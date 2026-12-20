using System.Collections.Concurrent;
using CentralColab.Core.Processos;
using Xunit;

namespace CentralColab.Core.Tests;

public sealed class ExecutorProcessoTests
{
    [Fact]
    public async Task ExecutarAsync_ComSaidaGrandeEmStdoutEStderr_DrenaEmParaleloSemTravamento()
    {
        var executor = new ExecutorProcesso();
        var stdoutAoVivo = new ConcurrentQueue<string>();
        var stderrAoVivo = new ConcurrentQueue<string>();

        var resultado = await executor.ExecutarAsync(new RequisicaoProcesso
        {
            Executavel = "cmd.exe",
            Argumentos = ["/c", "for /L %i in (1,1,400) do @(echo OUT_%i & echo ERR_%i 1>&2)"],
            TempoLimite = TimeSpan.FromSeconds(15),
            AoReceberStdout = stdoutAoVivo.Enqueue,
            AoReceberStderr = stderrAoVivo.Enqueue
        });

        Assert.Equal(EstadoExecucaoProcesso.Concluido, resultado.Estado);
        Assert.Equal(0, resultado.CodigoSaida);
        Assert.Equal(400, resultado.LinhasStdout.Count);
        Assert.Equal(400, resultado.LinhasStderr.Count);
        Assert.Equal(400, stdoutAoVivo.Count);
        Assert.Equal(400, stderrAoVivo.Count);
    }

    [Fact]
    public async Task ExecutarAsync_QuandoTempoEsgota_RetornaTempoEsgotado()
    {
        var executor = new ExecutorProcesso();

        var resultado = await executor.ExecutarAsync(new RequisicaoProcesso
        {
            Executavel = "cmd.exe",
            Argumentos = ["/c", "ping -n 10 127.0.0.1 >nul"],
            TempoLimite = TimeSpan.FromMilliseconds(350)
        });

        Assert.Equal(EstadoExecucaoProcesso.TempoEsgotado, resultado.Estado);
        Assert.Null(resultado.CodigoSaida);
    }

    [Fact]
    public async Task ExecutarAsync_QuandoCancelado_RetornaCancelado()
    {
        var executor = new ExecutorProcesso();
        using var cts = new CancellationTokenSource(TimeSpan.FromMilliseconds(350));

        var resultado = await executor.ExecutarAsync(new RequisicaoProcesso
        {
            Executavel = "cmd.exe",
            Argumentos = ["/c", "ping -n 10 127.0.0.1 >nul"],
            TempoLimite = TimeSpan.FromSeconds(15)
        }, cts.Token);

        Assert.Equal(EstadoExecucaoProcesso.Cancelado, resultado.Estado);
        Assert.Null(resultado.CodigoSaida);
    }

    [Fact]
    public async Task ExecutarAsync_ExecutavelInexistente_RetornaExecutavelAusenteSemExcecao()
    {
        var executor = new ExecutorProcesso();

        var resultado = await executor.ExecutarAsync(new RequisicaoProcesso
        {
            Executavel = "executavel_que_nao_existe_central_colab_xyz.exe",
            Argumentos = ["--version"]
        });

        Assert.Equal(EstadoExecucaoProcesso.ExecutavelAusente, resultado.Estado);
        Assert.Null(resultado.CodigoSaida);
        Assert.False(string.IsNullOrWhiteSpace(resultado.MensagemErro));
    }
}
