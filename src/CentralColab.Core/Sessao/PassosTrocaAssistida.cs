using CentralColab.Core.Vm;

namespace CentralColab.Core.Sessao;

/// <summary>
/// Troca assistida: quem salva e encerra é a célula "Encerrar" do notebook. O aplicativo confere
/// o que ela gravou no Drive e só libera a outra VM quando a ausência da primeira está confirmada.
/// </summary>
public sealed class PassosTrocaAssistida(
    ModalidadeVm origem,
    Func<LeituraEstadoVm> lerEstado,
    IControleSessao controle,
    Func<VinculoSessao?> lerVinculo,
    Func<CancellationToken, Task<bool>>? confirmarNoNavegador = null) : IPassosTrocaVm
{
    private const string RodarEncerrar =
        "No notebook, rode a célula Encerrar com CONFIRMAR_ENCERRAMENTO = True. Depois volte aqui e retome a troca.";

    public Task<ResultadoPassoTroca> AguardarFimLoteOuCheckpointAsync(CancellationToken cancellationToken)
    {
        var leitura = lerEstado();
        if (origem == ModalidadeVm.Midia &&
            leitura is { Situacao: SituacaoEstadoVm.Recente, Estado.Fase: "convertendo" })
        {
            return Responder(ResultadoPassoTroca.Falha(
                "Há um vídeo em conversão.",
                "Espere o item atual terminar ou interrompa a célula de conversão; o original não é alterado. Depois rode a célula Encerrar."));
        }

        return Responder(ExigirLegivel(leitura) ?? ResultadoPassoTroca.Ok("Nenhum lote em andamento."));
    }

    public Task<ResultadoPassoTroca> SincronizarEConfirmarAsync(CancellationToken cancellationToken)
    {
        var leitura = lerEstado();
        return Responder(ExigirLegivel(leitura) ?? (leitura.Situacao == SituacaoEstadoVm.Encerrada
            ? ResultadoPassoTroca.Ok("O notebook informou que salvou tudo no Drive.")
            : ResultadoPassoTroca.Falha("O notebook ainda não informou o salvamento final.", RodarEncerrar)));
    }

    public Task<ResultadoPassoTroca> PararPonteTelegramAsync(CancellationToken cancellationToken)
    {
        if (origem == ModalidadeVm.Midia)
        {
            return Responder(ResultadoPassoTroca.Ok("A VM de mídia não usa o bot."));
        }

        var leitura = lerEstado();
        if (leitura.Situacao != SituacaoEstadoVm.Encerrada ||
            leitura.Estado?.Servicos is not { } servicos ||
            !servicos.TryGetValue("telegram", out var ligado))
        {
            return Responder(ResultadoPassoTroca.Desconhecido("Não sei se o bot do Telegram foi desligado.", RodarEncerrar));
        }

        return Responder(ligado
            ? ResultadoPassoTroca.Falha("O bot do Telegram ainda consta como ligado.", RodarEncerrar)
            : ResultadoPassoTroca.Ok("Bot do Telegram desligado."));
    }

    public async Task<ResultadoPassoTroca> EncerrarSessaoAsync(CancellationToken cancellationToken)
    {
        var consulta = await controle.ConsultarAsync(cancellationToken).ConfigureAwait(false);
        var correlacao = CorrelacionadorSessao.Correlacionar(lerVinculo(), consulta);
        if (!correlacao.PermiteParar)
        {
            // O próprio notebook já pediu o desligamento; o passo seguinte confere se ele aconteceu.
            return ResultadoPassoTroca.Ok("O notebook pediu o desligamento da VM.");
        }

        var parada = await controle.PararVinculadaAsync(correlacao, cancellationToken).ConfigureAwait(false);
        return parada.Sucesso
            ? ResultadoPassoTroca.Ok("Parada enviada somente para a sessão vinculada.")
            : ResultadoPassoTroca.Desconhecido(
                "A parada da sessão vinculada não foi confirmada.",
                "Confira em Gerenciar sessões, no Colab, e retome a troca.");
    }

    public Task<ResultadoPassoTroca> ConfirmarAusenciaAsync(CancellationToken cancellationToken) =>
        ConferirAusenciaAsync(cancellationToken);

    // A pessoa pode ter aberto outra VM depois da confirmação, então a conferência se repete.
    public Task<ResultadoPassoTroca> LiberarNovaReservaAsync(CancellationToken cancellationToken) =>
        ConferirAusenciaAsync(cancellationToken, jaConfirmadoNoNavegador: true);

    private bool _confirmadoNoNavegador;

    private async Task<ResultadoPassoTroca> ConferirAusenciaAsync(
        CancellationToken cancellationToken,
        bool jaConfirmadoNoNavegador = false)
    {
        var situacao = lerEstado().Situacao;
        if (situacao == SituacaoEstadoVm.Recente)
        {
            return ResultadoPassoTroca.Desconhecido("O notebook voltou a dar sinal depois do encerramento.", RodarEncerrar);
        }

        var consulta = await controle.ConsultarAsync(cancellationToken).ConfigureAwait(false);
        if (consulta.Sessoes.Count > 0)
        {
            return ResultadoPassoTroca.Falha(
                "O Colab ainda lista uma sessão ativa.",
                "Encerre-a em Gerenciar sessões, no Colab, e retome a troca. Só uma VM pode ficar ligada.");
        }

        // Se a VM foi reaberta e caiu, o Drive não diz mais "encerrada": só a pessoa pode liberar.
        if (consulta.ConsultaConfiavel && situacao == SituacaoEstadoVm.Encerrada)
        {
            return ResultadoPassoTroca.Ok("O notebook encerrou e o Colab não lista nenhuma sessão.");
        }

        if (jaConfirmadoNoNavegador && _confirmadoNoNavegador)
        {
            return ResultadoPassoTroca.Ok("Liberado com a sua confirmação no navegador.");
        }

        // Sem resposta do Colab, só a pessoa pode conferir; a resposta dela fica registrada como tal.
        _confirmadoNoNavegador = confirmarNoNavegador is not null &&
                                 await confirmarNoNavegador(cancellationToken).ConfigureAwait(false);
        return _confirmadoNoNavegador
            ? ResultadoPassoTroca.Ok("Você confirmou no navegador que não há sessão ativa.")
            : ResultadoPassoTroca.Desconhecido(
                "Não consegui confirmar no Colab que a VM foi desligada.",
                "Confira em Gerenciar sessões, no Colab, e retome a troca.");
    }

    private static ResultadoPassoTroca? ExigirLegivel(LeituraEstadoVm leitura) => leitura.Situacao switch
    {
        SituacaoEstadoVm.Ausente or SituacaoEstadoVm.Ilegivel => ResultadoPassoTroca.Desconhecido(
            leitura.Mensagem, "Confira a pasta do Google Drive e retome a troca."),
        SituacaoEstadoVm.SemSinalRecente => ResultadoPassoTroca.Desconhecido(
            leitura.Mensagem,
            "Abra o notebook. Se a VM ainda estiver ligada, rode a célula Encerrar. Se ela caiu, cancele esta troca e abra a outra VM por aqui; a Central pede sua confirmação antes."),
        _ => null
    };

    private static Task<ResultadoPassoTroca> Responder(ResultadoPassoTroca resultado) => Task.FromResult(resultado);
}
