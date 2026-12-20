using System.Text.Json;
using System.Text.Json.Serialization;
using CentralColab.Core.Sessao;

namespace CentralColab.Core.Vm;

/// <summary>Estado que o notebook grava no Drive. Campos ausentes ficam nulos: são desconhecidos, não zero.</summary>
public sealed record EstadoVm(
    [property: JsonPropertyName("modo")] string? Modo,
    [property: JsonPropertyName("geracao_id")] string? GeracaoId,
    [property: JsonPropertyName("inicio_utc")] DateTimeOffset? InicioUtc,
    [property: JsonPropertyName("atualizacao_utc")] DateTimeOffset? AtualizacaoUtc,
    [property: JsonPropertyName("fase")] string? Fase)
{
    [JsonPropertyName("contexto")] public int? Contexto { get; init; }
    [JsonPropertyName("modelo")] public string? Modelo { get; init; }
    [JsonPropertyName("servicos")] public IReadOnlyDictionary<string, bool>? Servicos { get; init; }
    [JsonPropertyName("painel_url")] public string? PainelUrl { get; init; }
    [JsonPropertyName("item_atual")] public string? ItemAtual { get; init; }
    [JsonPropertyName("encoder")] public string? Encoder { get; init; }
    [JsonPropertyName("totais")] public IReadOnlyDictionary<string, long>? Totais { get; init; }

    public bool Encerrada => string.Equals(Fase, "encerrado", StringComparison.Ordinal);

    /// <summary>Só devolve endereços https da rede Tailscale; o arquivo fica no Drive e pode ter sido alterado.</summary>
    public Uri? PainelValidado =>
        Uri.TryCreate(PainelUrl, UriKind.Absolute, out var uri) &&
        uri.Scheme == Uri.UriSchemeHttps &&
        uri.IsDefaultPort &&
        uri.UserInfo.Length == 0 &&
        uri.Host.EndsWith(".ts.net", StringComparison.OrdinalIgnoreCase)
            ? uri
            : null;
}

public enum SituacaoEstadoVm
{
    /// <summary>Nunca houve uma sessão desta modalidade nesta pasta.</summary>
    Ausente,
    Ilegivel,
    /// <summary>O último sinal é antigo: a VM pode ter caído ou o Drive pode estar atrasado.</summary>
    SemSinalRecente,
    Recente,
    Encerrada
}

public sealed record LeituraEstadoVm(SituacaoEstadoVm Situacao, EstadoVm? Estado, TimeSpan? Idade, string Mensagem);

public static class LeitorEstadoVm
{
    /// <summary>O notebook renova a cada 60 s; a folga cobre o atraso normal do Drive.</summary>
    public static readonly TimeSpan IdadeMaximaRecente = TimeSpan.FromMinutes(5);

    public static string ObterCaminho(string raizDrive, ModalidadeVm modalidade) => modalidade switch
    {
        ModalidadeVm.OpenCode => Path.Combine(raizDrive, "opencode-glimmer-colab", "logs", "vm.json"),
        ModalidadeVm.Midia => Path.Combine(raizDrive, "midia-av1", "estado", "vm.json"),
        _ => throw new ArgumentOutOfRangeException(nameof(modalidade), modalidade, "Modalidade desconhecida.")
    };

    public static LeituraEstadoVm Ler(string raizDrive, ModalidadeVm modalidade, TimeProvider? relogio = null)
    {
        var caminho = ObterCaminho(raizDrive, modalidade);
        EstadoVm? estado;
        try
        {
            if (!File.Exists(caminho))
            {
                return new LeituraEstadoVm(SituacaoEstadoVm.Ausente, null, null, "Nenhuma sessão registrada ainda.");
            }

            estado = JsonSerializer.Deserialize<EstadoVm>(File.ReadAllText(caminho));
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or JsonException)
        {
            return new LeituraEstadoVm(SituacaoEstadoVm.Ilegivel, null, null, "Não consegui ler o estado da VM no Drive.");
        }

        var modoEsperado = modalidade == ModalidadeVm.OpenCode ? "opencode" : "midia";
        if (estado?.AtualizacaoUtc is not { } atualizacao || estado.Modo != modoEsperado || string.IsNullOrWhiteSpace(estado.GeracaoId))
        {
            return new LeituraEstadoVm(SituacaoEstadoVm.Ilegivel, null, null, "O estado da VM no Drive está incompleto.");
        }

        var idade = (relogio ?? TimeProvider.System).GetUtcNow() - atualizacao;
        if (idade < TimeSpan.Zero)
        {
            idade = TimeSpan.Zero;
        }

        if (estado.Encerrada)
        {
            return new LeituraEstadoVm(SituacaoEstadoVm.Encerrada, estado, idade, "O notebook informou que salvou e encerrou.");
        }

        return idade <= IdadeMaximaRecente
            ? new LeituraEstadoVm(SituacaoEstadoVm.Recente, estado, idade, "A VM deu sinal recentemente.")
            : new LeituraEstadoVm(SituacaoEstadoVm.SemSinalRecente, estado, idade, "Sem sinal recente: a VM pode ter caído ou o Drive pode estar atrasado.");
    }
}
