using System.Windows.Input;

namespace CentralColab.App.Comum;

public sealed class Comando : ICommand
{
    private readonly Action _acao;
    private readonly Func<bool>? _podeExecutar;

    public Comando(Action acao, Func<bool>? podeExecutar = null)
    {
        _acao = acao ?? throw new ArgumentNullException(nameof(acao));
        _podeExecutar = podeExecutar;
    }

    public event EventHandler? CanExecuteChanged;

    public bool CanExecute(object? parameter) => _podeExecutar?.Invoke() ?? true;

    public void Execute(object? parameter)
    {
        if (CanExecute(parameter))
        {
            _acao();
        }
    }

    public void AtualizarDisponibilidade() => CanExecuteChanged?.Invoke(this, EventArgs.Empty);
}

public sealed class ComandoAssincrono : ICommand
{
    private readonly Func<Task> _acao;
    private readonly Func<bool>? _podeExecutar;
    private readonly Action<Exception>? _aoFalhar;
    private bool _executando;

    public ComandoAssincrono(
        Func<Task> acao,
        Func<bool>? podeExecutar = null,
        Action<Exception>? aoFalhar = null)
    {
        _acao = acao ?? throw new ArgumentNullException(nameof(acao));
        _podeExecutar = podeExecutar;
        _aoFalhar = aoFalhar;
    }

    public event EventHandler? CanExecuteChanged;

    public bool Executando => _executando;

    public bool CanExecute(object? parameter) => !_executando && (_podeExecutar?.Invoke() ?? true);

    public async void Execute(object? parameter)
    {
        await ExecutarAsync().ConfigureAwait(true);
    }

    public async Task ExecutarAsync()
    {
        if (_executando || !(_podeExecutar?.Invoke() ?? true))
        {
            return;
        }

        _executando = true;
        AtualizarDisponibilidade();

        try
        {
            await _acao().ConfigureAwait(true);
        }
        catch (Exception ex)
        {
            if (_aoFalhar is not null)
            {
                _aoFalhar(ex);
            }
            else
            {
                RegistroFalhas.Registrar("ComandoAssincrono", ex);
            }
        }
        finally
        {
            _executando = false;
            AtualizarDisponibilidade();
        }
    }

    public void AtualizarDisponibilidade() => CanExecuteChanged?.Invoke(this, EventArgs.Empty);
}
