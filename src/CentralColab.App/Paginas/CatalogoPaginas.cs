using CentralColab.App.Servicos;
using CentralColab.Core.Adaptador;
using CentralColab.Core.Consumo;
using CentralColab.Core.Diagnostico;
using CentralColab.Core.Sessao;

namespace CentralColab.App.Paginas;

public sealed record DependenciasCentral(
    IColabAdaptador? Adaptador,
    IVerificadorDiagnostico? Verificador,
    MonitorConsumo MonitorConsumo,
    IServicoDialogo Dialogo,
    ResultadoLocalizacaoLauncher LocalizacaoLauncher,
    string CaminhoHistoricoConsumo,
    bool HabilitarPollingConsumo = true,
    Func<TimeSpan, CancellationToken, Task>? AguardarPolling = null)
{
    public AjustesCompartilhados Ajustes { get; init; } = new();
    public IServicoSistema Sistema { get; init; } = new ServicoSistemaWindows();
    public bool HabilitarPollingVms { get; init; } = true;
    public TimeProvider? RelogioVms { get; init; }
    public bool ModoCaptura { get; init; }
    public IControleSessao? ControleSessao { get; init; }
    public IArmazenamentoEstadoTroca? ArmazenamentoTroca { get; init; }
}

public sealed record PaginasCriadas(
    IReadOnlyList<Pagina> Principais,
    IReadOnlyList<Pagina> Rodape,
    VisaoGeralViewModel VisaoGeral,
    SessaoViewModel SessaoVm,
    CompatibilidadeViewModel Compatibilidade,
    ConsumoViewModel Consumo,
    DiagnosticoViewModel Diagnostico,
    EstadoSessaoCompartilhado Sessao);

public static class CatalogoPaginas
{
    public static PaginasCriadas Criar(PrincipalViewModel vm, DependenciasCentral dependencias)
    {
        ArgumentNullException.ThrowIfNull(vm);
        ArgumentNullException.ThrowIfNull(dependencias);

        var sessao = new EstadoSessaoCompartilhado();

        var sessaoVm = new SessaoViewModel(
            ajustes: dependencias.Ajustes,
            sistema: dependencias.Sistema,
            dialogo: dependencias.Dialogo,
            controleSessao: dependencias.ControleSessao,
            armazenamentoTroca: dependencias.ArmazenamentoTroca,
            relogio: dependencias.RelogioVms,
            modoCaptura: dependencias.ModoCaptura);

        var googleDrive = new GoogleDriveViewModel(
            ajustes: dependencias.Ajustes,
            sistema: dependencias.Sistema,
            modoCaptura: dependencias.ModoCaptura);

        var consumo = new ConsumoViewModel(
            adaptador: dependencias.Adaptador,
            monitor: dependencias.MonitorConsumo,
            sessao: sessao,
            habilitarPolling: dependencias.HabilitarPollingConsumo,
            aguardar: dependencias.AguardarPolling,
            ajustes: dependencias.Ajustes);

        var openCode = new OpenCodeViewModel(
            ajustes: dependencias.Ajustes,
            sistema: dependencias.Sistema,
            relogio: dependencias.RelogioVms,
            permitirLeituraDisco: !dependencias.ModoCaptura,
            habilitarPolling: dependencias.HabilitarPollingVms,
            aguardar: dependencias.AguardarPolling);

        var midiaAv1 = new MidiaViewModel(
            ajustes: dependencias.Ajustes,
            sistema: dependencias.Sistema,
            relogio: dependencias.RelogioVms,
            permitirLeituraDisco: !dependencias.ModoCaptura,
            habilitarPolling: dependencias.HabilitarPollingVms,
            aguardar: dependencias.AguardarPolling);

        var t3Code = new PaginaEmBreveViewModel(
            nome: "T3 Code",
            icone: "\uE943",
            subtitulo: "Integração com o ambiente de desenvolvimento T3 Code",
            slug: "t3-code");

        var diagnostico = new DiagnosticoViewModel(
            verificador: dependencias.Verificador,
            sessao: sessao);

        var compatibilidade = new CompatibilidadeViewModel(
            adaptador: dependencias.Adaptador,
            dialogo: dependencias.Dialogo,
            sessao: sessao,
            launcher: dependencias.LocalizacaoLauncher);

        var configuracoes = new ConfiguracoesViewModel(
            localizacaoLauncher: dependencias.LocalizacaoLauncher,
            caminhoHistoricoConsumo: dependencias.CaminhoHistoricoConsumo,
            ajustes: dependencias.Ajustes,
            modoCaptura: dependencias.ModoCaptura);

        var visaoGeral = new VisaoGeralViewModel(
            sessao: sessao,
            navegar: p => vm.SelecionarPagina(p),
            paginaCompatibilidade: compatibilidade,
            paginaConsumo: consumo,
            paginaDiagnostico: diagnostico);

        return new PaginasCriadas(
            Principais: [visaoGeral, sessaoVm, googleDrive, consumo, openCode, midiaAv1, t3Code, diagnostico],
            Rodape: [compatibilidade, configuracoes],
            VisaoGeral: visaoGeral,
            SessaoVm: sessaoVm,
            Compatibilidade: compatibilidade,
            Consumo: consumo,
            Diagnostico: diagnostico,
            Sessao: sessao);
    }
}
