using CentralColab.Core.Processos;
using CentralColab.Core.Sessao;
using Xunit;

namespace CentralColab.Core.Tests;

public sealed class SessaoTestes : IDisposable
{
    private readonly string _pastaTemp;

    public SessaoTestes()
    {
        _pastaTemp = Path.Combine(Path.GetTempPath(), $"central-colab-sessao-{Guid.NewGuid():N}");
        Directory.CreateDirectory(_pastaTemp);
    }

    public void Dispose()
    {
        if (Directory.Exists(_pastaTemp))
        {
            Directory.Delete(_pastaTemp, recursive: true);
        }
    }

    [Fact]
    public void VinculoSessao_SalvaCarregaELimpa()
    {
        var caminho = Path.Combine(_pastaTemp, "vinculo.json");
        var arm = new ArmazenamentoVinculoSessao(caminho);
        var vinculo = VinculoSessao.Criar(
            ModalidadeVm.OpenCode,
            OrigemVinculoSessao.Cli,
            new DateTimeOffset(2026, 12, 20, 14, 0, 0, TimeSpan.Zero),
            endpointRemoto: "m-s-abc123",
            idRemoto: "id-1",
            nomeSessao: "opencode");

        arm.Salvar(vinculo);
        var lido = arm.Carregar();

        Assert.NotNull(lido);
        Assert.Equal(vinculo.Marcador, lido.Marcador);
        Assert.Equal(ModalidadeVm.OpenCode, lido.Modalidade);
        Assert.Equal("m-s-abc123", lido.EndpointRemoto);

        arm.Limpar();
        Assert.Null(arm.Carregar());
    }

    [Fact]
    public void AnalisadorSessoes_ReconheceFormatosERecusaLinhasInvalidas()
    {
        var comStatus = AnalisadorSessoesColab.AnalisarLinhas(
        [
            "[opencode] m-s-111 | Hardware: L4 | Shape: HIGH_RAM | Variant: GPU | Status: READY",
            "[?] m-s-222 | Hardware: T4 | Shape: STANDARD | Variant: GPU"
        ]);

        Assert.Equal(EstadoConsultaSessoes.Ok, comStatus.Estado);
        Assert.Equal(2, comStatus.Sessoes.Count);
        Assert.Equal("READY", comStatus.Sessoes[0].Status);
        Assert.Equal("?", comStatus.Sessoes[1].Nome);
        Assert.Null(comStatus.Sessoes[1].Status);

        var vazia = AnalisadorSessoesColab.AnalisarLinhas(["No active sessions."]);
        Assert.Equal(EstadoConsultaSessoes.ListaVazia, vazia.Estado);

        // Silêncio não prova que não há sessão.
        Assert.Equal(EstadoConsultaSessoes.Desconhecido, AnalisadorSessoesColab.AnalisarLinhas([]).Estado);

        var linhaEstranha = AnalisadorSessoesColab.AnalisarLinhas(["aviso inesperado do servidor"]);
        Assert.Equal(EstadoConsultaSessoes.Desconhecido, linhaEstranha.Estado);
        Assert.Single(linhaEstranha.LinhasNaoReconhecidas);

        var falha = AnalisadorSessoesColab.AnalisarResultado(
            new ResultadoProcesso(EstadoExecucaoProcesso.TempoEsgotado, null, [], [], "timeout"));
        Assert.Equal(EstadoConsultaSessoes.Desconhecido, falha.Estado);
    }

    [Fact]
    public void Correlacionador_NomeReutilizadoBloqueiaParadaENuncaUsaStopAll()
    {
        var vinculo = VinculoSessao.Criar(
            ModalidadeVm.OpenCode,
            OrigemVinculoSessao.Cli,
            DateTimeOffset.UtcNow,
            endpointRemoto: "m-s-antigo",
            nomeSessao: "opencode");

        var consultaReutilizado = AnalisadorSessoesColab.AnalisarLinhas(
            ["[opencode] m-s-novo | Hardware: L4 | Shape: STANDARD | Variant: GPU | Status: READY"]);

        var corrReutilizado = CorrelacionadorSessao.Correlacionar(vinculo, consultaReutilizado);
        Assert.Equal(EstadoCorrelacaoSessao.NaoVinculada, corrReutilizado.Estado);
        Assert.False(corrReutilizado.PermiteParar);
        Assert.Throws<InvalidOperationException>(() => CorrelacionadorSessao.MontarArgumentosParar(corrReutilizado));

        var consultaOk = AnalisadorSessoesColab.AnalisarLinhas(
            ["[opencode] m-s-antigo | Hardware: L4 | Shape: STANDARD | Variant: GPU | Status: READY"]);

        var corrOk = CorrelacionadorSessao.Correlacionar(vinculo, consultaOk);
        Assert.Equal(EstadoCorrelacaoSessao.Vinculada, corrOk.Estado);
        Assert.True(corrOk.PermiteParar);

        var args = CorrelacionadorSessao.MontarArgumentosParar(corrOk);
        Assert.Equal(["stop", "-s", "m-s-antigo"], args);
        Assert.DoesNotContain("--all", args);
    }

    [Fact]
    public void TravaInicioSessao_DuasInstancias_SegundaBloqueada()
    {
        var nome = $@"Local\CentralColab.Teste.{Guid.NewGuid():N}";
        var trava = new TravaInicioSessao(nome);

        using var primeira = trava.TentarAdquirir(TimeSpan.Zero);
        Assert.True(primeira.Adquirida);
        Assert.False(primeira.RecuperadaDeAbandono);

        using var segunda = trava.TentarAdquirir(TimeSpan.Zero);
        Assert.False(segunda.Adquirida);
    }

    [Fact]
    public void TravaInicioSessao_TravaAbandonada_RecuperadaComSeguranca()
    {
        var nome = $@"Local\CentralColab.Abandonada.{Guid.NewGuid():N}";
        var adquiriu = new ManualResetEventSlim(false);

        var threadQueAbandona = new Thread(() =>
        {
            var mutex = new Mutex(false, nome);
            mutex.WaitOne();
            adquiriu.Set();
            // Encerra a thread propositalmente sem ReleaseMutex para simular crash do processo.
        });
        threadQueAbandona.Start();
        adquiriu.Wait();
        threadQueAbandona.Join();

        var trava = new TravaInicioSessao(nome);
        using var recuperada = trava.TentarAdquirir(TimeSpan.FromSeconds(1));

        Assert.True(recuperada.Adquirida);
        Assert.True(recuperada.RecuperadaDeAbandono);
    }

    [Fact]
    public async Task CoordenadorInicio_L4IndisponivelNaoDisparaSegundaReserva()
    {
        var nome = $@"Local\CentralColab.Coord.{Guid.NewGuid():N}";
        var coordenador = new CoordenadorInicioSessao(new TravaInicioSessao(nome));
        var tentativasInicio = 0;

        var relatorio = await coordenador.TentarIniciarAsync(
            consultarSessoesAsync: _ => Task.FromResult(AnalisadorSessoesColab.AnalisarLinhas(["[colab] No active sessions."])),
            iniciarUmaVezAsync: _ =>
            {
                tentativasInicio++;
                return Task.FromResult((false, "L4 indisponível no momento."));
            });

        Assert.Equal(ResultadoCoordenacaoInicio.FalhaAoIniciar, relatorio.Resultado);
        Assert.Equal(1, tentativasInicio);

        // Consulta desconhecida também bloqueia início.
        var bloqueado = await coordenador.TentarIniciarAsync(
            consultarSessoesAsync: _ => Task.FromResult(
                new ResultadoConsultaSessoes(EstadoConsultaSessoes.Desconhecido, [], [], "rede caiu")),
            iniciarUmaVezAsync: _ =>
            {
                tentativasInicio++;
                return Task.FromResult((true, "não deveria executar"));
            });

        Assert.Equal(ResultadoCoordenacaoInicio.BloqueadaPorConsultaDesconhecida, bloqueado.Resultado);
        Assert.Equal(1, tentativasInicio);
    }

    [Theory]
    [InlineData(0)]
    [InlineData(1)]
    [InlineData(2)]
    [InlineData(3)]
    [InlineData(4)]
    [InlineData(5)]
    public async Task MaquinaTroca_QuedaDeRedeEmCadaPasso_InterrompeSemPularERetoma(int indicePassoFalha)
    {
        var passos = new PassosTrocaFalso { IndiceFalhaUmaVez = indicePassoFalha };
        var caminhoEstado = Path.Combine(_pastaTemp, $"troca-{indicePassoFalha}.json");
        var armazenamento = new ArmazenamentoEstadoTrocaArquivo(caminhoEstado);
        var historico = new List<EstadoPassoTroca>();

        var maquina = new MaquinaTrocaVm(passos, armazenamento);
        maquina.AoProgredir += e => historico.Add(e.EstadoAtual);

        var interrompida = await maquina.IniciarAsync(ModalidadeVm.OpenCode, ModalidadeVm.Midia);

        Assert.Equal(EstadoPassoTroca.Interrompida, interrompida.EstadoAtual);
        Assert.False(interrompida.NovaReservaLiberada);
        Assert.NotEmpty(interrompida.Motivo ?? string.Empty);
        Assert.NotEmpty(interrompida.ProximaAcao ?? string.Empty);
        Assert.Equal(indicePassoFalha, interrompida.PassosConcluidos.Count);
        Assert.Contains(EstadoPassoTroca.Interrompida, historico);

        // Retoma em nova instância simulando reabertura do app.
        var maquinaRetomada = new MaquinaTrocaVm(passos, new ArmazenamentoEstadoTrocaArquivo(caminhoEstado));
        var concluida = await maquinaRetomada.RetomarAsync();

        Assert.Equal(EstadoPassoTroca.Concluida, concluida.EstadoAtual);
        Assert.True(concluida.NovaReservaLiberada);
        Assert.Equal(6, concluida.PassosConcluidos.Count);
    }

    [Fact]
    public async Task MaquinaTroca_RetomarAntesDeEncerrarSalvaDeNovoENaoSobrescrevePendente()
    {
        var passos = new PassosTrocaFalso { IndiceFalhaUmaVez = 3 };
        var maquina = new MaquinaTrocaVm(passos);
        await maquina.IniciarAsync(ModalidadeVm.OpenCode, ModalidadeVm.Midia);

        await Assert.ThrowsAsync<InvalidOperationException>(
            () => maquina.IniciarAsync(ModalidadeVm.OpenCode, ModalidadeVm.Midia));

        await maquina.RetomarAsync();
        Assert.Equal([0, 1, 2, 3, 0, 1, 2, 3, 4, 5], passos.Chamadas);
    }

    [Fact]
    public async Task MaquinaTroca_RetomarDepoisDeEncerrarNaoRepeteEncerramento()
    {
        var passos = new PassosTrocaFalso { IndiceFalhaUmaVez = 4 };
        var maquina = new MaquinaTrocaVm(passos);
        await maquina.IniciarAsync(ModalidadeVm.OpenCode, ModalidadeVm.Midia);
        await maquina.RetomarAsync();
        Assert.Equal([0, 1, 2, 3, 4, 4, 5], passos.Chamadas);
    }

    [Fact]
    public async Task MaquinaTroca_CancelarAntesDoEncerramentoMantemSessao()
    {
        var passos = new PassosTrocaFalso { IndiceFalhaUmaVez = 1 };
        var maquina = new MaquinaTrocaVm(passos);

        var interrompida = await maquina.IniciarAsync(ModalidadeVm.OpenCode, ModalidadeVm.Midia);
        Assert.Equal(EstadoPassoTroca.Interrompida, interrompida.EstadoAtual);

        var cancelada = maquina.CancelarAntesDoEncerramento();
        Assert.Equal(EstadoPassoTroca.Cancelada, cancelada.EstadoAtual);
        Assert.False(cancelada.NovaReservaLiberada);

        // Se já encerrou (índice 4), não permite cancelar.
        var passosPosEncerramento = new PassosTrocaFalso { IndiceFalhaUmaVez = 4 };
        var maquina2 = new MaquinaTrocaVm(passosPosEncerramento);
        await maquina2.IniciarAsync(ModalidadeVm.OpenCode, ModalidadeVm.Midia);
        Assert.Throws<InvalidOperationException>(() => maquina2.CancelarAntesDoEncerramento());
    }

    [Theory]
    [InlineData("https://colab.research.google.com/drive/1AbCdEfGhIjKlMnOpQr", true, "1AbCdEfGhIjKlMnOpQr")]
    [InlineData("https://drive.google.com/file/d/1AbCdEfGhIjKlMnOpQr/view", true, "1AbCdEfGhIjKlMnOpQr")]
    [InlineData("1AbCdEfGhIjKlMnOpQr", true, "1AbCdEfGhIjKlMnOpQr")]
    [InlineData("http://colab.research.google.com/drive/1AbCdEfGhIjKlMnOpQr", false, null)]
    [InlineData("https://evil.example.com/drive/1AbCdEfGhIjKlMnOpQr", false, null)]
    [InlineData("https://user:pass@colab.research.google.com/drive/1AbCdEfGhIjKlMnOpQr", false, null)]
    [InlineData("", false, null)]
    public void ValidadorUrlNotebook_ValidaHostsEsquemaEId(string entrada, bool validoEsperado, string? idEsperado)
    {
        var resultado = ValidadorUrlNotebook.Validar(entrada);

        Assert.Equal(validoEsperado, resultado.Valido);
        Assert.Equal(idEsperado, resultado.IdDrive);
    }

    private sealed class PassosTrocaFalso : IPassosTrocaVm
    {
        private bool _jaFalhou;
        public int? IndiceFalhaUmaVez { get; init; }
        public List<int> Chamadas { get; } = [];

        private Task<ResultadoPassoTroca> ExecutarAsync(int indice, string nome)
        {
            Chamadas.Add(indice);
            if (!_jaFalhou && IndiceFalhaUmaVez == indice)
            {
                _jaFalhou = true;
                return Task.FromResult(ResultadoPassoTroca.Falha(
                    $"Queda de rede no passo {nome}.",
                    "Reconecte e retome a troca."));
            }

            return Task.FromResult(ResultadoPassoTroca.Ok($"{nome} ok."));
        }

        public Task<ResultadoPassoTroca> AguardarFimLoteOuCheckpointAsync(CancellationToken cancellationToken) =>
            ExecutarAsync(0, "checkpoint");

        public Task<ResultadoPassoTroca> SincronizarEConfirmarAsync(CancellationToken cancellationToken) =>
            ExecutarAsync(1, "sync");

        public Task<ResultadoPassoTroca> PararPonteTelegramAsync(CancellationToken cancellationToken) =>
            ExecutarAsync(2, "telegram");

        public Task<ResultadoPassoTroca> EncerrarSessaoAsync(CancellationToken cancellationToken) =>
            ExecutarAsync(3, "encerrar");

        public Task<ResultadoPassoTroca> ConfirmarAusenciaAsync(CancellationToken cancellationToken) =>
            ExecutarAsync(4, "ausencia");

        public Task<ResultadoPassoTroca> LiberarNovaReservaAsync(CancellationToken cancellationToken) =>
            ExecutarAsync(5, "liberar");
    }
}
