namespace CentralColab.Core.Consumo;

public sealed record ResumoConsumoSessao(
    decimal EstimativaSessao,
    decimal DeltaSaldo,
    decimal TotalRecargas,
    int Lacunas,
    bool TotalCompartilhado);

public static class CalculadoraConsumo
{
    public static ResumoConsumoSessao Calcular(
        IReadOnlyList<LeituraConsumo> leituras,
        TimeSpan limiteLacuna)
    {
        ArgumentNullException.ThrowIfNull(leituras);

        var validas = leituras
            .Where(l => l.Valida)
            .OrderBy(l => l.LidaEmUtc)
            .ToList();

        if (validas.Count == 0)
        {
            return new ResumoConsumoSessao(0m, 0m, 0m, 0, false);
        }

        decimal estimativa = 0m;
        decimal totalRecargas = 0m;
        int lacunas = 0;
        bool compartilhado = validas.Any(v => v.TotalCompartilhado);

        for (var i = 1; i < validas.Count; i++)
        {
            var anterior = validas[i - 1];
            var atual = validas[i];

            var intervalo = atual.LidaEmUtc - anterior.LidaEmUtc;
            if (intervalo > limiteLacuna)
            {
                lacunas++;
            }
            else if (intervalo > TimeSpan.Zero)
            {
                estimativa += (anterior.TaxaHoraria!.Value * intervalo.Ticks) / TimeSpan.TicksPerHour;
            }

            var diffSaldo = atual.Saldo!.Value - anterior.Saldo!.Value;
            if (diffSaldo > 0m)
            {
                totalRecargas += diffSaldo;
            }
        }

        var deltaSaldo = validas[^1].Saldo!.Value - validas[0].Saldo!.Value;

        return new ResumoConsumoSessao(
            EstimativaSessao: estimativa,
            DeltaSaldo: deltaSaldo,
            TotalRecargas: totalRecargas,
            Lacunas: lacunas,
            TotalCompartilhado: compartilhado);
    }
}

public enum TipoAlertaConsumo
{
    SaldoMinimo,
    HorasRestantes
}

public sealed record AlertaConsumo(
    TipoAlertaConsumo Tipo,
    decimal ValorAtual,
    decimal Limite,
    string Mensagem);

public sealed record ConfiguracaoMonitoramentoConsumo
{
    public TimeSpan LimiteLacuna { get; init; } = TimeSpan.FromMinutes(15);
    public decimal? SaldoMinimoAlerta { get; init; }
    public decimal? HorasRestantesAlerta { get; init; }
    public TimeSpan RecuoInicial { get; init; } = TimeSpan.FromSeconds(15);
    public TimeSpan RecuoMaximo { get; init; } = TimeSpan.FromMinutes(10);
    public int ColetasPerdidasParaLeituraAntiga { get; init; } = 2;
}

public sealed class PoliticaRecuoExponencial
{
    private readonly TimeSpan _inicial;
    private readonly TimeSpan _maximo;
    private int _falhasConsecutivas;

    public PoliticaRecuoExponencial(TimeSpan inicial, TimeSpan maximo)
    {
        _inicial = inicial > TimeSpan.Zero ? inicial : TimeSpan.FromSeconds(1);
        _maximo = maximo >= _inicial ? maximo : _inicial;
    }

    public int FalhasConsecutivas => _falhasConsecutivas;

    public TimeSpan RegistrarFalha()
    {
        var multiplicador = Math.Pow(2, Math.Min(_falhasConsecutivas, 20));
        _falhasConsecutivas++;
        var ticks = _inicial.Ticks * multiplicador;
        return ticks >= _maximo.Ticks ? _maximo : TimeSpan.FromTicks((long)ticks);
    }

    public void RegistrarSucesso()
    {
        _falhasConsecutivas = 0;
    }
}

public sealed class MonitorConsumo
{
    private readonly ConfiguracaoMonitoramentoConsumo _config;
    private readonly HistoricoConsumoJsonl? _historico;
    private readonly List<LeituraConsumo> _leituras = [];
    private readonly PoliticaRecuoExponencial _recuo;

    private bool _alertaSaldoAtivo;
    private bool _alertaHorasAtivo;
    private int _coletasPerdidasConsecutivas;
    private LeituraConsumo? _ultimaLeituraValida;

    public MonitorConsumo(
        ConfiguracaoMonitoramentoConsumo? config = null,
        HistoricoConsumoJsonl? historico = null)
    {
        _config = config ?? new ConfiguracaoMonitoramentoConsumo();
        _historico = historico;
        _recuo = new PoliticaRecuoExponencial(_config.RecuoInicial, _config.RecuoMaximo);
    }

    public LeituraConsumo? UltimaLeituraValida => _ultimaLeituraValida;
    public int ColetasPerdidasConsecutivas => _coletasPerdidasConsecutivas;
    public bool LeituraAntiga => _ultimaLeituraValida is not null
                                 && _coletasPerdidasConsecutivas >= _config.ColetasPerdidasParaLeituraAntiga;

    public IReadOnlyList<AlertaConsumo> RegistrarLeitura(
        LeituraConsumo leitura,
        out TimeSpan? proximoRecuo)
    {
        ArgumentNullException.ThrowIfNull(leitura);

        _leituras.Add(leitura);
        _historico?.Registrar(leitura);

        var alertas = new List<AlertaConsumo>();

        if (!leitura.Valida)
        {
            _coletasPerdidasConsecutivas++;
            proximoRecuo = _recuo.RegistrarFalha();
            return alertas;
        }

        _coletasPerdidasConsecutivas = 0;
        _recuo.RegistrarSucesso();
        proximoRecuo = null;
        _ultimaLeituraValida = leitura;

        if (_config.SaldoMinimoAlerta is { } saldoMin)
        {
            var abaixo = leitura.Saldo!.Value <= saldoMin;
            if (abaixo && !_alertaSaldoAtivo)
            {
                _alertaSaldoAtivo = true;
                alertas.Add(new AlertaConsumo(
                    TipoAlertaConsumo.SaldoMinimo,
                    leitura.Saldo.Value,
                    saldoMin,
                    $"Saldo ({leitura.Saldo.Value:F2} UC) atingiu o mínimo configurado ({saldoMin:F2} UC)."));
            }
            else if (!abaixo)
            {
                _alertaSaldoAtivo = false;
            }
        }

        if (_config.HorasRestantesAlerta is { } horasMin && leitura.AutonomiaHoras is { } autonomia)
        {
            var abaixo = autonomia <= horasMin;
            if (abaixo && !_alertaHorasAtivo)
            {
                _alertaHorasAtivo = true;
                alertas.Add(new AlertaConsumo(
                    TipoAlertaConsumo.HorasRestantes,
                    autonomia,
                    horasMin,
                    $"Autonomia estimada ({autonomia:F2} h) atingiu o mínimo configurado ({horasMin:F2} h)."));
            }
            else if (!abaixo)
            {
                _alertaHorasAtivo = false;
            }
        }

        return alertas;
    }

    public ResumoConsumoSessao ObterResumo()
        => CalculadoraConsumo.Calcular(_leituras, _config.LimiteLacuna);
}
