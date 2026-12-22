# V2 · Conferir a sincronização

**Em validação** · [evidências](../../evidencias/V2.md) · [Índice](../DUAS-VMS.md) · [Decisões](DECISOES.md) · Pré-requisito — CP1.

![Conferir a sincronização](telas/V2-drive.svg)

## Subfases

- [ ] **V2.1** Assistente para Drive Desktop na mesma conta, Colab com L4, Tailscale PC e celular e Telegram. Selecionar raiz sem fixar letra. Abrir Drive web, Explorer, workspace, outputs, entrada e biblioteca. Explicar streaming, offline seletivo e custo de espelhar 5 TB.
- [x] **V2.2** Separar processo aberto, raiz legível, arquivo disponível, último snapshot e trânsito ponta a ponta. Gravar pequeno nonce no diretório de diagnóstico autorizado e aguardar resposta da VM com geração e hash. Sem VM exibir desconhecido. Não inferir estado global do cliente.
- [ ] **V2.3** VM1 restaura opencode-data local, preserva diretórios existentes com backup antes dos links workspace e outputs. Backup SQLite consistente, lock único, autosync 5 min e manual, ultimo-sync.json. Limitar --delete ao espelho validado, manter última versão boa. Falta: autosync de 5 min numa VM real e o notebook completo.

## Aceite CP2

- [ ] Pausar Drive, testar caminho offline e reiniciar VM. Sonda antiga nunca confirma nova sessão. Recuperar conversa e arquivo com hash igual sem apagar originais. Falta: pausar o Drive neste PC e o caminho offline.
- [ ] Registrar versão, cenário, comando ou ação, esperado, observado e evidência sanitizada. Separar simulação de execução real.

## Revisão da interface

- [x] **critique** — confirmar se a pessoa identifica quando pode usar “Abrir Meu Drive” e o que acontece se falhar.
- [x] **polish** — conferir espera, indisponibilidade, erro e recuperação sem perder a seleção.
- [ ] **layout** — validar teclado, janela 1280 × 720 e escala de 150% com rolagem. Falta: percorrer a página inteira só com Tab.
- [ ] **typeset** — conferir acentos, números pt-BR, alto contraste e leitura pelo Narrador. Falta: Narrador e tema de contraste real no EXE.
- [x] **animate** — indicar progresso real e respeitar movimento reduzido. Evitar percentual inventado.
