using System.Text.Json.Serialization;

namespace CentralColab.Core.Status;

public enum EstadoSessaoColab
{
    Desconhecido,
    Parada,
    Iniciando,
    Pronta,
    NaoRegistrada
}

public sealed record ConsumoNoStatus(
    [property: JsonPropertyName("status")] string? Status,
    [property: JsonPropertyName("balance")] decimal? Saldo,
    [property: JsonPropertyName("hourly_rate")] decimal? TaxaHoraria,
    [property: JsonPropertyName("active_assignments")] int? AtribuicoesAtivas);

public sealed record StatusColab(
    [property: JsonPropertyName("session_registered")] bool? SessaoRegistrada,
    [property: JsonPropertyName("session_listed")] bool? SessaoListada,
    [property: JsonPropertyName("state")] string? EstadoBruto,
    [property: JsonPropertyName("profile_index")] int? IndicePerfil,
    [property: JsonPropertyName("profile")] string? Perfil,
    [property: JsonPropertyName("model")] string? Modelo,
    [property: JsonPropertyName("requested_gpu")] string? GpuSolicitada,
    [property: JsonPropertyName("actual_gpu")] string? GpuReal,
    [property: JsonPropertyName("vram_total_mib")] int? VramTotalMib,
    [property: JsonPropertyName("ollama_processor")] string? ProcessadorOllama,
    [property: JsonPropertyName("telemetry_status")] string? StatusTelemetria,
    [property: JsonPropertyName("windows_api_accessible")] bool? ApiWindowsAcessivel,
    [property: JsonPropertyName("last_read")] DateTimeOffset? UltimaLeitura,
    [property: JsonPropertyName("phase")] string? Fase,
    [property: JsonPropertyName("usage")] ConsumoNoStatus? Consumo)
{
    [JsonIgnore]
    public EstadoSessaoColab EstadoSessao
    {
        get
        {
            if (SessaoListada is null)
            {
                return EstadoSessaoColab.Desconhecido;
            }

            if (SessaoListada is false)
            {
                return EstadoSessaoColab.Parada;
            }

            return EstadoBruto?.ToLowerInvariant() switch
            {
                "ready" => EstadoSessaoColab.Pronta,
                "starting" => EstadoSessaoColab.Iniciando,
                "unregistered" => EstadoSessaoColab.NaoRegistrada,
                "stopped" => EstadoSessaoColab.Parada,
                _ => EstadoSessaoColab.Desconhecido
            };
        }
    }

    [JsonIgnore]
    public bool ConfirmadaParada => SessaoListada is false;
}
