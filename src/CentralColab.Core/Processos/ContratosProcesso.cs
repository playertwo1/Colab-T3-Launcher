using System.Text;

namespace CentralColab.Core.Processos;

public enum EstadoExecucaoProcesso
{
    Concluido,
    TempoEsgotado,
    Cancelado,
    ExecutavelAusente,
    FalhaAoIniciar
}

public sealed record RequisicaoProcesso
{
    public required string Executavel { get; init; }
    public IReadOnlyList<string> Argumentos { get; init; } = [];
    public string? DiretorioTrabalho { get; init; }
    public IReadOnlyDictionary<string, string?>? VariaveisAmbiente { get; init; }
    public TimeSpan? TempoLimite { get; init; }
    public bool ManterEntradaAberta { get; init; }
    public Encoding? CodificacaoSaida { get; init; }
    public Encoding? CodificacaoEntrada { get; init; }
    public Action<string>? AoReceberStdout { get; init; }
    public Action<string>? AoReceberStderr { get; init; }
}

public sealed record ResultadoProcesso(
    EstadoExecucaoProcesso Estado,
    int? CodigoSaida,
    IReadOnlyList<string> LinhasStdout,
    IReadOnlyList<string> LinhasStderr,
    string? MensagemErro = null)
{
    public bool Sucesso => Estado == EstadoExecucaoProcesso.Concluido && CodigoSaida == 0;
}

public interface IProcessoEmExecucao : IAsyncDisposable
{
    bool Iniciado { get; }
    bool EntradaAberta { get; }
    Task EscreverEntradaAsync(string texto, CancellationToken cancellationToken = default);
    void FecharEntrada();
    void EncerrarArvore();
    Task<ResultadoProcesso> AguardarConclusaoAsync(CancellationToken cancellationToken = default);
}

public interface IExecutorProcesso
{
    Task<ResultadoProcesso> ExecutarAsync(RequisicaoProcesso requisicao, CancellationToken cancellationToken = default);
    IProcessoEmExecucao Iniciar(RequisicaoProcesso requisicao);
}
