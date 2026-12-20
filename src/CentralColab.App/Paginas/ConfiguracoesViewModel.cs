using System.Windows;
using CentralColab.App.Servicos;

namespace CentralColab.App.Paginas;

public sealed class ConfiguracoesViewModel : Pagina
{
    public ConfiguracoesViewModel(
        ResultadoLocalizacaoLauncher localizacaoLauncher,
        string caminhoHistoricoConsumo)
        : base(
            nome: "Configurações",
            icone: "\uE713",
            titulo: "Configurações",
            subtitulo: "Preferências e caminhos locais do aplicativo",
            itens: CriarItens(localizacaoLauncher, caminhoHistoricoConsumo),
            nota: "O aplicativo acompanha automaticamente o modo de alto contraste e as preferências de movimento do Windows.",
            slug: "configuracoes")
    {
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
