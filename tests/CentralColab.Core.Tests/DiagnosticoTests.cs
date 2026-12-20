using System.Text;
using CentralColab.Core.Diagnostico;
using CentralColab.Core.Processos;
using Xunit;

namespace CentralColab.Core.Tests;

public sealed class DiagnosticoTests
{
    [Fact]
    public async Task VerificarAsync_RetornaSeteItens_ComUtf16NoWslL_EIsolaFalhas()
    {
        var executor = new ExecutorProcessoFalso
        {
            AoExecutarAsync = req =>
            {
                if (req.Executavel == "wsl.exe" && req.Argumentos.Contains("-l"))
                {
                    Assert.Equal(Encoding.Unicode, req.CodificacaoSaida);
                    return Task.FromResult(new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, ["Ubuntu\0"], []));
                }

                if (req.Executavel == "tailscale")
                {
                    throw new InvalidOperationException("Falha simulada na sonda Tailscale");
                }

                if (req.Executavel == "pwsh.exe")
                {
                    return Task.FromResult(new ResultadoProcesso(EstadoExecucaoProcesso.ExecutavelAusente, null, [], []));
                }

                if (req.Executavel == "tasklist.exe")
                {
                    return Task.FromResult(new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, ["GoogleDriveFS.exe 1234 Console"], []));
                }

                return Task.FromResult(new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, ["ok"], []));
            }
        };

        var verificador = new VerificadorDiagnostico(executor);
        var itens = await verificador.VerificarAsync();

        Assert.Equal(7, itens.Count);
        Assert.Equal(EstadoDiagnostico.Ok, itens.Single(i => i.Nome == "WSL").Estado);
        Assert.Equal(EstadoDiagnostico.Ok, itens.Single(i => i.Nome == "Ubuntu (WSL)").Estado);
        Assert.Equal(EstadoDiagnostico.Ok, itens.Single(i => i.Nome == "colab (Ubuntu)").Estado);
        Assert.Equal(EstadoDiagnostico.Ok, itens.Single(i => i.Nome == "Google Drive").Estado);
        Assert.Equal(EstadoDiagnostico.ComProblema, itens.Single(i => i.Nome == "Tailscale").Estado);
        Assert.Equal(EstadoDiagnostico.Ok, itens.Single(i => i.Nome == "OpenCode").Estado);

        var pwsh = itens.Single(i => i.Nome == "PowerShell 7");
        Assert.Equal(EstadoDiagnostico.Ausente, pwsh.Estado);
        Assert.True(pwsh.Opcional);
    }
}
