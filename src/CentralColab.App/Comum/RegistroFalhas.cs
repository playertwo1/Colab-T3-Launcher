using System.IO;
using System.Text;
using System.Windows;

namespace CentralColab.App.Comum;

public static class RegistroFalhas
{
    private static readonly object Trava = new();

    public static string CaminhoArquivo => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "CentralColab",
        "logs",
        "falhas.log");

    /// <summary>
    /// Registra somente o tipo e a pilha da exceção, nunca a mensagem.
    /// </summary>
    public static void Registrar(string origem, Exception? excecao)
    {
        try
        {
            var texto = FormatarEntrada(origem, excecao);
            var caminho = CaminhoArquivo;
            var pasta = Path.GetDirectoryName(caminho);
            if (!string.IsNullOrEmpty(pasta))
            {
                Directory.CreateDirectory(pasta);
            }

            lock (Trava)
            {
                File.AppendAllText(caminho, texto, Encoding.UTF8);
            }
        }
        catch
        {
            // Não propaga falha ao registrar log.
        }
    }

    public static void AvisarUsuario(string? titulo = null)
    {
        try
        {
            MessageBox.Show(
                "Ocorreu uma falha inesperada e os detalhes técnicos (sem mensagens internas) foram gravados no registro de falhas.",
                titulo ?? "Central Colab — Falha inesperada",
                MessageBoxButton.OK,
                MessageBoxImage.Warning);
        }
        catch
        {
            // Sem interface disponível.
        }
    }

    private static string FormatarEntrada(string origem, Exception? excecao)
    {
        var sb = new StringBuilder();
        sb.Append('[').Append(DateTimeOffset.Now.ToString("O")).Append("] ");
        sb.Append("origem=").AppendLine(origem);

        var nivel = 0;
        var atual = excecao;
        while (atual is not null)
        {
            sb.Append("  excecao[").Append(nivel).Append("]=")
              .AppendLine(atual.GetType().FullName ?? atual.GetType().Name);

            if (!string.IsNullOrWhiteSpace(atual.StackTrace))
            {
                foreach (var linha in atual.StackTrace.Split(['\r', '\n'], StringSplitOptions.RemoveEmptyEntries))
                {
                    sb.Append("    ").AppendLine(linha);
                }
            }
            else
            {
                sb.AppendLine("    (sem pilha disponível)");
            }

            atual = atual.InnerException;
            nivel++;
        }

        if (nivel == 0)
        {
            sb.AppendLine("  excecao=desconhecida");
        }

        sb.AppendLine();
        return sb.ToString();
    }
}
