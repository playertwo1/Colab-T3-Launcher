using System.Windows;
using System.Windows.Automation;

namespace CentralColab.App.Janelas;

public partial class DialogoConfirmacao : Window
{
    public DialogoConfirmacao(string titulo, string mensagem, string rotuloConfirmar, string rotuloCancelar)
    {
        InitializeComponent();
        Title = titulo;
        TextoTitulo.Text = titulo;
        TextoMensagem.Text = mensagem;
        BotaoConfirmar.Content = rotuloConfirmar;
        BotaoCancelar.Content = rotuloCancelar;
        AutomationProperties.SetName(BotaoConfirmar, rotuloConfirmar);
        AutomationProperties.SetName(BotaoCancelar, rotuloCancelar);
    }

    private void AoConfirmar(object sender, RoutedEventArgs e)
    {
        DialogResult = true;
    }

    private void AoCancelar(object sender, RoutedEventArgs e)
    {
        DialogResult = false;
    }
}
