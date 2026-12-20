using CentralColab.App.Paginas;
using CentralColab.App.Servicos;
using CentralColab.Core.Consumo;
using CentralColab.Core.Diagnostico;
using CentralColab.Core.Midia;
using CentralColab.Core.Processos;
using CentralColab.Core.Sessao;
using CentralColab.Core.Vm;
using Xunit;

namespace CentralColab.App.Tests;

internal sealed class ExecutorProcessoFalso : IExecutorProcesso
{
    public int Chamadas { get; private set; }
    public RequisicaoProcesso? UltimaRequisicao { get; private set; }
    public Func<RequisicaoProcesso, CancellationToken, Task<ResultadoProcesso>>? AoExecutar { get; set; }

    public Task<ResultadoProcesso> ExecutarAsync(RequisicaoProcesso requisicao, CancellationToken cancellationToken = default)
    {
        Chamadas++;
        UltimaRequisicao = requisicao;
        if (AoExecutar is not null)
        {
            return AoExecutar(requisicao, cancellationToken);
        }

        return Task.FromResult(new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, [], []));
    }

    public IProcessoEmExecucao Iniciar(RequisicaoProcesso requisicao) =>
        throw new NotSupportedException();
}

internal sealed class AreaTransferenciaFalsa : IServicoAreaTransferencia
{
    public List<string> Copiados { get; } = [];
    public string? Erro { get; set; }

    public bool CopiarTexto(string texto, out string? erro)
    {
        Copiados.Add(texto);
        erro = Erro;
        return erro is null;
    }
}

internal sealed class SalvarArquivoFalso : IServicoSalvarArquivo
{
    public string? CaminhoEscolhido { get; set; }
    public string? UltimoCaminhoGravado { get; private set; }
    public string? UltimoConteudoGravado { get; private set; }
    public int ChamadasGravar { get; private set; }
    public string? ErroGravar { get; set; }

    public string? EscolherDestinoSalvar(string titulo, string nomePadrao, string filtro, string extensaoPadrao) =>
        CaminhoEscolhido;

    public bool GravarTexto(string caminho, string conteudo, out string? erro)
    {
        ChamadasGravar++;
        UltimoCaminhoGravado = caminho;
        UltimoConteudoGravado = conteudo;
        erro = ErroGravar;
        return erro is null;
    }
}

internal sealed class RelogioFixo(DateTimeOffset agora) : TimeProvider
{
    public override DateTimeOffset GetUtcNow() => agora;
}

public sealed class T3CodeVisaoDiagnosticoTests
{
    private static readonly ResultadoLocalizacaoLauncher LauncherOk =
        new(true, @"C:\fake\launcher", null);

    private static readonly ResultadoLocalizacaoLauncher LauncherAusente =
        new(false, null, "Launcher não encontrado.");

    [Fact]
    public async Task T3Code_EstadoInicialEModoCaptura_NaoExecutaNada()
    {
        var executor = new ExecutorProcessoFalso();
        var area = new AreaTransferenciaFalsa();
        using var vm = new T3CodeViewModel(LauncherOk, executor, area, modoCaptura: true);

        Assert.False(vm.ComandoTestarConexao.CanExecute(null));
        Assert.False(vm.ComandoCopiarComando.CanExecute(null));
        Assert.False(vm.ComandoCopiarArgumentos.CanExecute(null));
        Assert.Equal("Ainda não verificado", vm.ResumoParaVisaoGeral);
        Assert.Equal(EstadoItem.Desconhecido, vm.EstadoParaVisaoGeral);
        Assert.Equal(3, vm.Itens.Count);
        Assert.All(vm.Itens, i => Assert.Equal(EstadoItem.Desconhecido, i.Estado));

        await vm.TestarConexaoAsync();
        vm.CopiarComando();
        vm.CopiarArgumentos();

        Assert.Equal(0, executor.Chamadas);
        Assert.Empty(area.Copiados);
    }

    [Fact]
    public async Task T3Code_SucessoComPainelAtivo_AtualizaResumoEFormasDeUso()
    {
        const string json = """{"ferramentas":["central_estado","opencode_enviar","opencode_situacao","opencode_cancelar","tarefa_criar","tarefa_resultado"],"estado":{"opencode":{"situacao":"recente","painel_url":"https://vm.exemplo.ts.net"},"midia":{"situacao":"ausente"}},"aviso":null}""";
        var executor = new ExecutorProcessoFalso
        {
            AoExecutar = (_, _) => Task.FromResult(new ResultadoProcesso(
                EstadoExecucaoProcesso.Concluido,
                0,
                ["baixando dependências...", json],
                []))
        };
        using var vm = new T3CodeViewModel(LauncherOk, executor, new AreaTransferenciaFalsa());

        await vm.TestarConexaoAsync();

        Assert.Equal(1, executor.Chamadas);
        Assert.Equal("uv", executor.UltimaRequisicao?.Executavel);
        Assert.Equal(TimeSpan.FromSeconds(120), executor.UltimaRequisicao?.TempoLimite);
        Assert.Contains("--conferir", executor.UltimaRequisicao!.Argumentos);

        Assert.Equal(EstadoItem.Ok, vm.Aviso?.Estado);
        Assert.Contains("Ponte respondeu com 6 ferramentas", vm.Aviso?.Texto, StringComparison.Ordinal);
        Assert.Equal(EstadoItem.Ok, vm.EstadoParaVisaoGeral);
        Assert.Equal(EstadoItem.Ok, vm.ItemVerEstado.Estado);
        Assert.Equal(EstadoItem.Ok, vm.ItemConversarOpenCode.Estado);
        Assert.Equal(EstadoItem.Ok, vm.ItemTarefaArquivo.Estado);
    }

    [Fact]
    public async Task T3Code_SucessoComAvisoEEstadoNulo_MostraAtencaoEFormasIndisponiveis()
    {
        const string json = """{"ferramentas":["central_estado","opencode_enviar","opencode_situacao","opencode_cancelar","tarefa_criar","tarefa_resultado"],"estado":null,"aviso":"Escolha a pasta do Google Drive."}""";
        var executor = new ExecutorProcessoFalso
        {
            AoExecutar = (_, _) => Task.FromResult(new ResultadoProcesso(
                EstadoExecucaoProcesso.Concluido,
                0,
                [json],
                []))
        };
        using var vm = new T3CodeViewModel(LauncherOk, executor, new AreaTransferenciaFalsa());

        await vm.TestarConexaoAsync();

        Assert.Equal(EstadoItem.Atencao, vm.Aviso?.Estado);
        Assert.Contains("Ponte respondeu com 6 ferramentas", vm.Aviso?.Texto, StringComparison.Ordinal);
        Assert.Contains("Escolha a pasta do Google Drive.", vm.Aviso?.Texto, StringComparison.Ordinal);
        Assert.Equal(EstadoItem.Atencao, vm.EstadoParaVisaoGeral);
        Assert.Equal(EstadoItem.Atencao, vm.ItemVerEstado.Estado);
        Assert.Equal(EstadoItem.Atencao, vm.ItemConversarOpenCode.Estado);
        Assert.Equal(EstadoItem.Atencao, vm.ItemTarefaArquivo.Estado);
    }

    [Theory]
    [InlineData("recente", "")]
    [InlineData("sem_sinal_recente", "https://vm.exemplo.ts.net")]
    [InlineData("ausente", "")]
    [InlineData("encerrada", "https://vm.exemplo.ts.net")]
    [InlineData("ilegivel", "")]
    public async Task T3Code_OpenCodeSemSinalOuSemPainel_ConversaFicaEmAtencao(string situacao, string painelUrl)
    {
        var json = $$$"""{"ferramentas":["central_estado"],"estado":{"opencode":{"situacao":"{{{situacao}}}","painel_url":"{{{painelUrl}}}"},"midia":{"situacao":"ausente"}},"aviso":null}""";
        var executor = new ExecutorProcessoFalso
        {
            AoExecutar = (_, _) => Task.FromResult(new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, [json], []))
        };
        using var vm = new T3CodeViewModel(LauncherOk, executor, new AreaTransferenciaFalsa());

        await vm.TestarConexaoAsync();

        Assert.Equal(EstadoItem.Ok, vm.ItemVerEstado.Estado);
        Assert.Equal(EstadoItem.Ok, vm.ItemTarefaArquivo.Estado);
        Assert.Equal(EstadoItem.Atencao, vm.ItemConversarOpenCode.Estado);
    }

    [Fact]
    public async Task T3Code_UvAusente_OrientaWinget()
    {
        var executor = new ExecutorProcessoFalso
        {
            AoExecutar = (_, _) => Task.FromResult(new ResultadoProcesso(
                EstadoExecucaoProcesso.ExecutavelAusente, null, [], [], "uv não encontrado"))
        };
        using var vm = new T3CodeViewModel(LauncherOk, executor, new AreaTransferenciaFalsa());

        await vm.TestarConexaoAsync();

        Assert.Equal(EstadoItem.Erro, vm.Aviso?.Estado);
        Assert.Contains("winget install astral-sh.uv", vm.Aviso?.Texto, StringComparison.Ordinal);
        Assert.Equal(EstadoItem.Erro, vm.EstadoParaVisaoGeral);
    }

    [Fact]
    public async Task T3Code_TempoEsgotadoECodigoDiferenteDeZeroEJsonInvalido_ExibemErro()
    {
        var executor = new ExecutorProcessoFalso();
        using var vm = new T3CodeViewModel(LauncherOk, executor, new AreaTransferenciaFalsa());

        executor.AoExecutar = (_, _) => Task.FromResult(new ResultadoProcesso(EstadoExecucaoProcesso.TempoEsgotado, null, [], []));
        await vm.TestarConexaoAsync();
        Assert.Equal(EstadoItem.Erro, vm.Aviso?.Estado);
        Assert.Contains("120 segundos", vm.Aviso?.Texto, StringComparison.Ordinal);

        executor.AoExecutar = (_, _) => Task.FromResult(new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 2, ["""{"ferramentas":["a"]}"""], []));
        await vm.TestarConexaoAsync();
        Assert.Equal(EstadoItem.Erro, vm.Aviso?.Estado);
        Assert.Contains("código 2", vm.Aviso?.Texto, StringComparison.Ordinal);

        executor.AoExecutar = (_, _) => Task.FromResult(new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, ["não é json"], []));
        await vm.TestarConexaoAsync();
        Assert.Equal(EstadoItem.Erro, vm.Aviso?.Estado);
        Assert.Contains("JSON válido", vm.Aviso?.Texto, StringComparison.Ordinal);

        executor.AoExecutar = (_, _) => Task.FromResult(new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, ["""{"ferramentas":[]}"""], []));
        await vm.TestarConexaoAsync();
        Assert.Equal(EstadoItem.Erro, vm.Aviso?.Estado);
    }

    [Fact]
    public async Task T3Code_CliqueDuploBloqueadoECancelamentoFunciona()
    {
        var tcs = new TaskCompletionSource<ResultadoProcesso>();
        var executor = new ExecutorProcessoFalso
        {
            AoExecutar = async (_, ct) =>
            {
                using var registro = ct.Register(() => tcs.TrySetCanceled(ct));
                return await tcs.Task.ConfigureAwait(false);
            }
        };
        using var vm = new T3CodeViewModel(LauncherOk, executor, new AreaTransferenciaFalsa());

        var primeira = vm.TestarConexaoAsync();
        var segunda = vm.TestarConexaoAsync();

        Assert.Equal(1, executor.Chamadas);
        Assert.False(vm.ComandoTestarConexao.CanExecute(null));
        Assert.True(vm.ComandoCancelarTeste.CanExecute(null));

        vm.CancelarTeste();
        await Task.WhenAll(primeira, segunda);

        Assert.Equal(EstadoItem.Atencao, vm.Aviso?.Estado);
        Assert.Contains("cancelado", vm.Aviso?.Texto, StringComparison.OrdinalIgnoreCase);
    }

    [Fact]
    public void T3Code_CopiarComandoEArgumentos_UsaAreaDeTransferencia()
    {
        var area = new AreaTransferenciaFalsa();
        using var vm = new T3CodeViewModel(LauncherOk, new ExecutorProcessoFalso(), area);

        vm.CopiarComando();
        vm.CopiarArgumentos();

        Assert.Equal(["uv", @"run --script ""C:\fake\launcher\central_mcp.py"""], area.Copiados);
        Assert.Equal(EstadoItem.Ok, vm.Aviso?.Estado);

        area.Erro = "Falha simulada";
        vm.CopiarComando();
        Assert.Equal(EstadoItem.Erro, vm.Aviso?.Estado);
    }

    [Fact]
    public void T3Code_LauncherAusente_DesabilitaTesteEArgumentos()
    {
        using var vm = new T3CodeViewModel(LauncherAusente, new ExecutorProcessoFalso(), new AreaTransferenciaFalsa());

        Assert.False(vm.ScriptLocalizado);
        Assert.False(vm.ComandoTestarConexao.CanExecute(null));
        Assert.False(vm.ComandoCopiarArgumentos.CanExecute(null));
    }

    [Fact]
    public async Task VisaoGeral_MostraResumosReaisENavegaSemDispararProcessos()
    {
        var executor = new ExecutorProcessoFalso
        {
            AoExecutar = (_, _) => Task.FromResult(new ResultadoProcesso(
                EstadoExecucaoProcesso.Concluido,
                0,
                ["""{"ferramentas":["a","b","c","d","e","f"],"estado":{"opencode":{"situacao":"recente","painel_url":"https://vm.exemplo.ts.net"}},"aviso":null}"""],
                []))
        };
        var deps = new DependenciasCentral(
            Adaptador: null,
            Verificador: null,
            MonitorConsumo: new MonitorConsumo(),
            Dialogo: new ServicoDialogoFalso(),
            LocalizacaoLauncher: LauncherOk,
            CaminhoHistoricoConsumo: @"C:\fake\consumo.jsonl",
            HabilitarPollingConsumo: false)
        {
            Executor = executor,
            HabilitarPollingVms = false
        };

        using var principal = new PrincipalViewModel(deps);
        var visao = principal.VisaoGeral;

        Assert.Equal(8, visao.Itens.Count);
        Assert.DoesNotContain(visao.Itens, i => i.Detalhe.Contains("próxima versão", StringComparison.OrdinalIgnoreCase));

        var itemSessao = Assert.Single(visao.Itens, i => i.Titulo == "Sessão");
        var itemDrive = Assert.Single(visao.Itens, i => i.Titulo == "Google Drive");
        var itemOpenCode = Assert.Single(visao.Itens, i => i.Titulo == "OpenCode");
        var itemMidia = Assert.Single(visao.Itens, i => i.Titulo == "Mídia AV1");
        var itemT3 = Assert.Single(visao.Itens, i => i.Titulo == "T3 Code");

        Assert.Equal("Ainda não verificado", itemSessao.Detalhe);
        Assert.Equal("Ainda não verificado", itemDrive.Detalhe);
        Assert.Equal("Ainda não verificado", itemOpenCode.Detalhe);
        Assert.Equal("Ainda não verificado", itemMidia.Detalhe);
        Assert.Equal("Ainda não verificado", itemT3.Detalhe);
        Assert.Equal(0, executor.Chamadas);

        // Navegação pelos botões Abrir.
        itemT3.Abrir!.Execute(null);
        Assert.Same(principal.T3Code, principal.PaginaAtual);

        itemSessao.Abrir!.Execute(null);
        Assert.Same(principal.SessaoVm, principal.PaginaAtual);

        // Atualização reativa do T3 Code.
        await principal.T3Code.TestarConexaoAsync();
        Assert.Equal("Ponte respondeu com 6 ferramentas", itemT3.Detalhe);
        Assert.Equal(EstadoItem.Ok, itemT3.Estado);

        // Atualização reativa do OpenCode e Mídia sem processo novo.
        var openCode = (OpenCodeViewModel)principal.BuscarPorSlug("opencode")!;
        openCode.AplicarLeitura(new LeituraEstadoVm(
            SituacaoEstadoVm.Recente,
            new EstadoVm("opencode", "gen-1", DateTimeOffset.UtcNow, DateTimeOffset.UtcNow, "pronto"),
            TimeSpan.FromSeconds(10),
            "Sinal recente"));
        Assert.Equal(EstadoItem.Ok, itemOpenCode.Estado);
        Assert.Contains("Sinal recente", itemOpenCode.Detalhe, StringComparison.Ordinal);

        var midia = (MidiaViewModel)principal.BuscarPorSlug("midia-av1")!;
        midia.AplicarLeitura(
            new LeituraEstadoVm(
                SituacaoEstadoVm.SemSinalRecente,
                null,
                TimeSpan.FromMinutes(10),
                "Sem sinal recente"),
            new ResultadoRelatorioMidia(
                RelatorioExiste: false,
                RelatorioIlegivel: false,
                ConversaoExiste: false,
                ConversaoIlegivel: false,
                LinhasIlegiveis: 0,
                Resumo: null,
                Itens: [],
                Conversoes: [],
                TotalConvertidos: null,
                TotalFalhas: null,
                TotalSemLegendaPtBr: null,
                TotalConflitos: null,
                EconomiaBytes: null,
                QuantidadeComEconomia: 0,
                Problemas: [],
                Avisos: []));
        Assert.Equal(EstadoItem.Atencao, itemMidia.Estado);

        var drive = (GoogleDriveViewModel)principal.BuscarPorSlug("google-drive")!;
        drive.ItemRaiz.Detalhe = "Pasta legível: G:\\Meu Drive";
        drive.ItemRaiz.Estado = EstadoItem.Ok;
        Assert.Equal(EstadoItem.Ok, itemDrive.Estado);
        Assert.Equal("Pasta legível: G:\\Meu Drive", itemDrive.Detalhe);

        Assert.Equal(1, executor.Chamadas);
    }

    [Fact]
    public void Diagnostico_ExportarCancelado_NaoGravaArquivo()
    {
        var salvar = new SalvarArquivoFalso { CaminhoEscolhido = null };
        var vm = new DiagnosticoViewModel(null, new EstadoSessaoCompartilhado(), salvar);

        Assert.Equal("Exportar diagnóstico", vm.RotuloAcaoSecundaria);
        vm.ExportarDiagnostico();

        Assert.Equal(0, salvar.ChamadasGravar);
    }

    [Fact]
    public async Task Diagnostico_ExportarMascaraDadosSensiveisETrataFalhaDeGravacao()
    {
        var agora = new DateTimeOffset(2026, 12, 20, 17, 45, 0, TimeSpan.Zero);
        var salvar = new SalvarArquivoFalso { CaminhoEscolhido = @"C:\temp\diag.txt" };
        var verificador = new VerificadorFalso(
        [
            new ItemDiagnostico(
                "OpenCode",
                EstadoDiagnostico.Ok,
                @"Pasta C:\Users\rafael\Drive e usuario rafael, email rafael@exemplo.com, painel https://vm-colab.tail1234.ts.net:8443/chat, token abcdefghij1234567890XYZ")
        ]);

        var vm = new DiagnosticoViewModel(
            verificador,
            new EstadoSessaoCompartilhado(),
            salvar,
            perfilUsuario: @"C:\Users\rafael",
            nomeUsuario: "rafael",
            relogio: new RelogioFixo(agora));

        await vm.VerificarAsync();
        vm.ExportarDiagnostico();

        Assert.Equal(1, salvar.ChamadasGravar);
        Assert.Equal(EstadoItem.Ok, vm.Aviso?.Estado);

        var texto = salvar.UltimoConteudoGravado!;
        Assert.Contains("Versão:", texto, StringComparison.Ordinal);
        Assert.Contains("Windows:", texto, StringComparison.Ordinal);
        Assert.Contains("Data UTC: 2026-12-20T17:45:00Z", texto, StringComparison.Ordinal);
        Assert.Contains("%USERPROFILE%\\Drive", texto, StringComparison.Ordinal);
        Assert.Contains("<usuário>", texto, StringComparison.Ordinal);
        Assert.Contains("<email>", texto, StringComparison.Ordinal);
        Assert.Contains("<painel-ts.net>", texto, StringComparison.Ordinal);
        Assert.Contains("<token>", texto, StringComparison.Ordinal);

        Assert.DoesNotContain(@"C:\Users\rafael", texto, StringComparison.OrdinalIgnoreCase);
        Assert.DoesNotContain("rafael@exemplo.com", texto, StringComparison.OrdinalIgnoreCase);
        Assert.DoesNotContain("tail1234.ts.net", texto, StringComparison.OrdinalIgnoreCase);
        Assert.DoesNotContain("abcdefghij1234567890XYZ", texto, StringComparison.Ordinal);

        salvar.ErroGravar = "Disco cheio.";
        vm.ExportarDiagnostico();
        Assert.Equal(EstadoItem.Erro, vm.Aviso?.Estado);
        Assert.Contains("Disco cheio.", vm.Aviso?.Texto, StringComparison.Ordinal);
    }

    [Fact]
    public void Diagnostico_SanitizarTexto_MascaraTokenEstiloTelegram()
    {
        // Formato: ID numérico, ":", depois 35 caracteres [A-Za-z0-9_-]. O segredo é a parte após ":".
        const string token = "123456789:AAF-x_y9Z8w7V6u5T4s3R2q1P0o-n_m-L3k";

        var texto = DiagnosticoViewModel.SanitizarTexto($"bot {token} ativo", null, null);

        Assert.Equal("bot 123456789:<token> ativo", texto);
        Assert.DoesNotContain("AAF-x_y9Z8", texto, StringComparison.Ordinal);
    }

    [Fact]
    public void Diagnostico_SanitizarTexto_MascaraChaveComHifenEDigito_MasNaoPalavraLongaSemDigito()
    {
        const string chave = "sk-proj-Ab3dE5fG7hI9jK1lM3nO5pQ7rS9t";
        const string palavra = "Central-Colab-Launcher-Projeto-Windows";

        var texto = DiagnosticoViewModel.SanitizarTexto($"chave {chave} e {palavra}", null, null);

        Assert.Equal($"chave <token> e {palavra}", texto);
    }

    [Fact]
    public void Diagnostico_SanitizarTexto_MascaraSegredoTelegramSemDigito()
    {
        // Parte secreta de 35 caracteres com "-" e "_", sem nenhum dígito: só o ":" antes autoriza a máscara.
        const string token = "123456789:AAF-x_yZwvUTSrqPon-mLkJihGfEdCbA-zx";

        var texto = DiagnosticoViewModel.SanitizarTexto($"bot {token} ativo", null, null);

        Assert.Equal("bot 123456789:<token> ativo", texto);
        Assert.DoesNotContain("AAF-x_yZwv", texto, StringComparison.Ordinal);
    }

    [Fact]
    public void Diagnostico_SanitizarTexto_PreservaUrlHorarioECaminho()
    {
        const string texto = @"Atualizado 12:34 em https://exemplo.com/painel e em C:\Users\fulano\projetos\Colab-T3-Launcher";

        Assert.Equal(texto, DiagnosticoViewModel.SanitizarTexto(texto, null, null));
    }

    [Fact]
    public void Diagnostico_SanitizarTexto_CaminhoDoProjetoFicaLegivel()
    {
        var texto = DiagnosticoViewModel.SanitizarTexto(
            @"Projeto C:\Users\fulano\projetos\Colab-T3-Launcher",
            @"C:\Users\fulano",
            "fulano");

        Assert.Equal(@"Projeto %USERPROFILE%\projetos\Colab-T3-Launcher", texto);
    }

    [Fact]
    public void T3Code_Subtitulo_DescreveLigacaoAsVms()
    {
        using var vm = new T3CodeViewModel(LauncherOk, new ExecutorProcessoFalso(), new AreaTransferenciaFalsa());

        Assert.Equal("Ligue os agentes do T3 Code às suas VMs", vm.Subtitulo);
    }

    private static PrincipalViewModel CriarPrincipalSemProcessos()
    {
        var deps = new DependenciasCentral(
            Adaptador: null,
            Verificador: null,
            MonitorConsumo: new MonitorConsumo(),
            Dialogo: new ServicoDialogoFalso(),
            LocalizacaoLauncher: LauncherOk,
            CaminhoHistoricoConsumo: @"C:\fake\consumo.jsonl",
            HabilitarPollingConsumo: false)
        {
            Executor = new ExecutorProcessoFalso(),
            HabilitarPollingVms = false
        };

        return new PrincipalViewModel(deps);
    }

    [Fact]
    public void VisaoGeral_GoogleDrive_ErroDeSyncVenceRaizOk()
    {
        using var principal = CriarPrincipalSemProcessos();
        var itemDrive = Assert.Single(principal.VisaoGeral.Itens, i => i.Titulo == "Google Drive");
        var drive = (GoogleDriveViewModel)principal.BuscarPorSlug("google-drive")!;

        drive.ItemRaiz.Detalhe = "Pasta legível";
        drive.ItemRaiz.Estado = EstadoItem.Ok;
        drive.ItemUltimoSync.Detalhe = "Último sync falhou: sem permissão";
        drive.ItemUltimoSync.Estado = EstadoItem.Erro;

        Assert.Equal(EstadoItem.Erro, itemDrive.Estado);
        Assert.Equal("Último sync falhou: sem permissão", itemDrive.Detalhe);
    }

    [Theory]
    [InlineData(EstadoItem.Ok, EstadoItem.Atencao, EstadoItem.Andamento, EstadoItem.Ok, EstadoItem.Atencao, "Cliente")]
    [InlineData(EstadoItem.Andamento, EstadoItem.Ok, EstadoItem.Desconhecido, EstadoItem.Ok, EstadoItem.Andamento, "Raiz")]
    [InlineData(EstadoItem.Desconhecido, EstadoItem.Desconhecido, EstadoItem.Ok, EstadoItem.Desconhecido, EstadoItem.Ok, "Sync")]
    [InlineData(EstadoItem.Ok, EstadoItem.Ok, EstadoItem.Ok, EstadoItem.Erro, EstadoItem.Erro, "Sonda")]
    [InlineData(EstadoItem.Ok, EstadoItem.Ok, EstadoItem.Ok, EstadoItem.Ok, EstadoItem.Ok, "Raiz")]
    public void VisaoGeral_GoogleDrive_EscolhePiorEstadoConhecidoEmEmpateMantemOrdem(
        EstadoItem raiz,
        EstadoItem cliente,
        EstadoItem sync,
        EstadoItem sonda,
        EstadoItem esperado,
        string origem)
    {
        using var principal = CriarPrincipalSemProcessos();
        var itemDrive = Assert.Single(principal.VisaoGeral.Itens, i => i.Titulo == "Google Drive");
        var drive = (GoogleDriveViewModel)principal.BuscarPorSlug("google-drive")!;

        drive.ItemRaiz.Detalhe = "Raiz";
        drive.ItemRaiz.Estado = raiz;
        drive.ItemCliente.Detalhe = "Cliente";
        drive.ItemCliente.Estado = cliente;
        drive.ItemUltimoSync.Detalhe = "Sync";
        drive.ItemUltimoSync.Estado = sync;
        drive.ItemSonda.Detalhe = "Sonda";
        drive.ItemSonda.Estado = sonda;

        Assert.Equal(esperado, itemDrive.Estado);
        Assert.Equal(origem, itemDrive.Detalhe);
    }

    [Fact]
    public void VisaoGeral_GoogleDrive_TodosDesconhecidosContinuamDesconhecidos()
    {
        using var principal = CriarPrincipalSemProcessos();
        var itemDrive = Assert.Single(principal.VisaoGeral.Itens, i => i.Titulo == "Google Drive");

        Assert.Equal(EstadoItem.Desconhecido, itemDrive.Estado);
        Assert.Equal("Ainda não verificado", itemDrive.Detalhe);
    }
}
