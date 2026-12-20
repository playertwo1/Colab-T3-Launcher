using CentralColab.Core.Adaptador;
using CentralColab.Core.Consumo;
using CentralColab.Core.Perfis;
using CentralColab.Core.Processos;
using Xunit;

namespace CentralColab.Core.Tests;

public sealed class AdaptadorAuditoriaTestes
{
    [Theory]
    [InlineData(0, true, false)]
    [InlineData(1, false, true)]
    public async Task Cancelamento_tardio_nao_esconde_vm_ligada(int codigo, bool sucesso, bool cancelada)
    {
        var executor = new ExecutorProcessoFalso();
        var adaptador = new ColabAdaptador(executor, @"C:\projeto");
        var inicio = adaptador.IniciarAsync(CatalogoPerfis.Todos[0]);
        var processo = Assert.Single(executor.ProcessosIniciados);
        await adaptador.CancelarReservaAsync();
        processo.Concluir(new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, codigo, [], []));

        var resultado = await inicio;

        Assert.Equal(sucesso, resultado.Sucesso);
        Assert.Equal(cancelada, resultado.Cancelada);
        if (sucesso) Assert.Contains("VM está ligada", resultado.Mensagem);
    }

    [Theory]
    [InlineData("Warning: Keyring 'Login' is locked; waiting on unlock prompt for 30s", EstadoConsumo.AutenticacaoNecessaria)]
    [InlineData("sem resposta", EstadoConsumo.Indisponivel)]
    public async Task Tempo_esgotado_preserva_o_motivo_da_cli(string linha, EstadoConsumo esperado)
    {
        var executor = new ExecutorProcessoFalso(_ => new ResultadoProcesso(EstadoExecucaoProcesso.TempoEsgotado, null, [], [linha]));

        var leitura = await new ColabAdaptador(executor, @"C:\projeto").ConsultarConsumoAsync();

        Assert.Equal(esperado, leitura.Estado);
        Assert.Null(leitura.Saldo);
    }
}
