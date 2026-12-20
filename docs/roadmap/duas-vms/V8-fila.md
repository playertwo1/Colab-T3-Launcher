# V8 · Organizar a entrada

**Não iniciada** · [Índice](../DUAS-VMS.md) · [Decisões](DECISOES.md) · Pré-requisito — CP4.

![Organizar a entrada](telas/V8-fila.svg)

## Subfases

- [ ] **V8.1** Ler midia-av1/entrada sem modificar. Esperar arquivo estável e upload confirmado. Extrair ffprobe, ano, título limpo, S01E02 e 1x02, áudio, cor, legendas, anexos e tamanho.
- [ ] **V8.2** Gerar estado/_relatorio.json e CSV com destino Filmes/Título (Ano) ou Series/Título/Season 01. Excluir sample e trailer, segurar todos os conflitos inclusive diferenças de caixa. Mostrar origem e destino lado a lado.
- [ ] **V8.3** Resolver por escolha explícita sem substituir existente. Distinguir saída válida, parcial e danificada. Pôster genérico só com um vídeo. Conferir formato real da imagem.

## Aceite CP8

- [ ] Lote sintético de 12 produz 9 elegíveis, 2 bloqueados e 1 ignorado. Segundo scan idêntico e hashes originais iguais. Testar temporada e filme homônimos.
- [ ] Registrar versão, cenário, comando ou ação, esperado, observado e evidência sanitizada. Separar simulação de execução real.

## Revisão da interface

- [ ] **critique** — confirmar se a pessoa identifica quando pode usar “Analisar pasta” e o que acontece se falhar.
- [ ] **polish** — conferir espera, indisponibilidade, erro e recuperação sem perder a seleção.
- [ ] **layout** — validar teclado, janela 1280 × 720 e escala de 150% com rolagem.
- [ ] **typeset** — conferir acentos, números pt-BR, alto contraste e leitura pelo Narrador.
- [ ] **animate** — indicar progresso real e respeitar movimento reduzido. Evitar percentual inventado.
