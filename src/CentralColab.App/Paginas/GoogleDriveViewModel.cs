using System.Collections.ObjectModel;
using System.Diagnostics;
using System.IO;
using System.Windows.Input;
using CentralColab.App.Comum;
using CentralColab.App.Servicos;
using CentralColab.Core.Drive;

namespace CentralColab.App.Paginas;

public sealed record EstadoClienteDrive(
    EstadoInstalacaoDrive Instalacao,
    EstadoExecucaoDrive Execucao,
    string Detalhe);

public sealed class ItemDestinoDrive : Observavel
{
    public ItemDestinoDrive(
        DestinoDrive destino,
        string titulo,
        string caminhoRelativo,
        ICommand abrir)
    {
        Destino = destino;
        Titulo = titulo;
        CaminhoRelativo = caminhoRelativo;
        Abrir = abrir;
    }

    public DestinoDrive Destino { get; }
    public string Titulo { get; }
    public string CaminhoRelativo { get; }
    public ICommand Abrir { get; }
    public string NomeAcessivel => $"Abrir pasta {Titulo} no Explorador de Arquivos";
}

public sealed class ItemCandidataDrive
{
    public ItemCandidataDrive(CandidataRaizDrive candidata, ICommand usar)
    {
        Caminho = candidata.Caminho;
        Origem = candidata.Origem;
        Acessivel = candidata.Acessivel;
        Detalhe = candidata.TempoEsgotado
            ? "Tempo esgotado ao verificar."
            : candidata.Acessivel
                ? $"{candidata.Origem} • Acessível"
                : $"{candidata.Origem} • {candidata.Detalhe ?? "Indisponível"}";
        Usar = usar;
    }

    public string Caminho { get; }
    public string Origem { get; }
    public bool Acessivel { get; }
    public string Detalhe { get; }
    public ICommand Usar { get; }
    public string NomeAcessivel => $"Usar pasta {Caminho} como raiz do Google Drive";
}

public sealed class GoogleDriveViewModel : Pagina
{
    public const string TextoOrientacaoStreaming =
        "O modo streaming serve: marque como offline só o que precisar. Não espelhe os 5 TB inteiros neste PC.";

    public static readonly TimeSpan PrazoPadraoSonda = TimeSpan.FromMinutes(10);

    private readonly AjustesCompartilhados _ajustes;
    private readonly IServicoSistema _sistema;
    private readonly LocalizadorDrive _localizador;
    private readonly Func<EstadoClienteDrive> _inspetorCliente;
    private readonly TimeProvider _relogio;
    private readonly TimeSpan _prazoSonda;
    private readonly bool _modoCaptura;

    private string _raizEfetivaTexto;
    private string _estadoSondaTexto = "Desconhecido";
    private string _detalheSondaTexto = "Nenhuma sonda emitida nesta sessão.";
    private SondaDrive? _sonda;
    private RegistroSondaAtiva? _sondaAtiva;
    private string? _raizDaSonda;

    public GoogleDriveViewModel(
        AjustesCompartilhados ajustes,
        IServicoSistema sistema,
        LocalizadorDrive? localizador = null,
        Func<EstadoClienteDrive>? inspetorCliente = null,
        TimeProvider? relogio = null,
        TimeSpan? prazoSonda = null,
        bool modoCaptura = false)
        : base(
            nome: "Google Drive",
            icone: "\uE753",
            titulo: "Google Drive",
            subtitulo: "Localização da pasta Meu Drive, atalhos e sonda ponta a ponta",
            nota: TextoOrientacaoStreaming,
            slug: "google-drive")
    {
        ArgumentNullException.ThrowIfNull(ajustes);
        ArgumentNullException.ThrowIfNull(sistema);

        _ajustes = ajustes;
        _sistema = sistema;
        _localizador = localizador ?? new LocalizadorDrive();
        _inspetorCliente = inspetorCliente ?? InspecionarClientePadrao;
        _relogio = relogio ?? TimeProvider.System;
        _prazoSonda = prazoSonda is { } p && p > TimeSpan.Zero ? p : PrazoPadraoSonda;
        _modoCaptura = modoCaptura;

        _raizEfetivaTexto = string.IsNullOrWhiteSpace(_ajustes.Atual.RaizDrive)
            ? "Não configurada"
            : _ajustes.Atual.RaizDrive!;

        ItemCliente = new ItemEstado("Cliente Google Drive", "Ainda não verificado.", EstadoItem.Desconhecido);
        ItemRaiz = new ItemEstado(
            "Pasta Meu Drive",
            string.IsNullOrWhiteSpace(_ajustes.Atual.RaizDrive)
                ? "Nenhuma pasta configurada ainda."
                : $"Configurada: {_ajustes.Atual.RaizDrive} (ainda não verificada).",
            EstadoItem.Desconhecido);
        ItemUltimoSync = new ItemEstado("Último salvamento", "Ainda não verificado.", EstadoItem.Desconhecido);
        ItemSonda = new ItemEstado(
            "Sonda ponta a ponta",
            "Desconhecido — nenhuma sonda emitida.",
            EstadoItem.Desconhecido);

        Itens.Add(ItemCliente);
        Itens.Add(ItemRaiz);
        Itens.Add(ItemUltimoSync);
        Itens.Add(ItemSonda);

        Candidatas = [];
        Destinos = CriarDestinos();

        ComandoProcurar = new ComandoAssincrono(
            () => ProcurarAsync(),
            podeExecutar: () => !_modoCaptura && !Ocupada,
            aoFalhar: ex => Aviso = new AvisoPagina($"Não foi possível verificar o Google Drive: {ex.Message}", EstadoItem.Erro));

        ComandoEscolherPasta = new ComandoAssincrono(
            EscolherPastaAsync,
            podeExecutar: () => !_modoCaptura && !Ocupada,
            aoFalhar: ex => Aviso = new AvisoPagina($"Não foi possível selecionar a pasta: {ex.Message}", EstadoItem.Erro));

        ComandoAbrirMeuDriveWeb = new Comando(AbrirMeuDriveWeb);

        ComandoEmitirSonda = new ComandoAssincrono(
            EmitirSondaAsync,
            podeExecutar: () => !_modoCaptura && !Ocupada && TemRaizConfigurada,
            aoFalhar: ex => Aviso = new AvisoPagina($"Não foi possível emitir a sonda: {ex.Message}", EstadoItem.Erro));

        ComandoVerificarSonda = new ComandoAssincrono(
            VerificarSondaAsync,
            podeExecutar: () => !_modoCaptura && !Ocupada && _sondaAtiva is not null,
            aoFalhar: ex => Aviso = new AvisoPagina($"Não foi possível verificar a resposta da sonda: {ex.Message}", EstadoItem.Erro));

        RotuloAcaoPrincipal = "Procurar Google Drive";
        AcaoPrincipal = ComandoProcurar;
        RotuloAcaoSecundaria = "Abrir Meu Drive na web";
        AcaoSecundaria = ComandoAbrirMeuDriveWeb;
    }

    public ItemEstado ItemCliente { get; }
    public ItemEstado ItemRaiz { get; }
    public ItemEstado ItemUltimoSync { get; }
    public ItemEstado ItemSonda { get; }

    public ObservableCollection<ItemCandidataDrive> Candidatas { get; }
    public IReadOnlyList<ItemDestinoDrive> Destinos { get; }

    public ComandoAssincrono ComandoProcurar { get; }
    public ComandoAssincrono ComandoEscolherPasta { get; }
    public Comando ComandoAbrirMeuDriveWeb { get; }
    public ComandoAssincrono ComandoEmitirSonda { get; }
    public ComandoAssincrono ComandoVerificarSonda { get; }

    public bool TemCandidatas => Candidatas.Count > 0;
    public bool TemRaizConfigurada => !string.IsNullOrWhiteSpace(_ajustes.Atual.RaizDrive);
    public bool TemSondaAtiva => _sondaAtiva is not null;

    public string RaizEfetivaTexto
    {
        get => _raizEfetivaTexto;
        private set => Definir(ref _raizEfetivaTexto, value);
    }

    public string EstadoSondaTexto
    {
        get => _estadoSondaTexto;
        private set => Definir(ref _estadoSondaTexto, value);
    }

    public string DetalheSondaTexto
    {
        get => _detalheSondaTexto;
        private set => Definir(ref _detalheSondaTexto, value);
    }

    public async Task ProcurarAsync(CancellationToken cancellationToken = default)
    {
        if (_modoCaptura || Ocupada)
        {
            return;
        }

        Ocupada = true;
        AtualizarComandos();

        try
        {
            var raizSalva = _ajustes.Atual.RaizDrive;

            var clienteTask = Task.Run(_inspetorCliente, cancellationToken);
            var localizacaoTask = Task.Run(() => _localizador.LocalizarAsync(raizSalva, cancellationToken), cancellationToken);

            await Task.WhenAll(clienteTask, localizacaoTask).ConfigureAwait(true);

            var cliente = clienteTask.Result;
            var localizacao = localizacaoTask.Result;

            AplicarEstadoCliente(cliente);
            AplicarLocalizacao(localizacao);

            if (!string.IsNullOrWhiteSpace(localizacao.RaizEfetiva))
            {
                var ultimoSync = await Task.Run(
                    () => LeitorUltimoSync.LerDaRaiz(localizacao.RaizEfetiva, _relogio),
                    cancellationToken).ConfigureAwait(true);
                AplicarUltimoSync(ultimoSync);
            }
            else
            {
                ItemUltimoSync.Estado = EstadoItem.Desconhecido;
                ItemUltimoSync.Detalhe = "Indisponível até uma pasta Meu Drive legível ser selecionada.";
            }

            if (localizacao.RaizEfetiva is null)
            {
                Aviso = new AvisoPagina(
                    localizacao.Aviso ?? "Nenhuma pasta Meu Drive encontrada. Escolha uma pasta manualmente.",
                    EstadoItem.Atencao);
            }
            else
            {
                Aviso = new AvisoPagina(
                    "Verificação local concluída. Isso não confirma que todos os arquivos foram enviados para a nuvem.",
                    EstadoItem.Ok);
            }
        }
        finally
        {
            Ocupada = false;
            AtualizarComandos();
        }
    }

    public async Task EscolherPastaAsync()
    {
        if (_modoCaptura || Ocupada)
        {
            return;
        }

        var inicial = _ajustes.Atual.RaizDrive;
        var escolhida = _sistema.EscolherPasta("Escolha a pasta Meu Drive", inicial);
        if (string.IsNullOrWhiteSpace(escolhida))
        {
            return;
        }

        await DefinirRaizAsync(escolhida).ConfigureAwait(true);
    }

    public async Task DefinirRaizAsync(string caminho)
    {
        if (_modoCaptura || string.IsNullOrWhiteSpace(caminho))
        {
            return;
        }

        if (!_ajustes.TentarAtualizar(a => a with { RaizDrive = caminho }, out var erro))
        {
            Aviso = new AvisoPagina(erro ?? "Não consegui salvar a pasta do Google Drive.", EstadoItem.Erro);
            return;
        }

        RaizEfetivaTexto = caminho;
        AoAlterar(nameof(TemRaizConfigurada));

        // Reset sonda se a raiz mudou.
        if (!string.Equals(_raizDaSonda, caminho, StringComparison.OrdinalIgnoreCase))
        {
            _sonda = null;
            _sondaAtiva = null;
            _raizDaSonda = null;
            EstadoSondaTexto = "Desconhecido";
            DetalheSondaTexto = "Raiz alterada. Emita uma nova sonda quando quiser testar.";
            ItemSonda.Estado = EstadoItem.Desconhecido;
            ItemSonda.Detalhe = "Desconhecido — raiz alterada.";
            AoAlterar(nameof(TemSondaAtiva));
        }

        Ocupada = true;
        AtualizarComandos();
        try
        {
            var legivel = await Task.Run(() =>
            {
                try
                {
                    return Directory.Exists(caminho);
                }
                catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or NotSupportedException)
                {
                    return false;
                }
            }).ConfigureAwait(true);

            ItemRaiz.Estado = legivel ? EstadoItem.Ok : EstadoItem.Erro;
            ItemRaiz.Detalhe = legivel
                ? $"Pasta legível: {caminho}"
                : $"Pasta escolhida não está acessível agora: {caminho}";

            if (legivel)
            {
                var ultimoSync = await Task.Run(() => LeitorUltimoSync.LerDaRaiz(caminho, _relogio)).ConfigureAwait(true);
                AplicarUltimoSync(ultimoSync);
                Aviso = new AvisoPagina("Pasta do Google Drive salva nos ajustes.", EstadoItem.Ok);
            }
            else
            {
                ItemUltimoSync.Estado = EstadoItem.Desconhecido;
                ItemUltimoSync.Detalhe = "Pasta indisponível.";
                Aviso = new AvisoPagina("Pasta salva, mas não está legível neste momento.", EstadoItem.Atencao);
            }
        }
        finally
        {
            Ocupada = false;
            AtualizarComandos();
        }
    }

    public void AbrirMeuDriveWeb()
    {
        if (!_sistema.AbrirUrl(new Uri(DestinosDrive.UrlMeuDriveWeb), out var erro))
        {
            Aviso = new AvisoPagina(erro ?? "Não consegui abrir o Google Drive no navegador.", EstadoItem.Erro);
        }
    }

    public void AbrirDestino(DestinoDrive destino)
    {
        var raiz = _ajustes.Atual.RaizDrive;
        if (string.IsNullOrWhiteSpace(raiz))
        {
            Aviso = new AvisoPagina("Configure ou procure a pasta Meu Drive antes de abrir os atalhos.", EstadoItem.Atencao);
            return;
        }

        var resolvido = DestinosDrive.ResolverDestino(raiz, destino, criarSeAusente: false);
        if (!resolvido.Valido || resolvido.CaminhoCompleto is null)
        {
            Aviso = new AvisoPagina(resolvido.MensagemErro ?? "Caminho do destino inválido.", EstadoItem.Erro);
            return;
        }

        if (!_sistema.AbrirPasta(resolvido.CaminhoCompleto, out var erro))
        {
            Aviso = new AvisoPagina(
                erro ?? "A pasta não existe ou não está disponível. O aplicativo não cria pastas automaticamente.",
                EstadoItem.Atencao);
        }
    }

    public async Task EmitirSondaAsync()
    {
        if (_modoCaptura || Ocupada)
        {
            return;
        }

        var raiz = _ajustes.Atual.RaizDrive;
        if (string.IsNullOrWhiteSpace(raiz))
        {
            Aviso = new AvisoPagina("Configure a pasta Meu Drive antes de emitir a sonda.", EstadoItem.Atencao);
            return;
        }

        Ocupada = true;
        AtualizarComandos();
        try
        {
            var (sonda, registro) = await Task.Run(() =>
            {
                var novaSonda = new SondaDrive(raiz, _relogio);
                var novoRegistro = novaSonda.EmitirPedido(_prazoSonda);
                return (novaSonda, novoRegistro);
            }).ConfigureAwait(true);

            _sonda = sonda;
            _sondaAtiva = registro;
            _raizDaSonda = raiz;

            EstadoSondaTexto = "Desconhecido";
            DetalheSondaTexto = $"Pedido emitido ({registro.Pedido.Id}). Aguardando resposta da VM até {registro.PrazoLimite.ToLocalTime():HH:mm:ss}.";
            ItemSonda.Estado = EstadoItem.Desconhecido;
            ItemSonda.Detalhe = $"Desconhecido — pedido {registro.Pedido.Id} emitido; sem resposta confirmada.";
            Aviso = new AvisoPagina("Pedido de sonda gravado na pasta de diagnóstico. Clique em \"Verificar resposta\" após a VM responder.", EstadoItem.Atencao);
            AoAlterar(nameof(TemSondaAtiva));
        }
        finally
        {
            Ocupada = false;
            AtualizarComandos();
        }
    }

    public async Task VerificarSondaAsync()
    {
        if (_modoCaptura || Ocupada || _sonda is null || _sondaAtiva is null)
        {
            return;
        }

        Ocupada = true;
        AtualizarComandos();
        try
        {
            var sonda = _sonda;
            var ativa = _sondaAtiva;
            var resultado = await Task.Run(() => sonda.VerificarResposta(ativa)).ConfigureAwait(true);

            switch (resultado.Estado)
            {
                case EstadoSondaDrive.Confirmada:
                    EstadoSondaTexto = "Confirmada";
                    DetalheSondaTexto = $"{resultado.Mensagem} (Valida apenas este arquivo de sonda.)";
                    ItemSonda.Estado = EstadoItem.Ok;
                    ItemSonda.Detalhe = $"Confirmada ({resultado.Id}) — ID e hash conferem.";
                    Aviso = new AvisoPagina("Sonda ponta a ponta confirmada com a resposta correta.", EstadoItem.Ok);
                    break;

                case EstadoSondaDrive.Rejeitada:
                    EstadoSondaTexto = "Rejeitada";
                    DetalheSondaTexto = resultado.Mensagem;
                    ItemSonda.Estado = EstadoItem.Erro;
                    ItemSonda.Detalhe = $"Rejeitada: {resultado.Mensagem}";
                    Aviso = new AvisoPagina($"Resposta da sonda rejeitada: {resultado.Mensagem}", EstadoItem.Erro);
                    break;

                case EstadoSondaDrive.SemRetorno:
                    EstadoSondaTexto = "Desconhecido";
                    DetalheSondaTexto = $"Desconhecido — {resultado.Mensagem}";
                    ItemSonda.Estado = EstadoItem.Desconhecido;
                    ItemSonda.Detalhe = $"Desconhecido — sem resposta da VM ({resultado.Id}).";
                    Aviso = new AvisoPagina("Sonda sem resposta da VM. O estado permanece Desconhecido.", EstadoItem.Atencao);
                    break;

                default:
                    EstadoSondaTexto = "Desconhecido";
                    DetalheSondaTexto = $"Desconhecido — {resultado.Mensagem}";
                    ItemSonda.Estado = EstadoItem.Desconhecido;
                    ItemSonda.Detalhe = $"Desconhecido — aguardando resposta da VM ({resultado.Id}).";
                    Aviso = new AvisoPagina("Ainda não há resposta válida para a sonda. O estado permanece Desconhecido.", EstadoItem.Atencao);
                    break;
            }
        }
        finally
        {
            Ocupada = false;
            AtualizarComandos();
        }
    }

    private void AplicarEstadoCliente(EstadoClienteDrive cliente)
    {
        ItemCliente.Detalhe = cliente.Detalhe;
        ItemCliente.Estado = (cliente.Instalacao, cliente.Execucao) switch
        {
            (EstadoInstalacaoDrive.Instalado, EstadoExecucaoDrive.EmExecucao) => EstadoItem.Ok,
            (EstadoInstalacaoDrive.Instalado, EstadoExecucaoDrive.Parado) => EstadoItem.Atencao,
            (EstadoInstalacaoDrive.NaoInstalado, _) => EstadoItem.Erro,
            _ => EstadoItem.Desconhecido
        };
    }

    private void AplicarLocalizacao(ResultadoLocalizacaoDrive localizacao)
    {
        Candidatas.Clear();
        foreach (var candidata in localizacao.Candidatas)
        {
            var caminho = candidata.Caminho;
            var usar = new Comando(
                () => _ = DefinirRaizAsync(caminho),
                () => !_modoCaptura && !Ocupada && candidata.Acessivel);
            Candidatas.Add(new ItemCandidataDrive(candidata, usar));
        }
        AoAlterar(nameof(TemCandidatas));

        if (!string.IsNullOrWhiteSpace(localizacao.RaizEfetiva))
        {
            RaizEfetivaTexto = localizacao.RaizEfetiva;
            ItemRaiz.Estado = EstadoItem.Ok;
            ItemRaiz.Detalhe = localizacao.EscolhaUsuarioPrevaleceu
                ? $"Pasta escolhida legível: {localizacao.RaizEfetiva}"
                : $"Encontrada automaticamente (não salva): {localizacao.RaizEfetiva}";
        }
        else if (localizacao.RaizEscolhidaAusente)
        {
            RaizEfetivaTexto = _ajustes.Atual.RaizDrive ?? "Não configurada";
            ItemRaiz.Estado = EstadoItem.Erro;
            ItemRaiz.Detalhe = localizacao.Aviso ?? "A pasta configurada não está acessível.";
        }
        else
        {
            RaizEfetivaTexto = "Não encontrada";
            ItemRaiz.Estado = EstadoItem.Atencao;
            ItemRaiz.Detalhe = localizacao.Aviso ?? "Nenhuma pasta Meu Drive acessível encontrada.";
        }
    }

    private void AplicarUltimoSync(ResultadoUltimoSync resultado)
    {
        switch (resultado.Estado)
        {
            case EstadoLeituraUltimoSync.Ok:
                var resumo = resultado.Registro is { } r
                    ? $"{resultado.TextoIdade} • {r.Resultado ?? "sem resultado"} ({r.Motivo ?? "sem motivo"})"
                    : resultado.TextoIdade;
                ItemUltimoSync.Estado = resultado.Registro?.Resultado switch
                {
                    "ok" => resultado.RelogioAdiantado ? EstadoItem.Atencao : EstadoItem.Ok,
                    null => EstadoItem.Desconhecido,
                    _ => EstadoItem.Erro
                };
                ItemUltimoSync.Detalhe = string.IsNullOrWhiteSpace(resultado.Aviso)
                    ? resumo
                    : $"{resumo} — {resultado.Aviso}";
                break;

            case EstadoLeituraUltimoSync.Ausente:
                ItemUltimoSync.Estado = EstadoItem.Desconhecido;
                ItemUltimoSync.Detalhe = resultado.Aviso ?? "Sem registro ultimo-sync.json ainda.";
                break;

            case EstadoLeituraUltimoSync.Parcial:
                ItemUltimoSync.Estado = EstadoItem.Atencao;
                ItemUltimoSync.Detalhe = resultado.Aviso ?? "Registro ultimo-sync.json parcial ou em gravação.";
                break;

            default:
                ItemUltimoSync.Estado = EstadoItem.Erro;
                ItemUltimoSync.Detalhe = resultado.Aviso ?? "Não foi possível ler ultimo-sync.json.";
                break;
        }
    }

    private void AtualizarComandos()
    {
        ComandoProcurar.AtualizarDisponibilidade();
        ComandoEscolherPasta.AtualizarDisponibilidade();
        ComandoEmitirSonda.AtualizarDisponibilidade();
        ComandoVerificarSonda.AtualizarDisponibilidade();
        foreach (var candidata in Candidatas)
        {
            (candidata.Usar as Comando)?.AtualizarDisponibilidade();
        }
    }

    private IReadOnlyList<ItemDestinoDrive> CriarDestinos()
    {
        var definicoes = new (DestinoDrive Destino, string Titulo)[]
        {
            (DestinoDrive.MeuDrive, "Meu Drive"),
            (DestinoDrive.OpenCodeWorkspace, "OpenCode — workspace"),
            (DestinoDrive.OpenCodeOutputs, "OpenCode — outputs"),
            (DestinoDrive.OpenCodeLogs, "OpenCode — logs"),
            (DestinoDrive.OpenCodeDiagnostico, "OpenCode — diagnóstico"),
            (DestinoDrive.MidiaEntrada, "Mídia AV1 — entrada"),
            (DestinoDrive.MidiaBiblioteca, "Mídia AV1 — biblioteca"),
            (DestinoDrive.MidiaEstado, "Mídia AV1 — estado")
        };

        return definicoes
            .Select(d => new ItemDestinoDrive(
                d.Destino,
                d.Titulo,
                DestinosDrive.ObterCaminhoRelativo(d.Destino),
                new Comando(() => AbrirDestino(d.Destino))))
            .ToArray();
    }

    private static EstadoClienteDrive InspecionarClientePadrao()
    {
        try
        {
            var processos = Process.GetProcessesByName("GoogleDriveFS");
            var emExecucao = processos.Length > 0;
            foreach (var p in processos)
            {
                p.Dispose();
            }

            if (emExecucao)
            {
                return new EstadoClienteDrive(
                    EstadoInstalacaoDrive.Instalado,
                    EstadoExecucaoDrive.EmExecucao,
                    "Instalado e aberto neste PC. (Isso não confirma que arquivos foram enviados à nuvem.)");
            }

            var caminhos = new[]
            {
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "Google", "Drive File Stream"),
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86), "Google", "Drive File Stream"),
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Google", "Drive")
            };

            var instalado = caminhos.Any(Directory.Exists);
            return instalado
                ? new EstadoClienteDrive(
                    EstadoInstalacaoDrive.Instalado,
                    EstadoExecucaoDrive.Parado,
                    "Instalado, mas não está aberto no momento.")
                : new EstadoClienteDrive(
                    EstadoInstalacaoDrive.NaoInstalado,
                    EstadoExecucaoDrive.Parado,
                    "Cliente Google Drive para desktop não encontrado nos caminhos padrão.");
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or InvalidOperationException)
        {
            return new EstadoClienteDrive(
                EstadoInstalacaoDrive.Desconhecido,
                EstadoExecucaoDrive.Desconhecido,
                $"Não foi possível verificar o cliente: {ex.Message}");
        }
    }
}
