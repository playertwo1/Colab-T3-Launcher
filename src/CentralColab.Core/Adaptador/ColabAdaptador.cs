using CentralColab.Core.Consumo;
using CentralColab.Core.Perfis;
using CentralColab.Core.Processos;
using CentralColab.Core.Status;

namespace CentralColab.Core.Adaptador;

public sealed class ColabAdaptador : IColabAdaptador
{
    private readonly IExecutorProcesso _executor;
    private readonly string _pastaProjeto;
    private readonly string _executavelWsl;
    private readonly string _distro;
    private readonly TimeProvider _relogio;
    private readonly TimeSpan _timeoutStatus;
    private readonly TimeSpan _timeoutParar;
    private readonly TimeSpan _timeoutConsumo;
    private readonly Lock _travaInicio = new();

    private IProcessoEmExecucao? _processoInicio;
    private bool _inicioEmAndamento;
    private bool _cancelamentoSolicitado;

    public ColabAdaptador(
        IExecutorProcesso executor,
        string pastaProjeto,
        string executavelWsl = "wsl.exe",
        string distro = "Ubuntu",
        TimeProvider? relogio = null,
        TimeSpan? timeoutStatus = null,
        TimeSpan? timeoutParar = null,
        TimeSpan? timeoutConsumo = null)
    {
        ArgumentNullException.ThrowIfNull(executor);
        ArgumentException.ThrowIfNullOrWhiteSpace(pastaProjeto);
        ArgumentException.ThrowIfNullOrWhiteSpace(executavelWsl);
        ArgumentException.ThrowIfNullOrWhiteSpace(distro);

        _executor = executor;
        _pastaProjeto = pastaProjeto;
        _executavelWsl = executavelWsl;
        _distro = distro;
        _relogio = relogio ?? TimeProvider.System;
        _timeoutStatus = timeoutStatus ?? TimeSpan.FromSeconds(45);
        _timeoutParar = timeoutParar ?? TimeSpan.FromSeconds(150);
        // A CLI espera 30 s pelo cofre bloqueado antes de dizer que falta login.
        _timeoutConsumo = timeoutConsumo ?? TimeSpan.FromSeconds(75);
    }

    public bool InicioEmAndamento
    {
        get
        {
            lock (_travaInicio)
            {
                return _inicioEmAndamento;
            }
        }
    }

    public async Task<ResultadoOperacaoStatus> ConsultarStatusAsync(CancellationToken cancellationToken = default)
    {
        var req = CriarRequisicaoScript(["--status-json"], manterEntradaAberta: false, _timeoutStatus);
        var resultado = await _executor.ExecutarAsync(req, cancellationToken).ConfigureAwait(false);
        var status = AnalisadorStatusColab.AnalisarLinhas(resultado.LinhasStdout);

        if (status is not null)
        {
            var msg = status.EstadoSessao == EstadoSessaoColab.Desconhecido
                ? "Status recebido, mas estado da sessão é desconhecido."
                : $"Status consultado: {status.EstadoSessao}.";
            return new ResultadoOperacaoStatus(resultado.Sucesso, status, resultado, msg);
        }

        var mensagemErro = resultado.Estado switch
        {
            EstadoExecucaoProcesso.ExecutavelAusente => "WSL não encontrado para consultar o status.",
            EstadoExecucaoProcesso.TempoEsgotado => "Tempo esgotado ao consultar o status do Colab.",
            EstadoExecucaoProcesso.Cancelado => "Consulta de status cancelada.",
            _ => "Saída de status sem JSON válido."
        };

        return new ResultadoOperacaoStatus(false, null, resultado, mensagemErro);
    }

    public async Task<ResultadoIniciar> IniciarAsync(
        PerfilColab perfil,
        Action<string>? aoReceberLinha = null,
        Action<string?>? aoMudarFase = null,
        CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(perfil);

        lock (_travaInicio)
        {
            if (_inicioEmAndamento)
            {
                return new ResultadoIniciar(
                    Sucesso: false,
                    JaEmAndamento: true,
                    Cancelada: false,
                    FaseFinal: null,
                    ResultadoProcesso: null,
                    Mensagem: "Operação de início já em andamento.");
            }

            _inicioEmAndamento = true;
            _cancelamentoSolicitado = false;
        }

        string? ultimaFase = null;
        void TratarLinha(string linha)
        {
            var limpa = SanitizadorSaidaColab.Sanitizar(linha);
            aoReceberLinha?.Invoke(limpa);
            var fase = TradutorFaseColab.TraduzirLinha(limpa);
            if (fase is not null)
            {
                ultimaFase = fase;
                aoMudarFase?.Invoke(fase);
            }
        }

        IProcessoEmExecucao? execucao = null;
        try
        {
            var req = CriarRequisicaoScript(
                ["--gui-start"],
                manterEntradaAberta: true,
                tempoLimite: null,
                aoReceberStdout: TratarLinha,
                aoReceberStderr: TratarLinha);

            execucao = _executor.Iniciar(req);
            lock (_travaInicio)
            {
                _processoInicio = execucao;
            }

            if (execucao.EntradaAberta)
            {
                await execucao.EscreverEntradaAsync($"{perfil.Indice}\n", cancellationToken).ConfigureAwait(false);
                await execucao.EscreverEntradaAsync("s\n", cancellationToken).ConfigureAwait(false);
            }

            var resultado = await execucao.AguardarConclusaoAsync(cancellationToken).ConfigureAwait(false);

            bool pedidoCancelar;
            lock (_travaInicio)
            {
                pedidoCancelar = _cancelamentoSolicitado;
            }

            // O script só sai com 0 quando a VM está pronta. Um cancelamento que chegou tarde não a desligou.
            var sucesso = resultado.Sucesso;
            var cancelada = !sucesso && (pedidoCancelar || resultado.Estado == EstadoExecucaoProcesso.Cancelado);
            var mensagem = sucesso
                ? pedidoCancelar
                    ? "O cancelamento chegou tarde: a VM está ligada e consumindo UC. Use Parar VM."
                    : $"Perfil {perfil.Nome} iniciado com sucesso."
                : cancelada
                    ? "Reserva cancelada. Atualize o status para confirmar que nenhuma VM ficou ligada."
                    : resultado.Estado == EstadoExecucaoProcesso.ExecutavelAusente
                        ? "WSL não encontrado para iniciar o Colab."
                        : "Falha ao iniciar o perfil no Colab.";

            return new ResultadoIniciar(sucesso, JaEmAndamento: false, cancelada, ultimaFase, resultado, mensagem);
        }
        finally
        {
            if (execucao is not null)
            {
                await execucao.DisposeAsync().ConfigureAwait(false);
            }

            lock (_travaInicio)
            {
                _processoInicio = null;
                _inicioEmAndamento = false;
                _cancelamentoSolicitado = false;
            }
        }
    }

    public async Task<ResultadoCancelarReserva> CancelarReservaAsync(CancellationToken cancellationToken = default)
    {
        IProcessoEmExecucao? execucao;
        lock (_travaInicio)
        {
            execucao = _processoInicio;
            if (!_inicioEmAndamento || execucao is null || !execucao.EntradaAberta)
            {
                return new ResultadoCancelarReserva(false, "Nenhuma reserva em andamento para cancelar.");
            }

            _cancelamentoSolicitado = true;
        }

        await execucao.EscreverEntradaAsync("P", cancellationToken).ConfigureAwait(false);
        return new ResultadoCancelarReserva(true, "Cancelamento solicitado.");
    }

    public async Task<ResultadoParar> PararAsync(CancellationToken cancellationToken = default)
    {
        // Nunca usa stop --all; somente --stop (sessão registrada neste lançador).
        var req = CriarRequisicaoScript(["--stop"], manterEntradaAberta: false, _timeoutParar);
        var resultado = await _executor.ExecutarAsync(req, cancellationToken).ConfigureAwait(false);

        if (!resultado.Sucesso)
        {
            return new ResultadoParar(
                Confirmada: false,
                StatusPosterior: null,
                ResultadoProcesso: resultado,
                Mensagem: "Parada não confirmada: o comando --stop falhou.");
        }

        var statusPosterior = await ConsultarStatusAsync(cancellationToken).ConfigureAwait(false);
        if (statusPosterior.Status is { ConfirmadaParada: true })
        {
            return new ResultadoParar(
                Confirmada: true,
                StatusPosterior: statusPosterior.Status,
                ResultadoProcesso: resultado,
                Mensagem: "Parada confirmada: sessão fora da lista do Colab.");
        }

        return new ResultadoParar(
            Confirmada: false,
            StatusPosterior: statusPosterior.Status,
            ResultadoProcesso: resultado,
            Mensagem: "Parada não confirmada: status posterior não confirmou sessão parada.");
    }

    public async Task<LeituraConsumo> ConsultarConsumoAsync(CancellationToken cancellationToken = default)
    {
        var req = new RequisicaoProcesso
        {
            Executavel = _executavelWsl,
            Argumentos = ["-d", _distro, "--", "bash", "-lc", "colab usage"],
            ManterEntradaAberta = false,
            TempoLimite = _timeoutConsumo
        };

        var resultado = await _executor.ExecutarAsync(req, cancellationToken).ConfigureAwait(false);
        var instante = _relogio.GetUtcNow();

        var linhas = resultado.LinhasStdout.Concat(resultado.LinhasStderr).ToList();
        if (resultado.Estado == EstadoExecucaoProcesso.TempoEsgotado)
        {
            var parcial = AnalisadorConsumoColab.Analisar(linhas, resultado.CodigoSaida, instante);
            if (parcial.Estado == EstadoConsumo.AutenticacaoNecessaria)
            {
                return parcial;
            }
        }

        if (resultado.Estado != EstadoExecucaoProcesso.Concluido)
        {
            var detalhe = resultado.Estado switch
            {
                EstadoExecucaoProcesso.ExecutavelAusente => "WSL não encontrado para consultar consumo.",
                EstadoExecucaoProcesso.TempoEsgotado => "Tempo esgotado ao consultar consumo do Colab.",
                EstadoExecucaoProcesso.Cancelado => "Consulta de consumo cancelada.",
                _ => "Falha ao executar colab usage."
            };

            return new LeituraConsumo(
                EstadoConsumo.Indisponivel,
                Saldo: null,
                TaxaHoraria: null,
                AtribuicoesAtivas: null,
                LidaEmUtc: instante,
                Mensagem: SanitizadorSaidaColab.Sanitizar(detalhe),
                Avisos: []);
        }

        return AnalisadorConsumoColab.Analisar(linhas, resultado.CodigoSaida, instante);
    }

    private RequisicaoProcesso CriarRequisicaoScript(
        IReadOnlyList<string> argumentosScript,
        bool manterEntradaAberta,
        TimeSpan? tempoLimite,
        Action<string>? aoReceberStdout = null,
        Action<string>? aoReceberStderr = null)
    {
        List<string> args = ["-d", _distro, "--cd", _pastaProjeto, "--", "bash", "./colab-t3.sh"];
        args.AddRange(argumentosScript);

        return new RequisicaoProcesso
        {
            Executavel = _executavelWsl,
            Argumentos = args,
            ManterEntradaAberta = manterEntradaAberta,
            TempoLimite = tempoLimite,
            AoReceberStdout = aoReceberStdout,
            AoReceberStderr = aoReceberStderr
        };
    }
}
