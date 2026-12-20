using CentralColab.Core.Sessao;
using CentralColab.Core.Vm;
using Xunit;

namespace CentralColab.Core.Tests;

public sealed class EstadoVmTestes : IDisposable
{
    private readonly string _raiz = Directory.CreateTempSubdirectory("central-vm-").FullName;

    public void Dispose() => Directory.Delete(_raiz, recursive: true);

    private LeituraEstadoVm Gravar(ModalidadeVm modalidade, string json)
    {
        var caminho = LeitorEstadoVm.ObterCaminho(_raiz, modalidade);
        Directory.CreateDirectory(Path.GetDirectoryName(caminho)!);
        File.WriteAllText(caminho, json);
        return LeitorEstadoVm.Ler(_raiz, modalidade);
    }

    private static string Json(string modo, TimeSpan idade, string fase = "pronto", string extra = "") =>
        $$"""{"modo":"{{modo}}","geracao_id":"g1","inicio_utc":"2026-12-20T10:00:00Z","atualizacao_utc":"{{DateTimeOffset.UtcNow - idade:yyyy-MM-ddTHH:mm:ssZ}}","fase":"{{fase}}"{{extra}}}""";

    [Fact]
    public void ClassificaAusenteRecenteAntigaEncerradaEIlegivel()
    {
        Assert.Equal(SituacaoEstadoVm.Ausente, LeitorEstadoVm.Ler(_raiz, ModalidadeVm.Midia).Situacao);
        Assert.Equal(SituacaoEstadoVm.Recente, Gravar(ModalidadeVm.OpenCode, Json("opencode", TimeSpan.FromMinutes(1))).Situacao);
        Assert.Equal(SituacaoEstadoVm.SemSinalRecente, Gravar(ModalidadeVm.OpenCode, Json("opencode", TimeSpan.FromMinutes(20))).Situacao);
        Assert.Equal(SituacaoEstadoVm.Encerrada, Gravar(ModalidadeVm.OpenCode, Json("opencode", TimeSpan.FromDays(2), "encerrado")).Situacao);
        Assert.Equal(SituacaoEstadoVm.Ilegivel, Gravar(ModalidadeVm.OpenCode, "{\"modo\":").Situacao);
        Assert.Equal(SituacaoEstadoVm.Ilegivel, Gravar(ModalidadeVm.Midia, Json("opencode", TimeSpan.Zero)).Situacao);
    }

    [Fact]
    public void LeCamposDaMidiaEMantemAusentesComoDesconhecidos()
    {
        var estado = Gravar(ModalidadeVm.Midia, Json("midia", TimeSpan.Zero, "convertendo", ",\"item_atual\":\"a.mkv\",\"encoder\":null,\"totais\":{\"fila\":3}")).Estado!;

        Assert.Equal("a.mkv", estado.ItemAtual);
        Assert.Equal(3, estado.Totais!["fila"]);
        Assert.Null(estado.Encoder);
        Assert.Null(estado.Contexto);
    }

    [Theory]
    [InlineData("https://opencode-colab.exemplo.ts.net/", true)]
    [InlineData("http://opencode-colab.exemplo.ts.net/", false)]
    [InlineData("https://exemplo.com/.ts.net", false)]
    [InlineData("https://a:b@x.ts.net/", false)]
    [InlineData("file:///C:/x.exe", false)]
    public void PainelSoAceitaHttpsDaRedeTailscale(string url, bool aceito)
    {
        var estado = Gravar(ModalidadeVm.OpenCode, Json("opencode", TimeSpan.Zero, extra: $",\"painel_url\":\"{url}\"")).Estado!;
        Assert.Equal(aceito, estado.PainelValidado is not null);
    }
}
