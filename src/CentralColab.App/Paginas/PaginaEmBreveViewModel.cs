namespace CentralColab.App.Paginas;

public sealed class PaginaEmBreveViewModel : Pagina
{
    public const string TextoEmBreve = "Disponível em uma próxima versão";

    public PaginaEmBreveViewModel(
        string nome,
        string icone,
        string subtitulo,
        string slug)
        : base(
            nome: nome,
            icone: icone,
            titulo: nome,
            subtitulo: subtitulo,
            itens:
            [
                new ItemEstado(nome, TextoEmBreve, EstadoItem.Desconhecido)
            ],
            nota: "Este recurso ainda não está integrado nesta versão da Central Colab.",
            slug: slug)
    {
    }
}
