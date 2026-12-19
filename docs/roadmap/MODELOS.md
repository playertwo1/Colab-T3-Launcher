# Qual configuração resolve mais tarefas por unidade do Colab?

**Prioridade do produto** — começar pelo [launcher gráfico](LAUNCHER.md). A campanha não bloqueia o uso diário. Antes de M2, validar CU3 e CP1. Em M6 devolver os resultados à janela por [U4](launcher/U4.md).

**Estado em 19/12/2026** — M0 não iniciada. Comece pelo [prompt de execução](modelos/EXECUCAO.md). O histórico de resposta no OpenCode Windows não valida o T3.

| Fase | Resultado | Aceite | Estado |
|---|---|---|---|
| [M0 · Preparação e limites](modelos/M0.md) | Congelar orçamento, dados e instrumentos | CP0 | Não iniciada |
| [M1 · Referência no T3](modelos/M1.md) | Validar a cadeia completa com Gemma | CP1 | Condicional a CP0 |
| [M2 · Triagem na L4](modelos/M2.md) | Escolher até três candidatos | CP2 | Condicional a CP1 |
| [M3 · Formatos e capacidade](modelos/M3.md) | Selecionar uma configuração por candidato | CP3 | Condicional a CP2 |
| [M4 · Programação com ferramentas](modelos/M4.md) | Escolher até dois finalistas | CP4 | Condicional a CP3 |
| [M5 · Estabilidade e GPUs](modelos/M5.md) | Repetir em sessões independentes e comparar hardware | CP5 | Condicional a CP4 |
| [M6 · Pontuação e decisão](modelos/M6.md) | Publicar fichas reproduzíveis e decidir ou abster-se | CP6 | Condicional a CP5 |

## Regras permanentes

1. Só inferência e diagnóstico na VM. PC para T3, OpenCode, skills, repositório sintético e testes. Proibidos documentos privados, clientes, chaves, prompts pessoais e credenciais.
2. Sem alocação ou troca automática de GPU, conta ou plano. Pare ao atingir o orçamento, perder controle da sessão ou detectar acesso indevido. Confirme a remoção da sessão registrada.
3. Fixe [casos](modelos/CASOS.md), [registro](modelos/REGISTRO.md) e [pesos](modelos/M6.md) antes de medir. Um resultado pertence ao conjunto modelo, digest, formato, contexto, cache, GPU e versões.
4. Sem aprovação por simulação. Se nenhum candidato passar, encerre sem vencedor. Registre evidências locais e atualize os checkpoints após cada fase.

**Ferramenta planejada** — [Avaliador Python, painel HTML e testes de aceite](modelos/AVALIADOR.md).
