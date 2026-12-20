using System.Collections.ObjectModel;
using System.Globalization;
using CentralColab.App.Comum;
using CentralColab.App.Servicos;
using CentralColab.Core.Adaptador;
using CentralColab.Core.Consumo;
using CentralColab.Core.Perfis;
using CentralColab.Core.Status;

namespace CentralColab.App.Paginas;

public sealed class CompatibilidadeViewModel : Pagina
{
    public const int LimiteLinhasRegistro = 500;
    public const string TextoDesconhecido = "Desconhecido";
    private static readonly CultureInfo CulturaPtBr = CultureInfo.GetCultureInfo("pt-BR");

    private readonly IColabAdaptador? _adaptador;
    private readonly IServicoDialogo _dialogo;
    private readonly EstadoSessaoCompartilhado _sessao;
    private readonly ResultadoLocalizacaoLauncher _launcher;
    private readonly SynchronizationContext? _contextoUi;
    private readonly object _travaOperacao = new();

    private PerfilColab _perfilSelecionado;
    private string _faseAtual = "Aguardando ação";
    private string _estadoSessaoTexto = TextoDesconhecido;
    private string _gpuTexto = TextoDesconhecido;
    private string _vramTexto = TextoDesconhecido;
    private string _ollamaTexto = TextoDesconhecido;
    private string _registroTexto = string.Empty;
    private bool _iniciando;
    private bool _parando;
    private bool _consultando;
    private bool _cancelamentoSolicitado;

    public CompatibilidadeViewModel(
        IColabAdaptador? adaptador,
        IServicoDialogo dialogo,
        EstadoSessaoCompartilhado sessao,
        ResultadoLocalizacaoLauncher launcher)
        : base(
            nome: "Compatibilidade",
            icone: "\uE770",
            titulo: "Compatibilidade",
            subtitulo: "Controle direto da VM Colab, escolha de perfil e registro de execução",
            nota: "Escolha o perfil manualmente antes de iniciar. O aplicativo nunca troca o perfil selecionado por conta própria.",
            slug: "compatibilidade")
    {
        ArgumentNullException.ThrowIfNull(dialogo);
        ArgumentNullException.ThrowIfNull(sessao);
        ArgumentNullException.ThrowIfNull(launcher);

        _adaptador = adaptador;
        _dialogo = dialogo;
        _sessao = sessao;
        _launcher = launcher;
        _contextoUi = SynchronizationContext.Current;

        Perfis = CatalogoPerfis.Todos;
        _perfilSelecionado = Perfis[0];
        LinhasRegistro = [];

        ComandoIniciar = new ComandoAssincrono(
            IniciarVmAsync,
            podeExecutar: PodeIniciar,
            aoFalhar: ex => RegistrarFalhaOperacao("Falha ao iniciar VM", ex));

        ComandoCancelarEspera = new ComandoAssincrono(
            CancelarEsperaAsync,
            podeExecutar: PodeCancelarEspera,
            aoFalhar: ex => RegistrarFalhaOperacao("Falha ao cancelar espera", ex));

        ComandoParar = new ComandoAssincrono(
            PararVmAsync,
            podeExecutar: PodeParar,
            aoFalhar: ex => RegistrarFalhaOperacao("Falha ao parar VM", ex));

        ComandoAtualizarEstado = new ComandoAssincrono(
            AtualizarEstadoAsync,
            podeExecutar: PodeAtualizarEstado,
            aoFalhar: ex => RegistrarFalhaOperacao("Falha ao atualizar estado", ex));

        ComandoConfigurarOpenCode = new Comando(
            ConfigurarOpenCode,
            podeExecutar: () => LauncherDisponivel);

        ComandoAbrirCentralAntiga = new Comando(
            AbrirCentralAntiga,
            podeExecutar: () => LauncherDisponivel);

        if (!_launcher.Encontrado || string.IsNullOrWhiteSpace(_launcher.Pasta))
        {
            var erro = _launcher.MensagemErro ?? "Arquivos do launcher não encontrados.";
            Aviso = new AvisoPagina(erro, EstadoItem.Erro);
            FaseAtual = "Launcher ausente";
            _sessao.ResumoCompatibilidade = "Launcher não encontrado";
            _sessao.EstadoCompatibilidade = nameof(EstadoItem.Erro);
        }
        else if (_adaptador is null)
        {
            Aviso = new AvisoPagina("Modo de visualização: nenhuma operação externa está habilitada.", EstadoItem.Atencao);
            FaseAtual = "Aguardando ação";
            _sessao.ResumoCompatibilidade = "Ainda não verificado";
            _sessao.EstadoCompatibilidade = nameof(EstadoItem.Desconhecido);
        }
        else
        {
            _sessao.ResumoCompatibilidade = "Ainda não verificado";
            _sessao.EstadoCompatibilidade = nameof(EstadoItem.Desconhecido);
        }
    }

    public IReadOnlyList<PerfilColab> Perfis { get; }

    public ObservableCollection<string> LinhasRegistro { get; }

    public bool LauncherDisponivel => _launcher.Encontrado && !string.IsNullOrWhiteSpace(_launcher.Pasta) && _adaptador is not null;

    public PerfilColab PerfilSelecionado
    {
        get => _perfilSelecionado;
        set
        {
            if (Definir(ref _perfilSelecionado, value))
            {
                AoAlterar(nameof(ResumoPerfilSelecionado));
            }
        }
    }

    public string ResumoPerfilSelecionado =>
        $"GPU: {_perfilSelecionado.Gpu}   •   Modelo: {_perfilSelecionado.Modelo}   •   Contexto: {_perfilSelecionado.Contexto.ToString("N0", CulturaPtBr)} tokens";

    public string FaseAtual
    {
        get => _faseAtual;
        private set
        {
            if (Definir(ref _faseAtual, value))
            {
                AoAlterar(nameof(TextoProgresso));
            }
        }
    }

    public string TextoProgresso => $"Em andamento: {_faseAtual}";

    public string EstadoSessaoTexto
    {
        get => _estadoSessaoTexto;
        private set => Definir(ref _estadoSessaoTexto, value);
    }

    public string GpuTexto
    {
        get => _gpuTexto;
        private set => Definir(ref _gpuTexto, value);
    }

    public string VramTexto
    {
        get => _vramTexto;
        private set => Definir(ref _vramTexto, value);
    }

    public string OllamaTexto
    {
        get => _ollamaTexto;
        private set => Definir(ref _ollamaTexto, value);
    }

    public string RegistroTexto
    {
        get => _registroTexto;
        private set => Definir(ref _registroTexto, value);
    }

    public bool Iniciando => _iniciando;

    public ComandoAssincrono ComandoIniciar { get; }
    public ComandoAssincrono ComandoCancelarEspera { get; }
    public ComandoAssincrono ComandoParar { get; }
    public ComandoAssincrono ComandoAtualizarEstado { get; }
    public Comando ComandoConfigurarOpenCode { get; }
    public Comando ComandoAbrirCentralAntiga { get; }

    public bool PodeIniciar() => LauncherDisponivel && !_iniciando && !_parando && !_consultando;
    public bool PodeCancelarEspera() => LauncherDisponivel && _iniciando && !_cancelamentoSolicitado;
    public bool PodeParar() => LauncherDisponivel && !_parando && !_iniciando && !_consultando;
    public bool PodeAtualizarEstado() => LauncherDisponivel && !_iniciando && !_parando && !_consultando;

    public async Task IniciarVmAsync()
    {
        if (!LauncherDisponivel || _adaptador is null)
        {
            return;
        }

        lock (_travaOperacao)
        {
            if (_iniciando || _parando || _consultando)
            {
                return;
            }
        }

        var perfil = _perfilSelecionado;
        var confirmado = _dialogo.ConfirmarAcao(
            titulo: "Iniciar VM no Colab",
            mensagem: $"Deseja iniciar o perfil \"{perfil.Nome}\"?\n\nAtenção: uma VM ativa consome unidades de computação do Google Colab enquanto estiver ligada.",
            rotuloConfirmar: "Iniciar VM",
            rotuloCancelar: "Voltar");

        if (!confirmado)
        {
            return;
        }

        lock (_travaOperacao)
        {
            if (_iniciando || _parando || _consultando)
            {
                return;
            }

            _iniciando = true;
            _cancelamentoSolicitado = false;
        }

        _sessao.InicioEmAndamento = true;
        AtualizarEstadoOcupado();
        FaseAtual = $"Iniciando {perfil.Nome}";
        Aviso = new AvisoPagina($"Iniciando {perfil.Nome}. Acompanhe o registro abaixo.", EstadoItem.Andamento);
        AdicionarLinhaRegistro($"[Início] Solicitado perfil {perfil.Nome} ({perfil.Gpu}).");

        try
        {
            var resultado = await _adaptador.IniciarAsync(
                perfil,
                aoReceberLinha: linha => ExecutarNaUi(() => AdicionarLinhaRegistro(linha)),
                aoMudarFase: fase => ExecutarNaUi(() =>
                {
                    if (!string.IsNullOrWhiteSpace(fase))
                    {
                        FaseAtual = fase;
                    }
                })).ConfigureAwait(true);

            if (resultado.JaEmAndamento)
            {
                Aviso = new AvisoPagina(resultado.Mensagem, EstadoItem.Atencao);
                AdicionarLinhaRegistro(resultado.Mensagem);
                return;
            }

            if (resultado.Sucesso)
            {
                FaseAtual = resultado.FaseFinal ?? "VM pronta";
                Aviso = new AvisoPagina(resultado.Mensagem, EstadoItem.Ok);
                AdicionarLinhaRegistro(resultado.Mensagem);
                _sessao.ResumoCompatibilidade = $"VM pronta ({perfil.Nome})";
                _sessao.EstadoCompatibilidade = nameof(EstadoItem.Ok);
                await ConsultarStatusInternoAsync().ConfigureAwait(true);
            }
            else if (resultado.Cancelada)
            {
                FaseAtual = "Reserva cancelada";
                Aviso = new AvisoPagina(resultado.Mensagem, EstadoItem.Atencao);
                AdicionarLinhaRegistro(resultado.Mensagem);
                _sessao.ResumoCompatibilidade = "Reserva cancelada";
                _sessao.EstadoCompatibilidade = nameof(EstadoItem.Atencao);
            }
            else
            {
                FaseAtual = "Falha ao iniciar";
                Aviso = new AvisoPagina(resultado.Mensagem, EstadoItem.Erro);
                AdicionarLinhaRegistro(resultado.Mensagem);
                _sessao.ResumoCompatibilidade = "Falha ao iniciar";
                _sessao.EstadoCompatibilidade = nameof(EstadoItem.Erro);
            }

            if (!resultado.Sucesso)
            {
                await ConferirVmAposFalhaAsync().ConfigureAwait(true);
            }
        }
        finally
        {
            lock (_travaOperacao)
            {
                _iniciando = false;
                _cancelamentoSolicitado = false;
            }

            _sessao.InicioEmAndamento = false;
            AtualizarEstadoOcupado();
        }
    }

    /// <summary>Uma falha tardia pode deixar a VM ligada; sem conferir, fechar o app não avisaria.</summary>
    private async Task ConferirVmAposFalhaAsync()
    {
        var resultado = await _adaptador!.ConsultarStatusAsync().ConfigureAwait(true);
        if (resultado.Status is not { EstadoSessao: EstadoSessaoColab.Pronta or EstadoSessaoColab.Iniciando } status)
        {
            return;
        }

        AplicarStatus(status);
        const string texto = "Atenção: a VM está ligada e consome unidades. Use Parar VM se não for usá-la.";
        Aviso = new AvisoPagina(texto, EstadoItem.Erro);
        AdicionarLinhaRegistro(texto);
    }

    public async Task CancelarEsperaAsync()
    {
        if (!LauncherDisponivel || _adaptador is null || !_iniciando || _cancelamentoSolicitado)
        {
            return;
        }

        _cancelamentoSolicitado = true;
        ComandoCancelarEspera.AtualizarDisponibilidade();
        FaseAtual = "Cancelamento solicitado";
        AdicionarLinhaRegistro("Solicitando cancelamento da espera...");

        var resultado = await _adaptador.CancelarReservaAsync().ConfigureAwait(true);
        Aviso = new AvisoPagina(resultado.Mensagem, resultado.Solicitado ? EstadoItem.Atencao : EstadoItem.Desconhecido);
        AdicionarLinhaRegistro(resultado.Mensagem);
    }

    public async Task PararVmAsync()
    {
        if (!LauncherDisponivel || _adaptador is null)
        {
            return;
        }

        lock (_travaOperacao)
        {
            if (_iniciando || _parando || _consultando)
            {
                return;
            }
        }

        var confirmado = _dialogo.ConfirmarAcao(
            titulo: "Parar VM no Colab",
            mensagem: "Deseja encerrar a sessão registrada no Colab e confirmar a parada?\n\nSomente a sessão deste lançador será encerrada.",
            rotuloConfirmar: "Parar VM",
            rotuloCancelar: "Voltar");

        if (!confirmado)
        {
            return;
        }

        await PararVmSemConfirmacaoAsync().ConfigureAwait(true);
    }

    public async Task<bool> ExecutarPararParaFechamentoAsync()
    {
        if (!LauncherDisponivel || _adaptador is null)
        {
            return false;
        }

        if (_iniciando)
        {
            await CancelarEsperaAsync().ConfigureAwait(true);
            return false;
        }

        return await PararVmSemConfirmacaoAsync().ConfigureAwait(true);
    }

    private async Task<bool> PararVmSemConfirmacaoAsync()
    {
        if (_adaptador is null)
        {
            return false;
        }

        lock (_travaOperacao)
        {
            if (_parando)
            {
                return false;
            }

            _parando = true;
        }

        AtualizarEstadoOcupado();
        FaseAtual = "Encerrando VM e verificando";
        Aviso = new AvisoPagina("Encerrando sessão registrada e verificando status...", EstadoItem.Andamento);
        AdicionarLinhaRegistro("[Parada] Solicitando encerramento da sessão registrada...");

        try
        {
            var resultado = await _adaptador.PararAsync().ConfigureAwait(true);
            if (resultado.StatusPosterior is not null)
            {
                AplicarStatus(resultado.StatusPosterior);
            }

            if (resultado.Confirmada)
            {
                FaseAtual = "Parada confirmada";
                Aviso = new AvisoPagina(resultado.Mensagem, EstadoItem.Ok);
                AdicionarLinhaRegistro(resultado.Mensagem);
                _sessao.ResumoCompatibilidade = "Sessão parada (confirmada)";
                _sessao.EstadoCompatibilidade = nameof(EstadoItem.Ok);
                return true;
            }

            FaseAtual = "Parada não confirmada";
            Aviso = new AvisoPagina(resultado.Mensagem, EstadoItem.Erro);
            AdicionarLinhaRegistro(resultado.Mensagem);
            _sessao.ResumoCompatibilidade = "Parada não confirmada";
            _sessao.EstadoCompatibilidade = nameof(EstadoItem.Erro);
            return false;
        }
        finally
        {
            lock (_travaOperacao)
            {
                _parando = false;
            }

            AtualizarEstadoOcupado();
        }
    }

    public async Task AtualizarEstadoAsync()
    {
        if (!LauncherDisponivel || _adaptador is null)
        {
            return;
        }

        lock (_travaOperacao)
        {
            if (_iniciando || _parando || _consultando)
            {
                return;
            }

            _consultando = true;
        }

        AtualizarEstadoOcupado();
        FaseAtual = "Consultando estado";

        try
        {
            await ConsultarStatusInternoAsync().ConfigureAwait(true);
        }
        finally
        {
            lock (_travaOperacao)
            {
                _consultando = false;
            }

            AtualizarEstadoOcupado();
        }
    }

    private async Task ConsultarStatusInternoAsync()
    {
        if (_adaptador is null)
        {
            return;
        }

        var resultado = await _adaptador.ConsultarStatusAsync().ConfigureAwait(true);
        if (resultado.Status is not null)
        {
            AplicarStatus(resultado.Status);
            FaseAtual = string.IsNullOrWhiteSpace(resultado.Status.Fase)
                ? EstadoSessaoTexto
                : resultado.Status.Fase;
            Aviso = new AvisoPagina(
                resultado.Mensagem,
                resultado.Sucesso ? EstadoItem.Ok : EstadoItem.Atencao);
            AdicionarLinhaRegistro(resultado.Mensagem);
        }
        else
        {
            EstadoSessaoTexto = TextoDesconhecido;
            GpuTexto = TextoDesconhecido;
            VramTexto = TextoDesconhecido;
            OllamaTexto = TextoDesconhecido;
            FaseAtual = "Falha ao consultar estado";
            Aviso = new AvisoPagina(resultado.Mensagem, EstadoItem.Erro);
            AdicionarLinhaRegistro(resultado.Mensagem);
            _sessao.ResumoCompatibilidade = "Estado desconhecido";
            _sessao.EstadoCompatibilidade = nameof(EstadoItem.Atencao);
        }
    }

    private void AplicarStatus(StatusColab status)
    {
        _sessao.UltimoStatus = status;

        EstadoSessaoTexto = status.EstadoSessao switch
        {
            EstadoSessaoColab.Parada => "Parada",
            EstadoSessaoColab.Iniciando => "Iniciando",
            EstadoSessaoColab.Pronta => "Pronta",
            EstadoSessaoColab.NaoRegistrada => "Não registrada",
            _ => TextoDesconhecido
        };

        GpuTexto = !string.IsNullOrWhiteSpace(status.GpuReal)
            ? status.GpuReal
            : !string.IsNullOrWhiteSpace(status.GpuSolicitada)
                ? $"{status.GpuSolicitada} (solicitada)"
                : TextoDesconhecido;

        VramTexto = status.VramTotalMib is { } vram
            ? $"{vram.ToString("N0", CulturaPtBr)} MiB"
            : TextoDesconhecido;

        OllamaTexto = !string.IsNullOrWhiteSpace(status.ProcessadorOllama)
            ? status.ProcessadorOllama
            : TextoDesconhecido;

        var estadoItem = status.EstadoSessao switch
        {
            EstadoSessaoColab.Pronta => EstadoItem.Ok,
            EstadoSessaoColab.Parada => EstadoItem.Ok,
            EstadoSessaoColab.Iniciando => EstadoItem.Andamento,
            EstadoSessaoColab.NaoRegistrada => EstadoItem.Atencao,
            _ => EstadoItem.Desconhecido
        };

        _sessao.ResumoCompatibilidade = string.IsNullOrWhiteSpace(status.Perfil)
            ? EstadoSessaoTexto
            : $"{EstadoSessaoTexto} • {status.Perfil}";
        _sessao.EstadoCompatibilidade = estadoItem.ToString();
    }

    private void ConfigurarOpenCode()
    {
        if (!LauncherDisponivel || string.IsNullOrWhiteSpace(_launcher.Pasta))
        {
            return;
        }

        if (!_dialogo.AbrirConfigurarOpenCode(_launcher.Pasta, out var erro))
        {
            Aviso = new AvisoPagina(erro ?? "Não foi possível abrir a configuração do OpenCode.", EstadoItem.Erro);
        }
    }

    private void AbrirCentralAntiga()
    {
        if (!LauncherDisponivel || string.IsNullOrWhiteSpace(_launcher.Pasta))
        {
            return;
        }

        if (!_dialogo.AbrirCentralAntiga(_launcher.Pasta, out var erro))
        {
            Aviso = new AvisoPagina(erro ?? "Não foi possível abrir a central antiga.", EstadoItem.Erro);
        }
    }

    internal void AdicionarLinhaRegistro(string linha)
    {
        var sanitizada = SanitizadorSaidaColab.Sanitizar(linha);
        if (string.IsNullOrWhiteSpace(sanitizada))
        {
            return;
        }

        while (LinhasRegistro.Count >= LimiteLinhasRegistro)
        {
            LinhasRegistro.RemoveAt(0);
        }

        LinhasRegistro.Add(sanitizada);
        RegistroTexto = string.Join(Environment.NewLine, LinhasRegistro);
    }

    private void AtualizarEstadoOcupado()
    {
        Ocupada = _iniciando || _parando || _consultando;
        ComandoIniciar.AtualizarDisponibilidade();
        ComandoCancelarEspera.AtualizarDisponibilidade();
        ComandoParar.AtualizarDisponibilidade();
        ComandoAtualizarEstado.AtualizarDisponibilidade();
        ComandoConfigurarOpenCode.AtualizarDisponibilidade();
        ComandoAbrirCentralAntiga.AtualizarDisponibilidade();
        AoAlterar(nameof(Iniciando));
    }

    private void RegistrarFalhaOperacao(string prefixo, Exception ex)
    {
        var msg = $"{prefixo}: {SanitizadorSaidaColab.Sanitizar(ex.Message)}";
        FaseAtual = prefixo;
        Aviso = new AvisoPagina(msg, EstadoItem.Erro);
        AdicionarLinhaRegistro(msg);
    }

    private void ExecutarNaUi(Action acao)
    {
        if (_contextoUi is not null && SynchronizationContext.Current != _contextoUi)
        {
            _contextoUi.Post(_ => acao(), null);
        }
        else
        {
            acao();
        }
    }
}
