using System.ComponentModel;
using System.Windows;
using System.Windows.Media.Animation;
using CentralColab.App.Paginas;

namespace CentralColab.App;

public partial class MainWindow : Window
{
    private readonly PrincipalViewModel _viewModel;
    private bool _fechamentoConfirmado;
    private bool _verificandoFechamento;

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

    protected override async void OnClosing(CancelEventArgs e)
    {
        if (_fechamentoConfirmado || !_viewModel.PrecisaConfirmarFechamento)
        {
            base.OnClosing(e);
            return;
        }

        e.Cancel = true;

        if (_verificandoFechamento)
        {
            return;
        }

        _verificandoFechamento = true;
        try
        {
            var podeFechar = await _viewModel.TentarFecharAsync().ConfigureAwait(true);
            if (podeFechar)
            {
                _fechamentoConfirmado = true;
                Close();
            }
        }
        finally
        {
            _verificandoFechamento = false;
        }
    }

    protected override void OnClosed(EventArgs e)
    {
        _viewModel.PaginaTrocada -= AoTrocarPagina;
        base.OnClosed(e);
    }
}
