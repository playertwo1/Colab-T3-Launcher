# V10 · Revisar legendas e capa

**Não iniciada** · [Índice](../DUAS-VMS.md) · [Decisões](DECISOES.md) · Pré-requisito — CP9.

![Revisar legendas e capa](telas/V10-legendas.svg)

## Subfases

- [ ] **V10.1** Preservar pt-BR existente. Tentar OpenSubtitles com credenciais opcionais, depois texto traduzível por NLLB e enfim faster-whisper large-v3-turbo com VAD, preferindo áudio por. Não traduzir áudio português nem tratar bitmap como texto.
- [ ] **V10.2** Preservar tempos, até duas linhas de cerca de 42 caracteres e 7 s. Marcar por e pt-BR (gerada por IA), default sem duplicar. Cache em modelos, liberar GPU antes do encode. TMDB opcional com fallback local.
- [ ] **V10.3** Integrar antes do mux final da fase anterior. Exibir amostra e método, registrar erro sem descartar vídeo. Balanço por destino único com bytes antes e depois, falhas e origem das legendas.

## Aceite CP10

- [ ] Testar sem chaves, tradutor falso, áudio português, PGS, rede ausente e capa PNG. Revisar primeiro trecho real no player e registrar qualidade separada do sucesso técnico.
- [ ] Registrar versão, cenário, comando ou ação, esperado, observado e evidência sanitizada. Separar simulação de execução real.

## Revisão da interface

- [ ] **critique** — confirmar se a pessoa identifica quando pode usar “Revisar amostra” e o que acontece se falhar.
- [ ] **polish** — conferir espera, indisponibilidade, erro e recuperação sem perder a seleção.
- [ ] **layout** — validar teclado, janela 1280 × 720 e escala de 150% com rolagem.
- [ ] **typeset** — conferir acentos, números pt-BR, alto contraste e leitura pelo Narrador.
- [ ] **animate** — indicar progresso real e respeitar movimento reduzido. Evitar percentual inventado.
