using System.Collections.ObjectModel;
using CentralColab.App.Comum;
using CentralColab.App.Servicos;

namespace CentralColab.App.Paginas;

public sealed class PrincipalViewModel : Observavel, IDisposable
{
    private readonly IServicoDialogo _dialogo;
    private readonly PaginasCriadas _paginas;
    private Pagina? _paginaAtual;
    private Pagina? _selecionadaPrincipal;
    private Pagina? _selecionadaRodape;
    private bool _sincronizandoSelecao;

    public PrincipalViewModel(DependenciasCentral dependencias)
    {
        ArgumentNullException.ThrowIfNull(dependencias);

        _dialogo = dependencias.Dialogo;
        _paginas = CatalogoPaginas.Criar(this, dependencias);
        PaginasPrincipais = new ObservableCollection<Pagina>(_paginas.Principais);
        PaginasRodape = new ObservableCollection<Pagina>(_paginas.Rodape);

        if (PaginasPrincipais.Count > 0)
        {
            SelecionarPagina(PaginasPrincipais[0], animar: false);
        }
    }

    public event EventHandler<bool>? PaginaTrocada;

    public ObservableCollection<Pagina> PaginasPrincipais { get; }

    public ObservableCollection<Pagina> PaginasRodape { get; }

    public VisaoGeralViewModel VisaoGeral => _paginas.VisaoGeral;
    public SessaoViewModel SessaoVm => _paginas.SessaoVm;
    public T3CodeViewModel T3Code => _paginas.T3Code;
    public CompatibilidadeViewModel Compatibilidade => _paginas.Compatibilidade;
    public ConsumoViewModel Consumo => _paginas.Consumo;
    public DiagnosticoViewModel Diagnostico => _paginas.Diagnostico;
    public EstadoSessaoCompartilhado Sessao => _paginas.Sessao;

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

    public bool PrecisaConfirmarFechamento =>
        _paginas.Sessao.InicioEmAndamento || _paginas.Sessao.SessaoConfirmadaAtiva;

    public async Task<bool> TentarFecharAsync()
    {
        if (!PrecisaConfirmarFechamento)
        {
            return true;
        }

        var mensagem = _paginas.Sessao.InicioEmAndamento
            ? "Há uma inicialização de VM em andamento. O que deseja fazer?"
            : "Há uma sessão ativa confirmada no Colab consumindo unidades. O que deseja fazer?";

        var escolha = _dialogo.PerguntarAoFechar(mensagem);
        switch (escolha)
        {
            case EscolhaFechamento.ManterLigada:
                return true;

            case EscolhaFechamento.EncerrarEVerificar:
                var confirmada = await _paginas.Compatibilidade.ExecutarPararParaFechamentoAsync().ConfigureAwait(true);
                if (!confirmada)
                {
                    SelecionarPagina(_paginas.Compatibilidade, animar: false);
                    _dialogo.InformarErro(
                        "Encerramento não confirmado",
                        "O encerramento da VM não pôde ser confirmado. A janela permanecerá aberta para que você acompanhe o estado.");
                    return false;
                }

                return true;

            default:
                return false;
        }
    }

    public void SelecionarPagina(Pagina pagina, bool animar = true)
    {
        var anterior = _paginaAtual;
        var mudou = !ReferenceEquals(anterior, pagina);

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
            if (anterior is PaginaVmBase vmAnterior)
            {
                vmAnterior.DefinirVisivel(false);
            }

            if (pagina is PaginaVmBase vmNova)
            {
                vmNova.DefinirVisivel(true);
            }

            if (pagina is SessaoViewModel sessaoNova)
            {
                sessaoNova.AoAbrirPagina();
            }

            PaginaTrocada?.Invoke(this, animar);
        }
    }

    public Pagina? BuscarPorSlug(string slug) =>
        PaginasPrincipais.Concat(PaginasRodape)
            .FirstOrDefault(p => string.Equals(p.Slug, slug, StringComparison.OrdinalIgnoreCase));

    public void Dispose()
    {
        foreach (var pagina in PaginasPrincipais)
        {
            if (pagina is PaginaVmBase vmPagina)
            {
                vmPagina.Dispose();
            }
        }

        _paginas.SessaoVm.Dispose();
        _paginas.T3Code.Dispose();
        _paginas.VisaoGeral.Dispose();
        _paginas.Consumo.Dispose();
    }
}
