using CentralColab.Core.Consumo;
using Xunit;

namespace CentralColab.Core.Tests;

public sealed class ConsumoTests
{
    private static readonly DateTimeOffset BaseUtc = new(2026, 12, 20, 12, 0, 0, TimeSpan.Zero);

    [Fact]
    public void Calculadora_20MinA4Virgula2UcHora_IgualA1Virgula4Uc()
    {
        var l1 = new LeituraConsumo(EstadoConsumo.Disponivel, 100.00m, 4.20m, 1, BaseUtc, null, []);
        var l2 = new LeituraConsumo(EstadoConsumo.Disponivel, 98.60m, 4.20m, 1, BaseUtc.AddMinutes(20), null, []);

        var resumo = CalculadoraConsumo.Calcular([l1, l2], TimeSpan.FromMinutes(30));

        Assert.Equal(1.4m, resumo.EstimativaSessao);
        Assert.Equal(-1.4m, resumo.DeltaSaldo);
        Assert.Equal(0m, resumo.TotalRecargas);
        Assert.Equal(0, resumo.Lacunas);
        Assert.False(resumo.TotalCompartilhado);
    }

    [Fact]
    public void Analisar_ZeroReal_EhDisponivelComSaldoZero()
    {
        string[] linhas =
        [
            "Current balance: 0.00 compute units",
            "Usage rate: 0.00/hr",
            "Active assignments: 0"
        ];

        var leitura = AnalisadorConsumoColab.Analisar(linhas, 0, BaseUtc);

        Assert.Equal(EstadoConsumo.Disponivel, leitura.Estado);
        Assert.Equal(0.00m, leitura.Saldo);
        Assert.Equal(0.00m, leitura.TaxaHoraria);
        Assert.Null(leitura.AutonomiaHoras);
    }

    [Fact]
    public void Analisar_AvisoKeyringSeguidoDeTresLinhasValidas_EhDisponivel()
    {
        string[] linhas =
        [
            "[colab] Warning: Keyring is locked, falling back to cache",
            "Current balance: 123.45 compute units",
            "Usage rate: 4.20/hr",
            "Active assignments: 1"
        ];

        var leitura = AnalisadorConsumoColab.Analisar(linhas, 0, BaseUtc);

        Assert.Equal(EstadoConsumo.Disponivel, leitura.Estado);
        Assert.Equal(123.45m, leitura.Saldo);
        Assert.Single(leitura.Avisos);
    }

    [Fact]
    public void Analisar_FailedToFetchComCodigoZero_NuncaEhSaldoZero()
    {
        string[] linhas = ["[colab] Warning: failed to fetch compute-unit info"];

        var leitura = AnalisadorConsumoColab.Analisar(linhas, 0, BaseUtc);

        Assert.Equal(EstadoConsumo.Indisponivel, leitura.Estado);
        Assert.Null(leitura.Saldo);
    }

    [Theory]
    [InlineData("To authorize colab-cli visit https://accounts.google.com/o/oauth2/auth?code=secret user@example.com")]
    [InlineData("Enter authorization code:")]
    [InlineData("HTTP 401 Unauthorized")]
    [InlineData("HTTP 403 Forbidden")]
    public void Analisar_AutenticacaoVencida_RetornaAutenticacaoNecessariaESanitiza(string linha)
    {
        var leitura = AnalisadorConsumoColab.Analisar([linha], 1, BaseUtc);

        Assert.Equal(EstadoConsumo.AutenticacaoNecessaria, leitura.Estado);
        Assert.Null(leitura.Saldo);
        Assert.DoesNotContain("accounts.google.com", leitura.Mensagem ?? string.Empty, StringComparison.OrdinalIgnoreCase);
        Assert.DoesNotContain("user@example.com", leitura.Mensagem ?? string.Empty, StringComparison.OrdinalIgnoreCase);
    }

    [Fact]
    public void Sanitizador_RemoveUrlOAuthEEmail()
    {
        const string bruto = "Abra https://accounts.google.com/o/oauth2/v2/auth?client_id=123 para usuario@dominio.com.br";
        var limpo = SanitizadorSaidaColab.Sanitizar(bruto);

        Assert.DoesNotContain("https://", limpo, StringComparison.OrdinalIgnoreCase);
        Assert.DoesNotContain("usuario@dominio.com.br", limpo, StringComparison.OrdinalIgnoreCase);
    }

    [Fact]
    public void Calculadora_Recarga_DuasSessoes_ELacuna()
    {
        var l1 = new LeituraConsumo(EstadoConsumo.Disponivel, 10.0m, 3.0m, 1, BaseUtc, null, []);
        var l2 = new LeituraConsumo(EstadoConsumo.Disponivel, 109.5m, 3.0m, 2, BaseUtc.AddMinutes(10), null, []);
        var l3 = new LeituraConsumo(EstadoConsumo.Disponivel, 105.0m, 3.0m, 2, BaseUtc.AddHours(2), null, []);

        var resumo = CalculadoraConsumo.Calcular([l1, l2, l3], TimeSpan.FromMinutes(30));

        Assert.Equal(0.5m, resumo.EstimativaSessao);
        Assert.Equal(99.5m, resumo.TotalRecargas);
        Assert.Equal(95.0m, resumo.DeltaSaldo);
        Assert.Equal(1, resumo.Lacunas);
        Assert.True(resumo.TotalCompartilhado);
    }

    [Fact]
    public void MonitorConsumo_AlertaUmaVezPorCruzamento_LeituraAntigaERecuoExponencial()
    {
        var monitor = new MonitorConsumo(new ConfiguracaoMonitoramentoConsumo
        {
            SaldoMinimoAlerta = 20m,
            HorasRestantesAlerta = 5m,
            RecuoInicial = TimeSpan.FromSeconds(10),
            RecuoMaximo = TimeSpan.FromSeconds(30),
            ColetasPerdidasParaLeituraAntiga = 2
        });

        var a1 = monitor.RegistrarLeitura(new LeituraConsumo(EstadoConsumo.Disponivel, 15m, 5m, 1, BaseUtc, null, []), out var r1);
        Assert.Null(r1);
        Assert.Equal(2, a1.Count);

        var a2 = monitor.RegistrarLeitura(new LeituraConsumo(EstadoConsumo.Disponivel, 14m, 5m, 1, BaseUtc.AddMinutes(1), null, []), out _);
        Assert.Empty(a2);

        var invalida = new LeituraConsumo(EstadoConsumo.Indisponivel, null, null, null, BaseUtc.AddMinutes(2), "erro", []);
        monitor.RegistrarLeitura(invalida, out var recuo1);
        Assert.False(monitor.LeituraAntiga);
        Assert.Equal(TimeSpan.FromSeconds(10), recuo1);

        monitor.RegistrarLeitura(invalida, out var recuo2);
        Assert.True(monitor.LeituraAntiga);
        Assert.Equal(TimeSpan.FromSeconds(20), recuo2);

        monitor.RegistrarLeitura(invalida, out var recuo3);
        Assert.Equal(TimeSpan.FromSeconds(30), recuo3);

        monitor.RegistrarLeitura(invalida, out var recuo4);
        Assert.Equal(TimeSpan.FromSeconds(30), recuo4);
    }

    [Fact]
    public void HistoricoJsonl_AppendUtcEIgnoraLinhaCorrompidaComContagem()
    {
        var caminho = Path.Combine(Path.GetTempPath(), $"central-colab-{Guid.NewGuid():N}.jsonl");
        try
        {
            var historico = new HistoricoConsumoJsonl(caminho);
            historico.Registrar(new LeituraConsumo(EstadoConsumo.Disponivel, 50.5m, 2.5m, 1, BaseUtc.ToOffset(TimeSpan.FromHours(-3)), null, []));
            File.AppendAllText(caminho, "{linha corrompida\n");
            historico.Registrar(new LeituraConsumo(EstadoConsumo.Indisponivel, null, null, null, BaseUtc.AddMinutes(5), "falha https://oauth.example a@b.com", []));

            var lido = historico.LerTodos();

            Assert.Equal(2, lido.Registros.Count);
            Assert.Equal(1, lido.LinhasCorrompidas);
            Assert.Equal(TimeSpan.Zero, lido.Registros[0].InstanteUtc.Offset);
            Assert.DoesNotContain("oauth.example", lido.Registros[1].Mensagem ?? string.Empty);
            Assert.DoesNotContain("a@b.com", lido.Registros[1].Mensagem ?? string.Empty);
        }
        finally
        {
            if (File.Exists(caminho))
            {
                File.Delete(caminho);
            }
        }
    }
}
