using System.Text.Json;
using System.Text.RegularExpressions;

namespace CentralColab.Core.Status;

public static class AnalisadorStatusColab
{
    private static readonly JsonSerializerOptions OpcoesJson = new()
    {
        PropertyNameCaseInsensitive = true
    };

    public static StatusColab? AnalisarLinha(string? linha)
    {
        if (string.IsNullOrWhiteSpace(linha))
        {
            return null;
        }

        var aparada = linha.Trim();
        if (!aparada.StartsWith('{') || !aparada.EndsWith('}'))
        {
            return null;
        }

        try
        {
            using var doc = JsonDocument.Parse(aparada);
            if (doc.RootElement.ValueKind != JsonValueKind.Object || !doc.RootElement.TryGetProperty("state", out _))
            {
                return null;
            }

            return JsonSerializer.Deserialize<StatusColab>(aparada, OpcoesJson);
        }
        catch (JsonException)
        {
            return null;
        }
    }

    public static StatusColab? AnalisarLinhas(IEnumerable<string> linhas)
    {
        ArgumentNullException.ThrowIfNull(linhas);

        StatusColab? ultimoValido = null;
        foreach (var linha in linhas)
        {
            var analisado = AnalisarLinha(linha);
            if (analisado is not null)
            {
                ultimoValido = analisado;
            }
        }

        return ultimoValido;
    }
}

public static partial class TradutorFaseColab
{
    public static string? TraduzirLinha(string? linha)
    {
        if (string.IsNullOrWhiteSpace(linha))
        {
            return null;
        }

        var mFase = RegexFase().Match(linha);
        if (mFase.Success)
        {
            return mFase.Groups[1].Value.Trim();
        }

        if (RegexGpuAlocada().IsMatch(linha))
        {
            return "GPU real e VRAM verificadas";
        }

        if (RegexBaixando().IsMatch(linha))
        {
            return "download do modelo";
        }

        if (RegexPrimeiraResposta().IsMatch(linha))
        {
            return "primeira resposta do modelo";
        }

        if (RegexRespostaVm().IsMatch(linha))
        {
            return "resposta de texto validada";
        }

        if (RegexPronto().IsMatch(linha))
        {
            return "pronto: resposta final e API Windows acessível";
        }

        if (RegexFalha().IsMatch(linha))
        {
            return "falha ou confirmação necessária";
        }

        if (RegexParadaConfirmada().IsMatch(linha))
        {
            return "parada confirmada";
        }

        return null;
    }

    [GeneratedRegex(@"^Fase:\s*(.+)$", RegexOptions.CultureInvariant)]
    private static partial Regex RegexFase();

    [GeneratedRegex(@"^GPU alocada:", RegexOptions.CultureInvariant)]
    private static partial Regex RegexGpuAlocada();

    [GeneratedRegex(@"^Baixando\s", RegexOptions.CultureInvariant)]
    private static partial Regex RegexBaixando();

    [GeneratedRegex(@"aguardando texto útil|Aguardando a primeira resposta", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant)]
    private static partial Regex RegexPrimeiraResposta();

    [GeneratedRegex(@"^Resposta da VM:", RegexOptions.CultureInvariant)]
    private static partial Regex RegexRespostaVm();

    [GeneratedRegex(@"^PRONTO:", RegexOptions.CultureInvariant)]
    private static partial Regex RegexPronto();

    [GeneratedRegex(@"Falha|Falhou|NAO CONFIRMADO|erro", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant)]
    private static partial Regex RegexFalha();

    [GeneratedRegex(@"confirmada fora da lista", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant)]
    private static partial Regex RegexParadaConfirmada();
}
