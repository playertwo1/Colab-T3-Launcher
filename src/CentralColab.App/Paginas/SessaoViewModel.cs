using System.Collections.ObjectModel;
using System.IO;
using System.Windows.Input;
using CentralColab.App.Comum;
using CentralColab.App.Servicos;
using CentralColab.Core.Sessao;
using CentralColab.Core.Vm;

namespace CentralColab.App.Paginas;

public sealed class CartaoModalidadeSessao : Observavel
{
    private string _situacaoTexto = "Ainda não verificado";
    private EstadoItem _estado = EstadoItem.Desconhecido;
    private bool _bloqueado;
    private string? _motivoBloqueio;
    private ICommand? _abrirNotebook;

    public CartaoModalidadeSessao(ModalidadeVm modalidade, string titulo, string descricao)
    {
        Modalidade = modalidade;
        Titulo = titulo;
        Descricao = descricao;
    }

    public ModalidadeVm Modalidade { get; }
    public string Titulo { get; }
    public string Descricao { get; }

    public string SituacaoTexto
    {
        get => _situacaoTexto;
        set
        {
            if (Definir(ref _situacaoTexto, value))
            {
                AoAlterar(nameof(NomeAcessivel));
            }
        }
    }

    public EstadoItem Estado
    {
        get => _estado;
        set
        {
            if (Definir(ref _estado, value))
            {
                AoAlterar(nameof(SimboloEstado));
                AoAlterar(nameof(NomeEstado));
                AoAlterar(nameof(NomeAcessivel));
            }
        }
    }

    public bool Bloqueado
    {
        get => _bloqueado;
        set => Definir(ref _bloqueado, value);
    }

    public string? MotivoBloqueio
    {
        get => _motivoBloqueio;
        set
        {
            if (Definir(ref _motivoBloqueio, value))
            {
                AoAlterar(nameof(TemMotivoBloqueio));
                AoAlterar(nameof(NomeAcessivel));
            }
        }
    }

    public bool TemMotivoBloqueio => !string.IsNullOrWhiteSpace(_motivoBloqueio);

    public ICommand? AbrirNotebook
    {
        get => _abrirNotebook;
        set => Definir(ref _abrirNotebook, value);
    }

    public string NomeEstado => ItemEstado.ObterNomeEstado(_estado);
    public string SimboloEstado => ItemEstado.ObterSimboloEstado(_estado);
    public string NomeAcessivel => TemMotivoBloqueio
        ? $"{Titulo}, {NomeEstado}. {SituacaoTexto}. {MotivoBloqueio}"
        : $"{Titulo}, {NomeEstado}. {SituacaoTexto}";
    public string NomeAcessivelBotao => $"Abrir notebook de {Titulo}";
}

public sealed class PassoTrocaItem : Observavel
{
    private string _situacaoTexto = "Pendente";
    private EstadoItem _estado = EstadoItem.Desconhecido;

    public PassoTrocaItem(int numero, EstadoPassoTroca passo, string titulo)
    {
        Numero = numero;
        Passo = passo;
        Titulo = titulo;
    }

    public int Numero { get; }
    public EstadoPassoTroca Passo { get; }
    public string Titulo { get; }

    public string SituacaoTexto
    {
        get => _situacaoTexto;
        set
        {
            if (Definir(ref _situacaoTexto, value))
            {
                AoAlterar(nameof(NomeAcessivel));
            }
        }
    }

    public EstadoItem Estado
    {
        get => _estado;
        set
        {
            if (Definir(ref _estado, value))
            {
                AoAlterar(nameof(SimboloEstado));
                AoAlterar(nameof(NomeAcessivel));
            }
        }
    }

    public string SimboloEstado => ItemEstado.ObterSimboloEstado(_estado);
    public string NomeAcessivel => $"Passo {Numero}: {Titulo}, {SituacaoTexto}";
}

public sealed class OpcaoDirecaoTroca(ModalidadeVm origem, ModalidadeVm destino, string rotulo)
{
    public ModalidadeVm Origem { get; } = origem;
    public ModalidadeVm Destino { get; } = destino;
    public string Rotulo { get; } = rotulo;

    public override string ToString() => Rotulo;
}

public sealed class SessaoViewModel : Pagina, IDisposable
{
    public const string TextoDesconhecido = "Desconhecido";
    public const string TextoAindaNaoVerificado = "Ainda não verificado";
    public const string TextoAvisoPagina = "Uma VM por vez. Abrir o notebook não inicia a VM; você executa as células no navegador.";

    private static readonly (EstadoPassoTroca Passo, string Titulo)[] DefinicoesPassos =
    [
        (EstadoPassoTroca.AguardandoFimLoteOuCheckpoint, "Aguardar fim do lote ou checkpoint"),
        (EstadoPassoTroca.SincronizandoEConfirmando, "Confirmar salvamento no Drive"),
        (EstadoPassoTroca.ParandoPonteTelegram, "Confirmar parada do bot do Telegram"),
        (EstadoPassoTroca.EncerrandoSessao, "Encerrar sessão vinculada"),
        (EstadoPassoTroca.ConfirmandoAusencia, "Confirmar ausência da sessão"),
        (EstadoPassoTroca.LiberandoNovaReserva, "Liberar a outra VM")
    ];

    private readonly AjustesCompartilhados _ajustes;
    private readonly IServicoSistema _sistema;
    private readonly IServicoDialogo _dialogo;
    private readonly IControleSessao? _controleSessao;
    private readonly IArmazenamentoEstadoTroca? _armazenamentoTroca;
    private readonly Func<VinculoSessao?> _lerVinculo;
    private readonly TimeProvider _relogio;
    private readonly bool _modoCaptura;
    private readonly SynchronizationContext? _sincronizacao;

    private CancellationTokenSource? _ctsConsulta;
    private bool _descartado;
    private bool _consultandoSessoes;
    private bool _trocando;
    private bool _estadoInicialCarregado;

    private string _estadoConsultaTexto = TextoAindaNaoVerificado;
    private string _detalheConsultaTexto = "Use \"Conferir sessões no Colab\" para verificar as sessões ativas (pode levar até 75 s).";
    private EstadoItem _estadoConsulta = EstadoItem.Desconhecido;

    private EstadoTrocaVmPersistido? _estadoTroca;
    private OpcaoDirecaoTroca _direcaoSelecionada;
    private string _resumoTrocaTexto = "Nenhuma troca em andamento.";
    private string? _motivoTrocaTexto;
    private string? _proximaAcaoTrocaTexto;

    private LeituraEstadoVm? _ultimaLeituraOpenCode;
    private LeituraEstadoVm? _ultimaLeituraMidia;

    public SessaoViewModel(
        AjustesCompartilhados ajustes,
        IServicoSistema sistema,
        IServicoDialogo dialogo,
        IControleSessao? controleSessao = null,
        IArmazenamentoEstadoTroca? armazenamentoTroca = null,
        Func<VinculoSessao?>? lerVinculo = null,
        TimeProvider? relogio = null,
        bool modoCaptura = false)
        : base(
            nome: "Sessão",
            icone: "\uE8AB",
            titulo: "Escolher uma VM",
            subtitulo: "Use uma VM por vez. Abra o notebook ou faça a troca assistida.",
            nota: TextoAvisoPagina,
            slug: "sessao")
    {
        ArgumentNullException.ThrowIfNull(ajustes);
        ArgumentNullException.ThrowIfNull(sistema);
        ArgumentNullException.ThrowIfNull(dialogo);

        _ajustes = ajustes;
        _sistema = sistema;
        _dialogo = dialogo;
        _controleSessao = controleSessao;
        _armazenamentoTroca = armazenamentoTroca;
        _lerVinculo = lerVinculo ?? (() => null);
        _relogio = relogio ?? TimeProvider.System;
        _modoCaptura = modoCaptura;
        _sincronizacao = SynchronizationContext.Current;

        CartaoOpenCode = new CartaoModalidadeSessao(
            ModalidadeVm.OpenCode,
            "OpenCode",
            "Ambiente de programação com Ollama e OpenCode");
        CartaoMidia = new CartaoModalidadeSessao(
            ModalidadeVm.Midia,
            "Mídia AV1",
            "Conversão de vídeos em lote com AV1");
        Modalidades = [CartaoOpenCode, CartaoMidia];

        SessoesColab = [];

        PassosTroca = new ObservableCollection<PassoTrocaItem>(
            DefinicoesPassos.Select((d, i) => new PassoTrocaItem(i + 1, d.Passo, d.Titulo)));

        DirecoesTroca =
        [
            new OpcaoDirecaoTroca(ModalidadeVm.OpenCode, ModalidadeVm.Midia, "OpenCode → Mídia AV1"),
            new OpcaoDirecaoTroca(ModalidadeVm.Midia, ModalidadeVm.OpenCode, "Mídia AV1 → OpenCode")
        ];
        _direcaoSelecionada = DirecoesTroca[0];

        ComandoAtualizar = new ComandoAssincrono(
            AtualizarAsync,
            podeExecutar: () => !_modoCaptura && !Ocupada,
            aoFalhar: ex => Aviso = new AvisoPagina($"Não consegui atualizar o estado da sessão: {ex.Message}", EstadoItem.Erro));

        ComandoConferirSessoes = new ComandoAssincrono(
            ConferirSessoesAsync,
            podeExecutar: () => !_modoCaptura && _controleSessao is not null && !Ocupada,
            aoFalhar: ex =>
            {
                EstadoConsulta = EstadoItem.Desconhecido;
                EstadoConsultaTexto = TextoDesconhecido;
                DetalheConsultaTexto = $"Falha ao consultar o Colab: {ex.Message}";
                Aviso = new AvisoPagina($"Não consegui conferir as sessões no Colab: {ex.Message}", EstadoItem.Erro);
            });

        ComandoAbrirOpenCode = new ComandoAssincrono(
            () => AbrirNotebookAsync(ModalidadeVm.OpenCode),
            podeExecutar: () => !_modoCaptura && !Ocupada,
            aoFalhar: ex => Aviso = new AvisoPagina($"Não consegui abrir o notebook de OpenCode: {ex.Message}", EstadoItem.Erro));

        ComandoAbrirMidia = new ComandoAssincrono(
            () => AbrirNotebookAsync(ModalidadeVm.Midia),
            podeExecutar: () => !_modoCaptura && !Ocupada,
            aoFalhar: ex => Aviso = new AvisoPagina($"Não consegui abrir o notebook de Mídia AV1: {ex.Message}", EstadoItem.Erro));

        CartaoOpenCode.AbrirNotebook = ComandoAbrirOpenCode;
        CartaoMidia.AbrirNotebook = ComandoAbrirMidia;

        ComandoIniciarTroca = new ComandoAssincrono(
            IniciarTrocaAsync,
            podeExecutar: PodeIniciarTroca,
            aoFalhar: ex => Aviso = new AvisoPagina($"Não consegui iniciar a troca: {ex.Message}", EstadoItem.Erro));

        ComandoRetomarTroca = new ComandoAssincrono(
            RetomarTrocaAsync,
            podeExecutar: PodeRetomarTroca,
            aoFalhar: ex => Aviso = new AvisoPagina($"Não consegui retomar a troca: {ex.Message}", EstadoItem.Erro));

        ComandoCancelarTroca = new Comando(
            CancelarTroca,
            podeExecutar: PodeCancelarTroca);

        RotuloAcaoSecundaria = "Atualizar";
        AcaoSecundaria = ComandoAtualizar;
        RotuloAcaoPrincipal = "Conferir sessões no Colab";
        AcaoPrincipal = ComandoConferirSessoes;

        _ajustes.Alterados += AoAlterarAjustes;

        if (_modoCaptura)
        {
            CartaoOpenCode.SituacaoTexto = TextoAindaNaoVerificado;
            CartaoMidia.SituacaoTexto = TextoAindaNaoVerificado;
            EstadoConsultaTexto = TextoAindaNaoVerificado;
            DetalheConsultaTexto = "Use \"Conferir sessões no Colab\" para verificar as sessões ativas (pode levar até 75 s).";
        }
    }

    public CartaoModalidadeSessao CartaoOpenCode { get; }
    public CartaoModalidadeSessao CartaoMidia { get; }
    public IReadOnlyList<CartaoModalidadeSessao> Modalidades { get; }

    public ObservableCollection<SessaoColabListada> SessoesColab { get; }
    public ObservableCollection<PassoTrocaItem> PassosTroca { get; }
    public IReadOnlyList<OpcaoDirecaoTroca> DirecoesTroca { get; }

    public ComandoAssincrono ComandoAtualizar { get; }
    public ComandoAssincrono ComandoConferirSessoes { get; }
    public ComandoAssincrono ComandoAbrirOpenCode { get; }
    public ComandoAssincrono ComandoAbrirMidia { get; }
    public ComandoAssincrono ComandoIniciarTroca { get; }
    public ComandoAssincrono ComandoRetomarTroca { get; }
    public Comando ComandoCancelarTroca { get; }

    public bool ConsultandoSessoes
    {
        get => _consultandoSessoes;
        private set => Definir(ref _consultandoSessoes, value);
    }

    public bool Trocando
    {
        get => _trocando;
        private set => Definir(ref _trocando, value);
    }

    public string EstadoConsultaTexto
    {
        get => _estadoConsultaTexto;
        private set => Definir(ref _estadoConsultaTexto, value);
    }

    public string DetalheConsultaTexto
    {
        get => _detalheConsultaTexto;
        private set => Definir(ref _detalheConsultaTexto, value);
    }

    public EstadoItem EstadoConsulta
    {
        get => _estadoConsulta;
        private set
        {
            if (Definir(ref _estadoConsulta, value))
            {
                AoAlterar(nameof(SimboloConsulta));
            }
        }
    }

    public string SimboloConsulta => ItemEstado.ObterSimboloEstado(_estadoConsulta);
    public bool TemSessoesColab => SessoesColab.Count > 0;

    public OpcaoDirecaoTroca DirecaoSelecionada
    {
        get => _direcaoSelecionada;
        set
        {
            if (value is not null)
            {
                Definir(ref _direcaoSelecionada, value);
            }
        }
    }

    public EstadoTrocaVmPersistido? EstadoTroca => _estadoTroca;

    public bool TemTrocaPendente =>
        _estadoTroca is not null &&
        _estadoTroca.EstadoAtual is not (EstadoPassoTroca.Concluida or EstadoPassoTroca.Cancelada);

    public string ResumoTrocaTexto
    {
        get => _resumoTrocaTexto;
        private set => Definir(ref _resumoTrocaTexto, value);
    }

    public string? MotivoTrocaTexto
    {
        get => _motivoTrocaTexto;
        private set
        {
            if (Definir(ref _motivoTrocaTexto, value))
            {
                AoAlterar(nameof(TemMotivoTroca));
            }
        }
    }

    public bool TemMotivoTroca => !string.IsNullOrWhiteSpace(_motivoTrocaTexto);

    public string? ProximaAcaoTrocaTexto
    {
        get => _proximaAcaoTrocaTexto;
        private set
        {
            if (Definir(ref _proximaAcaoTrocaTexto, value))
            {
                AoAlterar(nameof(TemProximaAcaoTroca));
            }
        }
    }

    public bool TemProximaAcaoTroca => !string.IsNullOrWhiteSpace(_proximaAcaoTrocaTexto);

    public void AoAbrirPagina()
    {
        if (_descartado || _modoCaptura)
        {
            return;
        }

        if (!_estadoInicialCarregado)
        {
            _estadoInicialCarregado = true;
            _ = AtualizarAsync();
        }
    }

    public async Task AtualizarAsync()
    {
        if (_descartado || _modoCaptura || Ocupada)
        {
            return;
        }

        Ocupada = true;
        AtualizarComandos();

        try
        {
            var raiz = _ajustes.Atual.RaizDrive;
            var relogio = _relogio;
            var armazenamento = _armazenamentoTroca;

            var (openCode, midia, troca) = await Task.Run(() =>
            {
                LeituraEstadoVm? oc = null;
                LeituraEstadoVm? md = null;
                if (!string.IsNullOrWhiteSpace(raiz))
                {
                    oc = LeitorEstadoVm.Ler(raiz, ModalidadeVm.OpenCode, relogio);
                    md = LeitorEstadoVm.Ler(raiz, ModalidadeVm.Midia, relogio);
                }

                var salvo = armazenamento?.Carregar();
                return (oc, md, salvo);
            }).ConfigureAwait(true);

            if (_descartado)
            {
                return;
            }

            _ultimaLeituraOpenCode = openCode;
            _ultimaLeituraMidia = midia;

            AplicarEstadoTroca(troca);
            AtualizarCartoes();
        }
        finally
        {
            if (!_descartado)
            {
                Ocupada = false;
                AtualizarComandos();
            }
        }
    }

    public async Task AbrirNotebookAsync(ModalidadeVm modalidade)
    {
        if (_descartado || _modoCaptura || Ocupada)
        {
            return;
        }

        var urlConfigurada = ObterUrlNotebook(modalidade);
        var validacao = ValidadorUrlNotebook.Validar(urlConfigurada);
        if (!validacao.Valido || validacao.UrlAbertura is null)
        {
            Aviso = new AvisoPagina(
                validacao.MensagemErro ?? "O endereço do notebook é inválido. Configure em Configurações.",
                EstadoItem.Atencao);
            return;
        }

        var outra = modalidade == ModalidadeVm.OpenCode ? ModalidadeVm.Midia : ModalidadeVm.OpenCode;
        var nomeAtual = NomeModalidade(modalidade);
        var nomeOutra = NomeModalidade(outra);

        Ocupada = true;
        AtualizarComandos();

        try
        {
            // Relê sempre do disco no momento do clique, nunca confiando apenas na última tela.
            var raiz = _ajustes.Atual.RaizDrive;
            var relogio = _relogio;
            var armazenamento = _armazenamentoTroca;

            var (leituraOpenCode, leituraMidia, trocaSalva) = await Task.Run(() =>
            {
                LeituraEstadoVm? oc = null;
                LeituraEstadoVm? md = null;
                if (!string.IsNullOrWhiteSpace(raiz))
                {
                    oc = LeitorEstadoVm.Ler(raiz, ModalidadeVm.OpenCode, relogio);
                    md = LeitorEstadoVm.Ler(raiz, ModalidadeVm.Midia, relogio);
                }

                var salvo = armazenamento?.Carregar();
                return (oc, md, salvo);
            }).ConfigureAwait(true);

            if (_descartado)
            {
                return;
            }

            _ultimaLeituraOpenCode = leituraOpenCode;
            _ultimaLeituraMidia = leituraMidia;
            AplicarEstadoTroca(trocaSalva);
            AtualizarCartoes();

            if (EhTrocaPendente(trocaSalva))
            {
                Aviso = new AvisoPagina(
                    $"Abertura de {nomeAtual} bloqueada: há uma troca de VM pendente ainda não concluída. Retome ou cancele a troca antes.",
                    EstadoItem.Atencao);
                return;
            }

            var leituraOutra = outra == ModalidadeVm.OpenCode ? leituraOpenCode : leituraMidia;
            if (leituraOutra?.Situacao == SituacaoEstadoVm.Recente)
            {
                Aviso = new AvisoPagina(
                    $"Abertura de {nomeAtual} bloqueada: {nomeOutra} deu sinal recentemente. Use \"Trocar de VM\" para encerrar com segurança.",
                    EstadoItem.Atencao);
                return;
            }

            if (leituraOutra is null)
            {
                var confirmarSemRaiz = _dialogo.ConfirmarAcao(
                    $"Abrir notebook de {nomeAtual}",
                    $"Não foi possível verificar o estado de {nomeOutra} porque a pasta do Google Drive não está configurada. " +
                    "Antes de abrir, confira em Gerenciar sessões, no Colab, se não há outra VM ligada. Deseja abrir mesmo assim?",
                    "Abrir mesmo assim",
                    "Cancelar");
                if (!confirmarSemRaiz)
                {
                    Aviso = new AvisoPagina($"Abertura de {nomeAtual} cancelada.", EstadoItem.Desconhecido);
                    return;
                }
            }
            else if (leituraOutra.Situacao is SituacaoEstadoVm.SemSinalRecente or SituacaoEstadoVm.Ilegivel)
            {
                var motivoOutra = leituraOutra.Situacao == SituacaoEstadoVm.SemSinalRecente
                    ? $"o último sinal de {nomeOutra} é antigo (a VM pode ainda estar ligada ou o Drive pode estar atrasado)"
                    : $"o estado de {nomeOutra} no Drive está ilegível";

                var confirmar = _dialogo.ConfirmarAcao(
                    $"Conferir antes de abrir {nomeAtual}",
                    $"Atenção: {motivoOutra}. Confira em Gerenciar sessões, no Colab, se não há sessão ativa antes de abrir outro notebook. Deseja continuar?",
                    "Já conferi, abrir",
                    "Cancelar");
                if (!confirmar)
                {
                    Aviso = new AvisoPagina(
                        $"Abertura de {nomeAtual} cancelada. Confira em Gerenciar sessões, no Colab.",
                        EstadoItem.Desconhecido);
                    return;
                }
            }

            if (!_sistema.AbrirUrl(validacao.UrlAbertura, out var erro))
            {
                Aviso = new AvisoPagina(erro ?? $"Não consegui abrir o notebook de {nomeAtual} no navegador.", EstadoItem.Erro);
            }
            else
            {
                Aviso = new AvisoPagina($"Notebook de {nomeAtual} aberto no navegador.", EstadoItem.Ok);
            }
        }
        finally
        {
            if (!_descartado)
            {
                Ocupada = false;
                AtualizarComandos();
            }
        }
    }

    public async Task ConferirSessoesAsync()
    {
        if (_descartado || _modoCaptura || _controleSessao is null || Ocupada)
        {
            return;
        }

        CancelarConsulta();
        _ctsConsulta = new CancellationTokenSource();
        var ct = _ctsConsulta.Token;

        Ocupada = true;
        ConsultandoSessoes = true;
        EstadoConsulta = EstadoItem.Andamento;
        EstadoConsultaTexto = "Consultando o Colab…";
        DetalheConsultaTexto = "Aguardando resposta da CLI (pode levar até 75 segundos).";
        AtualizarComandos();

        try
        {
            var controle = _controleSessao;
            var resultado = await Task.Run(() => controle.ConsultarAsync(ct), ct).ConfigureAwait(true);

            if (ct.IsCancellationRequested || _descartado)
            {
                return;
            }

            SessoesColab.Clear();
            foreach (var sessao in resultado.Sessoes)
            {
                SessoesColab.Add(sessao);
            }
            AoAlterar(nameof(TemSessoesColab));

            switch (resultado.Estado)
            {
                case EstadoConsultaSessoes.Ok:
                    EstadoConsulta = EstadoItem.Atencao;
                    EstadoConsultaTexto = resultado.Sessoes.Count == 1
                        ? "1 sessão ativa encontrada"
                        : $"{resultado.Sessoes.Count} sessões ativas encontradas";
                    DetalheConsultaTexto = resultado.Mensagem;
                    break;

                case EstadoConsultaSessoes.ListaVazia:
                    // A CLI pode não enxergar VMs abertas pelo navegador: lista vazia não é prova.
                    EstadoConsulta = EstadoItem.Desconhecido;
                    EstadoConsultaTexto = "O Colab não listou nenhuma sessão";
                    DetalheConsultaTexto = "Uma VM aberta pelo navegador pode não aparecer aqui. Para ter certeza, confira em Gerenciar sessões, no Colab.";
                    break;

                default:
                    // Desconhecido nunca é apresentado como nenhuma sessão.
                    EstadoConsulta = EstadoItem.Desconhecido;
                    EstadoConsultaTexto = TextoDesconhecido;
                    DetalheConsultaTexto = resultado.Mensagem;
                    break;
            }
        }
        catch (OperationCanceledException)
        {
            // Página fechada ou cancelada.
        }
        finally
        {
            if (!_descartado)
            {
                ConsultandoSessoes = false;
                Ocupada = false;
                AtualizarComandos();
            }
        }
    }

    public async Task IniciarTrocaAsync()
    {
        if (_descartado || _modoCaptura || Ocupada || !PodeIniciarTroca())
        {
            return;
        }

        if (_controleSessao is null || _armazenamentoTroca is null)
        {
            Aviso = new AvisoPagina("Serviços de troca indisponíveis nesta execução.", EstadoItem.Erro);
            return;
        }

        var origem = _direcaoSelecionada.Origem;
        var destino = _direcaoSelecionada.Destino;
        var maquina = CriarMaquinaTroca(origem);

        await ExecutarTrocaAsync(() => maquina.IniciarAsync(origem, destino), maquina).ConfigureAwait(true);
    }

    public async Task RetomarTrocaAsync()
    {
        if (_descartado || _modoCaptura || Ocupada || _estadoTroca is null || !PodeRetomarTroca())
        {
            return;
        }

        if (_controleSessao is null || _armazenamentoTroca is null)
        {
            Aviso = new AvisoPagina("Serviços de troca indisponíveis nesta execução.", EstadoItem.Erro);
            return;
        }

        var maquina = CriarMaquinaTroca(_estadoTroca.Origem);
        await ExecutarTrocaAsync(() => maquina.RetomarAsync(), maquina).ConfigureAwait(true);
    }

    public void CancelarTroca()
    {
        if (_descartado || _modoCaptura || _armazenamentoTroca is null || _controleSessao is null)
        {
            return;
        }

        try
        {
            var maquina = CriarMaquinaTroca(_estadoTroca?.Origem ?? _direcaoSelecionada.Origem);
            var cancelada = maquina.CancelarAntesDoEncerramento();
            AplicarEstadoTroca(cancelada);
            AtualizarCartoes();
            Aviso = new AvisoPagina(cancelada.Motivo ?? "Troca cancelada antes do encerramento.", EstadoItem.Atencao);
        }
        catch (InvalidOperationException ex)
        {
            Aviso = new AvisoPagina(ex.Message, EstadoItem.Atencao);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            Aviso = new AvisoPagina(TextoFalhaGravacao, EstadoItem.Erro);
        }
        finally
        {
            AtualizarComandos();
        }
    }

    private async Task ExecutarTrocaAsync(Func<Task<EstadoTrocaVmPersistido>> acao, MaquinaTrocaVm maquina)
    {
        Ocupada = true;
        Trocando = true;
        Aviso = null;
        AtualizarComandos();

        Action<EstadoTrocaVmPersistido> handler = estado =>
            ExecutarNaUi(() =>
            {
                AplicarEstadoTroca(estado);
                AtualizarCartoes();
                AtualizarComandos();
            });

        maquina.AoProgredir += handler;

        try
        {
            var final = await Task.Run(acao).ConfigureAwait(true);
            if (_descartado)
            {
                return;
            }

            AplicarEstadoTroca(final);

            // Atualiza leitura das VMs após finalizar ou interromper a troca.
            var raiz = _ajustes.Atual.RaizDrive;
            if (!string.IsNullOrWhiteSpace(raiz))
            {
                var relogio = _relogio;
                var (oc, md) = await Task.Run(() => (
                    LeitorEstadoVm.Ler(raiz, ModalidadeVm.OpenCode, relogio),
                    LeitorEstadoVm.Ler(raiz, ModalidadeVm.Midia, relogio))).ConfigureAwait(true);
                _ultimaLeituraOpenCode = oc;
                _ultimaLeituraMidia = md;
            }

            AtualizarCartoes();

            Aviso = final.EstadoAtual switch
            {
                EstadoPassoTroca.Concluida => new AvisoPagina(
                    final.Motivo ?? "Troca concluída. A outra VM já pode ser aberta.",
                    EstadoItem.Ok),
                EstadoPassoTroca.Interrompida => new AvisoPagina(
                    final.Motivo ?? "Troca interrompida. Veja o motivo e a próxima ação abaixo.",
                    EstadoItem.Atencao),
                EstadoPassoTroca.Cancelada => new AvisoPagina(
                    final.Motivo ?? "Troca cancelada antes do encerramento.",
                    EstadoItem.Atencao),
                _ => null
            };
        }
        catch (InvalidOperationException ex)
        {
            Aviso = new AvisoPagina(ex.Message, EstadoItem.Atencao);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            Aviso = new AvisoPagina(TextoFalhaGravacao, EstadoItem.Erro);
        }
        finally
        {
            maquina.AoProgredir -= handler;
            if (!_descartado)
            {
                Trocando = false;
                Ocupada = false;
                AtualizarComandos();
            }
        }
    }

    private MaquinaTrocaVm CriarMaquinaTroca(ModalidadeVm origem)
    {
        var raiz = _ajustes.Atual.RaizDrive;
        var relogio = _relogio;

        LeituraEstadoVm LerEstadoOrigem()
        {
            if (string.IsNullOrWhiteSpace(raiz))
            {
                return new LeituraEstadoVm(
                    SituacaoEstadoVm.Ilegivel,
                    null,
                    null,
                    "Pasta do Google Drive não configurada.");
            }

            return LeitorEstadoVm.Ler(raiz, origem, relogio);
        }

        var passos = new PassosTrocaAssistida(
            origem: origem,
            lerEstado: LerEstadoOrigem,
            controle: _controleSessao!,
            lerVinculo: _lerVinculo,
            confirmarNoNavegador: ConfirmarNoNavegadorAsync);

        return new MaquinaTrocaVm(passos, _armazenamentoTroca, _relogio);
    }

    private Task<bool> ConfirmarNoNavegadorAsync(CancellationToken ct)
    {
        if (ct.IsCancellationRequested)
        {
            return Task.FromResult(false);
        }

        const string titulo = "Confirmar no navegador";
        const string mensagem =
            "Não foi possível confirmar automaticamente no Colab que não há sessão ativa. " +
            "Você conferiu em \"Gerenciar sessões\", no Colab, que nenhuma VM está ligada?";

        if (_sincronizacao is null || SynchronizationContext.Current == _sincronizacao)
        {
            return Task.FromResult(_dialogo.ConfirmarAcao(titulo, mensagem, "Sim, nenhuma VM ligada", "Não"));
        }

        var tcs = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        _sincronizacao.Post(_ =>
        {
            try
            {
                var ok = !ct.IsCancellationRequested &&
                         _dialogo.ConfirmarAcao(titulo, mensagem, "Sim, nenhuma VM ligada", "Não");
                tcs.TrySetResult(ok);
            }
            catch (Exception ex)
            {
                tcs.TrySetException(ex);
            }
        }, null);

        return tcs.Task;
    }

    private void ExecutarNaUi(Action acao)
    {
        if (_sincronizacao is null || SynchronizationContext.Current == _sincronizacao)
        {
            if (!_descartado)
            {
                acao();
            }

            return;
        }

        _sincronizacao.Post(_ =>
        {
            if (!_descartado)
            {
                acao();
            }
        }, null);
    }

    private void AplicarEstadoTroca(EstadoTrocaVmPersistido? estado)
    {
        _estadoTroca = estado;
        AoAlterar(nameof(EstadoTroca));
        AoAlterar(nameof(TemTrocaPendente));

        if (estado is null)
        {
            ResumoTrocaTexto = "Nenhuma troca registrada.";
            MotivoTrocaTexto = null;
            ProximaAcaoTrocaTexto = null;
            foreach (var item in PassosTroca)
            {
                item.Estado = EstadoItem.Desconhecido;
                item.SituacaoTexto = "Pendente";
            }

            return;
        }

        var rotuloDirecao = $"{NomeModalidade(estado.Origem)} → {NomeModalidade(estado.Destino)}";
        ResumoTrocaTexto = estado.EstadoAtual switch
        {
            EstadoPassoTroca.Concluida => $"Troca concluída ({rotuloDirecao})",
            EstadoPassoTroca.Cancelada => $"Troca cancelada ({rotuloDirecao})",
            EstadoPassoTroca.Interrompida => $"Troca interrompida ({rotuloDirecao})",
            EstadoPassoTroca.NaoIniciada => $"Troca iniciada ({rotuloDirecao})",
            _ => $"Troca em andamento ({rotuloDirecao})"
        };

        MotivoTrocaTexto = estado.Motivo;
        ProximaAcaoTrocaTexto = estado.ProximaAcao;

        var paradaNoMeio = !Trocando && EhTrocaPendente(estado) && estado.EstadoAtual != EstadoPassoTroca.Interrompida;
        if (paradaNoMeio)
        {
            ResumoTrocaTexto = $"Troca interrompida ({rotuloDirecao})";
            MotivoTrocaTexto = "A Central foi fechada durante a troca.";
            ProximaAcaoTrocaTexto = "Retome a troca. A Central confere o estado outra vez antes de continuar.";
        }

        var concluidos = estado.PassosConcluidos.ToHashSet();
        foreach (var item in PassosTroca)
        {
            if (concluidos.Contains(item.Passo))
            {
                item.Estado = EstadoItem.Ok;
                item.SituacaoTexto = "Concluído";
            }
            else if ((paradaNoMeio || estado.EstadoAtual == EstadoPassoTroca.Interrompida) && estado.ProximoPasso == item.Passo)
            {
                item.Estado = EstadoItem.Atencao;
                item.SituacaoTexto = "Interrompido";
            }
            else if (estado.EstadoAtual == item.Passo)
            {
                item.Estado = EstadoItem.Andamento;
                item.SituacaoTexto = "Em andamento";
            }
            else if (estado.EstadoAtual == EstadoPassoTroca.Cancelada)
            {
                item.Estado = EstadoItem.Desconhecido;
                item.SituacaoTexto = "Cancelado";
            }
            else
            {
                item.Estado = EstadoItem.Desconhecido;
                item.SituacaoTexto = "Pendente";
            }
        }
    }

    private void AtualizarCartoes()
    {
        AtualizarCartao(CartaoOpenCode, _ultimaLeituraOpenCode, _ultimaLeituraMidia, "Mídia AV1");
        AtualizarCartao(CartaoMidia, _ultimaLeituraMidia, _ultimaLeituraOpenCode, "OpenCode");
    }

    private void AtualizarCartao(
        CartaoModalidadeSessao cartao,
        LeituraEstadoVm? leituraPropria,
        LeituraEstadoVm? leituraOutra,
        string nomeOutra)
    {
        if (_modoCaptura)
        {
            cartao.SituacaoTexto = TextoAindaNaoVerificado;
            cartao.Estado = EstadoItem.Desconhecido;
            cartao.Bloqueado = false;
            cartao.MotivoBloqueio = null;
            return;
        }

        if (leituraPropria is null)
        {
            cartao.SituacaoTexto = string.IsNullOrWhiteSpace(_ajustes.Atual.RaizDrive)
                ? "Pasta do Google Drive não configurada."
                : TextoAindaNaoVerificado;
            cartao.Estado = EstadoItem.Desconhecido;
        }
        else
        {
            var sufixoIdade = leituraPropria.Idade is { } idade ? $" ({PaginaVmBase.FormatarIdade(idade)})" : string.Empty;
            (cartao.SituacaoTexto, cartao.Estado) = leituraPropria.Situacao switch
            {
                SituacaoEstadoVm.Recente => ($"Sinal recente{sufixoIdade}", EstadoItem.Ok),
                SituacaoEstadoVm.SemSinalRecente => ($"Sem sinal recente{sufixoIdade}. A VM pode ter caído ou o Drive pode estar atrasado", EstadoItem.Atencao),
                SituacaoEstadoVm.Encerrada => ($"Encerrada{sufixoIdade}", EstadoItem.Desconhecido),
                SituacaoEstadoVm.Ilegivel => ("Estado ilegível no Drive", EstadoItem.Erro),
                _ => ("Nenhuma sessão registrada", EstadoItem.Desconhecido)
            };
        }

        if (EhTrocaPendente(_estadoTroca))
        {
            cartao.Bloqueado = true;
            cartao.MotivoBloqueio = "Bloqueado: há uma troca de VM pendente ainda não concluída.";
        }
        else if (leituraOutra?.Situacao == SituacaoEstadoVm.Recente)
        {
            cartao.Bloqueado = true;
            cartao.MotivoBloqueio = $"Bloqueado: {nomeOutra} deu sinal recentemente. Use \"Trocar de VM\" primeiro.";
        }
        else if (leituraOutra?.Situacao is SituacaoEstadoVm.SemSinalRecente or SituacaoEstadoVm.Ilegivel)
        {
            cartao.Bloqueado = false;
            cartao.MotivoBloqueio = $"Exige confirmação: confira {nomeOutra} em Gerenciar sessões, no Colab.";
        }
        else
        {
            cartao.Bloqueado = false;
            cartao.MotivoBloqueio = null;
        }
    }

    private const string TextoFalhaGravacao =
        "Não consegui gravar o andamento da troca neste PC, então parei. Confira o espaço em disco e retome a troca.";

    private bool PodeIniciarTroca() =>
        !_modoCaptura &&
        !Ocupada &&
        _controleSessao is not null &&
        _armazenamentoTroca is not null &&
        !EhTrocaPendente(_estadoTroca);

    private bool PodeRetomarTroca() =>
        !_modoCaptura &&
        !Ocupada &&
        _controleSessao is not null &&
        _armazenamentoTroca is not null &&
        EhTrocaPendente(_estadoTroca);

    private bool PodeCancelarTroca()
    {
        if (_modoCaptura || Ocupada || _estadoTroca is null || !EhTrocaPendente(_estadoTroca))
        {
            return false;
        }

        var jaEncerrouOuIniciouEncerramento =
            _estadoTroca.EstadoAtual is EstadoPassoTroca.EncerrandoSessao
                or EstadoPassoTroca.ConfirmandoAusencia
                or EstadoPassoTroca.LiberandoNovaReserva ||
            _estadoTroca.PassosConcluidos.Contains(EstadoPassoTroca.EncerrandoSessao);

        return !jaEncerrouOuIniciouEncerramento;
    }

    private static bool EhTrocaPendente(EstadoTrocaVmPersistido? estado) =>
        estado is not null &&
        estado.EstadoAtual is not (EstadoPassoTroca.Concluida or EstadoPassoTroca.Cancelada);

    private string? ObterUrlNotebook(ModalidadeVm modalidade) => modalidade switch
    {
        ModalidadeVm.OpenCode => _ajustes.Atual.NotebookOpenCode,
        ModalidadeVm.Midia => _ajustes.Atual.NotebookMidia,
        _ => null
    };

    private static string NomeModalidade(ModalidadeVm modalidade) => modalidade switch
    {
        ModalidadeVm.OpenCode => "OpenCode",
        ModalidadeVm.Midia => "Mídia AV1",
        _ => modalidade.ToString()
    };

    private void AtualizarComandos()
    {
        ComandoAtualizar.AtualizarDisponibilidade();
        ComandoConferirSessoes.AtualizarDisponibilidade();
        ComandoAbrirOpenCode.AtualizarDisponibilidade();
        ComandoAbrirMidia.AtualizarDisponibilidade();
        ComandoIniciarTroca.AtualizarDisponibilidade();
        ComandoRetomarTroca.AtualizarDisponibilidade();
        ComandoCancelarTroca.AtualizarDisponibilidade();
    }

    private void AoAlterarAjustes(object? sender, EventArgs e)
    {
        AtualizarCartoes();
        AtualizarComandos();
    }

    private void CancelarConsulta()
    {
        if (_ctsConsulta is null)
        {
            return;
        }

        _ctsConsulta.Cancel();
        _ctsConsulta.Dispose();
        _ctsConsulta = null;
    }

    public void Dispose()
    {
        if (_descartado)
        {
            return;
        }

        _descartado = true;
        _ajustes.Alterados -= AoAlterarAjustes;
        CancelarConsulta();
    }
}
