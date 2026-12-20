using System.Text.RegularExpressions;

namespace CentralColab.Core.Consumo;

public static partial class SanitizadorSaidaColab
{
    public static string Sanitizar(string? texto)
    {
        if (string.IsNullOrEmpty(texto))
        {
            return string.Empty;
        }

        var resultado = RegexUrlOAuth().Replace(texto, "[URL-REMOVIDA]");
        resultado = RegexEmail().Replace(resultado, "[EMAIL-REMOVIDO]");
        return resultado;
    }

    [GeneratedRegex(@"https?://\S+", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant)]
    private static partial Regex RegexUrlOAuth();

    [GeneratedRegex(@"[a-zA-Z0-9._%+\-]+@[a-zA-Z0-9.\-]+\.[a-zA-Z]{2,}", RegexOptions.CultureInvariant)]
    private static partial Regex RegexEmail();
}
