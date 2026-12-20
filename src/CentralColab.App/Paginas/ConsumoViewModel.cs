using System.Globalization;
using CentralColab.App.Comum;
using CentralColab.App.Servicos;
using CentralColab.Core.Consumo;

namespace CentralColab.App.Paginas;

public sealed class ConsumoViewModel : Pagina, IDisposable
{
    public const string TextoDesconhecido = "Desconhecido";
    private static readonly CultureInfo CulturaPtBr = CultureInfo.GetCultureInfo("pt-BR");
    private static readonly TimeSpan JanelaRecenciaMinima = TimeSpan.FromMinutes(5);

    private readonly IColabAdaptadorWrapper _consulta;
    private readonly MonitorConsumo _monitor;
    private readonly EstadoSessaoCompartilhado _sessao;
    private readonly AjustesCompartilhados? _ajustes;
    private readonly TimeProvider _relogio;
    private readonly bool _habilitarPolling;
    private readonly Func<TimeSpan, CancellationToken, Task> _aguardar;

    private CancellationTokenSource? _ctsPolling;
    private bool _descartado;
    private int _leiturasValidas;

    private string _saldoTexto = TextoDesconhecido;
    private string _taxaTexto = TextoDesconhecido;
    private string _sessoesAtivasTexto = TextoDesconhecido;
    private string _autonomiaTexto = TextoDesconhecido;
    private string _gastoSessaoTexto = TextoDesconhecido;
    private string _ultimaLeituraTexto = "Nenhuma leitura registrada";
    private string _estadoLeituraTexto = "Ainda não consultado";
    private EstadoItem _estadoLeituraItem = EstadoItem.Desconhecido;

    public ConsumoViewModel(
        CentralColab.Core.Adaptador.IColabAdaptador? adaptador,
        MonitorConsumo monitor,
        EstadoSessaoCompartilhado sessao,
        bool habilitarPolling = true,
        Func<TimeSpan, CancellationToken, Task>? aguardar = null,
        AjustesCompartilhados? ajustes = null,
        TimeProvider? relogio = null)
        : base(
            nome: "Consumo",
            icone: "\uE823",
            titulo: "Consumo",
            subtitulo: "Unidades de computação, taxa de uso e estimativas da conta Colab",
            nota: "Os valores só são atualizados quando você solicita ou, havendo sessão ativa confirmada, em consultas periódicas com recuo automático em falhas. Estimativas não substituem a fatura oficial.",
            slug: "consumo")
    {
        ArgumentNullException.ThrowIfNull(monitor);
        ArgumentNullException.ThrowIfNull(sessao);

        _consulta = new IColabAdaptadorWrapper(adaptador);
        _monitor = monitor;
        _sessao = sessao;
        _ajustes = ajustes;
        _relogio = relogio ?? TimeProvider.System;
        _habilitarPolling = habilitarPolling;
        _aguardar = aguardar ?? ((atraso, ct) => Task.Delay(atraso, ct));

        ComandoAtualizar = new ComandoAssincrono(
            AtualizarAsync,
            podeExecutar: () => _consulta.Disponivel && !Ocupada,
            aoFalhar: ex =>
            {
                EstadoLeituraItem = EstadoItem.Erro;
                EstadoLeituraTexto = "Indisponível";
                Aviso = new AvisoPagina($"Não foi possível consultar o consumo: {ex.Message}", EstadoItem.Erro);
                AtualizarResumoCompartilhado();
            });

        RotuloAcaoPrincipal = "Atualizar consumo";
        AcaoPrincipal = ComandoAtualizar;

        _sessao.SessaoAlterada += AoAlterarSessao;
        if (_ajustes is not null)
        {
            _ajustes.Alterados += AoAlterarAjustes;
        }

        if (!_consulta.Disponivel)
        {
            Aviso = new AvisoPagina("Consulta de consumo indisponível neste modo.", EstadoItem.Atencao);
            EstadoLeituraTexto = "Ainda não consultado";
            EstadoLeituraItem = EstadoItem.Desconhecido;
        }

        SincronizarItens();
        AtualizarResumoCompartilhado();
    }

    public ComandoAssincrono ComandoAtualizar { get; }

    public string SaldoTexto
    {
        get => _saldoTexto;
        private set => Definir(ref _saldoTexto, value);
    }

    public string TaxaTexto
    {
        get => _taxaTexto;
        private set => Definir(ref _taxaTexto, value);
    }

    public string SessoesAtivasTexto
    {
        get => _sessoesAtivasTexto;
        private set => Definir(ref _sessoesAtivasTexto, value);
    }

    public string AutonomiaTexto
    {
        get => _autonomiaTexto;
        private set => Definir(ref _autonomiaTexto, value);
    }

    public string GastoSessaoTexto
    {
        get => _gastoSessaoTexto;
        private set => Definir(ref _gastoSessaoTexto, value);
    }

    public string UltimaLeituraTexto
    {
        get => _ultimaLeituraTexto;
        private set => Definir(ref _ultimaLeituraTexto, value);
    }

    public string EstadoLeituraTexto
    {
        get => _estadoLeituraTexto;
        private set => Definir(ref _estadoLeituraTexto, value);
    }

    public EstadoItem EstadoLeituraItem
    {
        get => _estadoLeituraItem;
        private set => Definir(ref _estadoLeituraItem, value);
    }

    public bool PollingAtivo => _ctsPolling is not null && !_ctsPolling.IsCancellationRequested;

    public async Task<TimeSpan?> AtualizarAsync()
    {
        if (!_consulta.Disponivel || Ocupada)
        {
            return null;
        }

        Ocupada = true;
        ComandoAtualizar.AtualizarDisponibilidade();

        try
        {
            var leitura = await _consulta.ConsultarConsumoAsync().ConfigureAwait(true);
            return AplicarLeitura(leitura);
        }
        finally
        {
            Ocupada = false;
            ComandoAtualizar.AtualizarDisponibilidade();
        }
    }

    internal TimeSpan? AplicarLeitura(LeituraConsumo leitura)
    {
        var alertas = _monitor.RegistrarLeitura(leitura, out var proximoRecuo);
        var resumo = _monitor.ObterResumo();

        UltimaLeituraTexto = leitura.LidaEmUtc.ToLocalTime().ToString("dd/MM/yyyy HH:mm:ss", CulturaPtBr);

        if (leitura.Valida)
        {
            _leiturasValidas++;
            SaldoTexto = $"{leitura.Saldo!.Value.ToString("N2", CulturaPtBr)} UC";
            TaxaTexto = $"{leitura.TaxaHoraria!.Value.ToString("N2", CulturaPtBr)} UC/h";
            SessoesAtivasTexto = leitura.AtribuicoesAtivas!.Value.ToString("N0", CulturaPtBr);
            AutonomiaTexto = leitura.AutonomiaHoras is { } autonomia
                ? $"{autonomia.ToString("N1", CulturaPtBr)} h (estimativa)"
                : TextoDesconhecido;
            // Uma leitura só não mede gasto; mostrar 0,00 seria inventar um valor.
            GastoSessaoTexto = _leiturasValidas < 2
                ? "Desconhecido até a próxima leitura"
                : $"{resumo.EstimativaSessao.ToString("N2", CulturaPtBr)} UC (estimativa)";

            EstadoLeituraTexto = leitura.TotalCompartilhado
                ? "Disponível (mais de uma sessão ativa)"
                : "Disponível";
            EstadoLeituraItem = leitura.TotalCompartilhado ? EstadoItem.Atencao : EstadoItem.Ok;

            var mensagensAlerta = new List<string>(alertas.Select(a => a.Mensagem));
            mensagensAlerta.AddRange(AvaliarAlertasAjustes(leitura));

            if (mensagensAlerta.Count > 0)
            {
                Aviso = new AvisoPagina(string.Join(" ", mensagensAlerta), EstadoItem.Atencao);
            }
            else if (leitura.TotalCompartilhado && !string.IsNullOrWhiteSpace(leitura.Mensagem))
            {
                Aviso = new AvisoPagina(leitura.Mensagem, EstadoItem.Atencao);
            }
            else
            {
                Aviso = null;
            }
        }
        else
        {
            var ultima = _monitor.UltimaLeituraValida;
            if (ultima is not null && _monitor.LeituraAntiga)
            {
                // Mantém o último valor válido, mas sinaliza explicitamente que a leitura está antiga.
                SaldoTexto = $"{ultima.Saldo!.Value.ToString("N2", CulturaPtBr)} UC (antiga)";
                TaxaTexto = $"{ultima.TaxaHoraria!.Value.ToString("N2", CulturaPtBr)} UC/h (antiga)";
                SessoesAtivasTexto = ultima.AtribuicoesAtivas!.Value.ToString("N0", CulturaPtBr);
                AutonomiaTexto = ultima.AutonomiaHoras is { } autonomia
                    ? $"{autonomia.ToString("N1", CulturaPtBr)} h (estimativa antiga)"
                    : TextoDesconhecido;
                EstadoLeituraTexto = "Leitura antiga";
                EstadoLeituraItem = EstadoItem.Atencao;
            }
            else if (ultima is null)
            {
                SaldoTexto = TextoDesconhecido;
                TaxaTexto = TextoDesconhecido;
                SessoesAtivasTexto = TextoDesconhecido;
                AutonomiaTexto = TextoDesconhecido;
                GastoSessaoTexto = TextoDesconhecido;
                DefinirEstadoNaoValido(leitura);
            }
            else
            {
                DefinirEstadoNaoValido(leitura);
            }

            var mensagemAviso = leitura.Estado switch
            {
                EstadoConsumo.AutenticacaoNecessaria => "Login necessário no Colab para consultar o consumo. Autentique a CLI no Ubuntu.",
                EstadoConsumo.Indisponivel => string.IsNullOrWhiteSpace(leitura.Mensagem)
                    ? "Consumo indisponível no momento."
                    : leitura.Mensagem,
                _ => string.IsNullOrWhiteSpace(leitura.Mensagem)
                    ? "Não foi possível interpretar o retorno do consumo."
                    : leitura.Mensagem
            };

            if (_monitor.LeituraAntiga)
            {
                mensagemAviso = $"Leitura antiga (novas tentativas falharam). {mensagemAviso}";
            }

            Aviso = new AvisoPagina(mensagemAviso, EstadoItem.Atencao);
        }

        SincronizarItens();
        AtualizarResumoCompartilhado();
        return proximoRecuo;
    }

    private void DefinirEstadoNaoValido(LeituraConsumo leitura)
    {
        switch (leitura.Estado)
        {
            case EstadoConsumo.AutenticacaoNecessaria:
                EstadoLeituraTexto = "Login necessário";
                EstadoLeituraItem = EstadoItem.Atencao;
                break;
            case EstadoConsumo.Indisponivel:
                EstadoLeituraTexto = "Indisponível";
                EstadoLeituraItem = EstadoItem.Erro;
                break;
            default:
                EstadoLeituraTexto = "Formato desconhecido";
                EstadoLeituraItem = EstadoItem.Desconhecido;
                break;
        }
    }

    private void SincronizarItens()
    {
        Itens.Clear();
        Itens.Add(new ItemEstado("Estado da leitura", EstadoLeituraTexto, EstadoLeituraItem));
        Itens.Add(new ItemEstado("Saldo disponível", SaldoTexto, EstadoLeituraItem == EstadoItem.Ok ? EstadoItem.Ok : EstadoItem.Desconhecido));
        Itens.Add(new ItemEstado("Taxa de consumo", TaxaTexto, EstadoLeituraItem == EstadoItem.Ok ? EstadoItem.Ok : EstadoItem.Desconhecido));
        Itens.Add(new ItemEstado("Sessões ativas", SessoesAtivasTexto, EstadoLeituraItem == EstadoItem.Ok ? EstadoItem.Ok : EstadoItem.Desconhecido));
        Itens.Add(new ItemEstado("Autonomia", AutonomiaTexto, EstadoLeituraItem == EstadoItem.Ok ? EstadoItem.Ok : EstadoItem.Desconhecido));
        Itens.Add(new ItemEstado("Gasto da sessão", GastoSessaoTexto, EstadoLeituraItem == EstadoItem.Ok ? EstadoItem.Ok : EstadoItem.Desconhecido));
        Itens.Add(new ItemEstado("Última leitura", UltimaLeituraTexto, _monitor.UltimaLeituraValida is not null ? EstadoItem.Ok : EstadoItem.Desconhecido));
    }

    private void AtualizarResumoCompartilhado()
    {
        _sessao.ResumoConsumo = _monitor.UltimaLeituraValida is not null
            ? $"Saldo: {SaldoTexto} • {EstadoLeituraTexto}"
            : EstadoLeituraTexto;
        _sessao.EstadoConsumo = EstadoLeituraItem.ToString();
    }

    private void AoAlterarSessao(object? sender, EventArgs e)
    {
        if (!_habilitarPolling || _descartado || !_consulta.Disponivel)
        {
            return;
        }

        if (_sessao.SessaoConfirmadaAtiva)
        {
            IniciarPollingSeNecessario();
        }
        else
        {
            PararPolling();
        }
    }

    private void IniciarPollingSeNecessario()
    {
        if (_ctsPolling is not null && !_ctsPolling.IsCancellationRequested)
        {
            return;
        }

        _ctsPolling = new CancellationTokenSource();
        var token = _ctsPolling.Token;
        // Sem Task.Run: as leituras alteram listas ligadas à tela e precisam voltar à thread da interface.
        _ = LoopPollingAsync(token);
    }

    private TimeSpan ObterIntervaloConsulta()
        => _ajustes?.Atual.IntervaloConsulta ?? TimeSpan.FromSeconds(CentralColab.Core.Ajustes.AjustesUsuario.IntervaloConsultaPadraoSegundos);

    private bool LeituraEhRecente(LeituraConsumo leitura)
    {
        if (!leitura.Valida)
        {
            return false;
        }

        var intervalo = ObterIntervaloConsulta();
        var janelaRecencia = TimeSpan.FromTicks(Math.Max(JanelaRecenciaMinima.Ticks, intervalo.Ticks * 3));
        var idade = _relogio.GetUtcNow() - leitura.LidaEmUtc;
        return idade <= janelaRecencia;
    }

    private List<string> AvaliarAlertasAjustes(LeituraConsumo leitura)
    {
        var mensagens = new List<string>();
        if (_ajustes is null || !_ajustes.Atual.AlertasConsumo.Ativos)
        {
            return mensagens;
        }

        // Alerta só dispara em leitura real, válida e recente. Nunca em ausência ou leitura antiga.
        if (!LeituraEhRecente(leitura) || _monitor.LeituraAntiga)
        {
            return mensagens;
        }

        var cfg = _ajustes.Atual.AlertasConsumo;
        if (cfg.SaldoMinimo is { } saldoMin && leitura.Saldo!.Value < saldoMin)
        {
            mensagens.Add(
                $"Saldo atual ({leitura.Saldo.Value.ToString("N2", CulturaPtBr)} UC) está abaixo do mínimo configurado ({saldoMin.ToString("N2", CulturaPtBr)} UC).");
        }

        if (cfg.TaxaHorariaMaxima is { } taxaMax && leitura.TaxaHoraria!.Value > taxaMax)
        {
            mensagens.Add(
                $"Taxa atual ({leitura.TaxaHoraria.Value.ToString("N2", CulturaPtBr)} UC/h) está acima do máximo configurado ({taxaMax.ToString("N2", CulturaPtBr)} UC/h).");
        }

        return mensagens;
    }

    private void AoAlterarAjustes(object? sender, EventArgs e)
    {
        if (_descartado)
        {
            return;
        }

        var ultima = _monitor.UltimaLeituraValida;
        if (ultima is null || _monitor.LeituraAntiga || !LeituraEhRecente(ultima))
        {
            return;
        }

        var alertas = AvaliarAlertasAjustes(ultima);
        if (alertas.Count > 0)
        {
            Aviso = new AvisoPagina(string.Join(" ", alertas), EstadoItem.Atencao);
        }
        else if (ultima.TotalCompartilhado && !string.IsNullOrWhiteSpace(ultima.Mensagem))
        {
            Aviso = new AvisoPagina(ultima.Mensagem, EstadoItem.Atencao);
        }
        else
        {
            Aviso = null;
        }
    }

    private async Task LoopPollingAsync(CancellationToken ct)
    {
        var espera = ObterIntervaloConsulta();
        while (!ct.IsCancellationRequested && _sessao.SessaoConfirmadaAtiva)
        {
            try
            {
                await _aguardar(espera, ct).ConfigureAwait(true);
            }
            catch (OperationCanceledException)
            {
                break;
            }

            if (ct.IsCancellationRequested || !_sessao.SessaoConfirmadaAtiva)
            {
                break;
            }

            try
            {
                espera = await AtualizarAsync().ConfigureAwait(true) ?? ObterIntervaloConsulta();
            }
            catch (Exception ex)
            {
                RegistroFalhas.Registrar("ConsultaPeriodicaConsumo", ex);
                espera = ObterIntervaloConsulta();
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

    public void Dispose()
    {
        if (_descartado)
        {
            return;
        }

        _descartado = true;
        _sessao.SessaoAlterada -= AoAlterarSessao;
        if (_ajustes is not null)
        {
            _ajustes.Alterados -= AoAlterarAjustes;
        }
        PararPolling();
    }

    private sealed class IColabAdaptadorWrapper(CentralColab.Core.Adaptador.IColabAdaptador? adaptador)
    {
        public bool Disponivel => adaptador is not null;

        public Task<LeituraConsumo> ConsultarConsumoAsync()
            => adaptador!.ConsultarConsumoAsync();
    }
}
