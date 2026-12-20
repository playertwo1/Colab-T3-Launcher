using System.Windows;
using System.Windows.Media.Animation;
using CentralColab.App.Paginas;

namespace CentralColab.App;

public partial class MainWindow : Window
{
    private readonly PrincipalViewModel _viewModel;

    public MainWindow(PrincipalViewModel viewModel)
    {
        InitializeComponent();
        _viewModel = viewModel;
        DataContext = viewModel;
        _viewModel.PaginaTrocada += AoTrocarPagina;
    }

    private void AoTrocarPagina(object? sender, bool animar)
    {
        if (!animar || !SystemParameters.ClientAreaAnimation)
        {
            HostPagina.BeginAnimation(OpacityProperty, null);
            HostPagina.Opacity = 1.0;
            return;
        }

        var animacao = new DoubleAnimation
        {
            From = 0.0,
            To = 1.0,
            Duration = TimeSpan.FromMilliseconds(140),
            EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut }
        };

        HostPagina.BeginAnimation(OpacityProperty, animacao);
    }

    protected override void OnClosed(EventArgs e)
    {
        _viewModel.PaginaTrocada -= AoTrocarPagina;
        base.OnClosed(e);
    }
}
