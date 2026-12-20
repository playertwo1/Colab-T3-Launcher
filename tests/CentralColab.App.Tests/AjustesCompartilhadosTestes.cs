using System.IO;
using CentralColab.App.Servicos;
using CentralColab.Core.Ajustes;
using Xunit;

namespace CentralColab.App.Tests;

public sealed class AjustesCompartilhadosTestes
{
    [Fact]
    public void Gravacao_que_falha_mantem_o_valor_anterior_e_nao_avisa_mudanca()
    {
        var bloqueio = Path.GetTempFileName();
        try
        {
            // O "diretório" do arquivo de ajustes é um arquivo comum: criar a pasta falha.
            var ajustes = new AjustesCompartilhados(new ArmazenamentoAjustes(Path.Combine(bloqueio, "ajustes.json")));
            var avisos = 0;
            ajustes.Alterados += (_, _) => avisos++;

            Assert.False(ajustes.TentarAtualizar(a => a with { RaizDrive = @"G:\Meu Drive" }, out var erro));
            Assert.NotNull(erro);
            Assert.Null(ajustes.Atual.RaizDrive);
            Assert.Equal(0, avisos);
        }
        finally
        {
            File.Delete(bloqueio);
        }
    }

    [Fact]
    public void Endereco_que_nao_e_https_nao_e_aberto()
    {
        Assert.False(new ServicoSistemaWindows().AbrirUrl(new Uri("file:///C:/Windows/notepad.exe"), out var erro));
        Assert.NotNull(erro);
    }
}
