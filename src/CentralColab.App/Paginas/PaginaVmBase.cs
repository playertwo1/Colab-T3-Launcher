using System.Globalization;
using CentralColab.App.Comum;
using CentralColab.App.Servicos;
using CentralColab.Core.Sessao;
using CentralColab.Core.Vm;

namespace CentralColab.App.Paginas;

public abstract class PaginaVmBase : Pagina, IDisposable
{
    public const string TextoDesconhecido = "Desconhecido";
    public const string TextoSemRaiz = "Pasta do Google Drive não configurada. Configure a raiz em Google Drive para acompanhar o estado da VM.";
    public const string TextoAvisoNotebook = "Abrir o notebook não inicia a VM: você executa as células no navegador.";
    public static readonly TimeSpan IntervaloPollingPadrao = TimeSpan.FromSeconds(30);

    private static readonly CultureInfo CulturaPtBr = CultureInfo.GetCultureInfo("pt-BR");

    private readonly AjustesCompartilhados _ajustes;
    private readonly IServicoSistema _sistema;
    private readonly TimeProvider _relogio;
    private readonly bool _permitirLeituraDisco;
    private readonly bool _habilitarPolling;
    private readonly Func<TimeSpan, CancellationToken, Task> _aguardar;

    private CancellationTokenSource? _ctsPolling;
    private CancellationTokenSource? _ctsLeitura;
    private bool _visivel;
    private bool _descartado;
    private LeituraEstadoVm? _ultimaLeitura;

    protected PaginaVmBase(
        string nome,
        string icone,
        string titulo,
        string subtitulo,
        string slug,
        AjustesCompartilhados ajustes,
        IServicoSistema sistema,
        TimeProvider? relogio = null,
        bool permitirLeituraDisco = true,
        bool habilitarPolling = true,
        Func<TimeSpan, CancellationToken, Task>? aguardar = null)
        : base(
            nome: nome,
            icone: icone,
            titulo: titulo,
            subtitulo: subtitulo,
            nota: TextoAvisoNotebook,
            slug: slug)
    {
        ArgumentNullException.ThrowIfNull(ajustes);
        ArgumentNullException.ThrowIfNull(sistema);

        _ajustes = ajustes;
        _sistema = sistema;
        _relogio = relogio ?? TimeProvider.System;
        _permitirLeituraDisco = permitirLeituraDisco;
        _habilitarPolling = habilitarPolling;
        _aguardar = aguardar ?? ((atraso, ct) => Task.Delay(atraso, ct));

        ComandoAtualizar = new ComandoAssincrono(
            AtualizarAsync,
            podeExecutar: () => _permitirLeituraDisco && !Ocupada,
            aoFalhar: ex =>
            {
                Aviso = new AvisoPagina($"Não consegui atualizar o estado: {ex.Message}", EstadoItem.Erro);
            });

        ComandoAbrirNotebook = new Comando(
            AbrirNotebook,
            podeExecutar: () => ValidadorUrlNotebook.Validar(ObterUrlNotebook()).Valido);

        _ajustes.Alterados += AoAlterarAjustes;
    }

    public ComandoAssincrono ComandoAtualizar { get; }
    public Comando ComandoAbrirNotebook { get; }

    public bool Visivel => _visivel;
    public bool PollingAtivo => _ctsPolling is not null && !_ctsPolling.IsCancellationRequested;
    protected LeituraEstadoVm? UltimaLeitura => _ultimaLeitura;
    protected AjustesCompartilhados Ajustes => _ajustes;
    protected IServicoSistema Sistema => _sistema;
    protected TimeProvider Relogio => _relogio;
    protected bool PermitirLeituraDisco => _permitirLeituraDisco;
    protected bool Descartado => _descartado;

    protected abstract string? ObterUrlNotebook();
    protected abstract Task LerECarregamentoAsync(string raizDrive, CancellationToken ct);
    protected abstract void AplicarSemRaiz();
    protected abstract void AtualizarComandosDerivados();

    public void DefinirVisivel(bool visivel)
    {
        if (_descartado || _visivel == visivel)
        {
            return;
        }

        _visivel = visivel;
        if (_visivel)
        {
            if (_permitirLeituraDisco)
            {
                _ = AtualizarAsync();
                if (_habilitarPolling)
                {
                    IniciarPolling();
                }
            }
        }
        else
        {
            PararPolling();
        }
    }

    public async Task AtualizarAsync()
    {
        if (_descartado || !_permitirLeituraDisco || Ocupada)
        {
            return;
        }

        var raiz = _ajustes.Atual.RaizDrive;
        if (string.IsNullOrWhiteSpace(raiz))
        {
            _ultimaLeitura = null;
            Aviso = new AvisoPagina(TextoSemRaiz, EstadoItem.Atencao);
            AplicarSemRaiz();
            AtualizarComandosDerivados();
            return;
        }

        CancelarLeituraAtual();
        _ctsLeitura = new CancellationTokenSource();
        var ct = _ctsLeitura.Token;

        Ocupada = true;
        ComandoAtualizar.AtualizarDisponibilidade();

        try
        {
            await LerECarregamentoAsync(raiz, ct).ConfigureAwait(true);
        }
        catch (OperationCanceledException)
        {
            // Página fechada ou nova atualização iniciada.
        }
        finally
        {
            if (!_descartado)
            {
                Ocupada = false;
                ComandoAtualizar.AtualizarDisponibilidade();
                AtualizarComandosDerivados();
            }
        }
    }

    protected void RegistrarLeituraEstado(LeituraEstadoVm leitura)
    {
        _ultimaLeitura = leitura;
    }

    protected void AbrirNotebook()
    {
        var entrada = ObterUrlNotebook();
        var validacao = ValidadorUrlNotebook.Validar(entrada);
        if (!validacao.Valido || validacao.UrlAbertura is null)
        {
            Aviso = new AvisoPagina(
                validacao.MensagemErro ?? "O endereço do notebook é inválido.",
                EstadoItem.Atencao);
            return;
        }

        if (!_sistema.AbrirUrl(validacao.UrlAbertura, out var erro))
        {
            Aviso = new AvisoPagina(erro ?? "Não consegui abrir o notebook no navegador.", EstadoItem.Erro);
        }
    }

    protected static (string Texto, EstadoItem Estado) FormatarSituacao(SituacaoEstadoVm situacao, TimeSpan? idade)
    {
        var sufixoIdade = idade is { } d ? $" ({FormatarIdade(d)})" : string.Empty;
        return situacao switch
        {
            SituacaoEstadoVm.Recente => ($"Sinal recente{sufixoIdade}", EstadoItem.Ok),
            SituacaoEstadoVm.SemSinalRecente => ($"Sem sinal recente{sufixoIdade} — a VM pode ter caído ou o Drive pode estar atrasado", EstadoItem.Atencao),
            SituacaoEstadoVm.Encerrada => ($"Encerrada{sufixoIdade}", EstadoItem.Desconhecido),
            SituacaoEstadoVm.Ilegivel => ("Estado ilegível no Drive", EstadoItem.Erro),
            _ => ("Nenhuma sessão registrada", EstadoItem.Desconhecido)
        };
    }

    public static string FormatarIdade(TimeSpan idade)
    {
        if (idade.TotalSeconds < 60)
        {
            return $"há {Math.Max(0, (int)idade.TotalSeconds)} s";
        }

        if (idade.TotalMinutes < 60)
        {
            return $"há {(int)idade.TotalMinutes} min";
        }

        if (idade.TotalHours < 24)
        {
            return $"há {(int)idade.TotalHours} h";
        }

        return $"há {(int)idade.TotalDays} d";
    }

    public static string FormatarBytes(long bytes)
    {
        var absoluto = Math.Abs(bytes);
        var sinal = bytes < 0 ? "-" : string.Empty;
        if (absoluto >= 1024L * 1024L * 1024L)
        {
            return $"{sinal}{(absoluto / (1024d * 1024d * 1024d)).ToString("N2", CulturaPtBr)} GB";
        }

        if (absoluto >= 1024L * 1024L)
        {
            return $"{sinal}{(absoluto / (1024d * 1024d)).ToString("N2", CulturaPtBr)} MB";
        }

        if (absoluto >= 1024L)
        {
            return $"{sinal}{(absoluto / 1024d).ToString("N1", CulturaPtBr)} KB";
        }

        return $"{sinal}{absoluto.ToString("N0", CulturaPtBr)} bytes";
    }

    private void AoAlterarAjustes(object? sender, EventArgs e)
    {
        ComandoAbrirNotebook.AtualizarDisponibilidade();
        AtualizarComandosDerivados();
        if (_visivel && _permitirLeituraDisco)
        {
            _ = AtualizarAsync();
        }
    }

    private void IniciarPolling()
    {
        if (_ctsPolling is not null && !_ctsPolling.IsCancellationRequested)
        {
            return;
        }

        _ctsPolling = new CancellationTokenSource();
        var ct = _ctsPolling.Token;
        _ = LoopPollingAsync(ct);
    }

    private async Task LoopPollingAsync(CancellationToken ct)
    {
        while (!ct.IsCancellationRequested && _visivel && !_descartado)
        {
            try
            {
                await _aguardar(IntervaloPollingPadrao, ct).ConfigureAwait(true);
            }
            catch (OperationCanceledException)
            {
                break;
            }

            if (ct.IsCancellationRequested || !_visivel || _descartado)
            {
                break;
            }

            try
            {
                await AtualizarAsync().ConfigureAwait(true);
            }
            catch (Exception ex)
            {
                RegistroFalhas.Registrar("PollingPaginaVm", ex);
            }
        }
    }

    private void PararPolling()
    {
        if (_ctsPolling is null)
        {
            return;
        }

        _ctsPolling.Cancel();
        _ctsPolling.Dispose();
        _ctsPolling = null;
    }

    private void CancelarLeituraAtual()
    {
        if (_ctsLeitura is null)
        {
            return;
        }

        _ctsLeitura.Cancel();
        _ctsLeitura.Dispose();
        _ctsLeitura = null;
    }

    public virtual void Dispose()
    {
        if (_descartado)
        {
            return;
        }

        _descartado = true;
        _visivel = false;
        _ajustes.Alterados -= AoAlterarAjustes;
        PararPolling();
        CancelarLeituraAtual();
        GC.SuppressFinalize(this);
    }
}
