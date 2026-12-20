namespace CentralColab.Core.Drive;

public enum DestinoDrive
{
    MeuDrive,
    OpenCodeWorkspace,
    OpenCodeOutputs,
    OpenCodeLogs,
    OpenCodeDiagnostico,
    MidiaEntrada,
    MidiaBiblioteca,
    MidiaEstado
}

public sealed record ResultadoDestinoDrive(
    bool Valido,
    DestinoDrive Destino,
    string? CaminhoCompleto,
    string UrlWeb,
    bool Criada,
    string? MensagemErro = null);

public static class DestinosDrive
{
    public const string UrlMeuDriveWeb = "https://drive.google.com/drive/my-drive";

    public static string ObterCaminhoRelativo(DestinoDrive destino) => destino switch
    {
        DestinoDrive.MeuDrive => string.Empty,
        DestinoDrive.OpenCodeWorkspace => Path.Combine("opencode-glimmer-colab", "workspace"),
        DestinoDrive.OpenCodeOutputs => Path.Combine("opencode-glimmer-colab", "outputs"),
        DestinoDrive.OpenCodeLogs => Path.Combine("opencode-glimmer-colab", "logs"),
        DestinoDrive.OpenCodeDiagnostico => Path.Combine("opencode-glimmer-colab", "diagnostico"),
        DestinoDrive.MidiaEntrada => Path.Combine("midia-av1", "entrada"),
        DestinoDrive.MidiaBiblioteca => Path.Combine("midia-av1", "biblioteca"),
        DestinoDrive.MidiaEstado => Path.Combine("midia-av1", "estado"),
        _ => throw new ArgumentOutOfRangeException(nameof(destino), destino, "Destino do Drive desconhecido.")
    };

    public static ResultadoDestinoDrive ResolverDestino(
        string raizDrive,
        DestinoDrive destino,
        bool criarSeAusente = false)
    {
        var relativo = ObterCaminhoRelativo(destino);
        var resultado = ValidarCaminhoDentroDaRaiz(raizDrive, relativo);
        if (!resultado.Valido || resultado.CaminhoCompleto is null)
        {
            return new ResultadoDestinoDrive(
                Valido: false,
                Destino: destino,
                CaminhoCompleto: null,
                UrlWeb: UrlMeuDriveWeb,
                Criada: false,
                MensagemErro: resultado.MensagemErro);
        }

        var criada = false;
        if (criarSeAusente && !Directory.Exists(resultado.CaminhoCompleto))
        {
            Directory.CreateDirectory(resultado.CaminhoCompleto);
            criada = true;
        }

        return new ResultadoDestinoDrive(
            Valido: true,
            Destino: destino,
            CaminhoCompleto: resultado.CaminhoCompleto,
            UrlWeb: UrlMeuDriveWeb,
            Criada: criada);
    }

    public static (bool Valido, string? CaminhoCompleto, string? MensagemErro) ValidarCaminhoDentroDaRaiz(
        string raizDrive,
        string caminhoRelativo)
    {
        if (string.IsNullOrWhiteSpace(raizDrive))
        {
            return (false, null, "A raiz do Meu Drive não foi informada.");
        }

        if (caminhoRelativo is null)
        {
            return (false, null, "O caminho relativo é nulo.");
        }

        if (Path.IsPathRooted(caminhoRelativo))
        {
            return (false, null, "Caminho relativo não pode ser absoluto.");
        }

        var partes = caminhoRelativo
            .Split([Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar], StringSplitOptions.RemoveEmptyEntries);

        if (partes.Any(p => p == ".."))
        {
            return (false, null, "Caminho não pode conter navegação '..'.");
        }

        string raizCompleta;
        string destinoCompleto;
        try
        {
            raizCompleta = NormalizarDiretorio(Path.GetFullPath(raizDrive));
            destinoCompleto = partes.Length == 0
                ? raizCompleta
                : NormalizarDiretorio(Path.GetFullPath(Path.Combine([raizCompleta, .. partes])));
        }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or PathTooLongException)
        {
            return (false, null, $"Caminho inválido: {ex.Message}");
        }

        if (!EstaDentroDaRaiz(raizCompleta, destinoCompleto))
        {
            return (false, null, "O caminho resolvido escapa da raiz do Meu Drive.");
        }

        var raizCanonica = ResolverDestinoRealSeLink(raizCompleta) ?? raizCompleta;

        var atual = raizCompleta;
        foreach (var parte in partes)
        {
            atual = Path.Combine(atual, parte);
            if (!Directory.Exists(atual) && !File.Exists(atual))
            {
                break;
            }

            var alvoReal = ResolverDestinoRealSeLink(atual);
            if (alvoReal is not null && !EstaDentroDaRaiz(raizCanonica, NormalizarDiretorio(alvoReal)))
            {
                return (false, null, $"O segmento '{parte}' aponta para fora da raiz do Meu Drive (junction/link simbólico).");
            }
        }

        return (true, destinoCompleto, null);
    }

    private static string? ResolverDestinoRealSeLink(string caminho)
    {
        try
        {
            FileSystemInfo info = Directory.Exists(caminho)
                ? new DirectoryInfo(caminho)
                : new FileInfo(caminho);

            if ((info.Attributes & FileAttributes.ReparsePoint) == 0 && info.LinkTarget is null)
            {
                return null;
            }

            var destino = info.ResolveLinkTarget(returnFinalTarget: true);
            return destino?.FullName;
        }
        catch (IOException)
        {
            return null;
        }
        catch (UnauthorizedAccessException)
        {
            return null;
        }
    }

    private static string NormalizarDiretorio(string caminho) =>
        caminho.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);

    private static bool EstaDentroDaRaiz(string raizNormalizada, string candidatoNormalizado)
    {
        if (string.Equals(raizNormalizada, candidatoNormalizado, StringComparison.OrdinalIgnoreCase))
        {
            return true;
        }

        var prefixo = raizNormalizada + Path.DirectorySeparatorChar;
        return candidatoNormalizado.StartsWith(prefixo, StringComparison.OrdinalIgnoreCase);
    }
}
