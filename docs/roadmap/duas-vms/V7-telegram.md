# V7 · Controlar a conversa

**Condicional a CP5** · [Índice](../DUAS-VMS.md) · [Decisões](DECISOES.md) · Pré-requisito — CP5 e ambiente permitido.

![Controlar a conversa](telas/V7-telegram.svg)

## Subfases

- [ ] **V7.1** Gerar telegram_bridge.py stdlib idêntico à célula. Validar getMe, ID e chat privado inclusive callbacks. Proteger credenciais e filtrar URLs nos logs. Um consumidor, 409 encerra com orientação.
- [ ] **V7.2** Implementar ajuda, novo, agente, status, cancelar, typing, divisão em 4000 caracteres e erro recuperável. Persistir sessão, agente e deduplicação de update_id. Associar botões de permissão ao turno e chat corretos.
- [ ] **V7.3** Confirmar se OpenCode aceita subagent no campo agent. Se necessário usar delegação explícita pelo build e confirmar executor. Serializar GPU e manter cancelamento responsivo.

## Aceite CP7

- [ ] HTTP falso cobre intruso, callback vencido, 409, turno ocupado, abort e reinício. Em ambiente permitido validar /ajuda, /agente temis e resposta real sem duplicação.
- [ ] Registrar versão, cenário, comando ou ação, esperado, observado e evidência sanitizada. Separar simulação de execução real.

## Revisão da interface

- [ ] **critique** — confirmar se a pessoa identifica quando pode usar “Verificar bot” e o que acontece se falhar.
- [ ] **polish** — conferir espera, indisponibilidade, erro e recuperação sem perder a seleção.
- [ ] **layout** — validar teclado, janela 1280 × 720 e escala de 150% com rolagem.
- [ ] **typeset** — conferir acentos, números pt-BR, alto contraste e leitura pelo Narrador.
- [ ] **animate** — indicar progresso real e respeitar movimento reduzido. Evitar percentual inventado.
