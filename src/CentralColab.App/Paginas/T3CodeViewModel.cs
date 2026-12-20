using System.IO;
using System.Text;
using System.Text.Json;
using CentralColab.App.Comum;
using CentralColab.App.Servicos;
using CentralColab.Core.Processos;

namespace CentralColab.App.Paginas;

public sealed class T3CodeViewModel : Pagina, IDisposable
{
    public const string ArquivoScriptMcp = "central_mcp.py";
    public const string ComandoMcp = "uv";
    public const string TextoAindaNaoVerificado = "Ainda não verificado";
    public const string TextoDesconhecido = "Desconhecido";
    public const string TextoInstrucaoT3 =
        "No T3 Code, em Settings > MCP, adicione um servidor com o comando e os argumentos abaixo. A Central Colab nunca edita arquivos do T3 Code.";
    public const string TextoAvisoEscopo =
        "O teste verifica apenas a ponte neste PC. Ele não testa o T3 Code nem a VM.";
    public static readonly TimeSpan TempoLimiteTeste = TimeSpan.FromSeconds(120);

    private readonly IExecutorProcesso? _executor;
    private readonly IServicoAreaTransferencia _areaTransferencia;
    private readonly ResultadoLocalizacaoLauncher _localizacaoLauncher;
    private readonly bool _modoCaptura;

    private CancellationTokenSource? _ctsTeste;
    private bool _descartado;
    private bool _testando;
    private string _resumoParaVisaoGeral = TextoAindaNaoVerificado;
    private EstadoItem _estadoParaVisaoGeral = EstadoItem.Desconhecido;
    private string _resultadoTesteTexto = TextoAindaNaoVerificado;
    private EstadoItem _estadoResultadoTeste = EstadoItem.Desconhecido;

    public T3CodeViewModel(
        ResultadoLocalizacaoLauncher localizacaoLauncher,
        IExecutorProcesso? executor,
        IServicoAreaTransferencia? areaTransferencia = null,
        bool modoCaptura = false)
        : base(
            nome: "T3 Code",
            icone: "\uE943",
            titulo: "T3 Code",
            subtitulo: "Ponte local entre o T3 Code e a Central Colab (somente leitura até você testar)",
            nota: TextoAvisoEscopo,
            slug: "t3-code")
    {
        ArgumentNullException.ThrowIfNull(localizacaoLauncher);

        _localizacaoLauncher = localizacaoLauncher;
        _executor = executor;
        _areaTransferencia = areaTransferencia ?? new ServicoAreaTransferenciaWpf();
        _modoCaptura = modoCaptura;

        CaminhoScript = localizacaoLauncher.Encontrado && !string.IsNullOrWhiteSpace(localizacaoLauncher.Pasta)
            ? Path.Combine(localizacaoLauncher.Pasta, ArquivoScriptMcp)
            : null;

        ArgumentosMcp = CaminhoScript is not null
            ? $"run --script \"{CaminhoScript}\""
            : $"run --script \"{ArquivoScriptMcp}\"";

        ItemVerEstado = new ItemEstado(
            "Ver o estado",
            "Desconhecido. Precisa da pasta do Google Drive configurada.",
            EstadoItem.Desconhecido);
        ItemConversarOpenCode = new ItemEstado(
            "Conversar com o OpenCode",
            "Desconhecido. Precisa do painel privado ativo na VM.",
            EstadoItem.Desconhecido);
        ItemTarefaArquivo = new ItemEstado(
            "Tarefa por arquivo",
            "Desconhecido. Você roda a célula \"Executar tarefa do PC\" no notebook.",
            EstadoItem.Desconhecido);

        Itens.Add(ItemVerEstado);
        Itens.Add(ItemConversarOpenCode);
        Itens.Add(ItemTarefaArquivo);

        ComandoTestarConexao = new ComandoAssincrono(
            TestarConexaoAsync,
            podeExecutar: () => !_modoCaptura && !Ocupada && _executor is not null && CaminhoScript is not null,
            aoFalhar: ex => AplicarErro($"Falha ao testar a ponte: {ex.Message} Tente novamente."));

        ComandoCancelarTeste = new Comando(
            CancelarTeste,
            podeExecutar: () => _testando && _ctsTeste is not null);

        ComandoCopiarComando = new Comando(
            CopiarComando,
            podeExecutar: () => !_modoCaptura);

        ComandoCopiarArgumentos = new Comando(
            CopiarArgumentos,
            podeExecutar: () => !_modoCaptura && CaminhoScript is not null);

        RotuloAcaoPrincipal = "Testar conexão";
        AcaoPrincipal = ComandoTestarConexao;
        RotuloAcaoSecundaria = "Cancelar teste";
        AcaoSecundaria = ComandoCancelarTeste;

        if (!_modoCaptura && CaminhoScript is null)
        {
            Aviso = new AvisoPagina(
                "Pasta do launcher não encontrada. Não é possível localizar o arquivo central_mcp.py.",
                EstadoItem.Atencao);
        }
        else if (!_modoCaptura && _executor is null)
        {
            Aviso = new AvisoPagina(
                "Executor de processos indisponível neste modo.",
                EstadoItem.Atencao);
        }
    }

    public string? CaminhoScript { get; }
    public string ComandoTexto => ComandoMcp;
    public string ArgumentosMcp { get; }
    public string InstrucaoConfiguracao => TextoInstrucaoT3;
    public bool ScriptLocalizado => CaminhoScript is not null;

    public ItemEstado ItemVerEstado { get; }
    public ItemEstado ItemConversarOpenCode { get; }
    public ItemEstado ItemTarefaArquivo { get; }

    public ComandoAssincrono ComandoTestarConexao { get; }
    public Comando ComandoCancelarTeste { get; }
    public Comando ComandoCopiarComando { get; }
    public Comando ComandoCopiarArgumentos { get; }

    public bool Testando
    {
        get => _testando;
        private set
        {
            if (Definir(ref _testando, value))
            {
                ComandoCancelarTeste.AtualizarDisponibilidade();
            }
        }
    }

    public string ResultadoTesteTexto
    {
        get => _resultadoTesteTexto;
        private set => Definir(ref _resultadoTesteTexto, value);
    }

    public EstadoItem EstadoResultadoTeste
    {
        get => _estadoResultadoTeste;
        private set
        {
            if (Definir(ref _estadoResultadoTeste, value))
            {
                AoAlterar(nameof(SimboloResultadoTeste));
                AoAlterar(nameof(NomeEstadoResultadoTeste));
            }
        }
    }

    public string SimboloResultadoTeste => ItemEstado.ObterSimboloEstado(_estadoResultadoTeste);
    public string NomeEstadoResultadoTeste => ItemEstado.ObterNomeEstado(_estadoResultadoTeste);

    public string ResumoParaVisaoGeral
    {
        get => _resumoParaVisaoGeral;
        private set => Definir(ref _resumoParaVisaoGeral, value);
    }

    public EstadoItem EstadoParaVisaoGeral
    {
        get => _estadoParaVisaoGeral;
        private set => Definir(ref _estadoParaVisaoGeral, value);
    }

    public async Task TestarConexaoAsync()
    {
        if (_descartado || _modoCaptura || Ocupada || _executor is null || CaminhoScript is null)
        {
            return;
        }

        CancelarTesteInterno();
        _ctsTeste = new CancellationTokenSource();
        var ct = _ctsTeste.Token;

        Ocupada = true;
        Testando = true;
        Aviso = new AvisoPagina("Testando a ponte local (limite de 120 segundos)...", EstadoItem.Andamento);
        ResultadoTesteTexto = "Testando a ponte neste PC...";
        EstadoResultadoTeste = EstadoItem.Andamento;
        AtualizarComandos();

        try
        {
            var requisicao = new RequisicaoProcesso
            {
                Executavel = ComandoMcp,
                Argumentos = ["run", "--script", CaminhoScript, "--conferir"],
                DiretorioTrabalho = _localizacaoLauncher.Pasta,
                TempoLimite = TempoLimiteTeste,
                CodificacaoSaida = Encoding.UTF8
            };

            var resultado = await _executor.ExecutarAsync(requisicao, ct).ConfigureAwait(true);

            if (_descartado)
            {
                return;
            }

            ProcessarResultado(resultado);
        }
        catch (OperationCanceledException)
        {
            if (!_descartado)
            {
                AplicarCancelado();
            }
        }
        finally
        {
            if (!_descartado)
            {
                Testando = false;
                Ocupada = false;
                AtualizarComandos();
            }

            _ctsTeste?.Dispose();
            _ctsTeste = null;
        }
    }

    public void CancelarTeste()
    {
        if (!_testando || _ctsTeste is null)
        {
            return;
        }

        CancelarTesteInterno();
    }

    public void CopiarComando()
    {
        if (_modoCaptura)
        {
            return;
        }

        if (_areaTransferencia.CopiarTexto(ComandoTexto, out var erro))
        {
            Aviso = new AvisoPagina("Comando copiado para a área de transferência.", EstadoItem.Ok);
        }
        else
        {
            Aviso = new AvisoPagina(erro ?? "Não foi possível copiar o comando.", EstadoItem.Erro);
        }
    }

    public void CopiarArgumentos()
    {
        if (_modoCaptura || CaminhoScript is null)
        {
            return;
        }

        if (_areaTransferencia.CopiarTexto(ArgumentosMcp, out var erro))
        {
            Aviso = new AvisoPagina("Argumentos copiados para a área de transferência.", EstadoItem.Ok);
        }
        else
        {
            Aviso = new AvisoPagina(erro ?? "Não foi possível copiar os argumentos.", EstadoItem.Erro);
        }
    }

    private void ProcessarResultado(ResultadoProcesso resultado)
    {
        switch (resultado.Estado)
        {
            case EstadoExecucaoProcesso.Cancelado:
                AplicarCancelado();
                return;

            case EstadoExecucaoProcesso.ExecutavelAusente:
                AplicarErro("O programa uv não foi encontrado neste PC. Instale com: winget install astral-sh.uv");
                return;

            case EstadoExecucaoProcesso.TempoEsgotado:
                AplicarErro("O teste passou de 120 segundos e foi interrompido. Confira a conexão do uv e tente novamente.");
                return;

            case EstadoExecucaoProcesso.FalhaAoIniciar:
                AplicarErro(
                    string.IsNullOrWhiteSpace(resultado.MensagemErro)
                        ? "Não foi possível iniciar o uv. Confira se ele está instalado e tente novamente."
                        : $"Não foi possível iniciar o uv: {resultado.MensagemErro} Confira a instalação e tente novamente.");
                return;
        }

        if (resultado.CodigoSaida != 0)
        {
            var codigo = resultado.CodigoSaida?.ToString() ?? "desconhecido";
            AplicarErro($"A ponte saiu com código {codigo}. Confira se o uv e o arquivo central_mcp.py estão íntegros e tente novamente.");
            return;
        }

        var ultimaLinha = resultado.LinhasStdout
            .LastOrDefault(l => !string.IsNullOrWhiteSpace(l));

        if (string.IsNullOrWhiteSpace(ultimaLinha))
        {
            AplicarErro("A ponte não retornou resposta JSON. Confira o arquivo central_mcp.py e tente novamente.");
            return;
        }

        try
        {
            using var doc = JsonDocument.Parse(ultimaLinha);
            var raiz = doc.RootElement;
            if (raiz.ValueKind != JsonValueKind.Object)
            {
                AplicarErro("A resposta da ponte não é um objeto JSON válido. Atualize o launcher e tente novamente.");
                return;
            }

            if (!raiz.TryGetProperty("ferramentas", out var ferramentasEl)
                || ferramentasEl.ValueKind != JsonValueKind.Array)
            {
                AplicarErro("A resposta da ponte não informou a lista de ferramentas. Atualize o launcher e tente novamente.");
                return;
            }

            var quantidadeFerramentas = 0;
            foreach (var f in ferramentasEl.EnumerateArray())
            {
                if (f.ValueKind == JsonValueKind.String && !string.IsNullOrWhiteSpace(f.GetString()))
                {
                    quantidadeFerramentas++;
                }
            }

            if (quantidadeFerramentas == 0)
            {
                AplicarErro("A ponte respondeu sem ferramentas disponíveis. Atualize o launcher e tente novamente.");
                return;
            }

            string? avisoTexto = null;
            if (raiz.TryGetProperty("aviso", out var avisoEl) && avisoEl.ValueKind == JsonValueKind.String)
            {
                var valor = avisoEl.GetString();
                if (!string.IsNullOrWhiteSpace(valor))
                {
                    avisoTexto = valor.Trim();
                }
            }

            var temEstado = raiz.TryGetProperty("estado", out var estadoEl)
                            && estadoEl.ValueKind == JsonValueKind.Object;

            AtualizarFormasUso(temEstado, temEstado ? estadoEl : default);

            var mensagemSucesso = $"Ponte respondeu com {quantidadeFerramentas} ferramentas";
            if (!string.IsNullOrWhiteSpace(avisoTexto))
            {
                ResultadoTesteTexto = $"{mensagemSucesso}. Atenção: {avisoTexto}";
                EstadoResultadoTeste = EstadoItem.Atencao;
                Aviso = new AvisoPagina($"{mensagemSucesso}. Atenção: {avisoTexto}", EstadoItem.Atencao);
                ResumoParaVisaoGeral = $"{mensagemSucesso} (com aviso)";
                EstadoParaVisaoGeral = EstadoItem.Atencao;
            }
            else
            {
                ResultadoTesteTexto = $"{mensagemSucesso}.";
                EstadoResultadoTeste = EstadoItem.Ok;
                Aviso = new AvisoPagina($"{mensagemSucesso}.", EstadoItem.Ok);
                ResumoParaVisaoGeral = mensagemSucesso;
                EstadoParaVisaoGeral = EstadoItem.Ok;
            }
        }
        catch (JsonException)
        {
            AplicarErro("A resposta da ponte não é um JSON válido. Atualize o arquivo central_mcp.py e tente novamente.");
        }
    }

    private void AtualizarFormasUso(bool temEstado, JsonElement estadoEl)
    {
        if (!temEstado)
        {
            ItemVerEstado.Estado = EstadoItem.Atencao;
            ItemVerEstado.Detalhe = "Indisponível. Configure a pasta do Google Drive na Central Colab.";

            ItemConversarOpenCode.Estado = EstadoItem.Atencao;
            ItemConversarOpenCode.Detalhe = "Indisponível. Configure a pasta do Google Drive na Central Colab.";

            ItemTarefaArquivo.Estado = EstadoItem.Atencao;
            ItemTarefaArquivo.Detalhe = "Indisponível. Configure a pasta do Google Drive na Central Colab.";
            return;
        }

        ItemVerEstado.Estado = EstadoItem.Ok;
        ItemVerEstado.Detalhe = "Disponível neste PC pela pasta do Google Drive.";

        ItemTarefaArquivo.Estado = EstadoItem.Ok;
        ItemTarefaArquivo.Detalhe = "Disponível. Você roda a célula \"Executar tarefa do PC\" no notebook.";

        if (!estadoEl.TryGetProperty("opencode", out var openCodeEl)
            || openCodeEl.ValueKind != JsonValueKind.Object)
        {
            ItemConversarOpenCode.Estado = EstadoItem.Atencao;
            ItemConversarOpenCode.Detalhe = "Indisponível. Não há dados da VM do OpenCode.";
            return;
        }

        var situacao = openCodeEl.TryGetProperty("situacao", out var sitEl) && sitEl.ValueKind == JsonValueKind.String
            ? sitEl.GetString()
            : null;

        var painelUrl = openCodeEl.TryGetProperty("painel_url", out var urlEl) && urlEl.ValueKind == JsonValueKind.String
            ? urlEl.GetString()
            : null;

        if (string.Equals(situacao, "recente", StringComparison.OrdinalIgnoreCase)
            && !string.IsNullOrWhiteSpace(painelUrl))
        {
            ItemConversarOpenCode.Estado = EstadoItem.Ok;
            ItemConversarOpenCode.Detalhe = "Disponível. VM com sinal recente e painel privado publicado.";
        }
        else if (string.Equals(situacao, "recente", StringComparison.OrdinalIgnoreCase))
        {
            ItemConversarOpenCode.Estado = EstadoItem.Atencao;
            ItemConversarOpenCode.Detalhe = "Indisponível. VM recente, mas sem painel privado publicado.";
        }
        else
        {
            var textoSituacao = situacao switch
            {
                "ausente" => "nenhuma sessão encontrada no Drive",
                "sem_sinal_recente" => "sem sinal recente da VM",
                "encerrada" => "sessão encerrada",
                "ilegivel" => "estado ilegível no Drive",
                _ => "estado desconhecido"
            };
            ItemConversarOpenCode.Estado = EstadoItem.Atencao;
            ItemConversarOpenCode.Detalhe = $"Indisponível ({textoSituacao}).";
        }
    }

    private void AplicarCancelado()
    {
        Aviso = new AvisoPagina("Teste cancelado.", EstadoItem.Atencao);
        ResultadoTesteTexto = "Teste cancelado.";
        EstadoResultadoTeste = EstadoItem.Atencao;
        ResumoParaVisaoGeral = "Teste cancelado";
        EstadoParaVisaoGeral = EstadoItem.Atencao;
    }

    private void AplicarErro(string mensagem)
    {
        Aviso = new AvisoPagina(mensagem, EstadoItem.Erro);
        ResultadoTesteTexto = mensagem;
        EstadoResultadoTeste = EstadoItem.Erro;
        ResumoParaVisaoGeral = "Falha ao testar ponte";
        EstadoParaVisaoGeral = EstadoItem.Erro;

        ItemVerEstado.Estado = EstadoItem.Desconhecido;
        ItemVerEstado.Detalhe = "Desconhecido. O último teste falhou.";
        ItemConversarOpenCode.Estado = EstadoItem.Desconhecido;
        ItemConversarOpenCode.Detalhe = "Desconhecido. O último teste falhou.";
        ItemTarefaArquivo.Estado = EstadoItem.Desconhecido;
        ItemTarefaArquivo.Detalhe = "Desconhecido. O último teste falhou.";
    }

    private void CancelarTesteInterno()
    {
        if (_ctsTeste is not null && !_ctsTeste.IsCancellationRequested)
        {
            _ctsTeste.Cancel();
        }
    }

    private void AtualizarComandos()
    {
        ComandoTestarConexao.AtualizarDisponibilidade();
        ComandoCancelarTeste.AtualizarDisponibilidade();
        ComandoCopiarComando.AtualizarDisponibilidade();
        ComandoCopiarArgumentos.AtualizarDisponibilidade();
    }

    public void Dispose()
    {
        if (_descartado)
        {
            return;
        }

        _descartado = true;
        CancelarTesteInterno();
        _ctsTeste?.Dispose();
        _ctsTeste = null;
    }
}
