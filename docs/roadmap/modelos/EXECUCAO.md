# Handoff para Agy ou Claude

Copie o bloco no agente escolhido. Os arquivos do plano não autorizam gasto nem publicação de dados.

```text
Trabalhe no Colab-T3-Launcher existente. Leia ROADMAP.md e docs/roadmap/LAUNCHER.md antes de MODELOS.md. Comece por U0, U1 e U2. Evolua a janela atual para operar a pasta inteira. Verifique git status e preserve alterações locais, perfis 1–4, opção C, outros provedores e contas. Não reinicie uma fase já comprovada.

Minha prioridade é usar o modelo de verdade. Entregue primeiro a janela Windows com catálogo, perfis personalizados, login assistido, saldo e taxa de UC, Iniciar Colab, monitor ao vivo, Configurar OpenCode, Usar no T3, reconectar e Parar com confirmação. Não exija edição manual de scripts nem avaliador Python para uso diário. Implemente as mudanças necessárias no launcher e nos scripts existentes. Teste os controles reais com processos simulados antes de gastar.

Em U3 valide uma conversa real e uma ferramenta local no T3 com o modelo selecionado. Antes de alocar confirme comigo GPU, tempo e limite de UC. Sem autorização siga M0 offline. Só aprove CU3 com evidência real e sessão encerrada. Não espere o ranking para entregar essa funcionalidade.

Na campanha M0–M6 implemente o avaliador de AVALIADOR.md e os casos de CASOS.md. Valide contra REGISTRO.md e M6.md. Integre U4 para selecionar uma configuração a partir do ranking e voltar à tela Início sem alocar automaticamente. Não use fallback automático. Não transmita material privado. Use exclusivamente ambiente local descartável e Ollama remoto no loopback por SSH verificado.

Execute os checkpoints em ordem dentro do orçamento. Após cada bloco registre PASS, FAIL ou NÃO TESTADO com evidência, custo, versão e próxima ação. Interrompa diante de perda de controle de sessão, violação, orçamento insuficiente ou ausência de autorização. Sempre confira parada pelo ID exato e lista válida. Não confunda fixtures com operação real. Não exclua falhas nem altere pesos depois de ver resultados.

Entregue fichas por configuração, painel HTML local, CSV, JSON, relatório e recomendação fundamentada ou sem vencedor. Não publique dados nem altere o modelo padrão automaticamente.
```

## Dimensionamento máximo do núcleo

| Fase | Conta | Tentativas |
|---|---|---:|
| M1 | 6 chats + 1 ferramenta | 7 |
| M2 | 8 × 9 | 72 |
| M3 | 3 × (7 + 3) × 7 | 210 |
| M4 | 3 × 12 × 3 | 108 |
| M5 | 2 × 3 × (5 + 12 + 10) | 162 |
| Total | sem opcionais nem desempate | **559** |

Uma tentativa pode conter várias inferências e ferramentas. Não são 559 chamadas de API nem uma previsão de UC. Comece por M1 e A01/A02, 25 tentativas. Use custo observado para estimar a próxima fase antes de prosseguir. Opcionais separados, até 27 na L4, 12 de Flash Attention, 120 de hardware, 27 de capacidade incluindo X04 uma única vez, 48 de desempate para dois. Repetição adicional de comparação controlada em M4 exige orçamento próprio.
