using CentralColab.App.Comum;
using CentralColab.App.Servicos;
using CentralColab.Core.Diagnostico;

namespace CentralColab.App.Paginas;

public sealed class DiagnosticoViewModel : Pagina
{
    private readonly IVerificadorDiagnostico? _verificador;
    private readonly EstadoSessaoCompartilhado _sessao;

    public DiagnosticoViewModel(
        IVerificadorDiagnostico? verificador,
        EstadoSessaoCompartilhado sessao)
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

        ComandoVerificar = new ComandoAssincrono(
            VerificarAsync,
            podeExecutar: () => _verificador is not null && !Ocupada,
            aoFalhar: ex =>
            {
                Aviso = new AvisoPagina($"Não foi possível concluir a verificação: {ex.Message}", EstadoItem.Erro);
                _sessao.ResumoDiagnostico = "Erro na verificação";
                _sessao.EstadoDiagnostico = nameof(EstadoItem.Erro);
            });

        RotuloAcaoPrincipal = "Verificar instalação";
        AcaoPrincipal = ComandoVerificar;

        if (_verificador is null)
        {
            Aviso = new AvisoPagina("Verificador de diagnóstico indisponível neste modo.", EstadoItem.Atencao);
        }
    }

    public ComandoAssincrono ComandoVerificar { get; }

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
                var palavra = obrigatoriosComProblema == 1 ? "pendência" : "pendências";
                Aviso = new AvisoPagina($"Verificação concluída: {obrigatoriosComProblema} {palavra} obrigatória(s).", EstadoItem.Atencao);
                _sessao.ResumoDiagnostico = $"{obrigatoriosComProblema} {palavra} obrigatória(s)";
                _sessao.EstadoDiagnostico = nameof(EstadoItem.Atencao);
            }
        }
        finally
        {
            Ocupada = false;
            ComandoVerificar.AtualizarDisponibilidade();
        }
    }

    private static EstadoItem MapearEstado(ItemDiagnostico item) => item.Estado switch
    {
        EstadoDiagnostico.Ok => EstadoItem.Ok,
        EstadoDiagnostico.Ausente => item.Opcional ? EstadoItem.Atencao : EstadoItem.Erro,
        EstadoDiagnostico.ComProblema => EstadoItem.Erro,
        _ => EstadoItem.Desconhecido
    };
}
