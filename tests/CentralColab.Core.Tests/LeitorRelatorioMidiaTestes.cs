using CentralColab.Core.Drive;
using CentralColab.Core.Midia;
using Xunit;

namespace CentralColab.Core.Tests;

public sealed class LeitorRelatorioMidiaTestes : IDisposable
{
    private readonly string _raiz = Directory.CreateTempSubdirectory("central-midia-").FullName;

    public void Dispose() => Directory.Delete(_raiz, recursive: true);

    private string PastaEstado
    {
        get
        {
            var pasta = Path.Combine(_raiz, DestinosDrive.ObterCaminhoRelativo(DestinoDrive.MidiaEstado));
            Directory.CreateDirectory(pasta);
            return pasta;
        }
    }

    [Fact]
    public async Task ArquivosAusentes_RetornaTotaisNulosSemFalhar()
    {
        var resultado = await LeitorRelatorioMidia.LerAsync(_raiz);

        Assert.False(resultado.RelatorioExiste);
        Assert.False(resultado.ConversaoExiste);
        Assert.Null(resultado.TotalConvertidos);
        Assert.Null(resultado.TotalFalhas);
        Assert.Null(resultado.TotalSemLegendaPtBr);
        Assert.Null(resultado.TotalConflitos);
        Assert.Null(resultado.EconomiaBytes);
        Assert.Empty(resultado.Problemas);
    }

    [Fact]
    public async Task JsonlTruncado_IgnoraUltimaLinhaEContaComoIlegivel()
    {
        var caminho = Path.Combine(PastaEstado, LeitorRelatorioMidia.NomeArquivoConversao);
        await File.WriteAllTextAsync(caminho, string.Join('\n',
        [
            """{"ok":true,"origem_rel":"a.mkv","destino":"a.av1.mkv","tamanho_antes":1000,"tamanho_depois":400,"legenda_pt_br":true}""",
            """{"ok":false,"origem_rel":"b.mkv","destino":"b.av1.mkv","erro":"ffmpeg falhou","legenda_pt_br":false}""",
            """{"ok":true,"origem_rel":"c.mkv","desti"""
        ]));

        var resultado = await LeitorRelatorioMidia.LerAsync(_raiz);

        Assert.True(resultado.ConversaoExiste);
        Assert.False(resultado.ConversaoIlegivel);
        Assert.Equal(1, resultado.LinhasIlegiveis);
        Assert.Equal(1, resultado.TotalConvertidos);
        Assert.Equal(1, resultado.TotalFalhas);
        Assert.Equal(1, resultado.TotalSemLegendaPtBr);
        Assert.Equal(600L, resultado.EconomiaBytes);
        Assert.Equal(1, resultado.QuantidadeComEconomia);
        Assert.Contains(resultado.Problemas, p => p.Tipo == TipoProblemaMidia.Falha && p.Detalhe.Contains("ffmpeg falhou", StringComparison.Ordinal));
    }

    [Fact]
    public async Task RepeticaoMesmoDestino_ValeAUltima()
    {
        var caminho = Path.Combine(PastaEstado, LeitorRelatorioMidia.NomeArquivoConversao);
        await File.WriteAllTextAsync(caminho, string.Join('\n',
        [
            """{"ok":false,"origem_rel":"filme.mkv","destino":"filme.av1.mkv","erro":"timeout","tamanho_antes":2000,"tamanho_depois":null}""",
            """{"ok":true,"origem_rel":"filme.mkv","destino":"filme.av1.mkv","tamanho_antes":2000,"tamanho_depois":800,"legenda_pt_br":true}"""
        ]));

        var resultado = await LeitorRelatorioMidia.LerAsync(_raiz);

        Assert.Single(resultado.Conversoes);
        Assert.Equal(1, resultado.TotalConvertidos);
        Assert.Equal(0, resultado.TotalFalhas);
        Assert.Equal(1200L, resultado.EconomiaBytes);
        Assert.Equal(1, resultado.QuantidadeComEconomia);
        Assert.DoesNotContain(resultado.Problemas, p => p.Tipo == TipoProblemaMidia.Falha);
    }

    [Fact]
    public async Task CamposNulos_PermanecemDesconhecidosEEconomiaSoSomaComAmbosTamanhos()
    {
        var caminhoRel = Path.Combine(PastaEstado, LeitorRelatorioMidia.NomeArquivoRelatorio);
        await File.WriteAllTextAsync(caminhoRel, """
        {
          "resumo": { "total": null },
          "itens": [
            { "tipo": null, "titulo": null, "ano": null, "temporada": null, "episodio": null, "codec_video": null, "largura": null, "altura": null, "tamanho_bytes": null, "estado_saida": null, "tem_legenda_pt_br": null, "origem": "o.mkv", "destino": "d.mkv" }
          ]
        }
        """);

        var caminhoConv = Path.Combine(PastaEstado, LeitorRelatorioMidia.NomeArquivoConversao);
        await File.WriteAllTextAsync(caminhoConv, string.Join('\n',
        [
            """{"ok":true,"destino":"d1.mkv","tamanho_antes":1000,"tamanho_depois":null,"legenda_pt_br":null}""",
            """{"ok":null,"destino":"d2.mkv","tamanho_antes":null,"tamanho_depois":500,"legenda_pt_br":null}"""
        ]));

        var resultado = await LeitorRelatorioMidia.LerAsync(_raiz);

        Assert.Single(resultado.Itens);
        Assert.Null(resultado.Itens[0].Titulo);
        Assert.Null(resultado.Itens[0].TamanhoBytes);
        Assert.Null(resultado.Itens[0].TemLegendaPtBr);
        Assert.Null(resultado.EconomiaBytes);
        Assert.Equal(0, resultado.QuantidadeComEconomia);
        Assert.Equal(0, resultado.TotalSemLegendaPtBr);
        Assert.Equal(0, resultado.TotalConflitos);
    }

    [Fact]
    public async Task ConflitosESemLegenda_SaoContadosEListados()
    {
        var caminhoRel = Path.Combine(PastaEstado, LeitorRelatorioMidia.NomeArquivoRelatorio);
        await File.WriteAllTextAsync(caminhoRel, """
        {
          "resumo": {},
          "itens": [
            { "titulo": "Filme A", "estado_saida": "conflito", "tem_legenda_pt_br": false, "origem": "a.mkv", "destino": "a.av1.mkv" },
            { "titulo": "Filme B", "estado_saida": "ok", "tem_legenda_pt_br": true, "origem": "b.mkv", "destino": "b.av1.mkv" }
          ]
        }
        """);

        var caminhoConv = Path.Combine(PastaEstado, LeitorRelatorioMidia.NomeArquivoConversao);
        await File.WriteAllTextAsync(caminhoConv,
            """{"ok":true,"destino":"a.av1.mkv","tamanho_antes":500,"tamanho_depois":250,"legenda_pt_br":false}""");

        var resultado = await LeitorRelatorioMidia.LerAsync(_raiz);

        Assert.Equal(1, resultado.TotalConflitos);
        Assert.Equal(1, resultado.TotalSemLegendaPtBr);
        Assert.Equal(250L, resultado.EconomiaBytes);
        Assert.Contains(resultado.Problemas, p => p.Tipo == TipoProblemaMidia.Conflito);
        Assert.Contains(resultado.Problemas, p => p.Tipo == TipoProblemaMidia.SemLegendaPtBr);
    }

    [Fact]
    public async Task ArquivoAcimaDoLimite_EhIgnoradoComAviso()
    {
        var caminhoConv = Path.Combine(PastaEstado, LeitorRelatorioMidia.NomeArquivoConversao);
        await File.WriteAllTextAsync(caminhoConv, """{"ok":true,"destino":"grande.mkv","tamanho_antes":1000,"tamanho_depois":500}""");

        var resultado = await LeitorRelatorioMidia.LerAsync(_raiz, limiteBytes: 10);

        Assert.True(resultado.ConversaoExiste);
        Assert.True(resultado.ConversaoIlegivel);
        Assert.Null(resultado.TotalConvertidos);
        Assert.NotEmpty(resultado.Avisos);
    }
}
