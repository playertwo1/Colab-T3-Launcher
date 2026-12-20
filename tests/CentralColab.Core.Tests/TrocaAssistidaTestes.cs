using CentralColab.Core.Processos;
using CentralColab.Core.Sessao;
using CentralColab.Core.Vm;
using Xunit;

namespace CentralColab.Core.Tests;

public sealed class TrocaAssistidaTestes
{
    private const string Vazia = "[colab] No active sessions.";
    private const string Endpoint = "gpu-l4-s-abc123";
    private static readonly DateTimeOffset Agora = new(2026, 12, 20, 12, 0, 0, TimeSpan.Zero);

    private static LeituraEstadoVm Leitura(SituacaoEstadoVm situacao, string fase = "encerrado", bool? telegram = false) => new(
        situacao,
        new EstadoVm("opencode", "g1", Agora, Agora, fase)
        {
            Servicos = telegram is { } t ? new Dictionary<string, bool> { ["telegram"] = t } : null
        },
        TimeSpan.Zero,
        "leitura de teste");

    private static async Task<EstadoTrocaVmPersistido> TrocarAsync(
        LeituraEstadoVm leitura,
        ControleFalso controle,
        ModalidadeVm origem = ModalidadeVm.OpenCode,
        VinculoSessao? vinculo = null,
        Func<CancellationToken, Task<bool>>? confirmar = null)
    {
        var passos = new PassosTrocaAssistida(origem, () => leitura, controle, () => vinculo, confirmar);
        return await new MaquinaTrocaVm(passos).IniciarAsync(
            origem, origem == ModalidadeVm.OpenCode ? ModalidadeVm.Midia : ModalidadeVm.OpenCode);
    }

    [Fact]
    public async Task Libera_quando_o_notebook_encerrou_e_o_colab_nao_lista_sessao()
    {
        var controle = new ControleFalso(Vazia);
        var fim = await TrocarAsync(Leitura(SituacaoEstadoVm.Encerrada), controle);

        Assert.True(fim.NovaReservaLiberada);
        Assert.Equal(0, controle.Paradas);
    }

    [Theory]
    [InlineData(SituacaoEstadoVm.Recente, "pronto")]
    [InlineData(SituacaoEstadoVm.SemSinalRecente, "pronto")]
    [InlineData(SituacaoEstadoVm.Ausente, "pronto")]
    [InlineData(SituacaoEstadoVm.Ilegivel, "pronto")]
    public async Task Lista_vazia_sozinha_nao_prova_que_a_vm_do_navegador_acabou(SituacaoEstadoVm situacao, string fase)
    {
        var controle = new ControleFalso(Vazia);
        var fim = await TrocarAsync(Leitura(situacao, fase), controle, confirmar: _ => Task.FromResult(true));

        Assert.Equal(EstadoPassoTroca.Interrompida, fim.EstadoAtual);
        Assert.False(fim.NovaReservaLiberada);
        Assert.Equal(0, controle.Paradas);
    }

    [Fact]
    public async Task Conversao_em_andamento_interrompe_a_troca()
    {
        var fim = await TrocarAsync(
            Leitura(SituacaoEstadoVm.Recente, "convertendo"), new ControleFalso(Vazia), ModalidadeVm.Midia);

        Assert.Equal(EstadoPassoTroca.AguardandoFimLoteOuCheckpoint, fim.ProximoPasso);
        Assert.False(fim.NovaReservaLiberada);
    }

    [Theory]
    [InlineData(true)]
    [InlineData(null)]
    public async Task Bot_ligado_ou_desconhecido_impede_a_troca(bool? telegram)
    {
        var fim = await TrocarAsync(Leitura(SituacaoEstadoVm.Encerrada, telegram: telegram), new ControleFalso(Vazia));

        Assert.Equal(EstadoPassoTroca.ParandoPonteTelegram, fim.ProximoPasso);
        Assert.False(fim.NovaReservaLiberada);
    }

    [Theory]
    [InlineData(false, false)]
    [InlineData(true, true)]
    public async Task Consulta_sem_resposta_so_libera_com_confirmacao_da_pessoa(bool confirma, bool libera)
    {
        var perguntas = 0;
        var fim = await TrocarAsync(
            Leitura(SituacaoEstadoVm.Encerrada),
            new ControleFalso("precisa entrar na conta"),
            confirmar: _ => { perguntas++; return Task.FromResult(confirma); });

        Assert.Equal(libera, fim.NovaReservaLiberada);
        Assert.Equal(1, perguntas);
    }

    [Fact]
    public async Task Outra_sessao_ativa_bloqueia_e_nunca_e_parada()
    {
        var controle = new ControleFalso($"[outra] {Endpoint} | Hardware: L4 | Shape: STANDARD | Variant: GPU");
        var vinculo = VinculoSessao.Criar(ModalidadeVm.OpenCode, OrigemVinculoSessao.Cli, Agora, "gpu-l4-s-diferente", nomeSessao: "outra");
        Assert.Single((await controle.ConsultarAsync()).Sessoes);

        var fim = await TrocarAsync(Leitura(SituacaoEstadoVm.Encerrada), controle, vinculo: vinculo, confirmar: _ => Task.FromResult(true));

        Assert.Equal(0, controle.Paradas);
        Assert.False(fim.NovaReservaLiberada);
    }

    [Fact]
    public async Task Parada_usa_apenas_o_endereco_vinculado_como_argumento_literal()
    {
        var executor = new ExecutorProcessoFalso();
        await new ControleSessaoColab(executor).PararVinculadaAsync(Vinculada(Endpoint));

        Assert.Equal(
            ["-d", "Ubuntu", "-e", "bash", "-lc", "exec colab \"$@\"", "colab", "stop", "-s", Endpoint],
            Assert.Single(executor.Requisicoes).Argumentos);
    }

    [Theory]
    [InlineData("--all")]
    [InlineData("a;reboot")]
    [InlineData("a b")]
    public async Task Endereco_suspeito_nunca_chega_a_cli(string endpoint)
    {
        var executor = new ExecutorProcessoFalso();

        await Assert.ThrowsAsync<InvalidOperationException>(
            () => new ControleSessaoColab(executor).PararVinculadaAsync(Vinculada(endpoint)));
        Assert.Empty(executor.Requisicoes);
    }

    private static ResultadoCorrelacaoSessao Vinculada(string endpoint) => new(
        EstadoCorrelacaoSessao.Vinculada,
        new SessaoColabListada("s", endpoint, "L4", "STANDARD", "GPU", null),
        PermiteParar: true,
        Mensagem: "");

    private sealed class ControleFalso(string saida) : IControleSessao
    {
        public int Paradas { get; private set; }

        public Task<ResultadoConsultaSessoes> ConsultarAsync(CancellationToken cancellationToken = default) =>
            Task.FromResult(AnalisadorSessoesColab.AnalisarLinhas([saida]));

        public Task<ResultadoProcesso> PararVinculadaAsync(ResultadoCorrelacaoSessao correlacao, CancellationToken cancellationToken = default)
        {
            Paradas++;
            return Task.FromResult(new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, [], []));
        }
    }
}
