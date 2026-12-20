using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Serialization;
using CentralColab.Core.Ajustes;

namespace CentralColab.Core.Sessao;

public enum ModalidadeVm
{
    OpenCode,
    Midia
}

public enum OrigemVinculoSessao
{
    Cli,
    NotebookAssistido
}

public sealed record VinculoSessao(
    [property: JsonPropertyName("modalidade")] ModalidadeVm Modalidade,
    [property: JsonPropertyName("marcador")] string Marcador,
    [property: JsonPropertyName("id_remoto")] string? IdRemoto,
    [property: JsonPropertyName("endpoint_remoto")] string? EndpointRemoto,
    [property: JsonPropertyName("nome_sessao")] string? NomeSessao,
    [property: JsonPropertyName("criado_em")] DateTimeOffset CriadoEm,
    [property: JsonPropertyName("origem")] OrigemVinculoSessao Origem)
{
    public static VinculoSessao Criar(
        ModalidadeVm modalidade,
        OrigemVinculoSessao origem,
        DateTimeOffset criadoEm,
        string? endpointRemoto = null,
        string? idRemoto = null,
        string? nomeSessao = null) =>
        new(
            Modalidade: modalidade,
            Marcador: Convert.ToHexStringLower(RandomNumberGenerator.GetBytes(16)),
            IdRemoto: string.IsNullOrWhiteSpace(idRemoto) ? null : idRemoto.Trim(),
            EndpointRemoto: string.IsNullOrWhiteSpace(endpointRemoto) ? null : endpointRemoto.Trim(),
            NomeSessao: string.IsNullOrWhiteSpace(nomeSessao) ? null : nomeSessao.Trim(),
            CriadoEm: criadoEm,
            Origem: origem);
}

public sealed class ArmazenamentoVinculoSessao
{
    private static readonly JsonSerializerOptions OpcoesJson = new()
    {
        WriteIndented = true,
        PropertyNameCaseInsensitive = true
    };

    public ArmazenamentoVinculoSessao(string? caminhoArquivo = null)
    {
        CaminhoArquivo = string.IsNullOrWhiteSpace(caminhoArquivo)
            ? ObterCaminhoPadrao()
            : caminhoArquivo;
    }

    public string CaminhoArquivo { get; }

    public static string ObterCaminhoPadrao()
    {
        var localAppData = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        return Path.Combine(localAppData, "CentralColab", "vinculo-sessao.json");
    }

    public VinculoSessao? Carregar()
    {
        if (!File.Exists(CaminhoArquivo))
        {
            return null;
        }

        try
        {
            var json = File.ReadAllText(CaminhoArquivo);
            return JsonSerializer.Deserialize<VinculoSessao>(json, OpcoesJson);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or JsonException)
        {
            return null;
        }
    }

    public void Salvar(VinculoSessao vinculo)
    {
        ArgumentNullException.ThrowIfNull(vinculo);
        var json = JsonSerializer.Serialize(vinculo, OpcoesJson);
        EscritaAtomicaArquivo.GravarTexto(CaminhoArquivo, json);
    }

    public void Limpar()
    {
        if (File.Exists(CaminhoArquivo))
        {
            File.Delete(CaminhoArquivo);
        }
    }
}
