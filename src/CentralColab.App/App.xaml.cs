using System.ComponentModel;
using System.Globalization;
using System.Windows;
using System.Windows.Markup;
using System.Windows.Threading;
using CentralColab.App.Comum;
using CentralColab.App.Paginas;

namespace CentralColab.App;

public partial class App : Application
{
    private InstanciaUnica? _instanciaUnica;
    private bool _emModoCaptura;

    protected override void OnStartup(StartupEventArgs e)
    {
        ConfigurarCultura();
        ConfigurarTratadoresDeFalha();
        AplicarTemaAtual();
        SystemParameters.StaticPropertyChanged += AoAlterarParametroSistema;

        base.OnStartup(e);

        var captura = OpcoesCaptura.TentarLer(e.Args);
        if (captura is not null)
        {
            _emModoCaptura = true;
            var vmCaptura = new PrincipalViewModel();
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

        var vm = new PrincipalViewModel();
        var janela = new MainWindow(vm);
        MainWindow = janela;
        janela.Show();
    }

    protected override void OnExit(ExitEventArgs e)
    {
        SystemParameters.StaticPropertyChanged -= AoAlterarParametroSistema;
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
