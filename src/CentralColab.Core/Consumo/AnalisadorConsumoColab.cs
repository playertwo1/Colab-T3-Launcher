using System.Globalization;
using System.Text.RegularExpressions;

namespace CentralColab.Core.Consumo;

public enum EstadoConsumo
{
    Disponivel,
    AutenticacaoNecessaria,
    Indisponivel,
    FormatoDesconhecido
}

public sealed record LeituraConsumo(
    EstadoConsumo Estado,
    decimal? Saldo,
    decimal? TaxaHoraria,
    int? AtribuicoesAtivas,
    DateTimeOffset LidaEmUtc,
    string? Mensagem,
    IReadOnlyList<string> Avisos)
{
    public bool Valida => Estado == EstadoConsumo.Disponivel
                          && Saldo.HasValue
                          && TaxaHoraria.HasValue
                          && AtribuicoesAtivas.HasValue;

    public decimal? AutonomiaHoras => Valida && TaxaHoraria!.Value > 0m
        ? Saldo!.Value / TaxaHoraria.Value
        : null;

    public bool TotalCompartilhado => AtribuicoesAtivas is > 1;
}

public static partial class AnalisadorConsumoColab
{
    public static LeituraConsumo Analisar(
        IEnumerable<string> linhas,
        int? codigoSaida,
        DateTimeOffset lidaEmUtc)
    {
        ArgumentNullException.ThrowIfNull(linhas);

        var todasLinhas = linhas.Select(l => l ?? string.Empty).ToList();
        var textoCompleto = string.Join("\n", todasLinhas);
        var avisos = new List<string>();

        decimal? saldo = null;
        decimal? taxa = null;
        int? atribuicoes = null;

        foreach (var linha in todasLinhas)
        {
            var sanitizada = SanitizadorSaidaColab.Sanitizar(linha.Trim());
            if (string.IsNullOrEmpty(sanitizada))
            {
                continue;
            }

            if (sanitizada.Contains("Warning", StringComparison.OrdinalIgnoreCase))
            {
                avisos.Add(sanitizada);
            }

            var mSaldo = RegexSaldo().Match(sanitizada);
            if (mSaldo.Success && decimal.TryParse(mSaldo.Groups[1].Value, NumberStyles.Number, CultureInfo.InvariantCulture, out var saldoParsed))
            {
                saldo = saldoParsed;
                continue;
            }

            var mTaxa = RegexTaxa().Match(sanitizada);
            if (mTaxa.Success && decimal.TryParse(mTaxa.Groups[1].Value, NumberStyles.Number, CultureInfo.InvariantCulture, out var taxaParsed))
            {
                taxa = taxaParsed;
                continue;
            }

            var mAtribuicoes = RegexAtribuicoes().Match(sanitizada);
            if (mAtribuicoes.Success && int.TryParse(mAtribuicoes.Groups[1].Value, NumberStyles.Integer, CultureInfo.InvariantCulture, out var atrParsed))
            {
                atribuicoes = atrParsed;
            }
        }

        // Um simples aviso de Keyring seguido das três linhas válidas é Disponivel.
        if (saldo.HasValue && taxa.HasValue && atribuicoes.HasValue)
        {
            return new LeituraConsumo(
                EstadoConsumo.Disponivel,
                saldo,
                taxa,
                atribuicoes,
                lidaEmUtc.ToUniversalTime(),
                Mensagem: atribuicoes > 1
                    ? "Mais de uma atribuição ativa: o total não pertence apenas a esta VM."
                    : null,
                Avisos: avisos);
        }

        var textoSanitizado = SanitizadorSaidaColab.Sanitizar(textoCompleto);
        if (IndicaAutenticacaoNecessaria(textoCompleto))
        {
            return new LeituraConsumo(
                EstadoConsumo.AutenticacaoNecessaria,
                Saldo: null,
                TaxaHoraria: null,
                AtribuicoesAtivas: null,
                lidaEmUtc.ToUniversalTime(),
                Mensagem: "Autenticação necessária para consultar o consumo do Colab.",
                Avisos: avisos);
        }

        if (textoCompleto.Contains("failed to fetch compute-unit info", StringComparison.OrdinalIgnoreCase)
            || (codigoSaida.HasValue && codigoSaida.Value != 0))
        {
            return new LeituraConsumo(
                EstadoConsumo.Indisponivel,
                Saldo: null,
                TaxaHoraria: null,
                AtribuicoesAtivas: null,
                lidaEmUtc.ToUniversalTime(),
                Mensagem: "Informações de consumo indisponíveis no momento.",
                Avisos: avisos);
        }

        return new LeituraConsumo(
            EstadoConsumo.FormatoDesconhecido,
            Saldo: null,
            TaxaHoraria: null,
            AtribuicoesAtivas: null,
            lidaEmUtc.ToUniversalTime(),
            Mensagem: string.IsNullOrWhiteSpace(textoSanitizado)
                ? "Saída vazia ao consultar consumo."
                : "Formato de saída de consumo não reconhecido.",
            Avisos: avisos);
    }

    private static bool IndicaAutenticacaoNecessaria(string texto)
    {
        return texto.Contains("Keyring", StringComparison.OrdinalIgnoreCase)
               || texto.Contains("To authorize colab-cli", StringComparison.OrdinalIgnoreCase)
               || texto.Contains("authorization code", StringComparison.OrdinalIgnoreCase)
               || RegexStatusAuth().IsMatch(texto);
    }

    [GeneratedRegex(@"^Current balance:\s*([0-9]+(?:\.[0-9]+)?)\s+compute units\b", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant)]
    private static partial Regex RegexSaldo();

    [GeneratedRegex(@"^Usage rate:\s*([0-9]+(?:\.[0-9]+)?)\s*/\s*hr\b", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant)]
    private static partial Regex RegexTaxa();

    [GeneratedRegex(@"^Active assignments:\s*([0-9]+)\b", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant)]
    private static partial Regex RegexAtribuicoes();

    [GeneratedRegex(@"\b(401|403)\b", RegexOptions.CultureInvariant)]
    private static partial Regex RegexStatusAuth();
}
