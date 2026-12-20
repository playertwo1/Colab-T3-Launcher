using System.ComponentModel;
using System.Runtime.CompilerServices;

namespace CentralColab.App.Comum;

public abstract class Observavel : INotifyPropertyChanged
{
    public event PropertyChangedEventHandler? PropertyChanged;

    protected bool Definir<T>(ref T campo, T valor, [CallerMemberName] string? propriedade = null)
    {
        if (EqualityComparer<T>.Default.Equals(campo, valor))
        {
            return false;
        }

        campo = valor;
        AoAlterar(propriedade);
        return true;
    }

    protected void AoAlterar([CallerMemberName] string? propriedade = null)
    {
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(propriedade));
    }
}
