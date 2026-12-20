using System.Globalization;
using CentralColab.App.Comum;
using CentralColab.App.Servicos;
using CentralColab.Core.Sessao;
using CentralColab.Core.Vm;

namespace CentralColab.App.Paginas;

public sealed class OpenCodeViewModel : PaginaVmBase
{
    private static readonly string[] NomesServicos = ["ollama", "opencode", "painel", "telegram"];
    private static readonly CultureInfo CulturaPtBr = CultureInfo.GetCultureInfo("pt-BR");

    public OpenCodeViewModel(
        AjustesCompartilhados ajustes,
        IServicoSistema sistema,
        TimeProvider? relogio = null,
        bool permitirLeituraDisco = true,
        bool habilitarPolling = true,
        Func<TimeSpan, CancellationToken, Task>? aguardar = null)
        : base(
            nome: "OpenCode",
            icone: "\uE756",
            titulo: "OpenCode",
            subtitulo: "Estado gravado pelo notebook no Google Drive (somente leitura)",
            slug: "opencode",
            ajustes: ajustes,
            sistema: sistema,
            relogio: relogio,
            permitirLeituraDisco: permitirLeituraDisco,
            habilitarPolling: habilitarPolling,
            aguardar: aguardar)
    {
        ComandoAbrirPainel = new Comando(
            AbrirPainel,
            podeExecutar: PodeAbrirPainel);

        if (!permitirLeituraDisco)
        {
            AplicarEstadoVazio("Modo de captura: nenhuma leitura de disco realizada.");
        }
        else if (string.IsNullOrWhiteSpace(ajustes.Atual.RaizDrive))
        {
            Aviso = new AvisoPagina(TextoSemRaiz, EstadoItem.Atencao);
            AplicarSemRaiz();
        }
        else
        {
            AplicarEstadoVazio("Ainda não verificado");
        }
    }

    public Comando ComandoAbrirPainel { get; }

    public bool PainelDisponivel => PodeAbrirPainel();

    protected override string? ObterUrlNotebook() => Ajustes.Atual.NotebookOpenCode;

    private bool PodeAbrirPainel() =>
        UltimaLeitura is { Situacao: SituacaoEstadoVm.Recente, Estado.PainelValidado: not null };

    protected override async Task LerECarregamentoAsync(string raizDrive, CancellationToken ct)
    {
        var relogio = Relogio;
        var leitura = await Task.Run(() => LeitorEstadoVm.Ler(raizDrive, ModalidadeVm.OpenCode, relogio), ct)
            .ConfigureAwait(true);

        if (ct.IsCancellationRequested || Descartado)
        {
            return;
        }

        AplicarLeitura(leitura);
    }

    public void AplicarLeitura(LeituraEstadoVm leitura)
    {
        ArgumentNullException.ThrowIfNull(leitura);
        RegistrarLeituraEstado(leitura);

        var (textoSituacao, estadoSituacao) = FormatarSituacao(leitura.Situacao, leitura.Idade);
        var sinalRecente = leitura.Situacao == SituacaoEstadoVm.Recente;
        var estado = leitura.Estado;

        Itens.Clear();
        Itens.Add(new ItemEstado("Situação do sinal", textoSituacao, estadoSituacao));

        var faseTexto = string.IsNullOrWhiteSpace(estado?.Fase) ? TextoDesconhecido : estado!.Fase!;
        var estadoFase = string.IsNullOrWhiteSpace(estado?.Fase)
            ? EstadoItem.Desconhecido
            : sinalRecente ? EstadoItem.Ok : EstadoItem.Atencao;
        Itens.Add(new ItemEstado("Fase", sinalRecente || string.IsNullOrWhiteSpace(estado?.Fase) ? faseTexto : $"{faseTexto} (último sinal)", estadoFase));

        var modeloTexto = string.IsNullOrWhiteSpace(estado?.Modelo) ? TextoDesconhecido : estado!.Modelo!;
        Itens.Add(new ItemEstado("Modelo", modeloTexto, string.IsNullOrWhiteSpace(estado?.Modelo) ? EstadoItem.Desconhecido : EstadoItem.Ok));

        var contextoTexto = estado?.Contexto is { } ctx
            ? $"{ctx.ToString("N0", CulturaPtBr)} tokens"
            : TextoDesconhecido;
        Itens.Add(new ItemEstado("Contexto", contextoTexto, estado?.Contexto is not null ? EstadoItem.Ok : EstadoItem.Desconhecido));

        foreach (var servico in NomesServicos)
        {
            Itens.Add(CriarItemServico(servico, estado?.Servicos, sinalRecente));
        }

        Aviso = leitura.Situacao switch
        {
            SituacaoEstadoVm.Recente => null,
            SituacaoEstadoVm.SemSinalRecente => new AvisoPagina(leitura.Mensagem, EstadoItem.Atencao),
            SituacaoEstadoVm.Ilegivel => new AvisoPagina(leitura.Mensagem, EstadoItem.Erro),
            SituacaoEstadoVm.Encerrada => new AvisoPagina(leitura.Mensagem, EstadoItem.Desconhecido),
            _ => new AvisoPagina(leitura.Mensagem, EstadoItem.Desconhecido)
        };

        AtualizarComandosDerivados();
    }

    protected override void AplicarSemRaiz()
    {
        AplicarEstadoVazio(TextoDesconhecido);
    }

    protected override void AtualizarComandosDerivados()
    {
        ComandoAbrirPainel.AtualizarDisponibilidade();
        AoAlterar(nameof(PainelDisponivel));
    }

    private void AbrirPainel()
    {
        if (UltimaLeitura is not { Situacao: SituacaoEstadoVm.Recente, Estado.PainelValidado: { } url })
        {
            Aviso = new AvisoPagina("O painel só pode ser aberto com sinal recente e endereço HTTPS válido da rede Tailscale (.ts.net).", EstadoItem.Atencao);
            return;
        }

        if (!Sistema.AbrirUrl(url, out var erro))
        {
            Aviso = new AvisoPagina(erro ?? "Não consegui abrir o painel no navegador.", EstadoItem.Erro);
        }
    }

    private void AplicarEstadoVazio(string detalheSituacao)
    {
        Itens.Clear();
        Itens.Add(new ItemEstado("Situação do sinal", detalheSituacao, EstadoItem.Desconhecido));
        Itens.Add(new ItemEstado("Fase", TextoDesconhecido, EstadoItem.Desconhecido));
        Itens.Add(new ItemEstado("Modelo", TextoDesconhecido, EstadoItem.Desconhecido));
        Itens.Add(new ItemEstado("Contexto", TextoDesconhecido, EstadoItem.Desconhecido));
        foreach (var servico in NomesServicos)
        {
            Itens.Add(new ItemEstado($"Serviço: {servico}", TextoDesconhecido, EstadoItem.Desconhecido));
        }

        AtualizarComandosDerivados();
    }

    private static ItemEstado CriarItemServico(
        string nome,
        IReadOnlyDictionary<string, bool>? servicos,
        bool sinalRecente)
    {
        if (servicos is null || !servicos.TryGetValue(nome, out var ativo))
        {
            return new ItemEstado($"Serviço: {nome}", TextoDesconhecido, EstadoItem.Desconhecido);
        }

        if (!sinalRecente)
        {
            var statusAntigo = ativo ? "Ativo no último sinal (sinal antigo)" : "Inativo no último sinal (sinal antigo)";
            return new ItemEstado($"Serviço: {nome}", statusAntigo, EstadoItem.Atencao);
        }

        return ativo
            ? new ItemEstado($"Serviço: {nome}", "Ativo", EstadoItem.Ok)
            : new ItemEstado($"Serviço: {nome}", "Inativo", EstadoItem.Atencao);
    }
}
