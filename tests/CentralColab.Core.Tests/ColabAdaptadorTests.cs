using CentralColab.Core.Adaptador;
using CentralColab.Core.Consumo;
using CentralColab.Core.Perfis;
using CentralColab.Core.Processos;
using Xunit;

namespace CentralColab.Core.Tests;

public sealed class ColabAdaptadorTests
{
    [Fact]
    public async Task IniciarAsync_EscreveIndiceES_MantemStdinAberto_EBloqueiaCliqueDuplo()
    {
        var executor = new ExecutorProcessoFalso();
        var adaptador = new ColabAdaptador(executor, @"C:\projeto");

        var tarefaInicio = adaptador.IniciarAsync(CatalogoPerfis.Todos[0]);

        Assert.True(adaptador.InicioEmAndamento);
        var proc = Assert.Single(executor.ProcessosIniciados);
        Assert.True(proc.Requisicao.ManterEntradaAberta);
        Assert.Equal(["1\n", "s\n"], proc.EntradasEscritas);
        Assert.Equal(["-d", "Ubuntu", "--cd", @"C:\projeto", "--", "bash", "./colab-t3.sh", "--gui-start"], proc.Requisicao.Argumentos);

        var segundo = await adaptador.IniciarAsync(CatalogoPerfis.Todos[1]);
        Assert.False(segundo.Sucesso);
        Assert.True(segundo.JaEmAndamento);
        Assert.Contains("já em andamento", segundo.Mensagem, StringComparison.OrdinalIgnoreCase);

        // Status permanece permitido durante a reserva.
        var status = await adaptador.ConsultarStatusAsync();
        Assert.NotNull(status);

        // Cancelar envia "P" no stdin aberto.
        var cancelamento = await adaptador.CancelarReservaAsync();
        Assert.True(cancelamento.Solicitado);
        Assert.Contains("P", proc.EntradasEscritas);

        proc.Concluir(new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 1, [], []));
        var resInicio = await tarefaInicio;
        Assert.True(resInicio.Cancelada);
        Assert.False(adaptador.InicioEmAndamento);
    }

    [Fact]
    public async Task PararAsync_SoConfirmaComCodigoZeroESessionListedFalse_NuncaUsaAll()
    {
        const string jsonParada = """{"session_listed": false, "state": "stopped"}""";
        const string jsonDesconhecido = """{"session_listed": null, "state": "unknown"}""";

        var executorOk = new ExecutorProcessoFalso(req =>
            req.Argumentos.Contains("--status-json")
                ? new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, [jsonParada], [])
                : new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, [], []));

        var adaptadorOk = new ColabAdaptador(executorOk, @"C:\projeto");
        var resOk = await adaptadorOk.PararAsync();
        Assert.True(resOk.Confirmada);
        Assert.All(executorOk.Requisicoes, r => Assert.DoesNotContain("--all", r.Argumentos));

        var executorIncerto = new ExecutorProcessoFalso(req =>
            req.Argumentos.Contains("--status-json")
                ? new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, [jsonDesconhecido], [])
                : new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, [], []));

        var adaptadorIncerto = new ColabAdaptador(executorIncerto, @"C:\projeto");
        var resIncerto = await adaptadorIncerto.PararAsync();
        Assert.False(resIncerto.Confirmada);
        Assert.Contains("não confirmada", resIncerto.Mensagem, StringComparison.OrdinalIgnoreCase);
    }

    [Fact]
    public async Task ConsultarConsumoAsync_UsaBashLcComStdinFechado()
    {
        var executor = new ExecutorProcessoFalso(_ => new ResultadoProcesso(
            EstadoExecucaoProcesso.Concluido,
            0,
            [
                "Current balance: 123.45 compute units",
                "Usage rate: 4.20/hr",
                "Active assignments: 1"
            ],
            []));
        var relogio = new RelogioFalso(new DateTimeOffset(2026, 12, 20, 12, 0, 0, TimeSpan.Zero));
        var adaptador = new ColabAdaptador(executor, @"C:\projeto", relogio: relogio);

        var leitura = await adaptador.ConsultarConsumoAsync();

        var req = Assert.Single(executor.Requisicoes);
        Assert.Equal("wsl.exe", req.Executavel);
        Assert.Equal(["-d", "Ubuntu", "--", "bash", "-lc", "colab usage"], req.Argumentos);
        Assert.False(req.ManterEntradaAberta);
        Assert.Equal(EstadoConsumo.Disponivel, leitura.Estado);
        Assert.Equal(123.45m, leitura.Saldo);
    }
}
