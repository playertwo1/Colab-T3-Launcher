using System.Text.RegularExpressions;
using CentralColab.Core.Perfis;
using Xunit;

namespace CentralColab.Core.Tests;

public sealed partial class CatalogoPerfisTests
{
    [Fact]
    public void Todos_CorrespondeExatamenteAoProfileDoColabT3Sh()
    {
        var caminhoScript = LocalizarColabT3Sh();
        var conteudo = File.ReadAllText(caminhoScript);

        var blocoMatch = RegexBlocoProfile().Match(conteudo);
        Assert.True(blocoMatch.Success, "Função profile() não encontrada em colab-t3.sh.");

        var encontrados = new List<PerfilColab>();
        foreach (Match m in RegexLinhaPerfil().Matches(blocoMatch.Groups[1].Value))
        {
            encontrados.Add(new PerfilColab(
                Indice: int.Parse(m.Groups["idx"].Value),
                Nome: m.Groups["label"].Value,
                Gpu: m.Groups["gpu"].Value,
                Modelo: m.Groups["model"].Value,
                VramMinimaMib: int.Parse(m.Groups["min"].Value),
                Contexto: int.Parse(m.Groups["ctx"].Value)));
        }

        Assert.Equal(7, encontrados.Count);
        Assert.Equal(encontrados, CatalogoPerfis.Todos);
    }

    [Fact]
    public void ObterPorIndice_InexistenteRetornaNulo()
    {
        Assert.Null(CatalogoPerfis.ObterPorIndice(0));
        Assert.Null(CatalogoPerfis.ObterPorIndice(8));
        Assert.NotNull(CatalogoPerfis.ObterPorIndice(1));
    }

    private static string LocalizarColabT3Sh()
    {
        var dir = new DirectoryInfo(AppContext.BaseDirectory);
        while (dir is not null)
        {
            var candidato = Path.Combine(dir.FullName, "colab-t3.sh");
            if (File.Exists(candidato))
            {
                return candidato;
            }

            dir = dir.Parent;
        }

        throw new FileNotFoundException("colab-t3.sh não encontrado a partir do diretório de testes.");
    }

    [GeneratedRegex(@"profile\(\)\s*\{(?<body>.*?)\n\}", RegexOptions.Singleline | RegexOptions.CultureInvariant)]
    private static partial Regex RegexBlocoProfile();

    [GeneratedRegex(@"^\s*(?<idx>\d+)\)\s*label='(?<label>[^']+)';\s*gpu=(?<gpu>[^;]+);\s*model=(?<model>[^;]+);\s*minimum=(?<min>\d+);\s*ctx=(?<ctx>\d+)\s*;;", RegexOptions.Multiline | RegexOptions.CultureInvariant)]
    private static partial Regex RegexLinhaPerfil();
}
