using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;
using CentralColab.Core.Drive;

namespace CentralColab.Core.Midia;

public sealed record ItemRelatorioMidia
{
    [JsonPropertyName("tipo")] public string? Tipo { get; init; }
    [JsonPropertyName("titulo")] public string? Titulo { get; init; }
    [JsonPropertyName("ano")] public int? Ano { get; init; }
    [JsonPropertyName("temporada")] public int? Temporada { get; init; }
    [JsonPropertyName("episodio")] public int? Episodio { get; init; }
    [JsonPropertyName("codec_video")] public string? CodecVideo { get; init; }
    [JsonPropertyName("largura")] public int? Largura { get; init; }
    [JsonPropertyName("altura")] public int? Altura { get; init; }
    [JsonPropertyName("tamanho_bytes")] public long? TamanhoBytes { get; init; }
    [JsonPropertyName("estado_saida")] public string? EstadoSaida { get; init; }
    [JsonPropertyName("tem_legenda_pt_br")] public bool? TemLegendaPtBr { get; init; }
    [JsonPropertyName("origem")] public string? Origem { get; init; }
    [JsonPropertyName("destino")] public string? Destino { get; init; }

    /// <summary>Dois originais apontam para a mesma saída; o motor não converte nenhum dos dois.</summary>
    [JsonPropertyName("colisao_destino")] public bool? ColisaoDestino { get; init; }

    public bool SaidaDanificada => string.Equals(EstadoSaida, "danificada", StringComparison.Ordinal);

    public string NomeExibicao =>
        !string.IsNullOrWhiteSpace(Titulo) ? Titulo!
        : !string.IsNullOrWhiteSpace(Destino) ? Destino!
        : !string.IsNullOrWhiteSpace(Origem) ? Origem!
        : "Desconhecido";
}

public sealed record RelatorioMidiaJson
{
    [JsonPropertyName("resumo")] public IReadOnlyDictionary<string, JsonElement>? Resumo { get; init; }
    [JsonPropertyName("itens")] public IReadOnlyList<ItemRelatorioMidia?>? Itens { get; init; }
}

public sealed record RegistroConversaoMidia
{
    [JsonPropertyName("ok")] public bool? Ok { get; init; }
    [JsonPropertyName("origem_rel")] public string? OrigemRel { get; init; }
    [JsonPropertyName("destino")] public string? Destino { get; init; }
    [JsonPropertyName("tamanho_antes")] public long? TamanhoAntes { get; init; }
    [JsonPropertyName("tamanho_depois")] public long? TamanhoDepois { get; init; }
    [JsonPropertyName("economia_bytes")] public long? EconomiaBytes { get; init; }
    [JsonPropertyName("economia_pct")] public double? EconomiaPct { get; init; }
    [JsonPropertyName("encoder")] public string? Encoder { get; init; }
    [JsonPropertyName("duracao_s")] public double? DuracaoS { get; init; }
    [JsonPropertyName("erro")] public string? Erro { get; init; }
    /// <summary>Objeto com "fonte": texto quando há legenda, nulo quando não há.</summary>
    [JsonPropertyName("legenda_pt_br")] public JsonElement? Legenda { get; init; }
    [JsonPropertyName("timestamp")] public string? Timestamp { get; init; }

    public bool? TemLegendaPtBr =>
        Legenda is { ValueKind: JsonValueKind.Object } legenda && legenda.TryGetProperty("fonte", out var fonte)
            ? fonte.ValueKind == JsonValueKind.String
            : null;

    public long? EconomiaCalculada =>
        TamanhoAntes is { } antes && TamanhoDepois is { } depois
            ? antes - depois
            : null;
}

public enum TipoProblemaMidia
{
    Falha,
    Conflito,
    SaidaDanificada,
    SemLegendaPtBr
}

public sealed record ProblemaMidia(
    TipoProblemaMidia Tipo,
    string Titulo,
    string Detalhe,
    string? Origem,
    string? Destino)
{
    public string RotuloTipo => Tipo switch
    {
        TipoProblemaMidia.Falha => "Falha",
        TipoProblemaMidia.Conflito => "Conflito",
        TipoProblemaMidia.SaidaDanificada => "Saída danificada",
        TipoProblemaMidia.SemLegendaPtBr => "Sem legenda pt-BR",
        _ => "Desconhecido"
    };
}

public sealed record ResultadoRelatorioMidia(
    bool RelatorioExiste,
    bool RelatorioIlegivel,
    bool ConversaoExiste,
    bool ConversaoIlegivel,
    int LinhasIlegiveis,
    IReadOnlyDictionary<string, JsonElement>? Resumo,
    IReadOnlyList<ItemRelatorioMidia> Itens,
    IReadOnlyList<RegistroConversaoMidia> Conversoes,
    int? TotalConvertidos,
    int? TotalFalhas,
    int? TotalSemLegendaPtBr,
    int? TotalConflitos,
    long? EconomiaBytes,
    int QuantidadeComEconomia,
    IReadOnlyList<ProblemaMidia> Problemas,
    IReadOnlyList<string> Avisos);

public static class LeitorRelatorioMidia
{
    public const string NomeArquivoRelatorio = "_relatorio.json";
    public const string NomeArquivoConversao = "_conversao.jsonl";
    public const long LimiteTamanhoBytes = 50L * 1024 * 1024;

    private static readonly JsonSerializerOptions OpcoesJson = new()
    {
        PropertyNameCaseInsensitive = true
    };

    public static Task<ResultadoRelatorioMidia> LerAsync(
        string? raizDrive,
        CancellationToken cancellationToken = default)
        => LerAsync(raizDrive, LimiteTamanhoBytes, cancellationToken);

    public static async Task<ResultadoRelatorioMidia> LerAsync(
        string? raizDrive,
        long limiteBytes,
        CancellationToken cancellationToken = default)
    {
        var avisos = new List<string>();
        var pastaResultado = DestinosDrive.ResolverDestino(raizDrive ?? string.Empty, DestinoDrive.MidiaEstado, criarSeAusente: false);
        if (!pastaResultado.Valido || pastaResultado.CaminhoCompleto is null)
        {
            return CriarVazio(avisos);
        }

        var caminhoRelatorio = Path.Combine(pastaResultado.CaminhoCompleto, NomeArquivoRelatorio);
        var caminhoConversao = Path.Combine(pastaResultado.CaminhoCompleto, NomeArquivoConversao);

        var (relExiste, relIlegivel, relatorio) = await LerRelatorioAsync(caminhoRelatorio, limiteBytes, avisos, cancellationToken)
            .ConfigureAwait(false);
        var (convExiste, convIlegivel, linhasIlegiveis, conversoes) = await LerConversaoAsync(caminhoConversao, limiteBytes, avisos, cancellationToken)
            .ConfigureAwait(false);

        var itens = relatorio?.Itens?
            .Where(static i => i is not null)
            .Select(static i => i!)
            .ToList() ?? [];

        var destinosSemLegenda = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var problemas = new List<ProblemaMidia>();
        var conflitos = 0;
        var semLegenda = 0;

        // A conversão é mais nova que o inventário: se ela trouxe a legenda, o item deixou de ser pendência.
        var legendaPorDestino = conversoes
            .Where(static c => c.TemLegendaPtBr is not null && !string.IsNullOrWhiteSpace(c.Destino))
            .ToDictionary(static c => c.Destino!.Trim(), static c => c.TemLegendaPtBr!.Value, StringComparer.OrdinalIgnoreCase);

        foreach (var item in itens)
        {
            if (item.SaidaDanificada)
            {
                problemas.Add(new ProblemaMidia(
                    TipoProblemaMidia.SaidaDanificada,
                    item.NomeExibicao,
                    "A saída existente não passou na conferência. O original não foi alterado.",
                    item.Origem,
                    item.Destino));
            }

            if (item.ColisaoDestino == true)
            {
                conflitos++;
                problemas.Add(new ProblemaMidia(
                    TipoProblemaMidia.Conflito,
                    item.NomeExibicao,
                    "Mais de um original leva à mesma saída. Nenhum deles será convertido até você escolher.",
                    item.Origem,
                    item.Destino));
            }

            if (item.TemLegendaPtBr == false &&
                !(item.Destino is { } destino && legendaPorDestino.GetValueOrDefault(destino.Trim())))
            {
                semLegenda++;
                if (!string.IsNullOrWhiteSpace(item.Destino))
                {
                    destinosSemLegenda.Add(item.Destino.Trim());
                }

                problemas.Add(new ProblemaMidia(
                    TipoProblemaMidia.SemLegendaPtBr,
                    item.NomeExibicao,
                    "Legenda pt-BR ausente no relatório.",
                    item.Origem,
                    item.Destino));
            }
        }

        var convertidos = 0;
        var falhas = 0;
        long? economiaBytes = null;
        var quantidadeComEconomia = 0;

        foreach (var conv in conversoes)
        {
            if (conv.Ok == true)
            {
                convertidos++;
            }
            else if (conv.Ok == false)
            {
                falhas++;
                var titulo = !string.IsNullOrWhiteSpace(conv.Destino) ? conv.Destino!
                    : !string.IsNullOrWhiteSpace(conv.OrigemRel) ? conv.OrigemRel!
                    : "Desconhecido";
                var motivo = string.IsNullOrWhiteSpace(conv.Erro) ? "Desconhecido" : conv.Erro!.Trim();
                problemas.Add(new ProblemaMidia(
                    TipoProblemaMidia.Falha,
                    titulo,
                    $"Motivo: {motivo}",
                    conv.OrigemRel,
                    conv.Destino));
            }

            if (conv.Ok == true && conv.TemLegendaPtBr == false)
            {
                var chaveDestino = string.IsNullOrWhiteSpace(conv.Destino) ? null : conv.Destino.Trim();
                if (chaveDestino is null || destinosSemLegenda.Add(chaveDestino))
                {
                    semLegenda++;
                    var titulo = chaveDestino
                        ?? (!string.IsNullOrWhiteSpace(conv.OrigemRel) ? conv.OrigemRel! : "Desconhecido");
                    problemas.Add(new ProblemaMidia(
                        TipoProblemaMidia.SemLegendaPtBr,
                        titulo,
                        "Legenda pt-BR ausente na conversão.",
                        conv.OrigemRel,
                        conv.Destino));
                }
            }

            if (conv.EconomiaCalculada is { } economia)
            {
                economiaBytes = (economiaBytes ?? 0L) + economia;
                quantidadeComEconomia++;
            }
        }

        var temFonteLegenda = (relExiste && !relIlegivel) || (convExiste && !convIlegivel);
        var temFonteRelatorio = relExiste && !relIlegivel;
        var temFonteConversao = convExiste && !convIlegivel;

        return new ResultadoRelatorioMidia(
            RelatorioExiste: relExiste,
            RelatorioIlegivel: relIlegivel,
            ConversaoExiste: convExiste,
            ConversaoIlegivel: convIlegivel,
            LinhasIlegiveis: linhasIlegiveis,
            Resumo: relatorio?.Resumo,
            Itens: itens,
            Conversoes: conversoes,
            TotalConvertidos: temFonteConversao ? convertidos : null,
            TotalFalhas: temFonteConversao ? falhas : null,
            TotalSemLegendaPtBr: temFonteLegenda ? semLegenda : null,
            TotalConflitos: temFonteRelatorio ? conflitos : null,
            EconomiaBytes: temFonteConversao ? economiaBytes : null,
            QuantidadeComEconomia: quantidadeComEconomia,
            Problemas: problemas,
            Avisos: avisos);
    }

    private static ResultadoRelatorioMidia CriarVazio(IReadOnlyList<string> avisos) =>
        new(
            RelatorioExiste: false,
            RelatorioIlegivel: false,
            ConversaoExiste: false,
            ConversaoIlegivel: false,
            LinhasIlegiveis: 0,
            Resumo: null,
            Itens: [],
            Conversoes: [],
            TotalConvertidos: null,
            TotalFalhas: null,
            TotalSemLegendaPtBr: null,
            TotalConflitos: null,
            EconomiaBytes: null,
            QuantidadeComEconomia: 0,
            Problemas: [],
            Avisos: avisos);

    private static async Task<(bool Existe, bool Ilegivel, RelatorioMidiaJson? Relatorio)> LerRelatorioAsync(
        string caminho,
        long limiteBytes,
        List<string> avisos,
        CancellationToken ct)
    {
        try
        {
            if (!File.Exists(caminho))
            {
                return (false, false, null);
            }

            await using var stream = AbrirLeituraCompartilhada(caminho);
            if (stream.Length > limiteBytes)
            {
                avisos.Add($"O arquivo {NomeArquivoRelatorio} passa do limite de {FormatarLimite(limiteBytes)} e foi ignorado.");
                return (true, true, null);
            }

            var relatorio = await JsonSerializer.DeserializeAsync<RelatorioMidiaJson>(stream, OpcoesJson, ct)
                .ConfigureAwait(false);
            if (relatorio is null)
            {
                avisos.Add($"O arquivo {NomeArquivoRelatorio} está vazio ou inválido.");
                return (true, true, null);
            }

            return (true, false, relatorio);
        }
        catch (OperationCanceledException)
        {
            throw;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or JsonException)
        {
            avisos.Add($"Não consegui ler {NomeArquivoRelatorio}: {ex.Message}");
            return (true, true, null);
        }
    }

    private static async Task<(bool Existe, bool Ilegivel, int LinhasIlegiveis, IReadOnlyList<RegistroConversaoMidia> Conversoes)> LerConversaoAsync(
        string caminho,
        long limiteBytes,
        List<string> avisos,
        CancellationToken ct)
    {
        try
        {
            if (!File.Exists(caminho))
            {
                return (false, false, 0, []);
            }

            await using var stream = AbrirLeituraCompartilhada(caminho);
            if (stream.Length > limiteBytes)
            {
                avisos.Add($"O arquivo {NomeArquivoConversao} passa do limite de {FormatarLimite(limiteBytes)} e foi ignorado.");
                return (true, true, 0, []);
            }

            using var leitor = new StreamReader(stream, Encoding.UTF8, detectEncodingFromByteOrderMarks: true);
            var porDestino = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
            var resultado = new List<RegistroConversaoMidia>();
            var ilegiveis = 0;

            while (true)
            {
                ct.ThrowIfCancellationRequested();
                var linha = await leitor.ReadLineAsync(ct).ConfigureAwait(false);
                if (linha is null)
                {
                    break;
                }

                if (string.IsNullOrWhiteSpace(linha))
                {
                    continue;
                }

                RegistroConversaoMidia? registro;
                try
                {
                    registro = JsonSerializer.Deserialize<RegistroConversaoMidia>(linha, OpcoesJson);
                }
                catch (JsonException)
                {
                    ilegiveis++;
                    continue;
                }

                if (registro is null)
                {
                    ilegiveis++;
                    continue;
                }

                if (!string.IsNullOrWhiteSpace(registro.Destino))
                {
                    var chave = registro.Destino.Trim();
                    if (porDestino.TryGetValue(chave, out var indiceExistente))
                    {
                        resultado[indiceExistente] = registro;
                    }
                    else
                    {
                        porDestino[chave] = resultado.Count;
                        resultado.Add(registro);
                    }
                }
                else
                {
                    resultado.Add(registro);
                }
            }

            return (true, false, ilegiveis, resultado);
        }
        catch (OperationCanceledException)
        {
            throw;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            avisos.Add($"Não consegui ler {NomeArquivoConversao}: {ex.Message}");
            return (true, true, 0, []);
        }
    }

    private static FileStream AbrirLeituraCompartilhada(string caminho) =>
        new(
            caminho,
            FileMode.Open,
            FileAccess.Read,
            FileShare.ReadWrite | FileShare.Delete,
            bufferSize: 65536,
            useAsync: true);

    private static string FormatarLimite(long bytes) =>
        bytes >= 1024L * 1024L
            ? $"{bytes / (1024d * 1024d):N0} MB"
            : $"{bytes:N0} bytes";
}
