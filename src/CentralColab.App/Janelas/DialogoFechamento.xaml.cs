using System.Windows;
using CentralColab.App.Servicos;

namespace CentralColab.App.Janelas;

public partial class DialogoFechamento : Window
{
    public DialogoFechamento(string mensagem)
    {
        InitializeComponent();
        TextoMensagem.Text = mensagem;
    }

    public EscolhaFechamento Escolha { get; private set; } = EscolhaFechamento.Voltar;

    private void AoEncerrar(object sender, RoutedEventArgs e)
    {
        Escolha = EscolhaFechamento.EncerrarEVerificar;
        DialogResult = true;
    }

    private void AoManter(object sender, RoutedEventArgs e)
    {
        Escolha = EscolhaFechamento.ManterLigada;
        DialogResult = true;
    }

    private void AoVoltar(object sender, RoutedEventArgs e)
    {
        Escolha = EscolhaFechamento.Voltar;
        DialogResult = false;
    }
}
