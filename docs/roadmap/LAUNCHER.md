# Launcher Windows para uso diário

**Estado** — Planejado. [Prompt atualizado para o Agy](modelos/EXECUCAO.md) · [Experimentos](MODELOS.md)

**Jornada principal** — Abrir Colab-T3.bat → escolher perfil → conferir GPU e UC → iniciar → acompanhar preparação → usar no T3 → verificar resposta e ferramentas → parar e confirmar.

| Fase | Entrega | Aceite | Estado |
|---|---|---|---|
| [U0 · Janela e preparação](launcher/U0.md) | Abrir a pasta existente como aplicativo Windows e verificar o ambiente sem gastar UC. | CU0 | Não iniciada |
| [U1 · Modelos e conexão](launcher/U1.md) | Escolher uma configuração que o backend e o OpenCode consigam realmente executar. | CU1 | Não iniciada |
| [U2 · Sessão e monitor](launcher/U2.md) | Iniciar, acompanhar, recuperar e encerrar a sessão sem digitar comandos. | CU2 | Não iniciada |
| [U3 · Usar no T3](launcher/U3.md) | Completar uma tarefa de programação pelo modelo selecionado antes de começar a disputa por notas. | CU3 | Não iniciada |
| [U4 · Resultados e reutilização](launcher/U4.md) | Transformar qualquer configuração avaliada em uma opção de uso diário sem copiar parâmetros. | CU4 | Não iniciada |

## Ordem de execução

1. U0–U2 primeiro. A janela existente é a base. O usuário deve conseguir operar o launcher sem executar scripts manualmente ou instalar o avaliador.
2. U3 é a primeira entrega de uso real. Antes de qualquer gasto confirme orçamento, tempo e GPU, preserve SSH verificado, loopback e sessões alheias. Só dados sintéticos na validação. Se faltar autorização, avance M0 offline.
3. M0–M6 avaliam desempenho. O aceite da interface é independente da nota. Cobrar a demonstração de U3 no orçamento combinado e nunca repetir uma medição válida só para mudar o nome da fase.
4. U4 conecta resultados ao seletor. Implementar a navegação com fixtures em M0 e confirmar com resultados após M6. Não promover um padrão automaticamente.
