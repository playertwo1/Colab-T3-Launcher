namespace CentralColab.App.Servicos;

public enum EscolhaFechamento
{
    Voltar,
    ManterLigada,
    EncerrarEVerificar
}

public interface IServicoDialogo
{
    bool ConfirmarAcao(string titulo, string mensagem, string rotuloConfirmar = "Confirmar", string rotuloCancelar = "Cancelar");
    EscolhaFechamento PerguntarAoFechar(string mensagem);
    void InformarErro(string titulo, string mensagem);
    bool AbrirConfigurarOpenCode(string pastaLauncher, out string? erro);
    bool AbrirCentralAntiga(string pastaLauncher, out string? erro);
}
