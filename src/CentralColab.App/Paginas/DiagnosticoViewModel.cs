using System.Globalization;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using CentralColab.App.Comum;
using CentralColab.App.Servicos;
using CentralColab.Core.Diagnostico;

namespace CentralColab.App.Paginas;

public sealed partial class DiagnosticoViewModel : Pagina
{
    private readonly IVerificadorDiagnostico? _verificador;
    private readonly EstadoSessaoCompartilhado _sessao;
    private readonly IServicoSalvarArquivo _salvarArquivo;
    private readonly string _perfilUsuario;
    private readonly string _nomeUsuario;
    private readonly TimeProvider _relogio;

    public DiagnosticoViewModel(
        IVerificadorDiagnostico? verificador,
        EstadoSessaoCompartilhado sessao,
        IServicoSalvarArquivo? salvarArquivo = null,
        string? perfilUsuario = null,
        string? nomeUsuario = null,
        TimeProvider? relogio = null)
        : base(
            nome: "Diagnóstico",
            icone: "\uE9D9",
            titulo: "Diagnóstico",
            subtitulo: "Verificação das dependências locais para uso do Colab",
            itens:
            [
                new ItemEstado("WSL", "Ainda não verificado", EstadoItem.Desconhecido),
                new ItemEstado("Ubuntu (WSL)", "Ainda não verificado", EstadoItem.Desconhecido),
                new ItemEstado("colab (Ubuntu)", "Ainda não verificado", EstadoItem.Desconhecido),
                new ItemEstado("Google Drive", "Ainda não verificado", EstadoItem.Desconhecido),
                new ItemEstado("Tailscale", "Ainda não verificado", EstadoItem.Desconhecido),
                new ItemEstado("OpenCode", "Ainda não verificado", EstadoItem.Desconhecido),
                new ItemEstado("PowerShell 7 (opcional)", "Ainda não verificado", EstadoItem.Desconhecido)
            ],
            nota: "Nenhuma verificação é executada ao abrir o aplicativo. Clique em \"Verificar instalação\" quando quiser conferir o ambiente.",
            slug: "diagnostico")
    {
        _verificador = verificador;
        _sessao = sessao;
        _salvarArquivo = salvarArquivo ?? new ServicoSalvarArquivoWpf();
        _perfilUsuario = perfilUsuario ?? Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        _nomeUsuario = nomeUsuario ?? Environment.UserName;
        _relogio = relogio ?? TimeProvider.System;

        ComandoVerificar = new ComandoAssincrono(
            VerificarAsync,
            podeExecutar: () => _verificador is not null && !Ocupada,
            aoFalhar: ex =>
            {
                Aviso = new AvisoPagina($"Não foi possível concluir a verificação: {ex.Message}", EstadoItem.Erro);
                _sessao.ResumoDiagnostico = "Erro na verificação";
                _sessao.EstadoDiagnostico = nameof(EstadoItem.Erro);
            });

        ComandoExportar = new Comando(ExportarDiagnostico);

        RotuloAcaoPrincipal = "Verificar instalação";
        AcaoPrincipal = ComandoVerificar;
        RotuloAcaoSecundaria = "Exportar diagnóstico";
        AcaoSecundaria = ComandoExportar;

        if (_verificador is null)
        {
            Aviso = new AvisoPagina("Verificador de diagnóstico indisponível neste modo.", EstadoItem.Atencao);
        }
    }

    public ComandoAssincrono ComandoVerificar { get; }
    public Comando ComandoExportar { get; }

    public async Task VerificarAsync()
    {
        if (_verificador is null || Ocupada)
        {
            return;
        }

        Ocupada = true;
        Aviso = new AvisoPagina("Verificando dependências locais...", EstadoItem.Andamento);
        ComandoVerificar.AtualizarDisponibilidade();

        try
        {
            var resultados = await _verificador.VerificarAsync().ConfigureAwait(true);

            Itens.Clear();
            var obrigatoriosComProblema = 0;
            var okCount = 0;

            foreach (var item in resultados)
            {
                var estado = MapearEstado(item);
                if (estado == EstadoItem.Ok)
                {
                    okCount++;
                }
                else if (!item.Opcional)
                {
                    obrigatoriosComProblema++;
                }

                var titulo = item.Opcional ? $"{item.Nome} (opcional)" : item.Nome;
                var detalhe = !string.IsNullOrWhiteSpace(item.ComoResolver) && item.Estado != EstadoDiagnostico.Ok
                    ? $"{item.Detalhe} O que fazer: {item.ComoResolver}"
                    : item.Detalhe;

                Itens.Add(new ItemEstado(titulo, detalhe, estado));
            }

            if (resultados.Count == 0)
            {
                Aviso = new AvisoPagina("Nenhuma dependência foi retornada pela verificação.", EstadoItem.Atencao);
                _sessao.ResumoDiagnostico = "Nenhum item verificado";
                _sessao.EstadoDiagnostico = nameof(EstadoItem.Atencao);
            }
            else if (obrigatoriosComProblema == 0)
            {
                Aviso = new AvisoPagina($"Verificação concluída: {okCount} de {resultados.Count} itens disponíveis.", EstadoItem.Ok);
                _sessao.ResumoDiagnostico = $"{okCount} de {resultados.Count} itens disponíveis";
                _sessao.EstadoDiagnostico = nameof(EstadoItem.Ok);
            }
            else
            {
                var palavra = obrigatoriosComProblema == 1 ? "pendência obrigatória" : "pendências obrigatórias";
                Aviso = new AvisoPagina($"Verificação concluída: {obrigatoriosComProblema} {palavra}.", EstadoItem.Atencao);
                _sessao.ResumoDiagnostico = $"{obrigatoriosComProblema} {palavra}";
                _sessao.EstadoDiagnostico = nameof(EstadoItem.Atencao);
            }
        }
        finally
        {
            Ocupada = false;
            ComandoVerificar.AtualizarDisponibilidade();
        }
    }

    public void ExportarDiagnostico()
    {
        var dataUtc = _relogio.GetUtcNow();
        var nomePadrao = $"diagnostico-central-colab-{dataUtc:yyyyMMdd-HHmmss}.txt";
        var caminho = _salvarArquivo.EscolherDestinoSalvar(
            titulo: "Exportar diagnóstico",
            nomePadrao: nomePadrao,
            filtro: "Arquivo de texto (*.txt)|*.txt",
            extensaoPadrao: "txt");

        if (string.IsNullOrWhiteSpace(caminho))
        {
            return;
        }

        var texto = GerarTextoExportacao(dataUtc);
        if (_salvarArquivo.GravarTexto(caminho, texto, out var erro))
        {
            Aviso = new AvisoPagina("Diagnóstico exportado com sucesso.", EstadoItem.Ok);
        }
        else
        {
            Aviso = new AvisoPagina(erro ?? "Não foi possível salvar o diagnóstico.", EstadoItem.Erro);
        }
    }

    public string GerarTextoExportacao(DateTimeOffset? dataUtc = null)
    {
        var versao = Assembly.GetExecutingAssembly().GetName().Version?.ToString() ?? "desconhecida";
        var windows = RuntimeInformation.OSDescription;
        var agora = (dataUtc ?? _relogio.GetUtcNow()).ToUniversalTime();

        var sb = new StringBuilder();
        sb.AppendLine("Central Colab - Diagnóstico");
        sb.AppendLine($"Versão: {versao}");
        sb.AppendLine($"Windows: {windows}");
        sb.AppendLine($"Data UTC: {agora.ToString("yyyy-MM-ddTHH:mm:ssZ", CultureInfo.InvariantCulture)}");
        sb.AppendLine();
        sb.AppendLine("Itens:");

        foreach (var item in Itens)
        {
            var titulo = SanitizarTexto(item.Titulo, _perfilUsuario, _nomeUsuario);
            var detalhe = SanitizarTexto(item.Detalhe, _perfilUsuario, _nomeUsuario);
            sb.AppendLine($"- {titulo} [{item.NomeEstado}]: {detalhe}");
        }

        return sb.ToString();
    }

    public static string SanitizarTexto(string? texto, string? perfilUsuario, string? nomeUsuario)
    {
        if (string.IsNullOrEmpty(texto))
        {
            return string.Empty;
        }

        var resultado = texto;

        if (!string.IsNullOrWhiteSpace(perfilUsuario))
        {
            var perfilNormalizado = perfilUsuario.TrimEnd('\\', '/');
            var perfilComBarraNormal = perfilNormalizado.Replace('\\', '/');
            resultado = resultado.Replace(perfilNormalizado, "%USERPROFILE%", StringComparison.OrdinalIgnoreCase);
            if (!string.Equals(perfilComBarraNormal, perfilNormalizado, StringComparison.OrdinalIgnoreCase))
            {
                resultado = resultado.Replace(perfilComBarraNormal, "%USERPROFILE%", StringComparison.OrdinalIgnoreCase);
            }
        }

        resultado = RegexUrlTailscale().Replace(resultado, "<painel-ts.net>");
        resultado = RegexEmail().Replace(resultado, "<email>");
        resultado = RegexTokenLongo().Replace(resultado, "<token>");

        if (!string.IsNullOrWhiteSpace(nomeUsuario))
        {
            var padraoUsuario = $@"\b{Regex.Escape(nomeUsuario)}\b";
            resultado = Regex.Replace(resultado, padraoUsuario, "<usuário>", RegexOptions.IgnoreCase);
        }

        return resultado;
    }

    private static EstadoItem MapearEstado(ItemDiagnostico item) => item.Estado switch
    {
        EstadoDiagnostico.Ok => EstadoItem.Ok,
        EstadoDiagnostico.Ausente => item.Opcional ? EstadoItem.Atencao : EstadoItem.Erro,
        EstadoDiagnostico.ComProblema => EstadoItem.Erro,
        _ => EstadoItem.Desconhecido
    };

    [GeneratedRegex(@"https://[a-zA-Z0-9.-]+\.ts\.net(?::\d+)?(?:/[^\s]*)?", RegexOptions.IgnoreCase)]
    private static partial Regex RegexUrlTailscale();

    [GeneratedRegex(@"[a-zA-Z0-9._%+\-]+@[a-zA-Z0-9.\-]+\.[a-zA-Z]{2,}")]
    private static partial Regex RegexEmail();

    [GeneratedRegex(@"\b(?:[a-zA-Z0-9]{20,}|(?=[\w-]*\d)[\w-]{20,}|(?<=:)[\w-]{20,})\b")]
    private static partial Regex RegexTokenLongo();
}
