using System.IO;

namespace CentralColab.App.Servicos;

public sealed record ResultadoLocalizacaoLauncher(
    bool Encontrado,
    string? Pasta,
    string? MensagemErro);

public static class LocalizadorLauncher
{
    public const string ArquivoBat = "Colab-T3.bat";
    public const string ArquivoScript = "colab-t3.sh";

    public static ResultadoLocalizacaoLauncher Localizar(string? pastaBase = null)
    {
        var origem = string.IsNullOrWhiteSpace(pastaBase)
            ? AppContext.BaseDirectory
            : pastaBase;

        if (!string.IsNullOrWhiteSpace(origem))
        {
            if (ContemLauncher(origem))
            {
                return new ResultadoLocalizacaoLauncher(true, Path.GetFullPath(origem), null);
            }

            var subpastaLauncher = Path.Combine(origem, "launcher");
            if (ContemLauncher(subpastaLauncher))
            {
                return new ResultadoLocalizacaoLauncher(true, Path.GetFullPath(subpastaLauncher), null);
            }

            var atual = new DirectoryInfo(origem);
            while (atual.Parent is not null)
            {
                atual = atual.Parent;
                if (ContemLauncher(atual.FullName))
                {
                    return new ResultadoLocalizacaoLauncher(true, atual.FullName, null);
                }

                var launcherNoPai = Path.Combine(atual.FullName, "launcher");
                if (ContemLauncher(launcherNoPai))
                {
                    return new ResultadoLocalizacaoLauncher(true, launcherNoPai, null);
                }
            }
        }

        return new ResultadoLocalizacaoLauncher(
            Encontrado: false,
            Pasta: null,
            MensagemErro: $"Arquivos do launcher ({ArquivoBat} e {ArquivoScript}) não foram encontrados na pasta do aplicativo, em 'launcher\\' nem nas pastas-pai.");
    }

    public static bool ContemLauncher(string pasta)
    {
        if (string.IsNullOrWhiteSpace(pasta) || !Directory.Exists(pasta))
        {
            return false;
        }

        return File.Exists(Path.Combine(pasta, ArquivoBat))
               && File.Exists(Path.Combine(pasta, ArquivoScript));
    }
}
