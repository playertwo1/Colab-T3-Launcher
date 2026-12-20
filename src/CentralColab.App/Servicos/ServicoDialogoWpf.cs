using System.Diagnostics;
using System.IO;
using System.Windows;
using CentralColab.App.Janelas;

namespace CentralColab.App.Servicos;

public sealed class ServicoDialogoWpf : IServicoDialogo
{
    public bool ConfirmarAcao(string titulo, string mensagem, string rotuloConfirmar = "Confirmar", string rotuloCancelar = "Cancelar")
    {
        var dialogo = new DialogoConfirmacao(titulo, mensagem, rotuloConfirmar, rotuloCancelar)
        {
            Owner = ObterJanelaDona()
        };
        return dialogo.ShowDialog() == true;
    }

    public EscolhaFechamento PerguntarAoFechar(string mensagem)
    {
        var dialogo = new DialogoFechamento(mensagem)
        {
            Owner = ObterJanelaDona()
        };
        dialogo.ShowDialog();
        return dialogo.Escolha;
    }

    public void InformarErro(string titulo, string mensagem)
    {
        var dono = ObterJanelaDona();
        if (dono is not null)
        {
            MessageBox.Show(dono, mensagem, titulo, MessageBoxButton.OK, MessageBoxImage.Warning);
        }
        else
        {
            MessageBox.Show(mensagem, titulo, MessageBoxButton.OK, MessageBoxImage.Warning);
        }
    }

    public bool AbrirConfigurarOpenCode(string pastaLauncher, out string? erro)
    {
        erro = null;
        var script = Path.Combine(pastaLauncher, "configurar-opencode.ps1");
        if (!File.Exists(script))
        {
            erro = "O script 'configurar-opencode.ps1' não foi encontrado na pasta do launcher.";
            return false;
        }

        try
        {
            var executavel = EncontrarPowerShell7();
            if (executavel is null)
            {
                erro = "Este passo precisa do PowerShell 7. Instale pelo Terminal com: winget install Microsoft.PowerShell";
                return false;
            }

            var info = new ProcessStartInfo
            {
                FileName = executavel,
                UseShellExecute = true,
                WorkingDirectory = pastaLauncher,
                Arguments = $"-NoProfile -NoExit -ExecutionPolicy Bypass -File \"{script}\""
            };
            Process.Start(info);
            return true;
        }
        catch (Exception)
        {
            erro = "Não foi possível abrir a configuração do OpenCode. Verifique se o PowerShell está disponível.";
            return false;
        }
    }

    public bool AbrirCentralAntiga(string pastaLauncher, out string? erro)
    {
        erro = null;
        var bat = Path.Combine(pastaLauncher, LocalizadorLauncher.ArquivoBat);
        if (!File.Exists(bat))
        {
            erro = $"O arquivo '{LocalizadorLauncher.ArquivoBat}' não foi encontrado na pasta do launcher.";
            return false;
        }

        try
        {
            var info = new ProcessStartInfo
            {
                FileName = bat,
                UseShellExecute = true,
                WorkingDirectory = pastaLauncher
            };
            Process.Start(info);
            return true;
        }
        catch (Exception)
        {
            erro = "Não foi possível abrir a central antiga.";
            return false;
        }
    }

    /// <summary>
    /// Só aceita PowerShell 7 completo. Cópias embutidas em outros programas vêm sem a
    /// pasta Modules e não executam o script.
    /// </summary>
    private static string? EncontrarPowerShell7()
    {
        var pastas = new List<string>
        {
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "PowerShell", "7")
        };
        pastas.AddRange((Environment.GetEnvironmentVariable("PATH") ?? string.Empty)
            .Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries));

        foreach (var pasta in pastas)
        {
            var candidato = Path.Join(pasta, "pwsh.exe");
            var ehAtalhoDaLoja = pasta.TrimEnd('\\').EndsWith(@"Microsoft\WindowsApps", StringComparison.OrdinalIgnoreCase);
            if (File.Exists(candidato) &&
                (ehAtalhoDaLoja || Directory.Exists(Path.Join(pasta, "Modules", "Microsoft.PowerShell.Utility"))))
            {
                return candidato;
            }
        }

        return null;
    }

    private static Window? ObterJanelaDona()
    {
        var app = Application.Current;
        if (app is null)
        {
            return null;
        }

        foreach (Window janela in app.Windows)
        {
            if (janela.IsActive && janela.IsVisible)
            {
                return janela;
            }
        }

        return app.MainWindow is { IsVisible: true } main ? main : null;
    }
}
