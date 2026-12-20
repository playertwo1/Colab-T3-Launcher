using System.Collections.ObjectModel;
using CentralColab.App.Comum;

namespace CentralColab.App.Paginas;

public sealed class PrincipalViewModel : Observavel
{
    private Pagina? _paginaAtual;
    private Pagina? _selecionadaPrincipal;
    private Pagina? _selecionadaRodape;
    private bool _sincronizandoSelecao;

    public PrincipalViewModel()
    {
        var (principais, rodape) = CatalogoPaginas.Criar(this);
        PaginasPrincipais = new ObservableCollection<Pagina>(principais);
        PaginasRodape = new ObservableCollection<Pagina>(rodape);

        if (PaginasPrincipais.Count > 0)
        {
            SelecionarPagina(PaginasPrincipais[0], animar: false);
        }
    }

    public event EventHandler<bool>? PaginaTrocada;

    public ObservableCollection<Pagina> PaginasPrincipais { get; }

    public ObservableCollection<Pagina> PaginasRodape { get; }

    public Pagina? PaginaAtual
    {
        get => _paginaAtual;
        private set
        {
            if (Definir(ref _paginaAtual, value))
            {
                AoAlterar(nameof(CaminhoAtual));
            }
        }
    }

    public string CaminhoAtual => _paginaAtual is null
        ? "Central Colab"
        : $"Central Colab   /   {_paginaAtual.Nome}";

    public Pagina? SelecionadaPrincipal
    {
        get => _selecionadaPrincipal;
        set
        {
            if (_sincronizandoSelecao)
            {
                return;
            }

            if (value is null)
            {
                // A lista sem o item atual não pode zerar a página selecionada.
                Definir(ref _selecionadaPrincipal, null);
                return;
            }

            SelecionarPagina(value, animar: true);
        }
    }

    public Pagina? SelecionadaRodape
    {
        get => _selecionadaRodape;
        set
        {
            if (_sincronizandoSelecao)
            {
                return;
            }

            if (value is null)
            {
                // A lista sem o item atual não pode zerar a página selecionada.
                Definir(ref _selecionadaRodape, null);
                return;
            }

            SelecionarPagina(value, animar: true);
        }
    }

    public void SelecionarPagina(Pagina pagina, bool animar = true)
    {
        var mudou = !ReferenceEquals(_paginaAtual, pagina);

        _sincronizandoSelecao = true;
        try
        {
            PaginaAtual = pagina;

            var emPrincipal = PaginasPrincipais.Contains(pagina);
            Definir(ref _selecionadaPrincipal, emPrincipal ? pagina : null, nameof(SelecionadaPrincipal));
            Definir(ref _selecionadaRodape, emPrincipal ? null : pagina, nameof(SelecionadaRodape));
        }
        finally
        {
            _sincronizandoSelecao = false;
        }

        if (mudou)
        {
            PaginaTrocada?.Invoke(this, animar);
        }
    }

    public Pagina? BuscarPorSlug(string slug) =>
        PaginasPrincipais.Concat(PaginasRodape)
            .FirstOrDefault(p => string.Equals(p.Slug, slug, StringComparison.OrdinalIgnoreCase));
}
