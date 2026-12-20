using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows;
using Microsoft.Win32;

namespace CentralColab.App.Servicos;

/// <summary>Área de transferência do Windows atrás de interface para teste.</summary>
public interface IServicoAreaTransferencia
{
    bool CopiarTexto(string texto, out string? erro);
}

public sealed class ServicoAreaTransferenciaWpf : IServicoAreaTransferencia
{
    public bool CopiarTexto(string texto, out string? erro)
    {
        try
        {
            Clipboard.SetText(texto);
            erro = null;
            return true;
        }
        catch (Exception ex) when (ex is ExternalException or InvalidOperationException)
        {
            erro = "Não foi possível copiar para a área de transferência.";
            return false;
        }
    }
}

/// <summary>Diálogo de salvar e gravação de texto atrás de interface para teste.</summary>
public interface IServicoSalvarArquivo
{
    string? EscolherDestinoSalvar(string titulo, string nomePadrao, string filtro, string extensaoPadrao);
    bool GravarTexto(string caminho, string conteudo, out string? erro);
}

public sealed class ServicoSalvarArquivoWpf : IServicoSalvarArquivo
{
    public string? EscolherDestinoSalvar(string titulo, string nomePadrao, string filtro, string extensaoPadrao)
    {
        var dialogo = new SaveFileDialog
        {
            Title = titulo,
            FileName = nomePadrao,
            Filter = filtro,
            DefaultExt = extensaoPadrao,
            AddExtension = true,
            OverwritePrompt = true
        };

        return dialogo.ShowDialog() == true ? dialogo.FileName : null;
    }

    public bool GravarTexto(string caminho, string conteudo, out string? erro)
    {
        try
        {
            File.WriteAllText(caminho, conteudo, new UTF8Encoding(encoderShouldEmitUTF8Identifier: false));
            erro = null;
            return true;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or NotSupportedException or ArgumentException)
        {
            erro = $"Não foi possível salvar o arquivo: {ex.Message}";
            return false;
        }
    }
}
