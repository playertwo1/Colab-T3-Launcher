using CentralColab.App.Paginas;
using CentralColab.App.Servicos;
using CentralColab.Core.Adaptador;
using CentralColab.Core.Consumo;
using CentralColab.Core.Diagnostico;
using CentralColab.Core.Perfis;
using CentralColab.Core.Processos;
using CentralColab.Core.Status;

namespace CentralColab.App.Tests;

internal sealed class AdaptadorFalso : IColabAdaptador
{
    public bool InicioEmAndamento { get; set; }
    public int ChamadasIniciar { get; private set; }
    public int ChamadasCancelar { get; private set; }
    public int ChamadasParar { get; private set; }
    public int ChamadasStatus { get; private set; }
    public int ChamadasConsumo { get; private set; }

    public Func<PerfilColab, Action<string>?, Action<string?>?, CancellationToken, Task<ResultadoIniciar>>? AoIniciar { get; set; }
    public Func<CancellationToken, Task<ResultadoCancelarReserva>>? AoCancelar { get; set; }
    public Func<CancellationToken, Task<ResultadoParar>>? AoParar { get; set; }
    public Func<CancellationToken, Task<ResultadoOperacaoStatus>>? AoConsultarStatus { get; set; }
    public Func<CancellationToken, Task<LeituraConsumo>>? AoConsultarConsumo { get; set; }

    public Task<ResultadoOperacaoStatus> ConsultarStatusAsync(CancellationToken cancellationToken = default)
    {
        ChamadasStatus++;
        if (AoConsultarStatus is not null)
        {
            return AoConsultarStatus(cancellationToken);
        }

        return Task.FromResult(new ResultadoOperacaoStatus(
            Sucesso: true,
            Status: CriarStatus(sessaoListada: false, estadoBruto: "stopped"),
            ResultadoProcesso: new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, [], []),
            Mensagem: "Status consultado: Parada."));
    }

    public Task<ResultadoIniciar> IniciarAsync(
        PerfilColab perfil,
        Action<string>? aoReceberLinha = null,
        Action<string?>? aoMudarFase = null,
        CancellationToken cancellationToken = default)
    {
        ChamadasIniciar++;
        if (AoIniciar is not null)
        {
            return AoIniciar(perfil, aoReceberLinha, aoMudarFase, cancellationToken);
        }

        aoMudarFase?.Invoke("VM pronta");
        return Task.FromResult(new ResultadoIniciar(
            Sucesso: true,
            JaEmAndamento: false,
            Cancelada: false,
            FaseFinal: "VM pronta",
            ResultadoProcesso: new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, [], []),
            Mensagem: $"Perfil {perfil.Nome} iniciado com sucesso."));
    }

    public Task<ResultadoCancelarReserva> CancelarReservaAsync(CancellationToken cancellationToken = default)
    {
        ChamadasCancelar++;
        if (AoCancelar is not null)
        {
            return AoCancelar(cancellationToken);
        }

        return Task.FromResult(new ResultadoCancelarReserva(true, "Cancelamento solicitado."));
    }

    public Task<ResultadoParar> PararAsync(CancellationToken cancellationToken = default)
    {
        ChamadasParar++;
        if (AoParar is not null)
        {
            return AoParar(cancellationToken);
        }

        return Task.FromResult(new ResultadoParar(
            Confirmada: true,
            StatusPosterior: CriarStatus(sessaoListada: false, estadoBruto: "stopped"),
            ResultadoProcesso: new ResultadoProcesso(EstadoExecucaoProcesso.Concluido, 0, [], []),
            Mensagem: "Parada confirmada."));
    }

    public Task<LeituraConsumo> ConsultarConsumoAsync(CancellationToken cancellationToken = default)
    {
        ChamadasConsumo++;
        if (AoConsultarConsumo is not null)
        {
            return AoConsultarConsumo(cancellationToken);
        }

        return Task.FromResult(new LeituraConsumo(
            EstadoConsumo.Disponivel,
            Saldo: 100.5m,
            TaxaHoraria: 2.0m,
            AtribuicoesAtivas: 1,
            LidaEmUtc: DateTimeOffset.UtcNow,
            Mensagem: null,
            Avisos: []));
    }

    public static StatusColab CriarStatus(
        bool? sessaoListada,
        string? estadoBruto,
        string? gpuReal = null,
        int? vramMib = null,
        string? ollama = null)
    {
        return new StatusColab(
            SessaoRegistrada: sessaoListada,
            SessaoListada: sessaoListada,
            EstadoBruto: estadoBruto,
            IndicePerfil: 1,
            Perfil: "Gemma 4 26B Q4 / L4",
            Modelo: "gemma4:26b-a4b-it-q4_K_M",
            GpuSolicitada: "L4",
            GpuReal: gpuReal,
            VramTotalMib: vramMib,
            ProcessadorOllama: ollama,
            StatusTelemetria: "ok",
            ApiWindowsAcessivel: sessaoListada == true,
            UltimaLeitura: DateTimeOffset.UtcNow,
            Fase: estadoBruto,
            Consumo: null);
    }
}

internal sealed class ServicoDialogoFalso : IServicoDialogo
{
    public bool RespostaConfirmar { get; set; } = true;
    public EscolhaFechamento RespostaFechar { get; set; } = EscolhaFechamento.Voltar;
    public List<(string Titulo, string Mensagem)> Confirmacoes { get; } = [];
    public List<(string Titulo, string Mensagem)> Erros { get; } = [];

    public bool ConfirmarAcao(string titulo, string mensagem, string rotuloConfirmar = "Confirmar", string rotuloCancelar = "Cancelar")
    {
        Confirmacoes.Add((titulo, mensagem));
        return RespostaConfirmar;
    }

    public EscolhaFechamento PerguntarAoFechar(string mensagem) => RespostaFechar;

    public void InformarErro(string titulo, string mensagem)
    {
        Erros.Add((titulo, mensagem));
    }

    public bool AbrirConfigurarOpenCode(string pastaLauncher, out string? erro)
    {
        erro = null;
        return true;
    }

    public bool AbrirCentralAntiga(string pastaLauncher, out string? erro)
    {
        erro = null;
        return true;
    }
}

internal sealed class VerificadorFalso(IReadOnlyList<ItemDiagnostico> itens) : IVerificadorDiagnostico
{
    public Task<IReadOnlyList<ItemDiagnostico>> VerificarAsync(CancellationToken cancellationToken = default)
        => Task.FromResult(itens);
}

internal sealed class ServicoSistemaFalso : IServicoSistema
{
    public List<Uri> Urls { get; } = [];
    public List<string> Pastas { get; } = [];
    public string? PastaEscolhida { get; set; }
    public string? Erro { get; set; }

    public bool AbrirUrl(Uri url, out string? erro)
    {
        Urls.Add(url);
        erro = Erro;
        return erro is null;
    }

    public bool AbrirPasta(string pasta, out string? erro)
    {
        Pastas.Add(pasta);
        erro = Erro;
        return erro is null;
    }

    public string? EscolherPasta(string titulo, string? pastaInicial = null) => PastaEscolhida;
}
