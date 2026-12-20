using System.ComponentModel;
using CentralColab.App.Comum;
using CentralColab.App.Servicos;

namespace CentralColab.App.Paginas;

public sealed class VisaoGeralViewModel : Pagina, IDisposable
{
    private readonly EstadoSessaoCompartilhado _sessao;
    private readonly ItemEstado _itemCompatibilidade;
    private readonly ItemEstado _itemConsumo;
    private readonly ItemEstado _itemDiagnostico;

    public VisaoGeralViewModel(
        EstadoSessaoCompartilhado sessao,
        Action<Pagina> navegar,
        Pagina paginaCompatibilidade,
        Pagina paginaConsumo,
        Pagina paginaDiagnostico)
        : base(
            nome: "Visão geral",
            icone: "\uE80F",
            titulo: "Visão geral",
            subtitulo: "Resumo atual da VM Colab, consumo de unidades e dependências locais",
            nota: "Os recursos listados como \"Disponível em uma próxima versão\" ainda não estão integrados nesta etapa.",
            slug: "visao-geral")
    {
        ArgumentNullException.ThrowIfNull(sessao);
        ArgumentNullException.ThrowIfNull(navegar);

        _sessao = sessao;

        _itemCompatibilidade = new ItemEstado(
            "VM e Compatibilidade",
            _sessao.ResumoCompatibilidade,
            ConverterEstado(_sessao.EstadoCompatibilidade),
            abrir: new Comando(() => navegar(paginaCompatibilidade)),
            rotuloAbrir: "Abrir");

        _itemConsumo = new ItemEstado(
            "Consumo de unidades",
            _sessao.ResumoConsumo,
            ConverterEstado(_sessao.EstadoConsumo),
            abrir: new Comando(() => navegar(paginaConsumo)),
            rotuloAbrir: "Abrir");

        _itemDiagnostico = new ItemEstado(
            "Ambiente e diagnóstico",
            _sessao.ResumoDiagnostico,
            ConverterEstado(_sessao.EstadoDiagnostico),
            abrir: new Comando(() => navegar(paginaDiagnostico)),
            rotuloAbrir: "Abrir");

        Itens.Add(_itemCompatibilidade);
        Itens.Add(_itemConsumo);
        Itens.Add(_itemDiagnostico);
        Itens.Add(new ItemEstado("Google Drive", PaginaEmBreveViewModel.TextoEmBreve, EstadoItem.Desconhecido));
        Itens.Add(new ItemEstado("OpenCode", PaginaEmBreveViewModel.TextoEmBreve, EstadoItem.Desconhecido));
        Itens.Add(new ItemEstado("Mídia AV1", PaginaEmBreveViewModel.TextoEmBreve, EstadoItem.Desconhecido));
        Itens.Add(new ItemEstado("T3 Code", PaginaEmBreveViewModel.TextoEmBreve, EstadoItem.Desconhecido));

        RotuloAcaoPrincipal = "Compatibilidade";
        AcaoPrincipal = new Comando(() => navegar(paginaCompatibilidade));
        RotuloAcaoSecundaria = "Diagnóstico";
        AcaoSecundaria = new Comando(() => navegar(paginaDiagnostico));

        _sessao.PropertyChanged += AoAlterarEstadoCompartilhado;
    }

    private void AoAlterarEstadoCompartilhado(object? sender, PropertyChangedEventArgs e)
    {
        _itemCompatibilidade.Detalhe = _sessao.ResumoCompatibilidade;
        _itemCompatibilidade.Estado = ConverterEstado(_sessao.EstadoCompatibilidade);

        _itemConsumo.Detalhe = _sessao.ResumoConsumo;
        _itemConsumo.Estado = ConverterEstado(_sessao.EstadoConsumo);

        _itemDiagnostico.Detalhe = _sessao.ResumoDiagnostico;
        _itemDiagnostico.Estado = ConverterEstado(_sessao.EstadoDiagnostico);
    }

    private static EstadoItem ConverterEstado(string valor) =>
        Enum.TryParse<EstadoItem>(valor, out var estado) ? estado : EstadoItem.Desconhecido;

    public void Dispose()
    {
        _sessao.PropertyChanged -= AoAlterarEstadoCompartilhado;
    }
}
