using System.Text.Json;
using System.Text.Json.Serialization;

namespace CentralColab.Core.Drive;

public enum EstadoLeituraUltimoSync
{
    Ok,
    Ausente,
    Parcial,
    Erro
}

public sealed record RegistroUltimoSync(
    [property: JsonPropertyName("quando")] DateTimeOffset? Quando,
    [property: JsonPropertyName("motivo")] string? Motivo,
    [property: JsonPropertyName("resultado")] string? Resultado,
    [property: JsonPropertyName("geracao")] string? Geracao,
    [property: JsonPropertyName("detalhe")] string? Detalhe);

public sealed record ResultadoUltimoSync(
    EstadoLeituraUltimoSync Estado,
    RegistroUltimoSync? Registro,
    TimeSpan? Idade,
    bool RelogioAdiantado,
    string TextoIdade,
    string? Aviso = null);

public static class LeitorUltimoSync
{
    public const string NomeArquivo = "ultimo-sync.json";

    private static readonly JsonSerializerOptions OpcoesJson = new()
    {
        PropertyNameCaseInsensitive = true
    };

    public static ResultadoUltimoSync LerDaRaiz(string raizDrive, TimeProvider? relogio = null)
    {
        var destino = DestinosDrive.ResolverDestino(raizDrive, DestinoDrive.OpenCodeLogs, criarSeAusente: false);
        if (!destino.Valido || destino.CaminhoCompleto is null)
        {
            return new ResultadoUltimoSync(
                EstadoLeituraUltimoSync.Erro,
                null,
                null,
                false,
                "idade desconhecida",
                destino.MensagemErro);
        }

        return LerArquivo(Path.Combine(destino.CaminhoCompleto, NomeArquivo), relogio);
    }

    public static ResultadoUltimoSync LerArquivo(string caminhoArquivo, TimeProvider? relogio = null)
    {
        if (string.IsNullOrWhiteSpace(caminhoArquivo) || !File.Exists(caminhoArquivo))
        {
            return new ResultadoUltimoSync(
                EstadoLeituraUltimoSync.Ausente,
                null,
                null,
                false,
                "sem registro",
                "Arquivo ultimo-sync.json ainda não existe.");
        }

        string conteudo;
        try
        {
            conteudo = File.ReadAllText(caminhoArquivo);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return new ResultadoUltimoSync(
                EstadoLeituraUltimoSync.Erro,
                null,
                null,
                false,
                "idade desconhecida",
                $"Não foi possível ler ultimo-sync.json: {ex.Message}");
        }

        if (string.IsNullOrWhiteSpace(conteudo))
        {
            return new ResultadoUltimoSync(
                EstadoLeituraUltimoSync.Parcial,
                null,
                null,
                false,
                "idade desconhecida",
                "Arquivo ultimo-sync.json está vazio ou em gravação.");
        }

        RegistroUltimoSync? registro;
        try
        {
            registro = JsonSerializer.Deserialize<RegistroUltimoSync>(conteudo, OpcoesJson);
        }
        catch (JsonException ex)
        {
            return new ResultadoUltimoSync(
                EstadoLeituraUltimoSync.Parcial,
                null,
                null,
                false,
                "idade desconhecida",
                $"Arquivo ultimo-sync.json parcial ou inválido: {ex.Message}");
        }

        if (registro is null)
        {
            return new ResultadoUltimoSync(
                EstadoLeituraUltimoSync.Parcial,
                null,
                null,
                false,
                "idade desconhecida",
                "Arquivo ultimo-sync.json sem conteúdo utilizável.");
        }

        var parcial = registro.Quando is null || string.IsNullOrWhiteSpace(registro.Resultado);
        var agora = (relogio ?? TimeProvider.System).GetUtcNow();

        TimeSpan? idade = null;
        var relogioAdiantado = false;
        string textoIdade;
        string? aviso = null;

        if (registro.Quando is null)
        {
            textoIdade = "idade desconhecida";
            aviso = "Registro parcial: campo 'quando' ausente.";
        }
        else
        {
            var diferenca = agora - registro.Quando.Value.ToUniversalTime();
            if (diferenca < TimeSpan.Zero)
            {
                relogioAdiantado = true;
                idade = TimeSpan.Zero;
                var adiantamento = diferenca.Negate();
                textoIdade = $"agora (relógio da VM +{FormatarDuracao(adiantamento)})";
                aviso = $"O relógio da VM está adiantado em {FormatarDuracao(adiantamento)} em relação a este PC.";
            }
            else
            {
                idade = diferenca;
                textoIdade = $"há {FormatarDuracao(diferenca)}";
            }
        }

        if (parcial && aviso is null)
        {
            aviso = "Registro parcial: campo 'resultado' ausente.";
        }

        return new ResultadoUltimoSync(
            Estado: parcial ? EstadoLeituraUltimoSync.Parcial : EstadoLeituraUltimoSync.Ok,
            Registro: registro,
            Idade: idade,
            RelogioAdiantado: relogioAdiantado,
            TextoIdade: textoIdade,
            Aviso: aviso);
    }

    private static string FormatarDuracao(TimeSpan duracao)
    {
        if (duracao.TotalSeconds < 60)
        {
            return $"{Math.Max(0, (int)duracao.TotalSeconds)} s";
        }

        if (duracao.TotalMinutes < 60)
        {
            return $"{(int)duracao.TotalMinutes} min";
        }

        if (duracao.TotalHours < 24)
        {
            return $"{(int)duracao.TotalHours} h {duracao.Minutes} min";
        }

        return $"{(int)duracao.TotalDays} d {duracao.Hours} h";
    }
}
