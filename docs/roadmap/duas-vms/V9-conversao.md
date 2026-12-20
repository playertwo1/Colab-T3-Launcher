# V9 · Converter um arquivo AV1

**Não iniciada** · [Índice](../DUAS-VMS.md) · [Decisões](DECISOES.md) · Pré-requisito — CP8.

![Converter um arquivo AV1](telas/V9-conversao.svg)

## Subfases

- [ ] **V9.1** Testar encode de 0,5 s em av1_nvenc, libsvtav1 e libaom-av1 nessa ordem. Avisar CPU. Exigir 2,2× livre, staging local por item, LIMITE=1 e janela de 300 min sem iniciar novo item após limite.
- [ ] **V9.2** CQ 30 p6 ou SVT CRF 30 preset 6. Copiar vídeo já AV1, todos os áudios, capítulos, bitmap e anexos. Texto em SRT. Conferir HDR10, cor e 10 bits. Avisar perda Dolby Vision antes do reencode.
- [ ] **V9.3** Validar AV1, duração ±2 s, faixas e integridade antes da cópia parcial ao Drive. Verificar tamanho e hash, impedir sobrescrita concorrente, registrar _conversao.jsonl. Retomar por arquivo, revalidar destino e manter original.

## Aceite CP9

- [ ] Interromper cópia, repetir sem duplicar, mover saída de teste e conferir retorno à fila. Liberar lote apenas após reprodução real com áudio, busca, cor e legenda. Mostrar economia inclusive negativa.
- [ ] Registrar versão, cenário, comando ou ação, esperado, observado e evidência sanitizada. Separar simulação de execução real.

## Revisão da interface

- [ ] **critique** — confirmar se a pessoa identifica quando pode usar “Verificar resultado” e o que acontece se falhar.
- [ ] **polish** — conferir espera, indisponibilidade, erro e recuperação sem perder a seleção.
- [ ] **layout** — validar teclado, janela 1280 × 720 e escala de 150% com rolagem.
- [ ] **typeset** — conferir acentos, números pt-BR, alto contraste e leitura pelo Narrador.
- [ ] **animate** — indicar progresso real e respeitar movimento reduzido. Evitar percentual inventado.
