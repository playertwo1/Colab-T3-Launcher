using CentralColab.App.Servicos;
using CentralColab.Core.Adaptador;
using CentralColab.Core.Consumo;
using CentralColab.Core.Diagnostico;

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
    public bool ModoCaptura { get; init; }
}

public sealed record PaginasCriadas(
    IReadOnlyList<Pagina> Principais,
    IReadOnlyList<Pagina> Rodape,
    VisaoGeralViewModel VisaoGeral,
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

        var openCode = new PaginaEmBreveViewModel(
            nome: "OpenCode",
            icone: "\uE756",
            subtitulo: "Execução e estado do ambiente de linha de comando",
            slug: "opencode");

        var midiaAv1 = new PaginaEmBreveViewModel(
            nome: "Mídia AV1",
            icone: "\uE768",
            subtitulo: "Preparo e acompanhamento de tarefas de mídia em AV1",
            slug: "midia-av1");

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
            Principais: [visaoGeral, googleDrive, consumo, openCode, midiaAv1, t3Code, diagnostico],
            Rodape: [compatibilidade, configuracoes],
            VisaoGeral: visaoGeral,
            Compatibilidade: compatibilidade,
            Consumo: consumo,
            Diagnostico: diagnostico,
            Sessao: sessao);
    }
}
