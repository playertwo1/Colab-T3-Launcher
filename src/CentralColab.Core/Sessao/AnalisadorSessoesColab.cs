using System.Text.RegularExpressions;
using CentralColab.Core.Processos;

namespace CentralColab.Core.Sessao;

public enum EstadoConsultaSessoes
{
    Ok,
    ListaVazia,
    Desconhecido
}

public sealed record SessaoColabListada(
    string Nome,
    string Endpoint,
    string Hardware,
    string Shape,
    string Variant,
    string? Status);

public sealed record ResultadoConsultaSessoes(
    EstadoConsultaSessoes Estado,
    IReadOnlyList<SessaoColabListada> Sessoes,
    IReadOnlyList<string> LinhasNaoReconhecidas,
    string Mensagem)
{
    public bool ConsultaConfiavel => Estado != EstadoConsultaSessoes.Desconhecido;
}

public static partial class AnalisadorSessoesColab
{
    private static readonly string[] FrasesListaVazia =
    [
        "no active sessions",
        "no sessions",
        "nenhuma sessão",
        "nenhuma sessao"
    ];

    public static ResultadoConsultaSessoes AnalisarResultado(ResultadoProcesso resultado)
    {
        ArgumentNullException.ThrowIfNull(resultado);

        if (!resultado.Sucesso)
        {
            var detalhe = !string.IsNullOrWhiteSpace(resultado.MensagemErro)
                ? resultado.MensagemErro
                : $"estado={resultado.Estado}, codigo={resultado.CodigoSaida?.ToString() ?? "nulo"}";

            return new ResultadoConsultaSessoes(
                EstadoConsultaSessoes.Desconhecido,
                [],
                [],
                $"Falha ao consultar sessões do Colab ({detalhe}).");
        }

        return AnalisarLinhas(resultado.LinhasStdout);
    }

    public static ResultadoConsultaSessoes AnalisarLinhas(IReadOnlyList<string> linhas)
    {
        ArgumentNullException.ThrowIfNull(linhas);

        var sessoes = new List<SessaoColabListada>();
        var naoReconhecidas = new List<string>();
        var viuAvisoListaVazia = false;

        foreach (var linhaBruta in linhas)
        {
            var linha = linhaBruta?.Trim();
            if (string.IsNullOrEmpty(linha))
            {
                continue;
            }

            if (FrasesListaVazia.Any(f => linha.Contains(f, StringComparison.OrdinalIgnoreCase)))
            {
                viuAvisoListaVazia = true;
                continue;
            }

            var match = RegexLinhaSessao().Match(linha);
            if (!match.Success)
            {
                naoReconhecidas.Add(linha);
                continue;
            }

            var statusBruto = match.Groups["status"].Success
                ? match.Groups["status"].Value.Trim()
                : null;

            sessoes.Add(new SessaoColabListada(
                Nome: match.Groups["nome"].Value.Trim(),
                Endpoint: match.Groups["endpoint"].Value.Trim(),
                Hardware: match.Groups["hardware"].Value.Trim(),
                Shape: match.Groups["shape"].Value.Trim(),
                Variant: match.Groups["variant"].Value.Trim(),
                Status: string.IsNullOrEmpty(statusBruto) ? null : statusBruto));
        }

        if (naoReconhecidas.Count > 0)
        {
            return new ResultadoConsultaSessoes(
                EstadoConsultaSessoes.Desconhecido,
                sessoes,
                naoReconhecidas,
                $"Saída de sessões contém {naoReconhecidas.Count} linha(s) não reconhecida(s); estado considerado desconhecido.");
        }

        // A CLI sempre escreve uma frase quando não há sessões. Silêncio não prova ausência.
        if (sessoes.Count == 0 && !viuAvisoListaVazia)
        {
            return new ResultadoConsultaSessoes(
                EstadoConsultaSessoes.Desconhecido,
                [],
                [],
                "O Colab não informou nenhuma sessão nem confirmou a ausência delas; estado desconhecido.");
        }

        if (sessoes.Count == 0)
        {
            return new ResultadoConsultaSessoes(
                EstadoConsultaSessoes.ListaVazia,
                [],
                [],
                "Nenhuma sessão ativa informada pelo Colab.");
        }

        return new ResultadoConsultaSessoes(
            EstadoConsultaSessoes.Ok,
            sessoes,
            [],
            $"{sessoes.Count} sessão(ões) ativa(s) encontrada(s).");
    }

    // Formato: [nome] endpoint | Hardware: X | Shape: Y | Variant: Z (| Status: W opcional)
    [GeneratedRegex(
        @"^\[(?<nome>[^\]]+)\]\s+(?<endpoint>[^|\s]+)\s*\|\s*Hardware:\s*(?<hardware>[^|]+?)\s*\|\s*Shape:\s*(?<shape>[^|]+?)\s*\|\s*Variant:\s*(?<variant>[^|]+?)(?:\s*\|\s*Status:\s*(?<status>[^|]+?))?\s*$",
        RegexOptions.CultureInvariant | RegexOptions.IgnoreCase)]
    private static partial Regex RegexLinhaSessao();
}
