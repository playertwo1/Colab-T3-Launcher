using System.IO;
using System.Security.Cryptography;
using System.Text.Json;
using CentralColab.App.Paginas;
using CentralColab.App.Servicos;
using CentralColab.Core.Ajustes;
using CentralColab.Core.Consumo;
using CentralColab.Core.Drive;
using Xunit;

namespace CentralColab.App.Tests;

public sealed class DriveConfigAlertasTests : IDisposable
{
    private static readonly ResultadoLocalizacaoLauncher LauncherOk =
        new(true, @"C:\fake\launcher", null);

    private readonly string _pastaTemp;

    public DriveConfigAlertasTests()
    {
        _pastaTemp = Path.Combine(Path.GetTempPath(), $"central-colab-test-{Guid.NewGuid():N}");
        Directory.CreateDirectory(_pastaTemp);
    }

    public void Dispose()
    {
        try
        {
            if (Directory.Exists(_pastaTemp))
            {
                Directory.Delete(_pastaTemp, recursive: true);
            }
        }
        catch (IOException)
        {
        }
        catch (UnauthorizedAccessException)
        {
        }
    }

    [Fact]
    public async Task GoogleDrive_RaizNaoEncontrada_SinalizaSemConfirmarSincronizacao()
    {
        var ajustes = new AjustesCompartilhados();
        var sistema = new ServicoSistemaFalso();
        var ambiente = new AmbienteDriveFalso([], pastaPerfil: null, pastasExistentes: []);
        var localizador = new LocalizadorDrive(ambiente);

        var vm = new GoogleDriveViewModel(
            ajustes: ajustes,
            sistema: sistema,
            localizador: localizador,
            inspetorCliente: () => new EstadoClienteDrive(
                EstadoInstalacaoDrive.Instalado,
                EstadoExecucaoDrive.Parado,
                "Instalado, mas fechado."));

        await vm.ProcurarAsync();

        Assert.Equal("Não encontrada", vm.RaizEfetivaTexto);
        Assert.Equal(EstadoItem.Atencao, vm.ItemRaiz.Estado);
        Assert.Equal(EstadoItem.Atencao, vm.ItemCliente.Estado);
        Assert.Equal(EstadoItem.Desconhecido, vm.ItemUltimoSync.Estado);
        Assert.Equal(EstadoItem.Desconhecido, vm.ItemSonda.Estado);
        Assert.Equal(EstadoItem.Atencao, vm.Aviso?.Estado);
        Assert.DoesNotContain("está sincronizado", vm.Aviso?.Texto ?? string.Empty, StringComparison.OrdinalIgnoreCase);
    }

    [Fact]
    public async Task GoogleDrive_SondaSemResposta_PermaneceDesconhecido()
    {
        var raiz = Path.Combine(_pastaTemp, "Meu Drive");
        Directory.CreateDirectory(raiz);

        var ajustes = new AjustesCompartilhados();
        ajustes.TentarAtualizar(a => a with { RaizDrive = raiz }, out _);
        var sistema = new ServicoSistemaFalso();
        var relogio = new RelogioFalso(new DateTimeOffset(2026, 12, 20, 15, 0, 0, TimeSpan.Zero));

        var vm = new GoogleDriveViewModel(
            ajustes: ajustes,
            sistema: sistema,
            relogio: relogio,
            prazoSonda: TimeSpan.FromMinutes(1));

        await vm.EmitirSondaAsync();
        Assert.True(vm.TemSondaAtiva);
        Assert.Equal("Desconhecido", vm.EstadoSondaTexto);
        Assert.Equal(EstadoItem.Desconhecido, vm.ItemSonda.Estado);

        await vm.VerificarSondaAsync();
        Assert.Equal("Desconhecido", vm.EstadoSondaTexto);
        Assert.Equal(EstadoItem.Desconhecido, vm.ItemSonda.Estado);

        // Após o prazo expirar e ainda sem resposta, continua Desconhecido.
        relogio.Avancar(TimeSpan.FromMinutes(2));
        await vm.VerificarSondaAsync();
        Assert.Equal("Desconhecido", vm.EstadoSondaTexto);
        Assert.Equal(EstadoItem.Desconhecido, vm.ItemSonda.Estado);
    }

    [Fact]
    public async Task GoogleDrive_SondaComRespostaCorreta_Confirma()
    {
        var raiz = Path.Combine(_pastaTemp, "Meu Drive");
        Directory.CreateDirectory(raiz);

        var ajustes = new AjustesCompartilhados();
        ajustes.TentarAtualizar(a => a with { RaizDrive = raiz }, out _);
        var sistema = new ServicoSistemaFalso();
        var relogio = new RelogioFalso(new DateTimeOffset(2026, 12, 20, 15, 0, 0, TimeSpan.Zero));

        var vm = new GoogleDriveViewModel(
            ajustes: ajustes,
            sistema: sistema,
            relogio: relogio,
            prazoSonda: TimeSpan.FromMinutes(2));

        await vm.EmitirSondaAsync();

        var pastaDiag = Path.Combine(raiz, "opencode-glimmer-colab", "diagnostico");
        var arquivoPedido = Directory.GetFiles(pastaDiag, "pedido-*.json").Single();
        var bytesPedido = await File.ReadAllBytesAsync(arquivoPedido);
        using var doc = JsonDocument.Parse(bytesPedido);
        var id = doc.RootElement.GetProperty("id").GetString()!;
        var sha = Convert.ToHexStringLower(SHA256.HashData(bytesPedido));

        var resposta = new RespostaSondaDrive(id, Geracao: "gen-1", Sha256: sha, RespondidoEm: relogio.GetUtcNow());
        var caminhoResposta = Path.Combine(pastaDiag, $"resposta-{id}.json");
        await File.WriteAllTextAsync(caminhoResposta, JsonSerializer.Serialize(resposta));

        await vm.VerificarSondaAsync();

        Assert.Equal("Confirmada", vm.EstadoSondaTexto);
        Assert.Equal(EstadoItem.Ok, vm.ItemSonda.Estado);
        Assert.DoesNotContain("está sincronizado", vm.DetalheSondaTexto, StringComparison.OrdinalIgnoreCase);
    }

    [Fact]
    public void GoogleDrive_AbrirDestinoAusente_NaoCriaPasta()
    {
        var raiz = Path.Combine(_pastaTemp, "Meu Drive");
        Directory.CreateDirectory(raiz);

        var ajustes = new AjustesCompartilhados();
        ajustes.TentarAtualizar(a => a with { RaizDrive = raiz }, out _);
        var sistema = new ServicoSistemaFalso { Erro = "Pasta ausente." };

        var vm = new GoogleDriveViewModel(ajustes, sistema);

        vm.AbrirDestino(DestinoDrive.MidiaEntrada);

        var esperado = Path.Combine(raiz, "midia-av1", "entrada");
        Assert.False(Directory.Exists(esperado));
        Assert.Equal(EstadoItem.Atencao, vm.Aviso?.Estado);
    }

    [Fact]
    public async Task GoogleDrive_ModoCaptura_NaoProcuraNemGrava()
    {
        var ajustes = new AjustesCompartilhados();
        var sistema = new ServicoSistemaFalso { PastaEscolhida = _pastaTemp };
        var ambiente = new AmbienteDriveFalso([], null, []);
        var vm = new GoogleDriveViewModel(
            ajustes: ajustes,
            sistema: sistema,
            localizador: new LocalizadorDrive(ambiente),
            modoCaptura: true);

        Assert.False(vm.ComandoProcurar.CanExecute(null));
        Assert.False(vm.ComandoEscolherPasta.CanExecute(null));
        Assert.False(vm.ComandoEmitirSonda.CanExecute(null));
        Assert.False(vm.ComandoVerificarSonda.CanExecute(null));

        await vm.ProcurarAsync();
        await vm.EscolherPastaAsync();

        Assert.Null(ajustes.Atual.RaizDrive);
        Assert.Equal(0, ambiente.ChamadasListar);
    }

    [Theory]
    [InlineData("4,2", true)]
    [InlineData("4.2", false)]
    [InlineData("1.000", false)]
    public void Ponto_decimal_e_recusado_em_vez_de_virar_milhar(string digitado, bool aceita)
    {
        var ajustes = new AjustesCompartilhados();
        var vm = new ConfiguracoesViewModel(
            new ResultadoLocalizacaoLauncher(false, null, "ausente"), "consumo.jsonl", ajustes)
        {
            TaxaMaximaTexto = digitado
        };

        Assert.Equal(aceita, vm.SalvarConfiguracoes());
        Assert.Equal(aceita ? 4.2m : null, ajustes.Atual.AlertasConsumo.TaxaHorariaMaxima);
        Assert.Equal(digitado, vm.TaxaMaximaTexto);
    }

    [Theory]
    [InlineData("ok", EstadoItem.Ok)]
    [InlineData("erro", EstadoItem.Erro)]
    [InlineData("bloqueado", EstadoItem.Erro)]
    public async Task Ultimo_salvamento_com_falha_nao_aparece_como_concluido(string resultado, EstadoItem esperado)
    {
        var raiz = Directory.CreateTempSubdirectory("central-sync-").FullName;
        try
        {
            var logs = Directory.CreateDirectory(Path.Combine(raiz, "opencode-glimmer-colab", "logs")).FullName;
            await File.WriteAllTextAsync(Path.Combine(logs, "ultimo-sync.json"),
                $$"""{"quando":"{{DateTimeOffset.UtcNow:O}}","motivo":"manual","resultado":"{{resultado}}","geracao":"g"}""");
            var vm = new GoogleDriveViewModel(new AjustesCompartilhados(), new ServicoSistemaFalso());

            await vm.DefinirRaizAsync(raiz);

            Assert.Equal(esperado, vm.ItemUltimoSync.Estado);
        }
        finally
        {
            Directory.Delete(raiz, recursive: true);
        }
    }

    [Fact]
    public void Configuracoes_NotebookInvalido_NaoSalvaEMantemDigitado()
    {
        var ajustes = new AjustesCompartilhados();
        var vm = new ConfiguracoesViewModel(LauncherOk, @"C:\fake\consumo.jsonl", ajustes)
        {
            NotebookOpenCode = "http://exemplo-invalido.com/notebook",
            NotebookMidia = "https://colab.research.google.com/drive/1234567890abcdef",
            SaldoMinimoTexto = "12,5",
            TaxaMaximaTexto = "4,25",
            IntervaloConsultaTexto = "45"
        };

        var salvou = vm.SalvarConfiguracoes();

        Assert.False(salvou);
        Assert.True(vm.TemErroNotebookOpenCode);
        Assert.False(vm.TemErroNotebookMidia);
        Assert.Null(ajustes.Atual.NotebookOpenCode);
        Assert.Null(ajustes.Atual.NotebookMidia);
        Assert.Equal("http://exemplo-invalido.com/notebook", vm.NotebookOpenCode);
        Assert.Equal("12,5", vm.SaldoMinimoTexto);
        Assert.Equal(EstadoItem.Erro, vm.Aviso?.Estado);
    }

    [Fact]
    public void Configuracoes_FalhaAoGravar_MantemValorDigitado()
    {
        var arquivoBloqueador = Path.Combine(_pastaTemp, "nao-eh-pasta");
        File.WriteAllText(arquivoBloqueador, "bloqueio");
        var caminhoInvalido = Path.Combine(arquivoBloqueador, "ajustes.json");
        var armazenamento = new ArmazenamentoAjustes(caminhoInvalido);
        var ajustes = new AjustesCompartilhados(armazenamento);

        var urlValida = "https://colab.research.google.com/drive/1234567890abcdef";
        var vm = new ConfiguracoesViewModel(LauncherOk, @"C:\fake\consumo.jsonl", ajustes)
        {
            NotebookOpenCode = urlValida,
            SaldoMinimoTexto = "20,5",
            TaxaMaximaTexto = "5,0",
            IntervaloConsultaTexto = "30"
        };

        var salvou = vm.SalvarConfiguracoes();

        Assert.False(salvou);
        Assert.Equal(urlValida, vm.NotebookOpenCode);
        Assert.Equal("20,5", vm.SaldoMinimoTexto);
        Assert.Equal("5,0", vm.TaxaMaximaTexto);
        Assert.Null(ajustes.Atual.NotebookOpenCode);
        Assert.Equal(EstadoItem.Erro, vm.Aviso?.Estado);
    }

    [Fact]
    public void Configuracoes_ValoresValidosPtBrEVazio_SalvaCorretamente()
    {
        var ajustes = new AjustesCompartilhados();
        var vm = new ConfiguracoesViewModel(LauncherOk, @"C:\fake\consumo.jsonl", ajustes)
        {
            NotebookOpenCode = "https://colab.research.google.com/drive/1234567890abcdef",
            NotebookMidia = "   ",
            SaldoMinimoTexto = "15,75",
            TaxaMaximaTexto = string.Empty,
            AlertasAtivos = true,
            IntervaloConsultaTexto = "45"
        };

        var salvou = vm.SalvarConfiguracoes();

        Assert.True(salvou);
        Assert.Equal("https://colab.research.google.com/drive/1234567890abcdef", ajustes.Atual.NotebookOpenCode);
        Assert.Null(ajustes.Atual.NotebookMidia);
        Assert.Equal(15.75m, ajustes.Atual.AlertasConsumo.SaldoMinimo);
        Assert.Null(ajustes.Atual.AlertasConsumo.TaxaHorariaMaxima);
        Assert.True(ajustes.Atual.AlertasConsumo.Ativos);
        Assert.Equal(45, ajustes.Atual.IntervaloConsultaSegundos);
        Assert.Equal(EstadoItem.Ok, vm.Aviso?.Estado);
    }

    [Fact]
    public async Task Consumo_AlertaDisparaApenasComLeituraRealERecente()
    {
        var agora = new DateTimeOffset(2026, 12, 20, 15, 0, 0, TimeSpan.Zero);
        var relogio = new RelogioFalso(agora);
        var ajustes = new AjustesCompartilhados();
        ajustes.TentarAtualizar(a => a with
        {
            IntervaloConsultaSegundos = 30,
            AlertasConsumo = new AlertasConsumoAjustes
            {
                Ativos = true,
                SaldoMinimo = 50m,
                TaxaHorariaMaxima = 3m
            }
        }, out _);

        var leituraAntiga = new LeituraConsumo(
            EstadoConsumo.Disponivel,
            Saldo: 10m,
            TaxaHoraria: 8m,
            AtribuicoesAtivas: 1,
            LidaEmUtc: agora.AddMinutes(-20),
            Mensagem: null,
            Avisos: []);

        var adaptador = new AdaptadorFalso
        {
            AoConsultarConsumo = _ => Task.FromResult(leituraAntiga)
        };
        var sessao = new EstadoSessaoCompartilhado();
        using var vm = new ConsumoViewModel(
            adaptador,
            new MonitorConsumo(),
            sessao,
            habilitarPolling: false,
            ajustes: ajustes,
            relogio: relogio);

        // Leitura antiga: não pode disparar alerta dos ajustes.
        await vm.AtualizarAsync();
        Assert.Null(vm.Aviso);

        // Leitura recente abaixo do saldo mínimo e acima da taxa máxima: deve disparar ambos os avisos.
        adaptador.AoConsultarConsumo = _ => Task.FromResult(new LeituraConsumo(
            EstadoConsumo.Disponivel,
            Saldo: 10m,
            TaxaHoraria: 8m,
            AtribuicoesAtivas: 1,
            LidaEmUtc: agora,
            Mensagem: null,
            Avisos: []));

        await vm.AtualizarAsync();
        Assert.NotNull(vm.Aviso);
        Assert.Equal(EstadoItem.Atencao, vm.Aviso!.Estado);
        Assert.Contains("abaixo do mínimo", vm.Aviso.Texto, StringComparison.OrdinalIgnoreCase);
        Assert.Contains("acima do máximo", vm.Aviso.Texto, StringComparison.OrdinalIgnoreCase);
    }

    [Fact]
    public async Task Consumo_LeituraAusente_NuncaDisparaAlertaNemViraZero()
    {
        var agora = new DateTimeOffset(2026, 12, 20, 15, 0, 0, TimeSpan.Zero);
        var relogio = new RelogioFalso(agora);
        var ajustes = new AjustesCompartilhados();
        ajustes.TentarAtualizar(a => a with
        {
            AlertasConsumo = new AlertasConsumoAjustes
            {
                Ativos = true,
                SaldoMinimo = 100m,
                TaxaHorariaMaxima = 1m
            }
        }, out _);

        var adaptador = new AdaptadorFalso
        {
            AoConsultarConsumo = _ => Task.FromResult(new LeituraConsumo(
                EstadoConsumo.Indisponivel,
                Saldo: null,
                TaxaHoraria: null,
                AtribuicoesAtivas: null,
                LidaEmUtc: agora,
                Mensagem: "Sem resposta.",
                Avisos: []))
        };
        var sessao = new EstadoSessaoCompartilhado();
        using var vm = new ConsumoViewModel(
            adaptador,
            new MonitorConsumo(),
            sessao,
            habilitarPolling: false,
            ajustes: ajustes,
            relogio: relogio);

        await vm.AtualizarAsync();

        Assert.Equal("Desconhecido", vm.SaldoTexto);
        Assert.DoesNotContain("abaixo do mínimo", vm.Aviso?.Texto ?? string.Empty, StringComparison.OrdinalIgnoreCase);
        Assert.DoesNotContain("acima do máximo", vm.Aviso?.Texto ?? string.Empty, StringComparison.OrdinalIgnoreCase);
    }

    private sealed class AmbienteDriveFalso(
        IReadOnlyList<string> unidades,
        string? pastaPerfil,
        IReadOnlyCollection<string> pastasExistentes) : IProvedorAmbienteDrive
    {
        private readonly HashSet<string> _existentes = new(pastasExistentes, StringComparer.OrdinalIgnoreCase);
        public int ChamadasListar { get; private set; }

        public IReadOnlyList<string> ListarRaizesUnidades()
        {
            ChamadasListar++;
            return unidades;
        }

        public string? ObterPastaPerfilUsuario() => pastaPerfil;

        public bool DiretorioExiste(string caminho) => _existentes.Contains(caminho);
    }

    private sealed class RelogioFalso(DateTimeOffset inicio) : TimeProvider
    {
        private DateTimeOffset _agora = inicio;

        public override DateTimeOffset GetUtcNow() => _agora;

        public void Avancar(TimeSpan duracao) => _agora = _agora.Add(duracao);
    }
}
