using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Serialization;
using System.Text.RegularExpressions;
using CentralColab.Core.Ajustes;

namespace CentralColab.Core.Drive;

public enum EstadoSondaDrive
{
    Aguardando,
    Confirmada,
    SemRetorno,
    Rejeitada
}

public sealed record PedidoSondaDrive(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("nonce")] string Nonce,
    [property: JsonPropertyName("criado_em")] DateTimeOffset CriadoEm);

public sealed record RespostaSondaDrive(
    [property: JsonPropertyName("id")] string? Id,
    [property: JsonPropertyName("geracao")] string? Geracao,
    [property: JsonPropertyName("sha256")] string? Sha256,
    [property: JsonPropertyName("respondido_em")] DateTimeOffset? RespondidoEm);

public sealed record RegistroSondaAtiva(
    PedidoSondaDrive Pedido,
    string Sha256Pedido,
    string CaminhoPedido,
    string CaminhoResposta,
    DateTimeOffset PrazoLimite,
    string? GeracaoEsperada);

public sealed record ResultadoSondaDrive(
    EstadoSondaDrive Estado,
    string Id,
    string? MotivoRejeicao,
    RespostaSondaDrive? Resposta,
    string Mensagem);

public sealed partial class SondaDrive
{
    private static readonly JsonSerializerOptions OpcoesJson = new()
    {
        WriteIndented = false,
        PropertyNameCaseInsensitive = true
    };

    private readonly string _diretorioDiagnostico;
    private readonly TimeProvider _relogio;
    private readonly HashSet<string> _arquivosCriados = new(StringComparer.OrdinalIgnoreCase);

    public SondaDrive(string raizDrive, TimeProvider? relogio = null)
    {
        var destino = DestinosDrive.ResolverDestino(raizDrive, DestinoDrive.OpenCodeDiagnostico, criarSeAusente: false);
        if (!destino.Valido || destino.CaminhoCompleto is null)
        {
            throw new InvalidOperationException(destino.MensagemErro ?? "Diretório de diagnóstico inválido.");
        }

        _diretorioDiagnostico = destino.CaminhoCompleto;
        _relogio = relogio ?? TimeProvider.System;
    }

    public string DiretorioDiagnostico => _diretorioDiagnostico;

    public static bool IdValido(string? id) =>
        !string.IsNullOrEmpty(id) && RegexIdSonda().IsMatch(id);

    public RegistroSondaAtiva EmitirPedido(
        TimeSpan prazo,
        string? id = null,
        string? geracaoEsperada = null)
    {
        if (prazo <= TimeSpan.Zero)
        {
            throw new ArgumentOutOfRangeException(nameof(prazo), "O prazo da sonda deve ser positivo.");
        }

        var idEfetivo = id ?? GerarId();
        if (!IdValido(idEfetivo))
        {
            throw new ArgumentException(
                "O ID da sonda deve corresponder ao formato ^[A-Za-z0-9_-]{1,64}$.",
                nameof(id));
        }

        Directory.CreateDirectory(_diretorioDiagnostico);

        var agora = _relogio.GetUtcNow();
        var nonce = Convert.ToHexStringLower(RandomNumberGenerator.GetBytes(16));
        var pedido = new PedidoSondaDrive(idEfetivo, nonce, agora);
        var bytes = JsonSerializer.SerializeToUtf8Bytes(pedido, OpcoesJson);
        var sha256 = Convert.ToHexStringLower(SHA256.HashData(bytes));

        var caminhoPedido = Path.Combine(_diretorioDiagnostico, $"pedido-{idEfetivo}.json");
        var caminhoResposta = Path.Combine(_diretorioDiagnostico, $"resposta-{idEfetivo}.json");

        EscritaAtomicaArquivo.GravarBytes(caminhoPedido, bytes);
        _arquivosCriados.Add(caminhoPedido);
        _arquivosCriados.Add(caminhoResposta);

        return new RegistroSondaAtiva(
            Pedido: pedido,
            Sha256Pedido: sha256,
            CaminhoPedido: caminhoPedido,
            CaminhoResposta: caminhoResposta,
            PrazoLimite: agora.Add(prazo),
            GeracaoEsperada: string.IsNullOrWhiteSpace(geracaoEsperada) ? null : geracaoEsperada);
    }

    public ResultadoSondaDrive VerificarResposta(RegistroSondaAtiva sonda)
    {
        ArgumentNullException.ThrowIfNull(sonda);
        var agora = _relogio.GetUtcNow();

        if (!File.Exists(sonda.CaminhoResposta))
        {
            return agora >= sonda.PrazoLimite
                ? new ResultadoSondaDrive(
                    EstadoSondaDrive.SemRetorno,
                    sonda.Pedido.Id,
                    "SemResposta",
                    null,
                    "A VM não retornou a resposta da sonda dentro do prazo.")
                : new ResultadoSondaDrive(
                    EstadoSondaDrive.Aguardando,
                    sonda.Pedido.Id,
                    null,
                    null,
                    "Aguardando resposta da VM.");
        }

        RespostaSondaDrive? resposta;
        try
        {
            var bytes = File.ReadAllBytes(sonda.CaminhoResposta);
            resposta = JsonSerializer.Deserialize<RespostaSondaDrive>(bytes, OpcoesJson);
        }
        catch (Exception ex) when (ex is JsonException or IOException or UnauthorizedAccessException)
        {
            return agora >= sonda.PrazoLimite
                ? new ResultadoSondaDrive(
                    EstadoSondaDrive.SemRetorno,
                    sonda.Pedido.Id,
                    "RespostaParcial",
                    null,
                    $"Resposta parcial ou ilegível até o fim do prazo: {ex.Message}")
                : new ResultadoSondaDrive(
                    EstadoSondaDrive.Aguardando,
                    sonda.Pedido.Id,
                    "RespostaParcial",
                    null,
                    "Resposta parcial ou em gravação; aguardando conclusão.");
        }

        if (resposta is null ||
            string.IsNullOrWhiteSpace(resposta.Id) ||
            string.IsNullOrWhiteSpace(resposta.Sha256) ||
            resposta.RespondidoEm is null)
        {
            return agora >= sonda.PrazoLimite
                ? new ResultadoSondaDrive(
                    EstadoSondaDrive.SemRetorno,
                    sonda.Pedido.Id,
                    "RespostaIncompleta",
                    resposta,
                    "Resposta da sonda permaneceu incompleta até o fim do prazo.")
                : new ResultadoSondaDrive(
                    EstadoSondaDrive.Aguardando,
                    sonda.Pedido.Id,
                    "RespostaIncompleta",
                    resposta,
                    "Resposta da sonda ainda está incompleta; aguardando.");
        }

        if (!string.Equals(resposta.Id, sonda.Pedido.Id, StringComparison.Ordinal))
        {
            return new ResultadoSondaDrive(
                EstadoSondaDrive.Rejeitada,
                sonda.Pedido.Id,
                "IdDivergente",
                resposta,
                "A resposta recebida pertence a outra sonda (ID divergente).");
        }

        if (!string.Equals(resposta.Sha256, sonda.Sha256Pedido, StringComparison.OrdinalIgnoreCase))
        {
            return new ResultadoSondaDrive(
                EstadoSondaDrive.Rejeitada,
                sonda.Pedido.Id,
                "HashDivergente",
                resposta,
                "O hash SHA-256 da resposta não confere com os bytes do pedido.");
        }

        // O carimbo não é comparado: os relógios do PC e da VM divergem e a VM arredonda
        // para segundos. O hash do pedido, que tem nonce aleatório, já prova que é recente.

        if (sonda.GeracaoEsperada is not null &&
            !string.Equals(resposta.Geracao, sonda.GeracaoEsperada, StringComparison.Ordinal))
        {
            return new ResultadoSondaDrive(
                EstadoSondaDrive.Rejeitada,
                sonda.Pedido.Id,
                "OutraGeracao",
                resposta,
                $"A resposta veio da geração '{resposta.Geracao ?? "ausente"}', diferente da geração atual '{sonda.GeracaoEsperada}'.");
        }

        return new ResultadoSondaDrive(
            EstadoSondaDrive.Confirmada,
            sonda.Pedido.Id,
            null,
            resposta,
            "Sonda ponta a ponta confirmada com ID, hash e geração compatíveis.");
    }

    /// <summary>
    /// Remove somente os arquivos pedido-/resposta- registrados por esta instância.
    /// </summary>
    public int LimparPropriosArquivos()
    {
        var removidos = 0;
        foreach (var caminho in _arquivosCriados.ToArray())
        {
            var nome = Path.GetFileName(caminho);
            if (!nome.StartsWith("pedido-", StringComparison.Ordinal) &&
                !nome.StartsWith("resposta-", StringComparison.Ordinal))
            {
                continue;
            }

            try
            {
                if (File.Exists(caminho))
                {
                    File.Delete(caminho);
                    removidos++;
                }
            }
            catch (IOException)
            {
            }
            catch (UnauthorizedAccessException)
            {
            }
        }

        _arquivosCriados.Clear();
        return removidos;
    }

    public static string GerarId() =>
        $"sonda-{Guid.NewGuid():N}";

    [GeneratedRegex("^[A-Za-z0-9_-]{1,64}$", RegexOptions.CultureInvariant)]
    private static partial Regex RegexIdSonda();
}
