using System.Globalization;
using System.Windows;
using CentralColab.App.Comum;
using CentralColab.App.Servicos;
using CentralColab.Core.Ajustes;
using CentralColab.Core.Sessao;

namespace CentralColab.App.Paginas;

public sealed class ConfiguracoesViewModel : Pagina
{
    private static readonly CultureInfo CulturaPtBr = CultureInfo.GetCultureInfo("pt-BR");

    private readonly AjustesCompartilhados _ajustes;
    private readonly bool _modoCaptura;

    private string _notebookOpenCode;
    private string _notebookMidia;
    private string _saldoMinimoTexto;
    private string _taxaMaximaTexto;
    private bool _alertasAtivos;
    private string _intervaloConsultaTexto;

    private string? _erroNotebookOpenCode;
    private string? _erroNotebookMidia;
    private string? _erroSaldoMinimo;
    private string? _erroTaxaMaxima;
    private string? _erroIntervaloConsulta;

    public ConfiguracoesViewModel(
        ResultadoLocalizacaoLauncher localizacaoLauncher,
        string caminhoHistoricoConsumo,
        AjustesCompartilhados? ajustes = null,
        bool modoCaptura = false)
        : base(
            nome: "Configurações",
            icone: "\uE713",
            titulo: "Configurações",
            subtitulo: "Notebooks, alertas de consumo e preferências locais do aplicativo",
            itens: CriarItens(localizacaoLauncher, caminhoHistoricoConsumo),
            nota: "O aplicativo acompanha automaticamente o modo de alto contraste e as preferências de movimento do Windows. Alertas apenas avisam e nunca encerram a VM.",
            slug: "configuracoes")
    {
        _ajustes = ajustes ?? new AjustesCompartilhados();
        _modoCaptura = modoCaptura;

        var atual = _ajustes.Atual;
        _notebookOpenCode = atual.NotebookOpenCode ?? string.Empty;
        _notebookMidia = atual.NotebookMidia ?? string.Empty;
        _saldoMinimoTexto = atual.AlertasConsumo.SaldoMinimo?.ToString("0.##", CulturaPtBr) ?? string.Empty;
        _taxaMaximaTexto = atual.AlertasConsumo.TaxaHorariaMaxima?.ToString("0.##", CulturaPtBr) ?? string.Empty;
        _alertasAtivos = atual.AlertasConsumo.Ativos;
        _intervaloConsultaTexto = atual.IntervaloConsultaSegundos.ToString(CulturaPtBr);

        ComandoSalvar = new Comando(Salvar, podeExecutar: () => !_modoCaptura);
        RotuloAcaoPrincipal = "Salvar configurações";
        AcaoPrincipal = ComandoSalvar;

        if (!string.IsNullOrWhiteSpace(_ajustes.AvisoLeitura))
        {
            Aviso = new AvisoPagina(_ajustes.AvisoLeitura, EstadoItem.Atencao);
        }
    }

    public Comando ComandoSalvar { get; }

    public string NotebookOpenCode
    {
        get => _notebookOpenCode;
        set => Definir(ref _notebookOpenCode, value);
    }

    public string NotebookMidia
    {
        get => _notebookMidia;
        set => Definir(ref _notebookMidia, value);
    }

    public string SaldoMinimoTexto
    {
        get => _saldoMinimoTexto;
        set => Definir(ref _saldoMinimoTexto, value);
    }

    public string TaxaMaximaTexto
    {
        get => _taxaMaximaTexto;
        set => Definir(ref _taxaMaximaTexto, value);
    }

    public bool AlertasAtivos
    {
        get => _alertasAtivos;
        set => Definir(ref _alertasAtivos, value);
    }

    public string IntervaloConsultaTexto
    {
        get => _intervaloConsultaTexto;
        set => Definir(ref _intervaloConsultaTexto, value);
    }

    public string? ErroNotebookOpenCode
    {
        get => _erroNotebookOpenCode;
        private set
        {
            if (Definir(ref _erroNotebookOpenCode, value))
            {
                AoAlterar(nameof(TemErroNotebookOpenCode));
            }
        }
    }

    public bool TemErroNotebookOpenCode => !string.IsNullOrWhiteSpace(_erroNotebookOpenCode);

    public string? ErroNotebookMidia
    {
        get => _erroNotebookMidia;
        private set
        {
            if (Definir(ref _erroNotebookMidia, value))
            {
                AoAlterar(nameof(TemErroNotebookMidia));
            }
        }
    }

    public bool TemErroNotebookMidia => !string.IsNullOrWhiteSpace(_erroNotebookMidia);

    public string? ErroSaldoMinimo
    {
        get => _erroSaldoMinimo;
        private set
        {
            if (Definir(ref _erroSaldoMinimo, value))
            {
                AoAlterar(nameof(TemErroSaldoMinimo));
            }
        }
    }

    public bool TemErroSaldoMinimo => !string.IsNullOrWhiteSpace(_erroSaldoMinimo);

    public string? ErroTaxaMaxima
    {
        get => _erroTaxaMaxima;
        private set
        {
            if (Definir(ref _erroTaxaMaxima, value))
            {
                AoAlterar(nameof(TemErroTaxaMaxima));
            }
        }
    }

    public bool TemErroTaxaMaxima => !string.IsNullOrWhiteSpace(_erroTaxaMaxima);

    public string? ErroIntervaloConsulta
    {
        get => _erroIntervaloConsulta;
        private set
        {
            if (Definir(ref _erroIntervaloConsulta, value))
            {
                AoAlterar(nameof(TemErroIntervaloConsulta));
            }
        }
    }

    public bool TemErroIntervaloConsulta => !string.IsNullOrWhiteSpace(_erroIntervaloConsulta);

    public bool SalvarConfiguracoes()
    {
        if (_modoCaptura)
        {
            return false;
        }

        string? notebookOpenCode = null;
        string? erroOpenCode = null;
        if (!string.IsNullOrWhiteSpace(NotebookOpenCode))
        {
            var validacao = ValidadorUrlNotebook.Validar(NotebookOpenCode);
            if (!validacao.Valido)
            {
                erroOpenCode = validacao.MensagemErro ?? "URL ou ID do notebook inválido.";
            }
            else
            {
                notebookOpenCode = NotebookOpenCode.Trim();
            }
        }

        string? notebookMidia = null;
        string? erroMidia = null;
        if (!string.IsNullOrWhiteSpace(NotebookMidia))
        {
            var validacao = ValidadorUrlNotebook.Validar(NotebookMidia);
            if (!validacao.Valido)
            {
                erroMidia = validacao.MensagemErro ?? "URL ou ID do notebook inválido.";
            }
            else
            {
                notebookMidia = NotebookMidia.Trim();
            }
        }

        var (saldoValido, saldoMinimo, erroSaldo) = LerDecimalOpcionalPtBr(SaldoMinimoTexto, "saldo mínimo");
        var (taxaValida, taxaMaxima, erroTaxa) = LerDecimalOpcionalPtBr(TaxaMaximaTexto, "taxa máxima");

        int intervaloSegundos = AjustesUsuario.IntervaloConsultaPadraoSegundos;
        string? erroIntervalo = null;
        if (!int.TryParse(IntervaloConsultaTexto?.Trim(), NumberStyles.Integer, CulturaPtBr, out var intervaloLido))
        {
            erroIntervalo = "Informe um número inteiro de segundos.";
        }
        else if (intervaloLido < AjustesUsuario.IntervaloConsultaMinimoSegundos)
        {
            erroIntervalo = $"O intervalo mínimo é {AjustesUsuario.IntervaloConsultaMinimoSegundos} segundos.";
        }
        else
        {
            intervaloSegundos = intervaloLido;
        }

        ErroNotebookOpenCode = erroOpenCode;
        ErroNotebookMidia = erroMidia;
        ErroSaldoMinimo = saldoValido ? null : erroSaldo;
        ErroTaxaMaxima = taxaValida ? null : erroTaxa;
        ErroIntervaloConsulta = erroIntervalo;

        if (erroOpenCode is not null ||
            erroMidia is not null ||
            !saldoValido ||
            !taxaValida ||
            erroIntervalo is not null)
        {
            Aviso = new AvisoPagina("Corrija os campos destacados antes de salvar.", EstadoItem.Erro);
            return false;
        }

        var ativos = AlertasAtivos;
        var salvou = _ajustes.TentarAtualizar(
            atual => atual with
            {
                NotebookOpenCode = notebookOpenCode,
                NotebookMidia = notebookMidia,
                IntervaloConsultaSegundos = intervaloSegundos,
                AlertasConsumo = atual.AlertasConsumo with
                {
                    Ativos = ativos,
                    SaldoMinimo = saldoMinimo,
                    TaxaHorariaMaxima = taxaMaxima
                }
            },
            out var erroSalvar);

        if (!salvou)
        {
            Aviso = new AvisoPagina(
                erroSalvar ?? "Não consegui salvar os ajustes. Os valores digitados foram mantidos.",
                EstadoItem.Erro);
            return false;
        }

        Aviso = new AvisoPagina("Configurações salvas.", EstadoItem.Ok);
        return true;
    }

    private void Salvar() => _ = SalvarConfiguracoes();

    private static (bool Valido, decimal? Valor, string? Erro) LerDecimalOpcionalPtBr(string? texto, string nomeCampo)
    {
        if (string.IsNullOrWhiteSpace(texto))
        {
            return (true, null, null);
        }

        // "4.2" viraria 42 com separador de milhar; só a vírgula decimal é aceita.
        if (!decimal.TryParse(texto.Trim(), NumberStyles.AllowDecimalPoint | NumberStyles.AllowLeadingSign, CulturaPtBr, out var valor))
        {
            return (false, null, $"Use um número com vírgula, como 4,2, em {nomeCampo}. Deixe vazio para não avisar.");
        }

        if (valor < 0m)
        {
            return (false, null, $"O valor de {nomeCampo} não pode ser negativo.");
        }

        return (true, valor, null);
    }

    private static IReadOnlyList<ItemEstado> CriarItens(
        ResultadoLocalizacaoLauncher localizacaoLauncher,
        string caminhoHistoricoConsumo)
    {
        var temaDetalhe = SystemParameters.HighContrast
            ? "Alto contraste ativo (seguindo o Windows)."
            : "Tema claro padrão (acompanha o alto contraste do Windows automaticamente).";

        var movimentoDetalhe = SystemParameters.ClientAreaAnimation
            ? "Animações habilitadas (seguindo o Windows)."
            : "Movimento reduzido ativo (animações desabilitadas).";

        var launcherItem = localizacaoLauncher.Encontrado
            ? new ItemEstado("Pasta do launcher", localizacaoLauncher.Pasta!, EstadoItem.Ok)
            : new ItemEstado("Pasta do launcher", localizacaoLauncher.MensagemErro ?? "Não encontrada.", EstadoItem.Erro);

        return
        [
            new ItemEstado("Tema e alto contraste", temaDetalhe, EstadoItem.Ok),
            new ItemEstado("Animações e movimento", movimentoDetalhe, EstadoItem.Ok),
            new ItemEstado("Histórico de consumo", caminhoHistoricoConsumo, EstadoItem.Ok),
            launcherItem
        ];
    }
}
