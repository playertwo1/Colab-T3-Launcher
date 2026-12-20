# V4 · Escolher uma VM

**Não iniciada** · [Índice](../DUAS-VMS.md) · [Decisões](DECISOES.md) · Pré-requisito — CP2 e CP3.

![Escolher uma VM](telas/V4-sessao.svg)

## Subfases

- [ ] **V4.1** Vincular IDs privados dos dois notebooks no Drive. Abrir no navegador padrão para autorização e montagem interativas. Não supor que abrir URL, colab url e executar notebook sejam equivalentes.
- [ ] **V4.2** Correlacionar sessions, ID remoto e marcador aleatório da inicialização. Provar visibilidade de runtime criado pelo navegador na CLI. Se não houver identidade inequívoca, manter controle assistido no notebook e bloquear stop remoto.
- [ ] **V4.3** Mutex Windows e nova consulta antes de iniciar. Tratar sessão desconhecida, reinício de kernel e VM perdida. Troca aguarda fim do lote ou checkpoint, sync, parada do bot, encerramento confirmado e só então nova alocação. Jamais stop --all.

## Aceite CP4

- [ ] Duas janelas, queda de rede, nome reutilizado e L4 indisponível não disparam segunda reserva. Confirmar GPU observada e parar exclusivamente sessão vinculada. Não prometer impedir ações manuais externas.
- [ ] Registrar versão, cenário, comando ou ação, esperado, observado e evidência sanitizada. Separar simulação de execução real.

## Revisão da interface

- [ ] **critique** — confirmar se a pessoa identifica quando pode usar “Abrir notebook” e o que acontece se falhar.
- [ ] **polish** — conferir espera, indisponibilidade, erro e recuperação sem perder a seleção.
- [ ] **layout** — validar teclado, janela 1280 × 720 e escala de 150% com rolagem.
- [ ] **typeset** — conferir acentos, números pt-BR, alto contraste e leitura pelo Narrador.
- [ ] **animate** — indicar progresso real e respeitar movimento reduzido. Evitar percentual inventado.
