using System.Text.RegularExpressions;

namespace CentralColab.Core.Sessao;

public sealed record ResultadoValidacaoNotebook(
    bool Valido,
    Uri? UrlAbertura,
    string? IdDrive,
    string? MensagemErro = null);

public static partial class ValidadorUrlNotebook
{
    public const string HostColab = "colab.research.google.com";
    public const string HostDrive = "drive.google.com";

    public static ResultadoValidacaoNotebook Validar(string? entrada)
    {
        if (string.IsNullOrWhiteSpace(entrada))
        {
            return new ResultadoValidacaoNotebook(
                false,
                null,
                null,
                "Informe a URL do notebook ou o ID do arquivo no Google Drive.");
        }

        var texto = entrada.Trim();

        if (!texto.Contains("://", StringComparison.Ordinal))
        {
            if (RegexIdDrive().IsMatch(texto))
            {
                var uri = new Uri($"https://{HostColab}/drive/{texto}");
                return new ResultadoValidacaoNotebook(true, uri, texto);
            }

            return new ResultadoValidacaoNotebook(
                false,
                null,
                null,
                "Valor inválido. Use uma URL https://colab.research.google.com/..., https://drive.google.com/... ou o ID do arquivo no Drive.");
        }

        if (!Uri.TryCreate(texto, UriKind.Absolute, out var url))
        {
            return new ResultadoValidacaoNotebook(false, null, null, "URL do notebook inválida.");
        }

        if (!string.Equals(url.Scheme, Uri.UriSchemeHttps, StringComparison.OrdinalIgnoreCase))
        {
            return new ResultadoValidacaoNotebook(false, null, null, "A URL do notebook deve usar HTTPS.");
        }

        if (!string.IsNullOrEmpty(url.UserInfo))
        {
            return new ResultadoValidacaoNotebook(false, null, null, "A URL não pode conter credenciais embutidas.");
        }

        var hostPermitido =
            string.Equals(url.Host, HostColab, StringComparison.OrdinalIgnoreCase) ||
            string.Equals(url.Host, HostDrive, StringComparison.OrdinalIgnoreCase);

        if (!hostPermitido)
        {
            return new ResultadoValidacaoNotebook(
                false,
                null,
                null,
                "Somente URLs de colab.research.google.com ou drive.google.com são permitidas.");
        }

        var idExtraido = ExtrairIdDrive(url);
        return new ResultadoValidacaoNotebook(true, url, idExtraido);
    }

    private static string? ExtrairIdDrive(Uri url)
    {
        var matchDrive = RegexIdNaUrl().Match(url.AbsolutePath);
        if (matchDrive.Success)
        {
            return matchDrive.Groups["id"].Value;
        }

        return null;
    }

    [GeneratedRegex("^[A-Za-z0-9_-]{10,128}$", RegexOptions.CultureInvariant)]
    private static partial Regex RegexIdDrive();

    [GeneratedRegex(@"/(?:drive|file/d)/(?<id>[A-Za-z0-9_-]{10,128})(?:/|$)", RegexOptions.CultureInvariant)]
    private static partial Regex RegexIdNaUrl();
}
