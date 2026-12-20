using System.ComponentModel;
using System.Globalization;
using System.IO;
using System.Windows;
using System.Windows.Markup;
using System.Windows.Threading;
using CentralColab.App.Comum;
using CentralColab.App.Paginas;
using CentralColab.App.Servicos;
using CentralColab.Core.Adaptador;
using CentralColab.Core.Ajustes;
using CentralColab.Core.Consumo;
using CentralColab.Core.Diagnostico;
using CentralColab.Core.Processos;
using CentralColab.Core.Sessao;

namespace CentralColab.App;

public partial class App : Application
{
    private InstanciaUnica? _instanciaUnica;
    private PrincipalViewModel? _viewModel;
    private bool _emModoCaptura;

    protected override void OnStartup(StartupEventArgs e)
    {
        ConfigurarCultura();
        ConfigurarTratadoresDeFalha();
        AplicarTemaAtual();
        SystemParameters.StaticPropertyChanged += AoAlterarParametroSistema;

        base.OnStartup(e);

        var caminhoHistorico = Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "CentralColab",
            "consumo.jsonl");

        var localizacaoLauncher = LocalizadorLauncher.Localizar();

        var captura = OpcoesCaptura.TentarLer(e.Args);
        if (captura is not null)
        {
            _emModoCaptura = true;
            var depsCaptura = new DependenciasCentral(
                Adaptador: null,
                Verificador: null,
                MonitorConsumo: new MonitorConsumo(),
                Dialogo: new ServicoDialogoWpf(),
                LocalizacaoLauncher: localizacaoLauncher,
                CaminhoHistoricoConsumo: caminhoHistorico,
                HabilitarPollingConsumo: false)
            {
                ModoCaptura = true
            };

            var vmCaptura = new PrincipalViewModel(depsCaptura);
            _viewModel = vmCaptura;
            var janelaCaptura = new MainWindow(vmCaptura);
            MainWindow = janelaCaptura;
            ModoCaptura.Executar(captura, janelaCaptura, vmCaptura);
            Shutdown(0);
            return;
        }

        _instanciaUnica = new InstanciaUnica("Central Colab");
        if (!_instanciaUnica.EhPrimeira)
        {
            _instanciaUnica.TrazerExistenteParaFrente();
            Shutdown(0);
            return;
        }

        var executor = new ExecutorProcesso();
        IColabAdaptador? adaptador = localizacaoLauncher.Encontrado && !string.IsNullOrWhiteSpace(localizacaoLauncher.Pasta)
            ? new ColabAdaptador(executor, localizacaoLauncher.Pasta)
            : null;
        var verificador = new VerificadorDiagnostico(executor);
        var historico = new HistoricoConsumoJsonl(caminhoHistorico);
        var monitor = new MonitorConsumo(historico: historico);

        var caminhoTroca = Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "CentralColab",
            "troca.json");

        var dependencias = new DependenciasCentral(
            Adaptador: adaptador,
            Verificador: verificador,
            MonitorConsumo: monitor,
            Dialogo: new ServicoDialogoWpf(),
            LocalizacaoLauncher: localizacaoLauncher,
            CaminhoHistoricoConsumo: caminhoHistorico,
            HabilitarPollingConsumo: true)
        {
            Ajustes = new AjustesCompartilhados(new ArmazenamentoAjustes()),
            ControleSessao = new ControleSessaoColab(executor),
            ArmazenamentoTroca = new ArmazenamentoEstadoTrocaArquivo(caminhoTroca),
            Executor = executor
        };

        var vm = new PrincipalViewModel(dependencias);
        _viewModel = vm;
        var janela = new MainWindow(vm);
        MainWindow = janela;
        janela.Show();
    }

    protected override void OnExit(ExitEventArgs e)
    {
        SystemParameters.StaticPropertyChanged -= AoAlterarParametroSistema;
        _viewModel?.Dispose();
        _viewModel = null;
        _instanciaUnica?.Dispose();
        _instanciaUnica = null;
        base.OnExit(e);
    }

    private static void ConfigurarCultura()
    {
        var cultura = CultureInfo.GetCultureInfo("pt-BR");
        CultureInfo.DefaultThreadCurrentCulture = cultura;
        CultureInfo.DefaultThreadCurrentUICulture = cultura;
        FrameworkElement.LanguageProperty.OverrideMetadata(
            typeof(FrameworkElement),
            new FrameworkPropertyMetadata(XmlLanguage.GetLanguage(cultura.IetfLanguageTag)));
    }

    private void ConfigurarTratadoresDeFalha()
    {
        DispatcherUnhandledException += AoFalharDispatcher;
        AppDomain.CurrentDomain.UnhandledException += AoFalharDominio;
        TaskScheduler.UnobservedTaskException += AoFalharTarefa;
    }

    private void AoFalharDispatcher(object sender, DispatcherUnhandledExceptionEventArgs e)
    {
        RegistroFalhas.Registrar("DispatcherUnhandledException", e.Exception);
        e.Handled = true;
        if (!_emModoCaptura)
        {
            RegistroFalhas.AvisarUsuario();
        }
    }

    private void AoFalharDominio(object sender, UnhandledExceptionEventArgs e)
    {
        RegistroFalhas.Registrar("AppDomain.UnhandledException", e.ExceptionObject as Exception);
    }

    private void AoFalharTarefa(object? sender, UnobservedTaskExceptionEventArgs e)
    {
        RegistroFalhas.Registrar("TaskScheduler.UnobservedTaskException", e.Exception);
        e.SetObserved();
    }

    private void AoAlterarParametroSistema(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(SystemParameters.HighContrast))
        {
            Dispatcher.BeginInvoke(AplicarTemaAtual);
        }
    }

    private void AplicarTemaAtual()
    {
        var origem = SystemParameters.HighContrast
            ? "Temas/AltoContraste.xaml"
            : "Temas/TemaClaro.xaml";

        var novoDicionario = new ResourceDictionary
        {
            Source = new Uri(origem, UriKind.Relative)
        };

        var mesclados = Resources.MergedDictionaries;
        if (mesclados.Count > 0)
        {
            mesclados[0] = novoDicionario;
        }
        else
        {
            mesclados.Insert(0, novoDicionario);
        }
    }
}
