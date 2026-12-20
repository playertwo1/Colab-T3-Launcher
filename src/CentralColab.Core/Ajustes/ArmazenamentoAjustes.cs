using System.Text;
using System.Text.Json;

namespace CentralColab.Core.Ajustes;

public sealed class ArmazenamentoAjustes
{
    private static readonly JsonSerializerOptions OpcoesJson = new()
    {
        WriteIndented = true,
        PropertyNameCaseInsensitive = true
    };

    private static readonly string[] TermosProibidos =
    [
        "senha",
        "password",
        "token",
        "secret",
        "segredo",
        "apikey",
        "api_key",
        "credencial",
        "credential"
    ];

    private readonly TimeProvider _relogio;

    public ArmazenamentoAjustes(string? caminhoArquivo = null, TimeProvider? relogio = null)
    {
        CaminhoArquivo = string.IsNullOrWhiteSpace(caminhoArquivo)
            ? ObterCaminhoPadrao()
            : caminhoArquivo;
        _relogio = relogio ?? TimeProvider.System;
    }

    public string CaminhoArquivo { get; }

    public static string ObterCaminhoPadrao()
    {
        var localAppData = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        return Path.Combine(localAppData, "CentralColab", "ajustes.json");
    }

    public ResultadoLeituraAjustes Carregar()
    {
        if (!File.Exists(CaminhoArquivo))
        {
            return new ResultadoLeituraAjustes(
                AjustesUsuario.Padrao,
                ArquivoExistia: false,
                RestauradoDoPadrao: false,
                CaminhoBackupCorrompido: null,
                Aviso: null);
        }

        string conteudo;
        try
        {
            conteudo = File.ReadAllText(CaminhoArquivo, Encoding.UTF8);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return new ResultadoLeituraAjustes(
                AjustesUsuario.Padrao,
                ArquivoExistia: true,
                RestauradoDoPadrao: true,
                CaminhoBackupCorrompido: null,
                Aviso: $"Não foi possível ler ajustes em '{CaminhoArquivo}': {ex.Message}. Usando valores padrão.");
        }

        try
        {
            using var doc = JsonDocument.Parse(conteudo);
            if (doc.RootElement.ValueKind != JsonValueKind.Object)
            {
                throw new JsonException("A raiz do arquivo de ajustes precisa ser um objeto JSON.");
            }

            var ajustes = JsonSerializer.Deserialize<AjustesUsuario>(conteudo, OpcoesJson)
                          ?? throw new JsonException("Não foi possível desserializar os ajustes.");

            return new ResultadoLeituraAjustes(
                Normalizar(ajustes),
                ArquivoExistia: true,
                RestauradoDoPadrao: false,
                CaminhoBackupCorrompido: null,
                Aviso: null);
        }
        catch (JsonException ex)
        {
            var backup = PreservarArquivoCorrompido();
            var aviso = backup is null
                ? $"Arquivo de ajustes corrompido ({ex.Message}). Valores padrão foram restaurados."
                : $"Arquivo de ajustes corrompido ({ex.Message}). Cópia preservada em '{backup}'. Valores padrão foram restaurados.";

            return new ResultadoLeituraAjustes(
                AjustesUsuario.Padrao,
                ArquivoExistia: true,
                RestauradoDoPadrao: true,
                CaminhoBackupCorrompido: backup,
                Aviso: aviso);
        }
    }

    public void Salvar(AjustesUsuario ajustes)
    {
        ArgumentNullException.ThrowIfNull(ajustes);
        GarantirSemCamposSensiveis(ajustes.CamposExtras);
        GarantirSemCamposSensiveis(ajustes.AlertasConsumo.CamposExtras);

        var normalizado = Normalizar(ajustes);
        var diretorio = Path.GetDirectoryName(CaminhoArquivo);
        if (!string.IsNullOrEmpty(diretorio))
        {
            Directory.CreateDirectory(diretorio);
        }

        var json = JsonSerializer.Serialize(normalizado, OpcoesJson);
        EscritaAtomicaArquivo.GravarTexto(CaminhoArquivo, json);
    }

    private string? PreservarArquivoCorrompido()
    {
        try
        {
            var diretorio = Path.GetDirectoryName(CaminhoArquivo) ?? ".";
            var nomeBase = Path.GetFileNameWithoutExtension(CaminhoArquivo);
            var extensao = Path.GetExtension(CaminhoArquivo);
            var carimbo = _relogio.GetUtcNow().ToString("yyyyMMdd-HHmmssfff");
            var destino = Path.Combine(diretorio, $"{nomeBase}.corrompido-{carimbo}{extensao}");
            var contador = 1;
            while (File.Exists(destino))
            {
                destino = Path.Combine(diretorio, $"{nomeBase}.corrompido-{carimbo}-{contador}{extensao}");
                contador++;
            }

            File.Move(CaminhoArquivo, destino, overwrite: false);
            return destino;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return null;
        }
    }

    private static AjustesUsuario Normalizar(AjustesUsuario ajustes)
    {
        var intervalo = ajustes.IntervaloConsultaSegundos < AjustesUsuario.IntervaloConsultaMinimoSegundos
            ? AjustesUsuario.IntervaloConsultaMinimoSegundos
            : ajustes.IntervaloConsultaSegundos;

        return ajustes with
        {
            IntervaloConsultaSegundos = intervalo,
            AlertasConsumo = ajustes.AlertasConsumo ?? new AlertasConsumoAjustes()
        };
    }

    private static void GarantirSemCamposSensiveis(IReadOnlyDictionary<string, JsonElement>? camposExtras)
    {
        if (camposExtras is null)
        {
            return;
        }

        foreach (var chave in camposExtras.Keys)
        {
            var normalizada = chave.ToLowerInvariant();
            if (TermosProibidos.Any(termo => normalizada.Contains(termo, StringComparison.Ordinal)))
            {
                throw new InvalidOperationException(
                    $"O campo '{chave}' não é permitido em ajustes.json: senhas e tokens nunca devem ser armazenados.");
            }
        }
    }
}

internal static class EscritaAtomicaArquivo
{
    public static void GravarTexto(string caminhoDestino, string conteudo)
        => GravarBytes(caminhoDestino, Encoding.UTF8.GetBytes(conteudo));

    public static void GravarBytes(string caminhoDestino, byte[] bytes)
    {
        var diretorio = Path.GetDirectoryName(caminhoDestino);
        if (!string.IsNullOrEmpty(diretorio))
        {
            Directory.CreateDirectory(diretorio);
        }

        var temporario = Path.Combine(
            string.IsNullOrEmpty(diretorio) ? "." : diretorio,
            $".{Path.GetFileName(caminhoDestino)}.{Guid.NewGuid():N}.tmp");

        try
        {
            using (var fluxo = new FileStream(
                       temporario,
                       FileMode.CreateNew,
                       FileAccess.Write,
                       FileShare.None,
                       bufferSize: 4096,
                       FileOptions.WriteThrough))
            {
                fluxo.Write(bytes, 0, bytes.Length);
                fluxo.Flush(flushToDisk: true);
            }

            File.Move(temporario, caminhoDestino, overwrite: true);
        }
        catch
        {
            try
            {
                if (File.Exists(temporario))
                {
                    File.Delete(temporario);
                }
            }
            catch (IOException)
            {
            }
            catch (UnauthorizedAccessException)
            {
            }

            throw;
        }
    }
}
