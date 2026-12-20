using System.ComponentModel;
using System.Diagnostics;
using System.Text;

namespace CentralColab.Core.Processos;

public sealed class ExecutorProcesso : IExecutorProcesso
{
    private static readonly UTF8Encoding Utf8SemBom = new(encoderShouldEmitUTF8Identifier: false);

    public async Task<ResultadoProcesso> ExecutarAsync(
        RequisicaoProcesso requisicao,
        CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(requisicao);

        await using var execucao = Iniciar(requisicao);
        if (!requisicao.ManterEntradaAberta && execucao.EntradaAberta)
        {
            execucao.FecharEntrada();
        }

        return await execucao.AguardarConclusaoAsync(cancellationToken).ConfigureAwait(false);
    }

    public IProcessoEmExecucao Iniciar(RequisicaoProcesso requisicao)
    {
        ArgumentNullException.ThrowIfNull(requisicao);

        if (string.IsNullOrWhiteSpace(requisicao.Executavel))
        {
            return new ProcessoComFalhaImediata(new ResultadoProcesso(
                EstadoExecucaoProcesso.ExecutavelAusente,
                CodigoSaida: null,
                LinhasStdout: [],
                LinhasStderr: [],
                MensagemErro: "Nome do executável vazio ou inválido."));
        }

        var codificacaoSaida = requisicao.CodificacaoSaida ?? Utf8SemBom;
        var codificacaoEntrada = requisicao.CodificacaoEntrada ?? Utf8SemBom;

        var info = new ProcessStartInfo
        {
            FileName = requisicao.Executavel,
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardInput = true,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            StandardInputEncoding = codificacaoEntrada,
            StandardOutputEncoding = codificacaoSaida,
            StandardErrorEncoding = codificacaoSaida
        };

        if (!string.IsNullOrWhiteSpace(requisicao.DiretorioTrabalho))
        {
            info.WorkingDirectory = requisicao.DiretorioTrabalho;
        }

        foreach (var argumento in requisicao.Argumentos)
        {
            info.ArgumentList.Add(argumento);
        }

        if (requisicao.VariaveisAmbiente is not null)
        {
            foreach (var par in requisicao.VariaveisAmbiente)
            {
                if (par.Value is null)
                {
                    info.Environment.Remove(par.Key);
                }
                else
                {
                    info.Environment[par.Key] = par.Value;
                }
            }
        }

        var processo = new Process { StartInfo = info };
        try
        {
            if (!processo.Start())
            {
                processo.Dispose();
                return new ProcessoComFalhaImediata(new ResultadoProcesso(
                    EstadoExecucaoProcesso.FalhaAoIniciar,
                    CodigoSaida: null,
                    LinhasStdout: [],
                    LinhasStderr: [],
                    MensagemErro: $"Não foi possível iniciar o processo '{requisicao.Executavel}'."));
            }
        }
        catch (Win32Exception ex) when (ex.NativeErrorCode is 2 or 3)
        {
            processo.Dispose();
            return new ProcessoComFalhaImediata(new ResultadoProcesso(
                EstadoExecucaoProcesso.ExecutavelAusente,
                CodigoSaida: null,
                LinhasStdout: [],
                LinhasStderr: [],
                MensagemErro: $"Executável não encontrado: '{requisicao.Executavel}'."));
        }
        catch (Win32Exception ex)
        {
            processo.Dispose();
            return new ProcessoComFalhaImediata(new ResultadoProcesso(
                EstadoExecucaoProcesso.FalhaAoIniciar,
                CodigoSaida: null,
                LinhasStdout: [],
                LinhasStderr: [],
                MensagemErro: $"Falha ao iniciar '{requisicao.Executavel}': {ex.Message}"));
        }
        catch (Exception ex) when (ex is InvalidOperationException or FileNotFoundException)
        {
            processo.Dispose();
            return new ProcessoComFalhaImediata(new ResultadoProcesso(
                EstadoExecucaoProcesso.ExecutavelAusente,
                CodigoSaida: null,
                LinhasStdout: [],
                LinhasStderr: [],
                MensagemErro: $"Executável não encontrado: '{requisicao.Executavel}'."));
        }

        return new ProcessoEmExecucaoReal(processo, requisicao);
    }

    private sealed class ProcessoComFalhaImediata(ResultadoProcesso resultado) : IProcessoEmExecucao
    {
        public bool Iniciado => false;
        public bool EntradaAberta => false;

        public Task EscreverEntradaAsync(string texto, CancellationToken cancellationToken = default)
            => Task.CompletedTask;

        public void FecharEntrada() { }

        public void EncerrarArvore() { }

        public Task<ResultadoProcesso> AguardarConclusaoAsync(CancellationToken cancellationToken = default)
            => Task.FromResult(resultado);

        public ValueTask DisposeAsync() => ValueTask.CompletedTask;
    }

    private sealed class ProcessoEmExecucaoReal : IProcessoEmExecucao
    {
        private readonly Process _processo;
        private readonly RequisicaoProcesso _requisicao;
        private readonly List<string> _stdout = [];
        private readonly List<string> _stderr = [];
        private readonly Task _drenarStdout;
        private readonly Task _drenarStderr;
        private readonly SemaphoreSlim _travaEntrada = new(1, 1);
        private bool _entradaFechada;
        private bool _descartado;

        public ProcessoEmExecucaoReal(Process processo, RequisicaoProcesso requisicao)
        {
            _processo = processo;
            _requisicao = requisicao;

            _drenarStdout = DrenarFluxoAsync(processo.StandardOutput, _stdout, requisicao.AoReceberStdout);
            _drenarStderr = DrenarFluxoAsync(processo.StandardError, _stderr, requisicao.AoReceberStderr);

            if (!requisicao.ManterEntradaAberta)
            {
                FecharEntrada();
            }
        }

        public bool Iniciado => true;

        public bool EntradaAberta => !_entradaFechada && !_descartado;

        public async Task EscreverEntradaAsync(string texto, CancellationToken cancellationToken = default)
        {
            ArgumentNullException.ThrowIfNull(texto);
            await _travaEntrada.WaitAsync(cancellationToken).ConfigureAwait(false);
            try
            {
                if (_entradaFechada || _descartado || _processo.HasExited)
                {
                    return;
                }

                await _processo.StandardInput.WriteAsync(texto.AsMemory(), cancellationToken).ConfigureAwait(false);
                await _processo.StandardInput.FlushAsync(cancellationToken).ConfigureAwait(false);
            }
            catch (IOException)
            {
                // Processo encerrou enquanto escrevíamos na entrada.
            }
            catch (ObjectDisposedException)
            {
            }
            catch (InvalidOperationException)
            {
            }
            finally
            {
                _travaEntrada.Release();
            }
        }

        public void FecharEntrada()
        {
            _travaEntrada.Wait();
            try
            {
                if (_entradaFechada || _descartado)
                {
                    return;
                }

                _entradaFechada = true;
                try
                {
                    _processo.StandardInput.Close();
                }
                catch (IOException) { }
                catch (ObjectDisposedException) { }
                catch (InvalidOperationException) { }
            }
            finally
            {
                _travaEntrada.Release();
            }
        }

        public void EncerrarArvore()
        {
            try
            {
                if (!_descartado && !_processo.HasExited)
                {
                    _processo.Kill(entireProcessTree: true);
                }
            }
            catch (InvalidOperationException) { }
            catch (Win32Exception) { }
        }

        public async Task<ResultadoProcesso> AguardarConclusaoAsync(CancellationToken cancellationToken = default)
        {
            using var ctsTimeout = _requisicao.TempoLimite is { } limite && limite != Timeout.InfiniteTimeSpan
                ? new CancellationTokenSource(limite)
                : null;
            using var ctsCombinado = ctsTimeout is null
                ? CancellationTokenSource.CreateLinkedTokenSource(cancellationToken)
                : CancellationTokenSource.CreateLinkedTokenSource(cancellationToken, ctsTimeout.Token);

            var estado = EstadoExecucaoProcesso.Concluido;
            string? mensagemErro = null;

            try
            {
                await _processo.WaitForExitAsync(ctsCombinado.Token).ConfigureAwait(false);
            }
            catch (OperationCanceledException)
            {
                EncerrarArvore();
                if (ctsTimeout is not null && ctsTimeout.IsCancellationRequested && !cancellationToken.IsCancellationRequested)
                {
                    estado = EstadoExecucaoProcesso.TempoEsgotado;
                    mensagemErro = $"Tempo limite excedido ({_requisicao.TempoLimite}).";
                }
                else
                {
                    estado = EstadoExecucaoProcesso.Cancelado;
                    mensagemErro = "Execução cancelada pelo chamador.";
                }

                try
                {
                    using var ctsEsperaSaida = new CancellationTokenSource(TimeSpan.FromSeconds(5));
                    await _processo.WaitForExitAsync(ctsEsperaSaida.Token).ConfigureAwait(false);
                }
                catch
                {
                    // Seguimos para drenar e devolver o resultado mesmo se o SO atrasar a saída.
                }
            }

            try
            {
                using var ctsDrenagem = new CancellationTokenSource(TimeSpan.FromSeconds(5));
                await Task.WhenAll(_drenarStdout, _drenarStderr).WaitAsync(ctsDrenagem.Token).ConfigureAwait(false);
            }
            catch
            {
                // Se um filho órfão manteve o pipe aberto após o timeout/cancelamento, não travamos.
            }

            int? codigoSaida = null;
            if (estado == EstadoExecucaoProcesso.Concluido)
            {
                try
                {
                    codigoSaida = _processo.ExitCode;
                }
                catch (InvalidOperationException) { }
            }

            List<string> stdoutCopia;
            List<string> stderrCopia;
            lock (_stdout) { stdoutCopia = [.. _stdout]; }
            lock (_stderr) { stderrCopia = [.. _stderr]; }

            return new ResultadoProcesso(estado, codigoSaida, stdoutCopia, stderrCopia, mensagemErro);
        }

        public ValueTask DisposeAsync()
        {
            if (_descartado)
            {
                return ValueTask.CompletedTask;
            }

            _descartado = true;
            EncerrarArvore();
            _processo.Dispose();
            _travaEntrada.Dispose();
            return ValueTask.CompletedTask;
        }

        private static async Task DrenarFluxoAsync(
            StreamReader leitor,
            List<string> destino,
            Action<string>? aoReceberLinha)
        {
            try
            {
                while (await leitor.ReadLineAsync().ConfigureAwait(false) is { } linha)
                {
                    lock (destino)
                    {
                        destino.Add(linha);
                    }

                    aoReceberLinha?.Invoke(linha);
                }
            }
            catch (IOException) { }
            catch (ObjectDisposedException) { }
            catch (InvalidOperationException) { }
        }
    }
}
