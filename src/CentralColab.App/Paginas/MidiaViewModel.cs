using System.Collections.ObjectModel;
using System.Globalization;
using CentralColab.App.Servicos;
using CentralColab.Core.Midia;
using CentralColab.Core.Sessao;
using CentralColab.Core.Vm;

namespace CentralColab.App.Paginas;

public sealed class MidiaViewModel : PaginaVmBase
{
    private static readonly CultureInfo CulturaPtBr = CultureInfo.GetCultureInfo("pt-BR");

    private string _convertidosTexto = TextoDesconhecido;
    private string _falhasTexto = TextoDesconhecido;
    private string _semLegendaTexto = TextoDesconhecido;
    private string _conflitosTexto = TextoDesconhecido;
    private string _economiaTexto = TextoDesconhecido;
    private string _linhasIlegiveisTexto = string.Empty;
    private string? _avisoRelatorio;
    private string _textoSemProblemas = "Relatório ainda não lido.";

    public MidiaViewModel(
        AjustesCompartilhados ajustes,
        IServicoSistema sistema,
        TimeProvider? relogio = null,
        bool permitirLeituraDisco = true,
        bool habilitarPolling = true,
        Func<TimeSpan, CancellationToken, Task>? aguardar = null)
        : base(
            nome: "Mídia AV1",
            icone: "\uE768",
            titulo: "Mídia AV1",
            subtitulo: "Estado da VM e relatório de conversão gravados no Google Drive (somente leitura)",
            slug: "midia-av1",
            ajustes: ajustes,
            sistema: sistema,
            relogio: relogio,
            permitirLeituraDisco: permitirLeituraDisco,
            habilitarPolling: habilitarPolling,
            aguardar: aguardar)
    {
        Problemas = [];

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

    public ObservableCollection<ProblemaMidia> Problemas { get; }

    public string ConvertidosTexto
    {
        get => _convertidosTexto;
        private set => Definir(ref _convertidosTexto, value);
    }

    public string FalhasTexto
    {
        get => _falhasTexto;
        private set => Definir(ref _falhasTexto, value);
    }

    public string SemLegendaTexto
    {
        get => _semLegendaTexto;
        private set => Definir(ref _semLegendaTexto, value);
    }

    public string ConflitosTexto
    {
        get => _conflitosTexto;
        private set => Definir(ref _conflitosTexto, value);
    }

    public string EconomiaTexto
    {
        get => _economiaTexto;
        private set => Definir(ref _economiaTexto, value);
    }

    public string LinhasIlegiveisTexto
    {
        get => _linhasIlegiveisTexto;
        private set
        {
            if (Definir(ref _linhasIlegiveisTexto, value))
            {
                AoAlterar(nameof(TemLinhasIlegiveis));
            }
        }
    }

    public bool TemLinhasIlegiveis => !string.IsNullOrWhiteSpace(_linhasIlegiveisTexto);

    public string? AvisoRelatorio
    {
        get => _avisoRelatorio;
        private set
        {
            if (Definir(ref _avisoRelatorio, value))
            {
                AoAlterar(nameof(TemAvisoRelatorio));
            }
        }
    }

    public bool TemAvisoRelatorio => !string.IsNullOrWhiteSpace(_avisoRelatorio);

    public bool TemProblemas => Problemas.Count > 0;

    public string TextoSemProblemas
    {
        get => _textoSemProblemas;
        private set => Definir(ref _textoSemProblemas, value);
    }

    protected override string? ObterUrlNotebook() => Ajustes.Atual.NotebookMidia;

    protected override async Task LerECarregamentoAsync(string raizDrive, CancellationToken ct)
    {
        var relogio = Relogio;
        var leituraEstado = await Task.Run(() => LeitorEstadoVm.Ler(raizDrive, ModalidadeVm.Midia, relogio), ct)
            .ConfigureAwait(true);

        var relatorio = await LeitorRelatorioMidia.LerAsync(raizDrive, ct)
            .ConfigureAwait(true);

        if (ct.IsCancellationRequested || Descartado)
        {
            return;
        }

        AplicarLeitura(leituraEstado, relatorio);
    }

    public void AplicarLeitura(LeituraEstadoVm leitura, ResultadoRelatorioMidia relatorio)
    {
        ArgumentNullException.ThrowIfNull(leitura);
        ArgumentNullException.ThrowIfNull(relatorio);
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

        var itemAtualTexto = !string.IsNullOrWhiteSpace(estado?.ItemAtual) ? estado!.ItemAtual!
            : sinalRecente ? "Nenhum item em conversão" : TextoDesconhecido;
        Itens.Add(new ItemEstado("Item atual", itemAtualTexto, string.IsNullOrWhiteSpace(estado?.ItemAtual) ? EstadoItem.Desconhecido : sinalRecente ? EstadoItem.Andamento : EstadoItem.Atencao));

        var encoderTexto = string.IsNullOrWhiteSpace(estado?.Encoder) ? TextoDesconhecido : estado!.Encoder!;
        Itens.Add(new ItemEstado("Encoder", encoderTexto, string.IsNullOrWhiteSpace(estado?.Encoder) ? EstadoItem.Desconhecido : EstadoItem.Ok));

        var totaisTexto = FormatarTotais(estado?.Totais);
        Itens.Add(new ItemEstado("Totais da VM", totaisTexto, estado?.Totais is { Count: > 0 } ? EstadoItem.Ok : EstadoItem.Desconhecido));

        ConvertidosTexto = relatorio.TotalConvertidos is { } conv
            ? conv.ToString("N0", CulturaPtBr)
            : TextoDesconhecido;
        FalhasTexto = relatorio.TotalFalhas is { } falhas
            ? falhas.ToString("N0", CulturaPtBr)
            : TextoDesconhecido;
        SemLegendaTexto = relatorio.TotalSemLegendaPtBr is { } semLeg
            ? semLeg.ToString("N0", CulturaPtBr)
            : TextoDesconhecido;
        ConflitosTexto = relatorio.TotalConflitos is { } conflitos
            ? conflitos.ToString("N0", CulturaPtBr)
            : TextoDesconhecido;
        EconomiaTexto = relatorio.EconomiaBytes is { } econ
            ? $"{FormatarBytes(econ)} ({relatorio.QuantidadeComEconomia.ToString("N0", CulturaPtBr)} com ambos os tamanhos)"
            : TextoDesconhecido;

        LinhasIlegiveisTexto = relatorio.LinhasIlegiveis > 0
            ? relatorio.LinhasIlegiveis == 1
                ? "1 linha truncada ou ilegível ignorada em _conversao.jsonl."
                : $"{relatorio.LinhasIlegiveis.ToString("N0", CulturaPtBr)} linhas truncadas ou ilegíveis ignoradas em _conversao.jsonl."
            : string.Empty;

        AvisoRelatorio = relatorio.Avisos.Count > 0
            ? string.Join(" ", relatorio.Avisos)
            : null;

        // Só refaz a lista quando algo mudou, para não perder a rolagem e a seleção a cada 30 s.
        if (!Problemas.SequenceEqual(relatorio.Problemas))
        {
            Problemas.Clear();
            foreach (var problema in relatorio.Problemas)
            {
                Problemas.Add(problema);
            }
        }

        TextoSemProblemas = relatorio.RelatorioExiste && !relatorio.RelatorioIlegivel
            ? "Nenhum problema no último relatório."
            : "Sem relatório legível. Rode o inventário no notebook.";

        AoAlterar(nameof(TemProblemas));

        Aviso = leitura.Situacao switch
        {
            SituacaoEstadoVm.Recente => null,
            SituacaoEstadoVm.SemSinalRecente => new AvisoPagina(leitura.Mensagem, EstadoItem.Atencao),
            SituacaoEstadoVm.Ilegivel => new AvisoPagina(leitura.Mensagem, EstadoItem.Erro),
            SituacaoEstadoVm.Encerrada => new AvisoPagina(leitura.Mensagem, EstadoItem.Desconhecido),
            _ => new AvisoPagina(leitura.Mensagem, EstadoItem.Desconhecido)
        };
    }

    protected override void AplicarSemRaiz()
    {
        AplicarEstadoVazio(TextoDesconhecido);
    }

    protected override void AtualizarComandosDerivados()
    {
        // Nenhum comando extra além de Atualizar e AbrirNotebook.
    }

    private void AplicarEstadoVazio(string detalheSituacao)
    {
        Itens.Clear();
        Itens.Add(new ItemEstado("Situação do sinal", detalheSituacao, EstadoItem.Desconhecido));
        Itens.Add(new ItemEstado("Fase", TextoDesconhecido, EstadoItem.Desconhecido));
        Itens.Add(new ItemEstado("Item atual", TextoDesconhecido, EstadoItem.Desconhecido));
        Itens.Add(new ItemEstado("Encoder", TextoDesconhecido, EstadoItem.Desconhecido));
        Itens.Add(new ItemEstado("Totais da VM", TextoDesconhecido, EstadoItem.Desconhecido));

        ConvertidosTexto = TextoDesconhecido;
        FalhasTexto = TextoDesconhecido;
        SemLegendaTexto = TextoDesconhecido;
        ConflitosTexto = TextoDesconhecido;
        EconomiaTexto = TextoDesconhecido;
        LinhasIlegiveisTexto = string.Empty;
        AvisoRelatorio = null;
        TextoSemProblemas = "Relatório ainda não lido.";

        Problemas.Clear();
        AoAlterar(nameof(TemProblemas));
    }

    private static string FormatarTotais(IReadOnlyDictionary<string, long>? totais)
    {
        if (totais is null || totais.Count == 0)
        {
            return TextoDesconhecido;
        }

        return string.Join(" • ", totais.Select(kv => $"{kv.Key.Replace('_', ' ')}: {kv.Value.ToString("N0", CulturaPtBr)}"));
    }
}
