using System.IO;
using CentralColab.App.Paginas;
using CentralColab.App.Servicos;
using CentralColab.Core.Consumo;
using CentralColab.Core.Processos;
using CentralColab.Core.Sessao;
using CentralColab.Core.Vm;
using Xunit;

namespace CentralColab.App.Tests;

public sealed class SessaoViewModelTests : IDisposable
{
    private const string UrlOpenCode = "https://colab.research.google.com/drive/1111111111abcdef";
    private const string UrlMidia = "https://colab.research.google.com/drive/2222222222abcdef";

    private readonly string _raiz = Directory.CreateTempSubdirectory("central-sessao-app-").FullName;

    public void Dispose()
    {
        if (Directory.Exists(_raiz))
        {
            Directory.Delete(_raiz, recursive: true);
        }
    }

    private sealed class ControleSessaoFalso : IControleSessao
    {
        public int ChamadasConsultar { get; private set; }
        public int ChamadasParar { get; private set; }
        public Func<CancellationToken, Task<ResultadoConsultaSessoes>>? AoConsultar { get; set; }

        public Task<ResultadoConsultaSessoes> ConsultarAsync(CancellationToken cancellationToken = default)
        {
            ChamadasConsultar++;
            if (AoConsultar is not null)
            {
                return AoConsultar(cancellationToken);
            }

            return Task.FromResult(new ResultadoConsultaSessoes(
                EstadoConsultaSessoes.ListaVazia,
                [],
                [],
                "Nenhuma sessão ativa informada pelo Colab."));
        }

        public Task<ResultadoProcesso> PararVinculadaAsync(
            ResultadoCorrelacaoSessao correlacao,
            CancellationToken cancellationToken = default)
        {
            ChamadasParar++;
            return Task.FromResult(new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, [], []));
        }
    }

    private sealed class ArmazenamentoTrocaContado : IArmazenamentoEstadoTroca
    {
        public int ChamadasCarregar { get; private set; }
        public int ChamadasSalvar { get; private set; }
        public EstadoTrocaVmPersistido? Estado { get; set; }

        public EstadoTrocaVmPersistido? Carregar()
        {
            ChamadasCarregar++;
            return Estado;
        }

        public void Salvar(EstadoTrocaVmPersistido estado)
        {
            ChamadasSalvar++;
            Estado = estado;
        }

        public void Limpar() => Estado = null;
    }

    private AjustesCompartilhados CriarAjustes()
    {
        var ajustes = new AjustesCompartilhados();
        ajustes.TentarAtualizar(
            a => a with
            {
                RaizDrive = _raiz,
                NotebookOpenCode = UrlOpenCode,
                NotebookMidia = UrlMidia
            },
            out _);
        return ajustes;
    }

    private void GravarEstado(ModalidadeVm modalidade, string modo, DateTimeOffset atualizacao, string fase, string? servicosJson = null)
    {
        var caminho = LeitorEstadoVm.ObterCaminho(_raiz, modalidade);
        Directory.CreateDirectory(Path.GetDirectoryName(caminho)!);
        var servicos = servicosJson is null ? "" : $",\n  \"servicos\": {servicosJson}";
        File.WriteAllText(caminho, $$"""
        {
          "modo": "{{modo}}",
          "geracao_id": "g-{{modo}}",
          "inicio_utc": "{{atualizacao:O}}",
          "atualizacao_utc": "{{atualizacao:O}}",
          "fase": "{{fase}}"{{servicos}}
        }
        """);
    }

    [Fact]
    public void CatalogoPaginas_PosicionaSessaoLogoAposVisaoGeral()
    {
        var deps = new DependenciasCentral(
            Adaptador: null,
            Verificador: null,
            MonitorConsumo: new MonitorConsumo(),
            Dialogo: new ServicoDialogoFalso(),
            LocalizacaoLauncher: new ResultadoLocalizacaoLauncher(false, null, "teste"),
            CaminhoHistoricoConsumo: Path.Combine(_raiz, "consumo.jsonl"),
            HabilitarPollingConsumo: false)
        {
            Ajustes = CriarAjustes(),
            Sistema = new ServicoSistemaFalso(),
            HabilitarPollingVms = false,
            ModoCaptura = true
        };

        using var principal = new PrincipalViewModel(deps);

        Assert.Equal("visao-geral", principal.PaginasPrincipais[0].Slug);
        Assert.Equal("sessao", principal.PaginasPrincipais[1].Slug);
        Assert.IsType<SessaoViewModel>(principal.PaginasPrincipais[1]);
    }

    [Fact]
    public async Task AbrirNotebook_OutraVmRecente_BloqueiaComMotivoENaoAbre()
    {
        GravarEstado(ModalidadeVm.Midia, "midia", DateTimeOffset.UtcNow, "convertendo");

        var sistema = new ServicoSistemaFalso();
        var dialogo = new ServicoDialogoFalso();
        var controle = new ControleSessaoFalso();
        var armazenamento = new ArmazenamentoTrocaContado();

        using var vm = new SessaoViewModel(CriarAjustes(), sistema, dialogo, controle, armazenamento);

        // Mesmo sem AtualizarAsync prévio, o clique relê do disco e bloqueia.
        await vm.AbrirNotebookAsync(ModalidadeVm.OpenCode);

        Assert.Empty(sistema.Urls);
        Assert.True(vm.CartaoOpenCode.Bloqueado);
        Assert.Contains("Mídia AV1", vm.CartaoOpenCode.MotivoBloqueio, StringComparison.Ordinal);
        Assert.Contains("bloqueada", vm.Aviso?.Texto, StringComparison.OrdinalIgnoreCase);
    }

    [Fact]
    public async Task AbrirNotebook_OutraVmSemSinalRecente_ExigeConfirmacaoERecusaNaoAbre()
    {
        GravarEstado(ModalidadeVm.Midia, "midia", DateTimeOffset.UtcNow - TimeSpan.FromMinutes(30), "convertendo");

        var sistema = new ServicoSistemaFalso();
        var dialogo = new ServicoDialogoFalso { RespostaConfirmar = false };
        var controle = new ControleSessaoFalso();
        var armazenamento = new ArmazenamentoTrocaContado();

        using var vm = new SessaoViewModel(CriarAjustes(), sistema, dialogo, controle, armazenamento);
        await vm.AbrirNotebookAsync(ModalidadeVm.OpenCode);

        Assert.Single(dialogo.Confirmacoes);
        Assert.Contains("Gerenciar sessões", dialogo.Confirmacoes[0].Mensagem, StringComparison.Ordinal);
        Assert.Empty(sistema.Urls);

        dialogo.RespostaConfirmar = true;
        await vm.AbrirNotebookAsync(ModalidadeVm.OpenCode);

        Assert.Equal(2, dialogo.Confirmacoes.Count);
        Assert.Single(sistema.Urls);
        Assert.Equal(UrlOpenCode, sistema.Urls[0].AbsoluteUri);
    }

    [Fact]
    public async Task AbrirNotebook_OutraVmIlegivel_ExigeConfirmacaoERecusaNaoAbre()
    {
        var caminho = LeitorEstadoVm.ObterCaminho(_raiz, ModalidadeVm.OpenCode);
        Directory.CreateDirectory(Path.GetDirectoryName(caminho)!);
        await File.WriteAllTextAsync(caminho, "{ json quebrado");

        var sistema = new ServicoSistemaFalso();
        var dialogo = new ServicoDialogoFalso { RespostaConfirmar = false };
        var controle = new ControleSessaoFalso();
        var armazenamento = new ArmazenamentoTrocaContado();

        using var vm = new SessaoViewModel(CriarAjustes(), sistema, dialogo, controle, armazenamento);
        await vm.AbrirNotebookAsync(ModalidadeVm.Midia);

        Assert.Single(dialogo.Confirmacoes);
        Assert.Contains("Gerenciar sessões", dialogo.Confirmacoes[0].Mensagem, StringComparison.Ordinal);
        Assert.Empty(sistema.Urls);
    }

    [Fact]
    public async Task ConferirSessoes_ConsultaDesconhecida_NuncaViraNenhumaSessao()
    {
        var controle = new ControleSessaoFalso
        {
            AoConsultar = _ => Task.FromResult(new ResultadoConsultaSessoes(
                EstadoConsultaSessoes.Desconhecido,
                [],
                ["linha estranha"],
                "Saída não reconhecida."))
        };

        using var vm = new SessaoViewModel(
            CriarAjustes(),
            new ServicoSistemaFalso(),
            new ServicoDialogoFalso(),
            controle,
            new ArmazenamentoTrocaContado());

        await vm.ConferirSessoesAsync();

        Assert.Equal(EstadoItem.Desconhecido, vm.EstadoConsulta);
        Assert.Equal("Desconhecido", vm.EstadoConsultaTexto);
        Assert.DoesNotContain("nenhuma sessão", vm.EstadoConsultaTexto, StringComparison.OrdinalIgnoreCase);
    }

    [Fact]
    public async Task TrocaCompleta_LiberaNovaReservaEAbreDestino()
    {
        GravarEstado(
            ModalidadeVm.OpenCode,
            "opencode",
            DateTimeOffset.UtcNow,
            "encerrado",
            """{ "telegram": false }""");

        var sistema = new ServicoSistemaFalso();
        var dialogo = new ServicoDialogoFalso();
        var controle = new ControleSessaoFalso();
        var armazenamento = new ArmazenamentoTrocaContado();

        using var vm = new SessaoViewModel(CriarAjustes(), sistema, dialogo, controle, armazenamento);
        vm.DirecaoSelecionada = vm.DirecoesTroca[0]; // OpenCode -> Mídia AV1

        await vm.IniciarTrocaAsync();

        Assert.NotNull(vm.EstadoTroca);
        Assert.Equal(EstadoPassoTroca.Concluida, vm.EstadoTroca!.EstadoAtual);
        Assert.True(vm.EstadoTroca.NovaReservaLiberada);
        Assert.All(vm.PassosTroca, p => Assert.Equal(EstadoItem.Ok, p.Estado));
        Assert.False(vm.TemTrocaPendente);

        await vm.AbrirNotebookAsync(ModalidadeVm.Midia);
        Assert.Single(sistema.Urls);
        Assert.Equal(UrlMidia, sistema.Urls[0].AbsoluteUri);
    }

    [Fact]
    public async Task TrocaInterrompida_MostraMotivoEProximaAcaoERetomaAteConcluir()
    {
        GravarEstado(ModalidadeVm.OpenCode, "opencode", DateTimeOffset.UtcNow, "pronto");

        var sistema = new ServicoSistemaFalso();
        var dialogo = new ServicoDialogoFalso();
        var controle = new ControleSessaoFalso();
        var armazenamento = new ArmazenamentoTrocaContado();

        using var vm = new SessaoViewModel(CriarAjustes(), sistema, dialogo, controle, armazenamento);
        vm.DirecaoSelecionada = vm.DirecoesTroca[0];

        await vm.IniciarTrocaAsync();

        Assert.Equal(EstadoPassoTroca.Interrompida, vm.EstadoTroca?.EstadoAtual);
        Assert.True(vm.TemTrocaPendente);
        Assert.False(string.IsNullOrWhiteSpace(vm.MotivoTrocaTexto));
        Assert.False(string.IsNullOrWhiteSpace(vm.ProximaAcaoTrocaTexto));
        Assert.True(vm.ComandoRetomarTroca.CanExecute(null));

        // Enquanto pendente, abrir notebook fica bloqueado.
        await vm.AbrirNotebookAsync(ModalidadeVm.Midia);
        Assert.Empty(sistema.Urls);

        // Agora o notebook salvou e encerrou.
        GravarEstado(
            ModalidadeVm.OpenCode,
            "opencode",
            DateTimeOffset.UtcNow,
            "encerrado",
            """{ "telegram": false }""");

        await vm.RetomarTrocaAsync();

        Assert.Equal(EstadoPassoTroca.Concluida, vm.EstadoTroca?.EstadoAtual);
        Assert.False(vm.TemTrocaPendente);
        Assert.All(vm.PassosTroca, p => Assert.Equal(EstadoItem.Ok, p.Estado));
    }

    [Fact]
    public async Task TrocaPendenteDeExecucaoAnterior_ApareceAoAbrir()
    {
        var pendente = new EstadoTrocaVmPersistido(
            IdTroca: "t-anterior",
            Origem: ModalidadeVm.OpenCode,
            Destino: ModalidadeVm.Midia,
            EstadoAtual: EstadoPassoTroca.Interrompida,
            ProximoPasso: EstadoPassoTroca.SincronizandoEConfirmando,
            PassosConcluidos: [EstadoPassoTroca.AguardandoFimLoteOuCheckpoint],
            Motivo: "O notebook ainda não informou o salvamento final.",
            ProximaAcao: "Rode a célula Encerrar.",
            AtualizadoEm: DateTimeOffset.UtcNow,
            NovaReservaLiberada: false);

        var armazenamento = new ArmazenamentoTrocaContado { Estado = pendente };

        using var vm = new SessaoViewModel(
            CriarAjustes(),
            new ServicoSistemaFalso(),
            new ServicoDialogoFalso(),
            new ControleSessaoFalso(),
            armazenamento);

        await vm.AtualizarAsync();

        Assert.True(vm.TemTrocaPendente);
        Assert.Equal("O notebook ainda não informou o salvamento final.", vm.MotivoTrocaTexto);
        Assert.Equal("Rode a célula Encerrar.", vm.ProximaAcaoTrocaTexto);
        Assert.Equal(EstadoItem.Ok, vm.PassosTroca[0].Estado);
        Assert.Equal(EstadoItem.Atencao, vm.PassosTroca[1].Estado);
        Assert.True(vm.CartaoMidia.Bloqueado);
    }

    [Fact]
    public async Task CancelarDepoisDoEncerramento_ViraAvisoENaoLanca()
    {
        var aposEncerramento = new EstadoTrocaVmPersistido(
            IdTroca: "t-enc",
            Origem: ModalidadeVm.OpenCode,
            Destino: ModalidadeVm.Midia,
            EstadoAtual: EstadoPassoTroca.ConfirmandoAusencia,
            ProximoPasso: EstadoPassoTroca.ConfirmandoAusencia,
            PassosConcluidos:
            [
                EstadoPassoTroca.AguardandoFimLoteOuCheckpoint,
                EstadoPassoTroca.SincronizandoEConfirmando,
                EstadoPassoTroca.ParandoPonteTelegram,
                EstadoPassoTroca.EncerrandoSessao
            ],
            Motivo: null,
            ProximaAcao: null,
            AtualizadoEm: DateTimeOffset.UtcNow,
            NovaReservaLiberada: false);

        var armazenamento = new ArmazenamentoTrocaContado { Estado = aposEncerramento };

        using var vm = new SessaoViewModel(
            CriarAjustes(),
            new ServicoSistemaFalso(),
            new ServicoDialogoFalso(),
            new ControleSessaoFalso(),
            armazenamento);

        await vm.AtualizarAsync();

        Assert.False(vm.ComandoCancelarTroca.CanExecute(null));

        var ex = Record.Exception(vm.CancelarTroca);
        Assert.Null(ex);
        Assert.Contains("Não é possível cancelar", vm.Aviso?.Texto, StringComparison.Ordinal);
        Assert.Equal(EstadoPassoTroca.ConfirmandoAusencia, vm.EstadoTroca?.EstadoAtual);
    }

    [Fact]
    public async Task VmReabertaQueCaiu_SoLiberaComConfirmacaoDaPessoa()
    {
        var armazenamento = new ArmazenamentoTrocaContado
        {
            Estado = new EstadoTrocaVmPersistido(
                "t-caiu", ModalidadeVm.OpenCode, ModalidadeVm.Midia,
                EstadoPassoTroca.ConfirmandoAusencia, EstadoPassoTroca.ConfirmandoAusencia,
                [
                    EstadoPassoTroca.AguardandoFimLoteOuCheckpoint, EstadoPassoTroca.SincronizandoEConfirmando,
                    EstadoPassoTroca.ParandoPonteTelegram, EstadoPassoTroca.EncerrandoSessao
                ],
                null, null, DateTimeOffset.UtcNow, false)
        };
        GravarEstado(ModalidadeVm.OpenCode, "opencode", DateTimeOffset.UtcNow.AddHours(-2), "pronto");
        var dialogo = new ServicoDialogoFalso { RespostaConfirmar = false };
        using var vm = new SessaoViewModel(
            CriarAjustes(), new ServicoSistemaFalso(), dialogo, new ControleSessaoFalso(), armazenamento);

        await vm.AtualizarAsync();
        Assert.Contains("interrompida", vm.ResumoTrocaTexto, StringComparison.Ordinal);

        await vm.RetomarTrocaAsync();
        Assert.True(vm.TemTrocaPendente);

        dialogo.RespostaConfirmar = true;
        await vm.RetomarTrocaAsync();
        Assert.Equal(EstadoPassoTroca.Concluida, vm.EstadoTroca?.EstadoAtual);
    }

    [Fact]
    public async Task ConferirSessoes_ListaVaziaNaoApareceComoConfirmada()
    {
        using var vm = new SessaoViewModel(
            CriarAjustes(), new ServicoSistemaFalso(), new ServicoDialogoFalso(), new ControleSessaoFalso(), new ArmazenamentoTrocaContado());

        await vm.ConferirSessoesAsync();

        Assert.Equal(EstadoItem.Desconhecido, vm.EstadoConsulta);
        Assert.Contains("Gerenciar sessões", vm.DetalheConsultaTexto, StringComparison.Ordinal);
    }

    [Fact]
    public async Task ModoCaptura_NaoTocaDiscoProcessoOuDialogo()
    {
        GravarEstado(ModalidadeVm.OpenCode, "opencode", DateTimeOffset.UtcNow, "pronto");

        var sistema = new ServicoSistemaFalso();
        var dialogo = new ServicoDialogoFalso();
        var controle = new ControleSessaoFalso();
        var armazenamento = new ArmazenamentoTrocaContado();

        using var vm = new SessaoViewModel(
            CriarAjustes(),
            sistema,
            dialogo,
            controle,
            armazenamento,
            modoCaptura: true);

        vm.AoAbrirPagina();
        await vm.AtualizarAsync();
        await vm.ConferirSessoesAsync();
        await vm.AbrirNotebookAsync(ModalidadeVm.OpenCode);
        await vm.IniciarTrocaAsync();

        Assert.Equal(0, controle.ChamadasConsultar);
        Assert.Equal(0, controle.ChamadasParar);
        Assert.Equal(0, armazenamento.ChamadasCarregar);
        Assert.Equal(0, armazenamento.ChamadasSalvar);
        Assert.Empty(dialogo.Confirmacoes);
        Assert.Empty(sistema.Urls);
        Assert.Equal("Ainda não verificado", vm.CartaoOpenCode.SituacaoTexto);
        Assert.Equal("Ainda não verificado", vm.CartaoMidia.SituacaoTexto);
    }
}
