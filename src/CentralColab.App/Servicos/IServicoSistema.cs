using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using Microsoft.Win32;

namespace CentralColab.App.Servicos;

/// <summary>Navegador, Explorer e seletor de pasta do Windows.</summary>
public interface IServicoSistema
{
    bool AbrirUrl(Uri url, out string? erro);
    bool AbrirPasta(string pasta, out string? erro);
    string? EscolherPasta(string titulo, string? pastaInicial = null);
}

public sealed class ServicoSistemaWindows : IServicoSistema
{
    public bool AbrirUrl(Uri url, out string? erro)
    {
        ArgumentNullException.ThrowIfNull(url);
        if (!url.IsAbsoluteUri || url.Scheme != Uri.UriSchemeHttps)
        {
            erro = "Só abro endereços https.";
            return false;
        }

        return Abrir(new ProcessStartInfo(url.AbsoluteUri) { UseShellExecute = true }, "Não consegui abrir o navegador padrão.", out erro);
    }

    public bool AbrirPasta(string pasta, out string? erro)
    {
        if (!Directory.Exists(pasta))
        {
            erro = "A pasta não está disponível agora. Confira se o Google Drive está aberto.";
            return false;
        }

        var info = new ProcessStartInfo("explorer.exe") { UseShellExecute = false };
        info.ArgumentList.Add(Path.GetFullPath(pasta));
        return Abrir(info, "Não consegui abrir o Explorador de Arquivos.", out erro);
    }

    public string? EscolherPasta(string titulo, string? pastaInicial = null)
    {
        var seletor = new OpenFolderDialog { Title = titulo };
        if (!string.IsNullOrWhiteSpace(pastaInicial) && Directory.Exists(pastaInicial))
        {
            seletor.InitialDirectory = pastaInicial;
        }

        return seletor.ShowDialog() == true ? seletor.FolderName : null;
    }

    private static bool Abrir(ProcessStartInfo info, string mensagem, out string? erro)
    {
        try
        {
            using var _ = Process.Start(info);
            erro = null;
            return true;
        }
        catch (Exception ex) when (ex is Win32Exception or InvalidOperationException or FileNotFoundException)
        {
            erro = mensagem;
            return false;
        }
    }
}
