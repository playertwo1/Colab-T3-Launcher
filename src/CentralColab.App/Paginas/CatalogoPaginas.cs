using CentralColab.App.Comum;

namespace CentralColab.App.Paginas;

public static class CatalogoPaginas
{
    public static (IReadOnlyList<Pagina> Principais, IReadOnlyList<Pagina> Rodape) Criar(PrincipalViewModel vm)
    {
        var googleDrive = new Pagina(
            nome: "Google Drive",
            icone: "\uE753",
            titulo: "Google Drive",
            subtitulo: "Conexão e pasta compartilhada para dados e sessões",
            itens:
            [
                new ItemEstado("Conta Google", "Ainda não verificado"),
                new ItemEstado("Pasta de trabalho no Drive", "Ainda não verificado"),
                new ItemEstado("Sincronização com o ambiente remoto", "Ainda não verificado")
            ],
            nota: "Nenhuma conta foi conectada ainda. Toda verificação aparecerá aqui após a integração.",
            slug: "google-drive");

        var consumo = new Pagina(
            nome: "Consumo",
            icone: "\uE823",
            titulo: "Consumo",
            subtitulo: "Acompanhamento de unidades de computação da conta selecionada",
            itens:
            [
                new ItemEstado("Unidades disponíveis", "Ainda não verificado"),
                new ItemEstado("Taxa de consumo atual", "Ainda não verificado"),
                new ItemEstado("Última leitura registrada", "Ainda não verificado")
            ],
            nota: "Os valores reais só serão exibidos depois da consulta autenticada à conta.",
            slug: "consumo");

        var openCode = new Pagina(
            nome: "OpenCode",
            icone: "\uE756",
            titulo: "OpenCode",
            subtitulo: "Execução e estado do ambiente de linha de comando",
            itens:
            [
                new ItemEstado("Instalação do OpenCode", "Ainda não verificado"),
                new ItemEstado("Sessão remota ativa", "Ainda não verificado"),
                new ItemEstado("Comunicação com o projeto local", "Ainda não verificado")
            ],
            nota: "Ainda não verificado.",
            slug: "opencode");

        var midiaAv1 = new Pagina(
            nome: "Mídia AV1",
            icone: "\uE768",
            titulo: "Mídia AV1",
            subtitulo: "Preparo e acompanhamento de tarefas de mídia em AV1",
            itens:
            [
                new ItemEstado("Suporte a codificação no ambiente", "Ainda não verificado"),
                new ItemEstado("Fila de arquivos", "Ainda não verificado"),
                new ItemEstado("Pasta de saída", "Ainda não verificado")
            ],
            nota: "Ainda não verificado.",
            slug: "midia-av1");

        var t3Code = new Pagina(
            nome: "T3 Code",
            icone: "\uE943",
            titulo: "T3 Code",
            subtitulo: "Integração com o ambiente de desenvolvimento T3 Code",
            itens:
            [
                new ItemEstado("Servidor local do T3 Code", "Ainda não verificado"),
                new ItemEstado("Vínculo com o ambiente remoto", "Ainda não verificado"),
                new ItemEstado("Canal de comunicação", "Ainda não verificado")
            ],
            nota: "Ainda não verificado.",
            slug: "t3-code");

        var diagnostico = new Pagina(
            nome: "Diagnóstico",
            icone: "\uE9D9",
            titulo: "Diagnóstico",
            subtitulo: "Registros e verificações gerais do aplicativo",
            itens:
            [
                new ItemEstado("Verificação do sistema local", "Ainda não verificado"),
                new ItemEstado("Registro de falhas", "Ainda não verificado"),
                new ItemEstado("Estado da rede local", "Ainda não verificado")
            ],
            nota: "Falhas inesperadas são gravadas localmente sem mensagens internas de exceção.",
            slug: "diagnostico");

        var compatibilidade = new Pagina(
            nome: "Compatibilidade",
            icone: "\uE770",
            titulo: "Compatibilidade",
            subtitulo: "Requisitos do Windows e componentes esperados",
            itens:
            [
                new ItemEstado("Sistema operacional", "Ainda não verificado"),
                new ItemEstado("WSL e distribuição Linux", "Ainda não verificado"),
                new ItemEstado("Ferramentas de linha de comando", "Ainda não verificado")
            ],
            nota: "Ainda não verificado.",
            slug: "compatibilidade");

        var configuracoes = new Pagina(
            nome: "Configurações",
            icone: "\uE713",
            titulo: "Configurações",
            subtitulo: "Preferências gerais do aplicativo",
            itens:
            [
                new ItemEstado("Tema e alto contraste", "Ainda não verificado"),
                new ItemEstado("Pasta de registros locais", "Ainda não verificado"),
                new ItemEstado("Comportamento de inicialização", "Ainda não verificado")
            ],
            nota: "O aplicativo acompanha automaticamente o modo de alto contraste do Windows.",
            slug: "configuracoes");

        var visaoGeral = new Pagina(
            nome: "Visão geral",
            icone: "\uE80F",
            titulo: "Visão geral",
            subtitulo: "Resumo do estado atual do Central Colab",
            itens:
            [
                new ItemEstado(
                    "Google Drive",
                    "Ainda não verificado",
                    EstadoItem.Desconhecido,
                    abrir: new Comando(() => vm.SelecionarPagina(googleDrive)),
                    rotuloAbrir: "Abrir"),
                new ItemEstado(
                    "Consumo de unidades",
                    "Ainda não verificado",
                    EstadoItem.Desconhecido,
                    abrir: new Comando(() => vm.SelecionarPagina(consumo)),
                    rotuloAbrir: "Abrir"),
                new ItemEstado(
                    "Ambiente e diagnóstico",
                    "Ainda não verificado",
                    EstadoItem.Desconhecido,
                    abrir: new Comando(() => vm.SelecionarPagina(diagnostico)),
                    rotuloAbrir: "Abrir")
            ],
            nota: "Esta é a estrutura inicial do aplicativo. Nenhuma verificação foi executada ainda.",
            slug: "visao-geral")
        {
            RotuloAcaoSecundaria = "Diagnóstico",
            AcaoSecundaria = new Comando(() => vm.SelecionarPagina(diagnostico))
        };

        return (
            Principais: [visaoGeral, googleDrive, consumo, openCode, midiaAv1, t3Code, diagnostico],
            Rodape: [compatibilidade, configuracoes]);
    }
}
