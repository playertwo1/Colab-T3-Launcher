using System.ComponentModel;
using CentralColab.App.Comum;
using CentralColab.App.Servicos;

namespace CentralColab.App.Paginas;

public sealed class VisaoGeralViewModel : Pagina, IDisposable
{
    public const string TextoAindaNaoVerificado = "Ainda não verificado";

    private readonly EstadoSessaoCompartilhado _sessao;
    private readonly SessaoViewModel _paginaSessao;
    private readonly GoogleDriveViewModel _paginaGoogleDrive;
    private readonly OpenCodeViewModel _paginaOpenCode;
    private readonly MidiaViewModel _paginaMidia;
    private readonly T3CodeViewModel _paginaT3Code;

    private readonly ItemEstado _itemCompatibilidade;
    private readonly ItemEstado _itemConsumo;
    private readonly ItemEstado _itemDiagnostico;
    private readonly ItemEstado _itemSessao;
    private readonly ItemEstado _itemGoogleDrive;
    private readonly ItemEstado _itemOpenCode;
    private readonly ItemEstado _itemMidia;
    private readonly ItemEstado _itemT3Code;

    private ItemEstado? _itemSituacaoOpenCode;
    private ItemEstado? _itemSituacaoMidia;

    public VisaoGeralViewModel(
        EstadoSessaoCompartilhado sessao,
        Action<Pagina> navegar,
        Pagina paginaCompatibilidade,
        Pagina paginaConsumo,
        Pagina paginaDiagnostico,
        SessaoViewModel paginaSessao,
        GoogleDriveViewModel paginaGoogleDrive,
        OpenCodeViewModel paginaOpenCode,
        MidiaViewModel paginaMidia,
        T3CodeViewModel paginaT3Code)
        : base(
            nome: "Visão geral",
            icone: "\uE80F",
            titulo: "Visão geral",
            subtitulo: "Resumo atual da VM Colab, consumo de unidades e dependências locais",
            nota: "Os resumos refletem apenas o que já foi verificado em cada página. Abrir a Visão geral não inicia leituras nem processos.",
            slug: "visao-geral")
    {
        ArgumentNullException.ThrowIfNull(sessao);
        ArgumentNullException.ThrowIfNull(navegar);
        ArgumentNullException.ThrowIfNull(paginaSessao);
        ArgumentNullException.ThrowIfNull(paginaGoogleDrive);
        ArgumentNullException.ThrowIfNull(paginaOpenCode);
        ArgumentNullException.ThrowIfNull(paginaMidia);
        ArgumentNullException.ThrowIfNull(paginaT3Code);

        _sessao = sessao;
        _paginaSessao = paginaSessao;
        _paginaGoogleDrive = paginaGoogleDrive;
        _paginaOpenCode = paginaOpenCode;
        _paginaMidia = paginaMidia;
        _paginaT3Code = paginaT3Code;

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

        _itemSessao = new ItemEstado(
            "Sessão",
            TextoAindaNaoVerificado,
            EstadoItem.Desconhecido,
            abrir: new Comando(() => navegar(paginaSessao)),
            rotuloAbrir: "Abrir");

        _itemGoogleDrive = new ItemEstado(
            "Google Drive",
            TextoAindaNaoVerificado,
            EstadoItem.Desconhecido,
            abrir: new Comando(() => navegar(paginaGoogleDrive)),
            rotuloAbrir: "Abrir");

        _itemOpenCode = new ItemEstado(
            "OpenCode",
            TextoAindaNaoVerificado,
            EstadoItem.Desconhecido,
            abrir: new Comando(() => navegar(paginaOpenCode)),
            rotuloAbrir: "Abrir");

        _itemMidia = new ItemEstado(
            "Mídia AV1",
            TextoAindaNaoVerificado,
            EstadoItem.Desconhecido,
            abrir: new Comando(() => navegar(paginaMidia)),
            rotuloAbrir: "Abrir");

        _itemT3Code = new ItemEstado(
            "T3 Code",
            TextoAindaNaoVerificado,
            EstadoItem.Desconhecido,
            abrir: new Comando(() => navegar(paginaT3Code)),
            rotuloAbrir: "Abrir");

        Itens.Add(_itemCompatibilidade);
        Itens.Add(_itemConsumo);
        Itens.Add(_itemDiagnostico);
        Itens.Add(_itemSessao);
        Itens.Add(_itemGoogleDrive);
        Itens.Add(_itemOpenCode);
        Itens.Add(_itemMidia);
        Itens.Add(_itemT3Code);

        RotuloAcaoPrincipal = "Compatibilidade";
        AcaoPrincipal = new Comando(() => navegar(paginaCompatibilidade));
        RotuloAcaoSecundaria = "Diagnóstico";
        AcaoSecundaria = new Comando(() => navegar(paginaDiagnostico));

        AssinarEventos();
        AtualizarTodosResumos();
    }

    private void AssinarEventos()
    {
        _sessao.PropertyChanged += AoAlterarEstadoCompartilhado;

        _paginaSessao.PropertyChanged += AoAlterarSessao;
        _paginaSessao.CartaoOpenCode.PropertyChanged += AoAlterarSessao;
        _paginaSessao.CartaoMidia.PropertyChanged += AoAlterarSessao;

        _paginaGoogleDrive.ItemCliente.PropertyChanged += AoAlterarGoogleDrive;
        _paginaGoogleDrive.ItemRaiz.PropertyChanged += AoAlterarGoogleDrive;
        _paginaGoogleDrive.ItemUltimoSync.PropertyChanged += AoAlterarGoogleDrive;
        _paginaGoogleDrive.ItemSonda.PropertyChanged += AoAlterarGoogleDrive;

        _paginaOpenCode.Itens.CollectionChanged += AoAlterarColecaoOpenCode;
        VincularItemSituacaoOpenCode();

        _paginaMidia.Itens.CollectionChanged += AoAlterarColecaoMidia;
        VincularItemSituacaoMidia();

        _paginaT3Code.PropertyChanged += AoAlterarT3Code;
    }

    private void VincularItemSituacaoOpenCode()
    {
        if (_itemSituacaoOpenCode is not null)
        {
            _itemSituacaoOpenCode.PropertyChanged -= AoAlterarItemOpenCode;
        }

        _itemSituacaoOpenCode = _paginaOpenCode.Itens.Count > 0 ? _paginaOpenCode.Itens[0] : null;
        if (_itemSituacaoOpenCode is not null)
        {
            _itemSituacaoOpenCode.PropertyChanged += AoAlterarItemOpenCode;
        }
    }

    private void VincularItemSituacaoMidia()
    {
        if (_itemSituacaoMidia is not null)
        {
            _itemSituacaoMidia.PropertyChanged -= AoAlterarItemMidia;
        }

        _itemSituacaoMidia = _paginaMidia.Itens.Count > 0 ? _paginaMidia.Itens[0] : null;
        if (_itemSituacaoMidia is not null)
        {
            _itemSituacaoMidia.PropertyChanged += AoAlterarItemMidia;
        }
    }

    private void AtualizarTodosResumos()
    {
        AtualizarEstadoCompartilhado();
        AtualizarSessao();
        AtualizarGoogleDrive();
        AtualizarOpenCode();
        AtualizarMidia();
        AtualizarT3Code();
    }

    private void AoAlterarEstadoCompartilhado(object? sender, PropertyChangedEventArgs e) =>
        AtualizarEstadoCompartilhado();

    private void AtualizarEstadoCompartilhado()
    {
        _itemCompatibilidade.Detalhe = _sessao.ResumoCompatibilidade;
        _itemCompatibilidade.Estado = ConverterEstado(_sessao.EstadoCompatibilidade);

        _itemConsumo.Detalhe = _sessao.ResumoConsumo;
        _itemConsumo.Estado = ConverterEstado(_sessao.EstadoConsumo);

        _itemDiagnostico.Detalhe = _sessao.ResumoDiagnostico;
        _itemDiagnostico.Estado = ConverterEstado(_sessao.EstadoDiagnostico);
    }

    private void AoAlterarSessao(object? sender, PropertyChangedEventArgs e) =>
        AtualizarSessao();

    private void AtualizarSessao()
    {
        if (_paginaSessao.TemTrocaPendente)
        {
            _itemSessao.Detalhe = _paginaSessao.ResumoTrocaTexto;
            _itemSessao.Estado = EstadoItem.Atencao;
            return;
        }

        var consultaFeita = _paginaSessao.EstadoConsulta != EstadoItem.Desconhecido
                            || !string.Equals(_paginaSessao.EstadoConsultaTexto, SessaoViewModel.TextoAindaNaoVerificado, StringComparison.Ordinal);

        if (consultaFeita)
        {
            _itemSessao.Detalhe = _paginaSessao.EstadoConsultaTexto;
            _itemSessao.Estado = _paginaSessao.EstadoConsulta;
            return;
        }

        var openCodeLido = !string.Equals(_paginaSessao.CartaoOpenCode.SituacaoTexto, SessaoViewModel.TextoAindaNaoVerificado, StringComparison.Ordinal);
        var midiaLida = !string.Equals(_paginaSessao.CartaoMidia.SituacaoTexto, SessaoViewModel.TextoAindaNaoVerificado, StringComparison.Ordinal);

        if (!openCodeLido && !midiaLida)
        {
            _itemSessao.Detalhe = TextoAindaNaoVerificado;
            _itemSessao.Estado = EstadoItem.Desconhecido;
            return;
        }

        if (openCodeLido && _paginaSessao.CartaoOpenCode.Estado == EstadoItem.Ok)
        {
            _itemSessao.Detalhe = $"OpenCode: {_paginaSessao.CartaoOpenCode.SituacaoTexto}";
            _itemSessao.Estado = EstadoItem.Ok;
            return;
        }

        if (midiaLida && _paginaSessao.CartaoMidia.Estado == EstadoItem.Ok)
        {
            _itemSessao.Detalhe = $"Mídia AV1: {_paginaSessao.CartaoMidia.SituacaoTexto}";
            _itemSessao.Estado = EstadoItem.Ok;
            return;
        }

        _itemSessao.Detalhe = $"OpenCode: {_paginaSessao.CartaoOpenCode.SituacaoTexto} | Mídia AV1: {_paginaSessao.CartaoMidia.SituacaoTexto}";
        _itemSessao.Estado = CombinarEstados(_paginaSessao.CartaoOpenCode.Estado, _paginaSessao.CartaoMidia.Estado);
    }

    private void AoAlterarGoogleDrive(object? sender, PropertyChangedEventArgs e) =>
        AtualizarGoogleDrive();

    private void AtualizarGoogleDrive()
    {
        var raiz = _paginaGoogleDrive.ItemRaiz;
        var cliente = _paginaGoogleDrive.ItemCliente;
        var sync = _paginaGoogleDrive.ItemUltimoSync;
        var sonda = _paginaGoogleDrive.ItemSonda;

        if (raiz.Estado == EstadoItem.Desconhecido
            && cliente.Estado == EstadoItem.Desconhecido
            && sync.Estado == EstadoItem.Desconhecido
            && sonda.Estado == EstadoItem.Desconhecido)
        {
            _itemGoogleDrive.Detalhe = TextoAindaNaoVerificado;
            _itemGoogleDrive.Estado = EstadoItem.Desconhecido;
            return;
        }

        if (raiz.Estado != EstadoItem.Desconhecido)
        {
            _itemGoogleDrive.Detalhe = raiz.Detalhe;
            _itemGoogleDrive.Estado = raiz.Estado;
            return;
        }

        if (cliente.Estado != EstadoItem.Desconhecido)
        {
            _itemGoogleDrive.Detalhe = cliente.Detalhe;
            _itemGoogleDrive.Estado = cliente.Estado;
            return;
        }

        _itemGoogleDrive.Detalhe = sync.Estado != EstadoItem.Desconhecido ? sync.Detalhe : sonda.Detalhe;
        _itemGoogleDrive.Estado = sync.Estado != EstadoItem.Desconhecido ? sync.Estado : sonda.Estado;
    }

    private void AoAlterarColecaoOpenCode(object? sender, System.Collections.Specialized.NotifyCollectionChangedEventArgs e)
    {
        VincularItemSituacaoOpenCode();
        AtualizarOpenCode();
    }

    private void AoAlterarItemOpenCode(object? sender, PropertyChangedEventArgs e) =>
        AtualizarOpenCode();

    private void AtualizarOpenCode()
    {
        var item = _itemSituacaoOpenCode;
        if (item is null || (item.Estado == EstadoItem.Desconhecido
                             && (string.Equals(item.Detalhe, TextoAindaNaoVerificado, StringComparison.Ordinal)
                                 || string.Equals(item.Detalhe, PaginaVmBase.TextoDesconhecido, StringComparison.Ordinal))))
        {
            _itemOpenCode.Detalhe = TextoAindaNaoVerificado;
            _itemOpenCode.Estado = EstadoItem.Desconhecido;
            return;
        }

        _itemOpenCode.Detalhe = item.Detalhe;
        _itemOpenCode.Estado = item.Estado;
    }

    private void AoAlterarColecaoMidia(object? sender, System.Collections.Specialized.NotifyCollectionChangedEventArgs e)
    {
        VincularItemSituacaoMidia();
        AtualizarMidia();
    }

    private void AoAlterarItemMidia(object? sender, PropertyChangedEventArgs e) =>
        AtualizarMidia();

    private void AtualizarMidia()
    {
        var item = _itemSituacaoMidia;
        if (item is null || (item.Estado == EstadoItem.Desconhecido
                             && (string.Equals(item.Detalhe, TextoAindaNaoVerificado, StringComparison.Ordinal)
                                 || string.Equals(item.Detalhe, PaginaVmBase.TextoDesconhecido, StringComparison.Ordinal))))
        {
            _itemMidia.Detalhe = TextoAindaNaoVerificado;
            _itemMidia.Estado = EstadoItem.Desconhecido;
            return;
        }

        _itemMidia.Detalhe = item.Detalhe;
        _itemMidia.Estado = item.Estado;
    }

    private void AoAlterarT3Code(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName is nameof(T3CodeViewModel.ResumoParaVisaoGeral) or nameof(T3CodeViewModel.EstadoParaVisaoGeral))
        {
            AtualizarT3Code();
        }
    }

    private void AtualizarT3Code()
    {
        _itemT3Code.Detalhe = _paginaT3Code.ResumoParaVisaoGeral;
        _itemT3Code.Estado = _paginaT3Code.EstadoParaVisaoGeral;
    }

    private static EstadoItem CombinarEstados(EstadoItem a, EstadoItem b)
    {
        if (a == EstadoItem.Erro || b == EstadoItem.Erro)
        {
            return EstadoItem.Erro;
        }

        if (a == EstadoItem.Atencao || b == EstadoItem.Atencao)
        {
            return EstadoItem.Atencao;
        }

        if (a == EstadoItem.Ok || b == EstadoItem.Ok)
        {
            return EstadoItem.Ok;
        }

        return EstadoItem.Desconhecido;
    }

    private static EstadoItem ConverterEstado(string valor) =>
        Enum.TryParse<EstadoItem>(valor, out var estado) ? estado : EstadoItem.Desconhecido;

    public void Dispose()
    {
        _sessao.PropertyChanged -= AoAlterarEstadoCompartilhado;

        _paginaSessao.PropertyChanged -= AoAlterarSessao;
        _paginaSessao.CartaoOpenCode.PropertyChanged -= AoAlterarSessao;
        _paginaSessao.CartaoMidia.PropertyChanged -= AoAlterarSessao;

        _paginaGoogleDrive.ItemCliente.PropertyChanged -= AoAlterarGoogleDrive;
        _paginaGoogleDrive.ItemRaiz.PropertyChanged -= AoAlterarGoogleDrive;
        _paginaGoogleDrive.ItemUltimoSync.PropertyChanged -= AoAlterarGoogleDrive;
        _paginaGoogleDrive.ItemSonda.PropertyChanged -= AoAlterarGoogleDrive;

        _paginaOpenCode.Itens.CollectionChanged -= AoAlterarColecaoOpenCode;
        if (_itemSituacaoOpenCode is not null)
        {
            _itemSituacaoOpenCode.PropertyChanged -= AoAlterarItemOpenCode;
        }

        _paginaMidia.Itens.CollectionChanged -= AoAlterarColecaoMidia;
        if (_itemSituacaoMidia is not null)
        {
            _itemSituacaoMidia.PropertyChanged -= AoAlterarItemMidia;
        }

        _paginaT3Code.PropertyChanged -= AoAlterarT3Code;
    }
}
