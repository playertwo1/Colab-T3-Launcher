# Handoff para Agy ou Claude

Copie o bloco no agente escolhido. Os arquivos do plano não autorizam gasto nem publicação de dados.

```text
Agy, execute o roadmap inteiro do Colab-T3-Launcher existente, de U0 a U8 e de M0 a M6. Leia README.md, REFERENCIAS.md, ROADMAP.md, docs/roadmap/LAUNCHER.md, docs/roadmap/MODELOS.md, os arquivos de cada fase e os anexos AVALIADOR.md, CASOS.md e REGISTRO.md. Confira git status, a implementação atual e os testes. Preserve alterações locais, os seis perfis, a opção C, o menu legado, outros provedores e contas. Reproduza os testes de base.

Implemente, teste, corrija e avance sem pedir aceite entre fases. Trate cada checkpoint como critério técnico. Registre evidências, versão e pendências no roadmap. Se uma etapa depender de acesso externo, continue as demais atividades offline. Só interrompa para uma decisão necessária, autorização de gasto, autenticação pessoal ou risco de perda de dados.

1. U0–U3. Priorize usar o modelo pela janela Windows. Implemente catálogo e perfis, login assistido, saldo e taxa de UC com horário, monitor ao vivo, iniciar, cancelar, reconectar, configurar OpenCode, usar no T3 e parar. Mantenha retry de HTTP 503 a cada 30 s por até 30 min, SSH verificado e loopback. PRONTO exige resposta final útil em até 600 s após download e API acessível no Windows. Valide uma conversa real de vários turnos e uma ferramenta local no T3. Investigue a perda de histórico comparando mensagens da API e do cliente, contexto efetivo e compactação.

2. U5–U6 após CU2. Instale Hermes diretamente na VM registrada, integre o MCP e permita retomar conversas por ID. Salve no PC o estado selecionado e protegido a cada turno. Prove em duas VMs distintas a recuperação de conversa, memória, skill e arquivo. Preserve Parar mesmo assim em falha de backup. Diferencie histórico do agente, kernel Python e contexto de inferência.

3. U7–U8 desde U0. Faça critique, layout, typeset, animate e polish nas seis áreas. Valide controles reais, escalas, acessibilidade e estados de falha. Gere Colab-T3-Launcher.exe x64, teste em Windows limpo, confira atualização e reversão, gere SHA256SUMS e notas. Publique a release autorizada após os aceites de U8 e confira o download. A entrega do aplicativo independe da conclusão do ranking.

4. M0–M6 e U4. Implemente o avaliador Python offline com os 24 testes mínimos e o caso de ouro. Congele regras, pesos, fixtures e orçamento antes das medições. Faça o piloto de 25 tentativas com Gemma e Qwen3-Coder, estime o custo restante e siga a triagem, quantizações, contexto, ferramentas e estabilidade conforme os limites aprovados. Compare GPUs com o mesmo digest e parâmetros. Aplique M6 sem descartar falhas. Integre o painel, CSV, JSON, fichas e Usar esta configuração. Não altere o modelo padrão automaticamente.

Antes da primeira alocação, confirme comigo de uma vez GPUs, limite total de UC, duração e autorização para avançar dentro desses limites. Inclua no orçamento a restauração entre VMs e a validação da release. Use dados sintéticos, sem clientes, documentos privados ou credenciais nos testes. Não troque GPU, conta ou plano automaticamente. Encerre apenas a sessão registrada e confirme ausência em duas listagens válidas. Em perda de controle ou orçamento insuficiente suspenda os gastos e prossiga offline.

Faça commits por marco e publique código, testes e documentação revisados no repositório autorizado, sem dados brutos, segredos, backups ou identificadores privados. Verifique SHA local e remoto. Entregue PASS, FAIL e NÃO TESTADO por fase, custos medidos, resultados reproduzíveis, capturas, links e pendências. Não declare vencedor, release estável ou integração real sem evidências.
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
