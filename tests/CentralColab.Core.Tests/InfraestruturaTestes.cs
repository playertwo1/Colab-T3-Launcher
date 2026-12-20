using CentralColab.Core.Processos;

namespace CentralColab.Core.Tests;

internal sealed class RelogioFalso(DateTimeOffset inicioUtc) : TimeProvider
{
    private DateTimeOffset _agora = inicioUtc.ToUniversalTime();

    public override DateTimeOffset GetUtcNow() => _agora;

    public void Avancar(TimeSpan delta) => _agora = _agora.Add(delta);
}

internal sealed class ProcessoFalsoEmExecucao : IProcessoEmExecucao
{
    private readonly TaskCompletionSource<ResultadoProcesso> _tcs = new(TaskCreationOptions.RunContinuationsAsynchronously);
    private readonly List<string> _entradasEscritas = [];
    private bool _entradaAberta;

    public ProcessoFalsoEmExecucao(RequisicaoProcesso requisicao)
    {
        Requisicao = requisicao;
        _entradaAberta = requisicao.ManterEntradaAberta;
    }

    public RequisicaoProcesso Requisicao { get; }
    public bool Iniciado => true;
    public bool EntradaAberta => _entradaAberta;
    public IReadOnlyList<string> EntradasEscritas
    {
        get
        {
            lock (_entradasEscritas)
            {
                return [.. _entradasEscritas];
            }
        }
    }

    public Task EscreverEntradaAsync(string texto, CancellationToken cancellationToken = default)
    {
        lock (_entradasEscritas)
        {
            _entradasEscritas.Add(texto);
        }

        return Task.CompletedTask;
    }

    public void FecharEntrada() => _entradaAberta = false;

    public void EncerrarArvore()
    {
        _tcs.TrySetResult(new ResultadoProcesso(EstadoExecucaoProcesso.Cancelado, null, [], [], "Encerrado."));
    }

    public void EmitirStdout(string linha) => Requisicao.AoReceberStdout?.Invoke(linha);

    public void Concluir(ResultadoProcesso resultado) => _tcs.TrySetResult(resultado);

    public Task<ResultadoProcesso> AguardarConclusaoAsync(CancellationToken cancellationToken = default)
        => _tcs.Task;

    public ValueTask DisposeAsync()
    {
        _entradaAberta = false;
        return ValueTask.CompletedTask;
    }
}

internal sealed class ExecutorProcessoFalso : IExecutorProcesso
{
    private readonly Func<RequisicaoProcesso, ResultadoProcesso>? _aoExecutar;
    private readonly List<RequisicaoProcesso> _requisicoes = [];

    public ExecutorProcessoFalso(Func<RequisicaoProcesso, ResultadoProcesso>? aoExecutar = null)
    {
        _aoExecutar = aoExecutar;
    }

    public List<ProcessoFalsoEmExecucao> ProcessosIniciados { get; } = [];
    public IReadOnlyList<RequisicaoProcesso> Requisicoes
    {
        get
        {
            lock (_requisicoes)
            {
                return [.. _requisicoes];
            }
        }
    }

    public Func<RequisicaoProcesso, Task<ResultadoProcesso>>? AoExecutarAsync { get; set; }

    public async Task<ResultadoProcesso> ExecutarAsync(
        RequisicaoProcesso requisicao,
        CancellationToken cancellationToken = default)
    {
        lock (_requisicoes)
        {
            _requisicoes.Add(requisicao);
        }

        if (AoExecutarAsync is not null)
        {
            return await AoExecutarAsync(requisicao).ConfigureAwait(false);
        }

        return _aoExecutar?.Invoke(requisicao)
               ?? new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, [], []);
    }

    public IProcessoEmExecucao Iniciar(RequisicaoProcesso requisicao)
    {
        lock (_requisicoes)
        {
            _requisicoes.Add(requisicao);
        }

        var proc = new ProcessoFalsoEmExecucao(requisicao);
        ProcessosIniciados.Add(proc);
        return proc;
    }
}
