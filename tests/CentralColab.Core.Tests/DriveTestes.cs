using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using CentralColab.Core.Drive;
using Xunit;

namespace CentralColab.Core.Tests;

public sealed class DriveTestes : IDisposable
{
    private readonly string _pastaTemp;

    public DriveTestes()
    {
        _pastaTemp = Path.Combine(Path.GetTempPath(), $"central-colab-drive-{Guid.NewGuid():N}");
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
    public void EstadosSeparados_AppAbertoSemVm_PermaneceDesconhecido()
    {
        var estado = EstadoDrive.AvaliarTransferencia(
            vmConectada: false,
            erroDetectado: false,
            pendenciaLocal: false,
            prova: null);

        Assert.Equal(EstadoTransferenciaArquivo.Desconhecido, estado);

        var envioSemProva = EstadoDrive.ConfirmarEnvio(
            gravacaoLocalConcluida: true,
            erroDetectado: false,
            provaRecebimentoVm: null);

        Assert.Equal(EstadoTransferenciaArquivo.Desconhecido, envioSemProva);

        var provaVm = new ProvaTransferencia(
            EmitidaPelaVm: true,
            Sha256: "abc123",
            TamanhoBytes: 10,
            Quando: DateTimeOffset.UtcNow,
            Geracao: "g1",
            Origem: "vm1");

        Assert.Equal(
            EstadoTransferenciaArquivo.RecebidoPelaVm,
            EstadoDrive.AvaliarTransferencia(true, false, false, provaVm));
    }

    [Theory]
    [InlineData((FileAttributes)InspetorAtributosDrive.FileAttributeRecallOnDataAccess)]
    [InlineData((FileAttributes)InspetorAtributosDrive.FileAttributeRecallOnOpen)]
    [InlineData(FileAttributes.Offline)]
    public void InspetorAtributos_PastaOuArquivoOffline_ClassificaSomenteNaNuvemSemAbrir(FileAttributes atributos)
    {
        var provedor = new ProvedorAtributosFalso(existe: true, atributos);

        var resultado = InspetorAtributosDrive.Inspecionar(@"Z:\Meu Drive\arquivo.bin", provedor);

        Assert.Equal(DisponibilidadeLocalArquivo.SomenteNaNuvem, resultado.DisponibilidadeLocal);
        Assert.Equal(EstadoTransferenciaArquivo.Desconhecido, resultado.Transferencia);
        Assert.Equal(1, provedor.ChamadasObterAtributos);
    }

    [Fact]
    public async Task LocalizadorDrive_DriveAusenteEEscolhaUsuarioSumiu_NaoTrocaSozinho()
    {
        var ambiente = new AmbienteDriveFalso(
            unidades: [@"D:\"],
            perfil: @"C:\Users\teste",
            existentes: [@"D:\My Drive"]);

        var localizador = new LocalizadorDrive(ambiente, TimeSpan.FromMilliseconds(200));

        var resultado = await localizador.LocalizarAsync(@"G:\Meu Drive");

        Assert.True(resultado.EscolhaUsuarioPrevaleceu);
        Assert.True(resultado.RaizEscolhidaAusente);
        Assert.Null(resultado.RaizEfetiva);
        Assert.NotEmpty(resultado.Candidatas);
        Assert.Contains("não trocará", resultado.Aviso ?? string.Empty, StringComparison.OrdinalIgnoreCase);
    }

    [Fact]
    public async Task LocalizadorDrive_UnidadeLenta_NaoTravaERetornaOutraCandidata()
    {
        var ambiente = new AmbienteDriveFalso(
            unidades: [@"Z:\", @"H:\"],
            perfil: null,
            existentes: [@"H:\Meu Drive"],
            lentos: [@"Z:\Meu Drive", @"Z:\My Drive"]);

        var localizador = new LocalizadorDrive(ambiente, TimeSpan.FromMilliseconds(60));

        var resultado = await localizador.LocalizarAsync();

        Assert.Equal(@"H:\Meu Drive", resultado.RaizEfetiva);
        Assert.Contains(resultado.Candidatas, c => c.TempoEsgotado && c.Caminho.StartsWith(@"Z:\", StringComparison.Ordinal));
    }

    [Fact]
    public void DestinosDrive_ValidaCaminhosENaoCriaSemPedidoExplicito()
    {
        var destino = DestinosDrive.ResolverDestino(_pastaTemp, DestinoDrive.OpenCodeWorkspace, criarSeAusente: false);

        Assert.True(destino.Valido);
        Assert.False(destino.Criada);
        Assert.Equal(DestinosDrive.UrlMeuDriveWeb, destino.UrlWeb);
        Assert.False(Directory.Exists(destino.CaminhoCompleto));

        var traversal = DestinosDrive.ValidarCaminhoDentroDaRaiz(_pastaTemp, @"..\fora");
        Assert.False(traversal.Valido);

        var absoluto = DestinosDrive.ValidarCaminhoDentroDaRaiz(_pastaTemp, _pastaTemp);
        Assert.False(absoluto.Valido);
    }

    [Fact]
    public void DestinosDrive_JunctionParaForaDaRaiz_Rejeita()
    {
        var raiz = Path.Combine(_pastaTemp, "raiz");
        var fora = Path.Combine(_pastaTemp, "fora");
        Directory.CreateDirectory(raiz);
        Directory.CreateDirectory(fora);

        var opencode = Path.Combine(raiz, "opencode-glimmer-colab");
        Directory.CreateDirectory(opencode);
        var link = Path.Combine(opencode, "workspace");

        try
        {
            Directory.CreateSymbolicLink(link, fora);
        }
        catch (IOException)
        {
            // Se o ambiente não permitir symlink sem privilégio, tenta junction via mklink.
            var psi = new System.Diagnostics.ProcessStartInfo("cmd.exe", $"/c mklink /J \"{link}\" \"{fora}\"")
            {
                CreateNoWindow = true,
                UseShellExecute = false
            };
            using var proc = System.Diagnostics.Process.Start(psi);
            proc?.WaitForExit(5000);
        }

        if (!Directory.Exists(link))
        {
            // Ambiente de teste não permitiu criar nem symlink nem junction.
            return;
        }

        var resultado = DestinosDrive.ResolverDestino(raiz, DestinoDrive.OpenCodeWorkspace, criarSeAusente: false);

        Assert.False(resultado.Valido);
        Assert.Contains("fora da raiz", resultado.MensagemErro ?? string.Empty, StringComparison.OrdinalIgnoreCase);
    }

    [Fact]
    public void SondaDrive_IdInvalido_Rejeita()
    {
        var sonda = new SondaDrive(_pastaTemp);

        Assert.False(SondaDrive.IdValido("../ruim"));
        Assert.False(SondaDrive.IdValido(""));
        Assert.True(SondaDrive.IdValido("sonda_abc-123"));
        Assert.Throws<ArgumentException>(() => sonda.EmitirPedido(TimeSpan.FromSeconds(5), id: "invalido/id"));
    }

    [Fact]
    public void SondaDrive_SondaAntigaOutraGeracaoParcialEConfirmada()
    {
        var inicio = new DateTimeOffset(2026, 12, 20, 12, 0, 0, TimeSpan.Zero);
        var relogio = new RelogioFalso(inicio);
        var sonda = new SondaDrive(_pastaTemp, relogio);

        var ativa = sonda.EmitirPedido(TimeSpan.FromSeconds(30), id: "teste-1", geracaoEsperada: "ger-atual");

        // Resposta ainda ausente -> Aguardando
        Assert.Equal(EstadoSondaDrive.Aguardando, sonda.VerificarResposta(ativa).Estado);

        // Resposta parcial -> Aguardando enquanto dentro do prazo
        File.WriteAllText(ativa.CaminhoResposta, "{\"id\":\"teste-1\"");
        Assert.Equal(EstadoSondaDrive.Aguardando, sonda.VerificarResposta(ativa).Estado);

        // Resposta de um pedido anterior (outro nonce, outro hash) -> Rejeitada
        var antiga = new RespostaSondaDrive(ativa.Pedido.Id, "ger-atual", new string('a', 64), inicio.AddSeconds(2));
        File.WriteAllText(ativa.CaminhoResposta, JsonSerializer.Serialize(antiga));
        var resAntiga = sonda.VerificarResposta(ativa);
        Assert.Equal(EstadoSondaDrive.Rejeitada, resAntiga.Estado);
        Assert.Equal("HashDivergente", resAntiga.MotivoRejeicao);

        // Outra geração -> Rejeitada
        var outraGer = new RespostaSondaDrive(ativa.Pedido.Id, "ger-velha", ativa.Sha256Pedido, inicio.AddSeconds(2));
        File.WriteAllText(ativa.CaminhoResposta, JsonSerializer.Serialize(outraGer));
        var resGer = sonda.VerificarResposta(ativa);
        Assert.Equal(EstadoSondaDrive.Rejeitada, resGer.Estado);
        Assert.Equal("OutraGeracao", resGer.MotivoRejeicao);

        // Válida -> Confirmada
        var valida = new RespostaSondaDrive(ativa.Pedido.Id, "ger-atual", ativa.Sha256Pedido, inicio.AddSeconds(-3)); // relógio da VM atrasado
        File.WriteAllText(ativa.CaminhoResposta, JsonSerializer.Serialize(valida));
        Assert.Equal(EstadoSondaDrive.Confirmada, sonda.VerificarResposta(ativa).Estado);

        // Prazo esgotado com resposta parcial -> SemRetorno
        var ativa2 = sonda.EmitirPedido(TimeSpan.FromSeconds(10), id: "teste-2", geracaoEsperada: "ger-atual");
        var arquivoAlheio = Path.Combine(sonda.DiretorioDiagnostico, "pedido-de-outra-instancia.json");
        File.WriteAllText(arquivoAlheio, "{}");
        File.WriteAllText(ativa2.CaminhoResposta, "{parcial");
        relogio.Avancar(TimeSpan.FromSeconds(11));
        Assert.Equal(EstadoSondaDrive.SemRetorno, sonda.VerificarResposta(ativa2).Estado);

        // Limpa somente os próprios arquivos
        var removidos = sonda.LimparPropriosArquivos();
        Assert.Equal(4, removidos);
        Assert.True(File.Exists(arquivoAlheio));
    }

    [Fact]
    public void LeitorUltimoSync_AusenteParcialERelogioAdiantado()
    {
        var relogio = new RelogioFalso(new DateTimeOffset(2026, 12, 20, 12, 0, 0, TimeSpan.Zero));
        var ausente = LeitorUltimoSync.LerDaRaiz(_pastaTemp, relogio);
        Assert.Equal(EstadoLeituraUltimoSync.Ausente, ausente.Estado);

        var pastaLogs = Path.Combine(_pastaTemp, "opencode-glimmer-colab", "logs");
        Directory.CreateDirectory(pastaLogs);
        var caminho = Path.Combine(pastaLogs, LeitorUltimoSync.NomeArquivo);

        File.WriteAllText(caminho, "{parcial");
        Assert.Equal(EstadoLeituraUltimoSync.Parcial, LeitorUltimoSync.LerDaRaiz(_pastaTemp, relogio).Estado);

        var futuro = relogio.GetUtcNow().AddMinutes(4);
        var json = JsonSerializer.Serialize(new RegistroUltimoSync(futuro, "autosync", "ok", "g2", "tudo certo"));
        File.WriteAllText(caminho, json);

        var adiantado = LeitorUltimoSync.LerDaRaiz(_pastaTemp, relogio);
        Assert.Equal(EstadoLeituraUltimoSync.Ok, adiantado.Estado);
        Assert.True(adiantado.RelogioAdiantado);
        Assert.Equal(TimeSpan.Zero, adiantado.Idade);
    }

    [Fact]
    public async Task VerificadorArquivoDrive_ConfereSha256TamanhoEProgresso()
    {
        var caminho = Path.Combine(_pastaTemp, "payload.bin");
        var dados = Encoding.UTF8.GetBytes("conteudo-de-teste-drive-sha256");
        await File.WriteAllBytesAsync(caminho, dados);
        var sha = Convert.ToHexStringLower(SHA256.HashData(dados));

        var ultimoProgresso = 0L;
        var progresso = new ProgressoInline(p => ultimoProgresso = p.BytesLidos);

        var ok = await VerificadorArquivoDrive.VerificarAsync(caminho, dados.Length, sha, progresso);
        Assert.True(ok.Corresponde);
        Assert.Equal(dados.Length, ultimoProgresso);

        var divergente = await VerificadorArquivoDrive.VerificarAsync(caminho, dados.Length + 1, sha);
        Assert.False(divergente.Corresponde);
        Assert.False(divergente.TamanhoCorresponde);
        Assert.True(divergente.Sha256Corresponde);
    }

    private sealed class ProgressoInline(Action<ProgressoVerificacaoArquivo> acao) : IProgress<ProgressoVerificacaoArquivo>
    {
        public void Report(ProgressoVerificacaoArquivo value) => acao(value);
    }

    private sealed class ProvedorAtributosFalso(bool existe, FileAttributes atributos) : IProvedorAtributosArquivo
    {
        public int ChamadasObterAtributos { get; private set; }
        public bool Existe(string caminho) => existe;

        public FileAttributes ObterAtributos(string caminho)
        {
            ChamadasObterAtributos++;
            return atributos;
        }
    }

    private sealed class AmbienteDriveFalso(
        IReadOnlyList<string> unidades,
        string? perfil,
        IReadOnlyList<string> existentes,
        IReadOnlyList<string>? lentos = null) : IProvedorAmbienteDrive
    {
        private readonly HashSet<string> _existentes = new(existentes, StringComparer.OrdinalIgnoreCase);
        private readonly HashSet<string> _lentos = new(lentos ?? [], StringComparer.OrdinalIgnoreCase);

        public IReadOnlyList<string> ListarRaizesUnidades() => unidades;
        public string? ObterPastaPerfilUsuario() => perfil;

        public bool DiretorioExiste(string caminho)
        {
            if (_lentos.Contains(caminho))
            {
                Thread.Sleep(500);
            }

            return _existentes.Contains(caminho);
        }
    }
}
