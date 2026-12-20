namespace CentralColab.Core.Sessao;

public sealed class ResultadoAquisicaoTrava : IDisposable
{
    private Action? _liberar;
    private int _liberada;

    public ResultadoAquisicaoTrava(
        bool adquirida,
        bool recuperadaDeAbandono,
        string? mensagem = null,
        Action? liberar = null)
    {
        Adquirida = adquirida;
        RecuperadaDeAbandono = recuperadaDeAbandono;
        Mensagem = mensagem;
        _liberar = liberar;
    }

    public bool Adquirida { get; }
    public bool RecuperadaDeAbandono { get; }
    public string? Mensagem { get; }

    public void Dispose()
    {
        if (Interlocked.Exchange(ref _liberada, 1) == 0)
        {
            Interlocked.Exchange(ref _liberar, null)?.Invoke();
        }
    }
}

/// <summary>
/// Trava entre processos do mesmo usuário usando Mutex nomeado em "Local\".
/// A aquisição e a liberação acontecem sempre na mesma thread dedicada para
/// funcionar corretamente com código async/await sem risco de ApplicationException.
/// Trata AbandonedMutexException marcando a trava como recuperada de abandono.
/// </summary>
public sealed class TravaInicioSessao
{
    public const string NomePadrao = @"Local\CentralColab.InicioSessao";

    private readonly string _nomeMutex;

    public TravaInicioSessao(string? nomeMutex = null)
    {
        _nomeMutex = string.IsNullOrWhiteSpace(nomeMutex) ? NomePadrao : nomeMutex;
    }

    public string NomeMutex => _nomeMutex;

    public ResultadoAquisicaoTrava TentarAdquirir(TimeSpan? espera = null)
    {
        var timeout = espera ?? TimeSpan.Zero;
        var pronto = new ManualResetEventSlim(false);
        var sinalLiberar = new ManualResetEventSlim(false);

        bool adquirida = false;
        bool abandonada = false;
        string? mensagemErro = null;

        var thread = new Thread(() =>
        {
            Mutex? mutex = null;
            var detemMutex = false;
            try
            {
                mutex = new Mutex(initiallyOwned: false, name: _nomeMutex);
                try
                {
                    detemMutex = mutex.WaitOne(timeout);
                }
                catch (AbandonedMutexException)
                {
                    detemMutex = true;
                    abandonada = true;
                }

                adquirida = detemMutex;
                pronto.Set();

                if (detemMutex)
                {
                    sinalLiberar.Wait();
                }
            }
            catch (Exception ex) when (ex is UnauthorizedAccessException or IOException or ArgumentException)
            {
                adquirida = false;
                mensagemErro = ex.Message;
                pronto.Set();
            }
            finally
            {
                if (detemMutex && mutex is not null)
                {
                    try
                    {
                        mutex.ReleaseMutex();
                    }
                    catch (ApplicationException)
                    {
                    }
                }

                mutex?.Dispose();
                sinalLiberar.Dispose();
            }
        })
        {
            IsBackground = true,
            Name = $"TravaInicioSessao:{_nomeMutex}"
        };

        thread.Start();
        pronto.Wait();
        pronto.Dispose();

        if (!adquirida)
        {
            sinalLiberar.Set();
            return new ResultadoAquisicaoTrava(
                adquirida: false,
                recuperadaDeAbandono: false,
                mensagem: mensagemErro ?? "Outra instância está iniciando uma sessão neste momento.");
        }

        return new ResultadoAquisicaoTrava(
            adquirida: true,
            recuperadaDeAbandono: abandonada,
            mensagem: abandonada ? "Trava anterior foi abandonada e recuperada com segurança." : null,
            liberar: () =>
            {
                sinalLiberar.Set();
                thread.Join(TimeSpan.FromSeconds(5));
            });
    }
}

public enum ResultadoCoordenacaoInicio
{
    Iniciada,
    BloqueadaPorOutraInstancia,
    BloqueadaPorSessaoExistente,
    BloqueadaPorConsultaDesconhecida,
    FalhaAoIniciar
}

public sealed record RelatorioInicioSessao(
    ResultadoCoordenacaoInicio Resultado,
    bool RecuperouTravaAbandonada,
    ResultadoConsultaSessoes? ConsultaPrevia,
    string Mensagem);

public sealed class CoordenadorInicioSessao
{
    private readonly TravaInicioSessao _trava;

    public CoordenadorInicioSessao(TravaInicioSessao? trava = null)
    {
        _trava = trava ?? new TravaInicioSessao();
    }

    public async Task<RelatorioInicioSessao> TentarIniciarAsync(
        Func<CancellationToken, Task<ResultadoConsultaSessoes>> consultarSessoesAsync,
        Func<CancellationToken, Task<(bool Sucesso, string Mensagem)>> iniciarUmaVezAsync,
        CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(consultarSessoesAsync);
        ArgumentNullException.ThrowIfNull(iniciarUmaVezAsync);

        using var trava = _trava.TentarAdquirir(TimeSpan.Zero);
        if (!trava.Adquirida)
        {
            return new RelatorioInicioSessao(
                ResultadoCoordenacaoInicio.BloqueadaPorOutraInstancia,
                false,
                null,
                trava.Mensagem ?? "Outra instância já detém a trava de início de sessão.");
        }

        ResultadoConsultaSessoes consulta;
        try
        {
            consulta = await consultarSessoesAsync(cancellationToken).ConfigureAwait(false);
        }
        catch (Exception ex) when (ex is not OperationCanceledException)
        {
            return new RelatorioInicioSessao(
                ResultadoCoordenacaoInicio.BloqueadaPorConsultaDesconhecida,
                trava.RecuperadaDeAbandono,
                null,
                $"Não foi possível consultar sessões antes de iniciar ({ex.Message}). Início bloqueado.");
        }

        if (consulta.Estado == EstadoConsultaSessoes.Desconhecido)
        {
            return new RelatorioInicioSessao(
                ResultadoCoordenacaoInicio.BloqueadaPorConsultaDesconhecida,
                trava.RecuperadaDeAbandono,
                consulta,
                "Estado das sessões desconhecido antes de iniciar. Início bloqueado para evitar segunda reserva.");
        }

        if (consulta.Sessoes.Count > 0)
        {
            return new RelatorioInicioSessao(
                ResultadoCoordenacaoInicio.BloqueadaPorSessaoExistente,
                trava.RecuperadaDeAbandono,
                consulta,
                $"Já existe(m) {consulta.Sessoes.Count} sessão(ões) ativa(s). Início bloqueado para evitar segunda reserva.");
        }

        var (sucesso, mensagem) = await iniciarUmaVezAsync(cancellationToken).ConfigureAwait(false);
        return new RelatorioInicioSessao(
            sucesso ? ResultadoCoordenacaoInicio.Iniciada : ResultadoCoordenacaoInicio.FalhaAoIniciar,
            trava.RecuperadaDeAbandono,
            consulta,
            mensagem);
    }
}
