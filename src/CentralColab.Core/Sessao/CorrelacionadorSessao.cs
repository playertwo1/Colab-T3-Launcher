namespace CentralColab.Core.Sessao;

public enum EstadoCorrelacaoSessao
{
    Vinculada,
    Ausente,
    NaoVinculada,
    Ambigua,
    Desconhecida
}

public sealed record ResultadoCorrelacaoSessao(
    EstadoCorrelacaoSessao Estado,
    SessaoColabListada? SessaoCorrespondente,
    bool PermiteParar,
    string Mensagem);

public static class CorrelacionadorSessao
{
    public static ResultadoCorrelacaoSessao Correlacionar(
        VinculoSessao? vinculo,
        ResultadoConsultaSessoes consulta)
    {
        ArgumentNullException.ThrowIfNull(consulta);

        if (consulta.Estado == EstadoConsultaSessoes.Desconhecido)
        {
            return new ResultadoCorrelacaoSessao(
                EstadoCorrelacaoSessao.Desconhecida,
                null,
                PermiteParar: false,
                Mensagem: "Não foi possível correlacionar a sessão porque a consulta está desconhecida.");
        }

        if (vinculo is null)
        {
            return consulta.Sessoes.Count == 0
                ? new ResultadoCorrelacaoSessao(
                    EstadoCorrelacaoSessao.Ausente,
                    null,
                    PermiteParar: false,
                    Mensagem: "Nenhum vínculo local e nenhuma sessão ativa.")
                : new ResultadoCorrelacaoSessao(
                    EstadoCorrelacaoSessao.NaoVinculada,
                    null,
                    PermiteParar: false,
                    Mensagem: "Há sessão(ões) ativa(s) sem vínculo registrado neste aplicativo. Parada remota bloqueada.");
        }

        if (consulta.Sessoes.Count == 0)
        {
            return new ResultadoCorrelacaoSessao(
                EstadoCorrelacaoSessao.Ausente,
                null,
                PermiteParar: false,
                Mensagem: "A sessão vinculada não está listada no Colab.");
        }

        if (!string.IsNullOrWhiteSpace(vinculo.EndpointRemoto))
        {
            var porEndpoint = consulta.Sessoes
                .Where(s => string.Equals(s.Endpoint, vinculo.EndpointRemoto, StringComparison.OrdinalIgnoreCase))
                .ToList();

            if (porEndpoint.Count > 1)
            {
                return new ResultadoCorrelacaoSessao(
                    EstadoCorrelacaoSessao.Ambigua,
                    null,
                    PermiteParar: false,
                    Mensagem: "Mais de uma sessão corresponde ao mesmo endpoint do vínculo. Parada remota bloqueada.");
            }

            if (porEndpoint.Count == 1)
            {
                return new ResultadoCorrelacaoSessao(
                    EstadoCorrelacaoSessao.Vinculada,
                    porEndpoint[0],
                    PermiteParar: true,
                    Mensagem: $"Sessão vinculada confirmada pelo endpoint '{porEndpoint[0].Endpoint}'.");
            }

            var mesmoNome = !string.IsNullOrWhiteSpace(vinculo.NomeSessao) &&
                            vinculo.NomeSessao != "?" &&
                            consulta.Sessoes.Any(s => string.Equals(s.Nome, vinculo.NomeSessao, StringComparison.OrdinalIgnoreCase));

            return new ResultadoCorrelacaoSessao(
                EstadoCorrelacaoSessao.NaoVinculada,
                null,
                PermiteParar: false,
                Mensagem: mesmoNome
                    ? "Existe sessão com o mesmo nome, mas endpoint diferente do vínculo (nome reutilizado). Parada remota bloqueada."
                    : "Existe outra sessão ativa que não corresponde ao vínculo atual. Parada remota bloqueada.");
        }

        return new ResultadoCorrelacaoSessao(
            EstadoCorrelacaoSessao.NaoVinculada,
            null,
            PermiteParar: false,
            Mensagem: "Vínculo sem endpoint remoto inequívoco. Mantenha controle assistido no notebook; parada remota bloqueada.");
    }

    /// <summary>
    /// Monta os argumentos seguros para parar somente a sessão vinculada.
    /// Nunca produz "stop --all".
    /// </summary>
    public static IReadOnlyList<string> MontarArgumentosParar(ResultadoCorrelacaoSessao correlacao)
    {
        ArgumentNullException.ThrowIfNull(correlacao);

        if (!correlacao.PermiteParar ||
            correlacao.Estado != EstadoCorrelacaoSessao.Vinculada ||
            correlacao.SessaoCorrespondente is null ||
            string.IsNullOrWhiteSpace(correlacao.SessaoCorrespondente.Endpoint))
        {
            throw new InvalidOperationException(
                "Só é permitido parar uma sessão com correlação Vinculada e endpoint conhecido.");
        }

        return ["stop", "-s", correlacao.SessaoCorrespondente.Endpoint];
    }
}
