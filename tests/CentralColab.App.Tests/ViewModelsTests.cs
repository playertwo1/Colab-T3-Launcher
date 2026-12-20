using CentralColab.App.Paginas;
using CentralColab.App.Servicos;
using CentralColab.Core.Adaptador;
using CentralColab.Core.Consumo;
using CentralColab.Core.Diagnostico;
using CentralColab.Core.Processos;
using Xunit;

namespace CentralColab.App.Tests;

public sealed class ViewModelsTests
{
    private static readonly ResultadoLocalizacaoLauncher LauncherOk =
        new(true, @"C:\fake\launcher", null);

    private static readonly ResultadoLocalizacaoLauncher LauncherAusente =
        new(false, null, "Arquivos do launcher não encontrados.");

    [Fact]
    public async Task CliqueDuploAoIniciar_DisparaApenasUmaOperacao()
    {
        var adaptador = new AdaptadorFalso();
        var dialogo = new ServicoDialogoFalso { RespostaConfirmar = true };
        var sessao = new EstadoSessaoCompartilhado();
        var tcs = new TaskCompletionSource<ResultadoIniciar>();

        adaptador.AoIniciar = (_, _, _, _) => tcs.Task;

        var vm = new CompatibilidadeViewModel(adaptador, dialogo, sessao, LauncherOk);

        var primeira = vm.IniciarVmAsync();
        var segunda = vm.IniciarVmAsync();

        Assert.Equal(1, adaptador.ChamadasIniciar);
        Assert.False(vm.ComandoIniciar.CanExecute(null));
        Assert.True(vm.ComandoCancelarEspera.CanExecute(null));

        tcs.SetResult(new ResultadoIniciar(
            Sucesso: true,
            JaEmAndamento: false,
            Cancelada: false,
            FaseFinal: "VM pronta",
            ResultadoProcesso: new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, [], []),
            Mensagem: "Iniciada."));

        await Task.WhenAll(primeira, segunda);

        Assert.Equal(1, adaptador.ChamadasIniciar);
        Assert.Contains("unidades", dialogo.Confirmacoes[0].Mensagem, StringComparison.OrdinalIgnoreCase);
    }

    [Fact]
    public async Task CancelamentoDuranteEspera_SolicitaCancelamentoEAtualizaFase()
    {
        var adaptador = new AdaptadorFalso();
        var dialogo = new ServicoDialogoFalso { RespostaConfirmar = true };
        var sessao = new EstadoSessaoCompartilhado();
        var tcs = new TaskCompletionSource<ResultadoIniciar>();

        adaptador.AoIniciar = (_, _, _, _) => tcs.Task;

        var vm = new CompatibilidadeViewModel(adaptador, dialogo, sessao, LauncherOk);

        var inicio = vm.IniciarVmAsync();
        await vm.CancelarEsperaAsync();

        Assert.Equal(1, adaptador.ChamadasCancelar);

        tcs.SetResult(new ResultadoIniciar(
            Sucesso: false,
            JaEmAndamento: false,
            Cancelada: true,
            FaseFinal: "reserva",
            ResultadoProcesso: new ResultadoProcesso(EstadoExecucaoProcesso.Cancelado, null, [], []),
            Mensagem: "Reserva cancelada."));

        await inicio;

        Assert.Equal("Reserva cancelada", vm.FaseAtual);
        Assert.Equal(EstadoItem.Atencao, vm.Aviso?.Estado);
    }

    [Fact]
    public async Task FalhaAoIniciar_ExibeErroEAtualizaResumo()
    {
        var adaptador = new AdaptadorFalso
        {
            AoIniciar = (_, _, _, _) => Task.FromResult(new ResultadoIniciar(
                Sucesso: false,
                JaEmAndamento: false,
                Cancelada: false,
                FaseFinal: "falha",
                ResultadoProcesso: new ResultadoProcesso(EstadoExecucaoProcesso.ExecutavelAusente, null, [], []),
                Mensagem: "WSL não encontrado para iniciar o Colab."))
        };
        var dialogo = new ServicoDialogoFalso { RespostaConfirmar = true };
        var sessao = new EstadoSessaoCompartilhado();

        var vm = new CompatibilidadeViewModel(adaptador, dialogo, sessao, LauncherOk);

        await vm.IniciarVmAsync();

        Assert.Equal("Falha ao iniciar", vm.FaseAtual);
        Assert.Equal(EstadoItem.Erro, vm.Aviso?.Estado);
        Assert.Contains("WSL", vm.Aviso?.Texto, StringComparison.OrdinalIgnoreCase);
        Assert.Equal("Falha ao iniciar", sessao.ResumoCompatibilidade);
    }

    [Fact]
    public async Task ConsumoIndisponivel_MostraDesconhecidoENuncaZero()
    {
        var adaptador = new AdaptadorFalso
        {
            AoConsultarConsumo = _ => Task.FromResult(new LeituraConsumo(
                EstadoConsumo.Indisponivel,
                Saldo: null,
                TaxaHoraria: null,
                AtribuicoesAtivas: null,
                LidaEmUtc: DateTimeOffset.UtcNow,
                Mensagem: "Serviço indisponível.",
                Avisos: []))
        };
        var sessao = new EstadoSessaoCompartilhado();
        using var vm = new ConsumoViewModel(adaptador, new MonitorConsumo(), sessao, habilitarPolling: false);

        await vm.AtualizarAsync();

        Assert.Equal("Desconhecido", vm.SaldoTexto);
        Assert.Equal("Desconhecido", vm.TaxaTexto);
        Assert.Equal("Desconhecido", vm.SessoesAtivasTexto);
        Assert.Equal("Desconhecido", vm.AutonomiaTexto);
        Assert.Equal("Desconhecido", vm.GastoSessaoTexto);
        Assert.Equal("Indisponível", vm.EstadoLeituraTexto);
    }

    [Fact]
    public async Task ConsumoLoginNecessario_ExibeAvisoEDesconhecido()
    {
        var adaptador = new AdaptadorFalso
        {
            AoConsultarConsumo = _ => Task.FromResult(new LeituraConsumo(
                EstadoConsumo.AutenticacaoNecessaria,
                Saldo: null,
                TaxaHoraria: null,
                AtribuicoesAtivas: null,
                LidaEmUtc: DateTimeOffset.UtcNow,
                Mensagem: "Autenticação necessária.",
                Avisos: []))
        };
        var sessao = new EstadoSessaoCompartilhado();
        using var vm = new ConsumoViewModel(adaptador, new MonitorConsumo(), sessao, habilitarPolling: false);

        await vm.AtualizarAsync();

        Assert.Equal("Login necessário", vm.EstadoLeituraTexto);
        Assert.Equal("Desconhecido", vm.SaldoTexto);
        Assert.Contains("Login necessário", vm.Aviso?.Texto, StringComparison.OrdinalIgnoreCase);
    }

    [Fact]
    public async Task FalhaTardiaComVmLigada_AvisaEExigeConfirmacaoAoFechar()
    {
        var adaptador = new AdaptadorFalso
        {
            AoIniciar = (_, _, _, _) => Task.FromResult(new ResultadoIniciar(false, false, false, null, null, "Falhou no fim.")),
            AoConsultarStatus = _ => Task.FromResult(new ResultadoOperacaoStatus(
                true,
                AdaptadorFalso.CriarStatus(sessaoListada: true, estadoBruto: "ready"),
                new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, [], []),
                "ok"))
        };
        var sessao = new EstadoSessaoCompartilhado();
        var vm = new CompatibilidadeViewModel(adaptador, new ServicoDialogoFalso(), sessao, LauncherOk);

        await vm.IniciarVmAsync();

        Assert.True(sessao.SessaoConfirmadaAtiva);
        Assert.Contains("ligada", vm.Aviso?.Texto, StringComparison.Ordinal);
    }

    /// <summary>A lista está ligada à tela: alterá-la fora da thread da interface derruba a consulta periódica.</summary>
    [Fact]
    public void ConsultaPeriodica_AlteraListaNaThreadDaInterface()
    {
        var foraDaThread = false;
        var mudancas = 0;
        var thread = new Thread(() =>
        {
            var dispatcher = System.Windows.Threading.Dispatcher.CurrentDispatcher;
            SynchronizationContext.SetSynchronizationContext(new System.Windows.Threading.DispatcherSynchronizationContext(dispatcher));
            var sessao = new EstadoSessaoCompartilhado();
            var vm = new ConsumoViewModel(new AdaptadorFalso(), new MonitorConsumo(), sessao,
                aguardar: (_, ct) => Task.Delay(20, ct));
            vm.Itens.CollectionChanged += (_, _) =>
            {
                foraDaThread |= !dispatcher.CheckAccess();
                if (++mudancas == 20)
                {
                    vm.Dispose();
                    dispatcher.BeginInvokeShutdown(System.Windows.Threading.DispatcherPriority.Background);
                }
            };
            sessao.SessaoConfirmadaAtiva = true;
            System.Windows.Threading.Dispatcher.Run();
        }) { IsBackground = true };
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();

        Assert.True(thread.Join(TimeSpan.FromSeconds(20)), "A consulta periódica não avançou.");
        Assert.False(foraDaThread);
    }

    [Fact]
    public async Task ConsumoValido_MostraEstimativaEFormatoPtBr()
    {
        var adaptador = new AdaptadorFalso
        {
            AoConsultarConsumo = _ => Task.FromResult(new LeituraConsumo(
                EstadoConsumo.Disponivel,
                Saldo: 120.5m,
                TaxaHoraria: 2.0m,
                AtribuicoesAtivas: 1,
                LidaEmUtc: DateTimeOffset.UtcNow,
                Mensagem: null,
                Avisos: []))
        };
        var sessao = new EstadoSessaoCompartilhado();
        using var vm = new ConsumoViewModel(adaptador, new MonitorConsumo(), sessao, habilitarPolling: false);

        await vm.AtualizarAsync();

        Assert.Contains("120,50", vm.SaldoTexto, StringComparison.Ordinal);
        Assert.Contains("2,00", vm.TaxaTexto, StringComparison.Ordinal);
        Assert.Contains("estimativa", vm.AutonomiaTexto, StringComparison.OrdinalIgnoreCase);
        Assert.StartsWith("Desconhecido", vm.GastoSessaoTexto, StringComparison.Ordinal);

        await vm.AtualizarAsync();
        Assert.Contains("estimativa", vm.GastoSessaoTexto, StringComparison.OrdinalIgnoreCase);
    }

    [Fact]
    public async Task FechamentoComEncerramentoNaoConfirmado_NaoPermiteFecharEInformaUsuario()
    {
        var adaptador = new AdaptadorFalso
        {
            AoParar = _ => Task.FromResult(new ResultadoParar(
                Confirmada: false,
                StatusPosterior: AdaptadorFalso.CriarStatus(sessaoListada: true, estadoBruto: "ready"),
                ResultadoProcesso: new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, [], []),
                Mensagem: "Parada não confirmada."))
        };
        var dialogo = new ServicoDialogoFalso
        {
            RespostaFechar = EscolhaFechamento.EncerrarEVerificar
        };

        var deps = new DependenciasCentral(
            Adaptador: adaptador,
            Verificador: null,
            MonitorConsumo: new MonitorConsumo(),
            Dialogo: dialogo,
            LocalizacaoLauncher: LauncherOk,
            CaminhoHistoricoConsumo: @"C:\fake\consumo.jsonl",
            HabilitarPollingConsumo: false);

        using var principal = new PrincipalViewModel(deps);
        principal.Sessao.UltimoStatus = AdaptadorFalso.CriarStatus(sessaoListada: true, estadoBruto: "ready");

        var podeFechar = await principal.TentarFecharAsync();

        Assert.False(podeFechar);
        Assert.Single(dialogo.Erros);
        Assert.Contains("não pôde ser confirmado", dialogo.Erros[0].Mensagem, StringComparison.OrdinalIgnoreCase);
        Assert.Same(principal.Compatibilidade, principal.PaginaAtual);
    }

    [Fact]
    public void LauncherAusente_ExibeErroEDesabilitaAcoes()
    {
        var dialogo = new ServicoDialogoFalso();
        var sessao = new EstadoSessaoCompartilhado();

        var vm = new CompatibilidadeViewModel(adaptador: null, dialogo, sessao, LauncherAusente);

        Assert.False(vm.LauncherDisponivel);
        Assert.Equal(EstadoItem.Erro, vm.Aviso?.Estado);
        Assert.False(vm.ComandoIniciar.CanExecute(null));
        Assert.False(vm.ComandoCancelarEspera.CanExecute(null));
        Assert.False(vm.ComandoParar.CanExecute(null));
        Assert.False(vm.ComandoAtualizarEstado.CanExecute(null));
        Assert.False(vm.ComandoConfigurarOpenCode.CanExecute(null));
        Assert.False(vm.ComandoAbrirCentralAntiga.CanExecute(null));
    }

    [Fact]
    public async Task Diagnostico_MapeiaItensEOQueFazerQuandoFalta()
    {
        var verificador = new VerificadorFalso(
        [
            new ItemDiagnostico("WSL", EstadoDiagnostico.Ok, "WSL disponível."),
            new ItemDiagnostico("colab (Ubuntu)", EstadoDiagnostico.Ausente, "Não encontrado.", "Instale via uv.")
        ]);
        var sessao = new EstadoSessaoCompartilhado();
        var vm = new DiagnosticoViewModel(verificador, sessao);

        await vm.VerificarAsync();

        Assert.Equal(2, vm.Itens.Count);
        Assert.Equal(EstadoItem.Ok, vm.Itens[0].Estado);
        Assert.Equal(EstadoItem.Erro, vm.Itens[1].Estado);
        Assert.Contains("O que fazer: Instale via uv.", vm.Itens[1].Detalhe, StringComparison.Ordinal);
    }

    [Fact]
    public async Task Registro_LimitaA500LinhasESanitizaUrlsEEmails()
    {
        var adaptador = new AdaptadorFalso
        {
            AoIniciar = (_, aoReceberLinha, _, _) =>
            {
                for (var i = 0; i < 520; i++)
                {
                    aoReceberLinha?.Invoke($"Linha {i} https://segredo.example/token usuario@teste.com");
                }

                return Task.FromResult(new ResultadoIniciar(
                    Sucesso: true,
                    JaEmAndamento: false,
                    Cancelada: false,
                    FaseFinal: "VM pronta",
                    ResultadoProcesso: new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, [], []),
                    Mensagem: "Iniciada."));
            }
        };
        var dialogo = new ServicoDialogoFalso { RespostaConfirmar = true };
        var sessao = new EstadoSessaoCompartilhado();
        var vm = new CompatibilidadeViewModel(adaptador, dialogo, sessao, LauncherOk);

        await vm.IniciarVmAsync();

        Assert.Equal(CompatibilidadeViewModel.LimiteLinhasRegistro, vm.LinhasRegistro.Count);
        Assert.DoesNotContain("https://segredo.example/token", vm.RegistroTexto, StringComparison.Ordinal);
        Assert.DoesNotContain("usuario@teste.com", vm.RegistroTexto, StringComparison.Ordinal);
        Assert.Contains("[URL-REMOVIDA]", vm.RegistroTexto, StringComparison.Ordinal);
        Assert.Contains("[EMAIL-REMOVIDO]", vm.RegistroTexto, StringComparison.Ordinal);
    }
}
