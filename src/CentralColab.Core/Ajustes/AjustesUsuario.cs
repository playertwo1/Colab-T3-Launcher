using System.Text.Json;
using System.Text.Json.Serialization;

namespace CentralColab.Core.Ajustes;

public sealed record AlertasConsumoAjustes
{
    [JsonPropertyName("ativos")]
    public bool Ativos { get; init; } = true;

    [JsonPropertyName("saldo_minimo")]
    public decimal? SaldoMinimo { get; init; }

    [JsonPropertyName("taxa_horaria_maxima")]
    public decimal? TaxaHorariaMaxima { get; init; }

    [JsonExtensionData]
    public Dictionary<string, JsonElement>? CamposExtras { get; init; }
}

public sealed record AjustesUsuario
{
    public const int VersaoAtual = 1;
    public const int IntervaloConsultaPadraoSegundos = 30;
    public const int IntervaloConsultaMinimoSegundos = 5;

    [JsonPropertyName("versao_esquema")]
    public int VersaoEsquema { get; init; } = VersaoAtual;

    [JsonPropertyName("raiz_drive")]
    public string? RaizDrive { get; init; }

    [JsonPropertyName("notebook_opencode")]
    public string? NotebookOpenCode { get; init; }

    [JsonPropertyName("notebook_midia")]
    public string? NotebookMidia { get; init; }

    [JsonPropertyName("alertas_consumo")]
    public AlertasConsumoAjustes AlertasConsumo { get; init; } = new();

    [JsonPropertyName("intervalo_consulta_segundos")]
    public int IntervaloConsultaSegundos { get; init; } = IntervaloConsultaPadraoSegundos;

    [JsonExtensionData]
    public Dictionary<string, JsonElement>? CamposExtras { get; init; }

    public static AjustesUsuario Padrao { get; } = new();

    public TimeSpan IntervaloConsulta =>
        TimeSpan.FromSeconds(Math.Max(IntervaloConsultaMinimoSegundos, IntervaloConsultaSegundos));
}

public sealed record ResultadoLeituraAjustes(
    AjustesUsuario Ajustes,
    bool ArquivoExistia,
    bool RestauradoDoPadrao,
    string? CaminhoBackupCorrompido,
    string? Aviso);
