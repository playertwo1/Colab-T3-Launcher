# V5 · Programar com Glimmer

**Não iniciada** · [Índice](../DUAS-VMS.md) · [Decisões](DECISOES.md) · Pré-requisito — CP4.

![Programar com Glimmer](telas/V5-opencode.svg)

## Subfases

- [ ] **V5.1** Fixar versão OpenCode 1.x testada e digest do modelo. Restaurar ollama-models, iniciar um serve com Flash Attention e contexto igual ao limite do provedor. Só ollama/muse-glimmer-1.5 em model e small_model. Sem nuvem ou fallback.
- [ ] **V5.2** Validar build principal, plan e seis textos originais com preâmbulo. temis 0,1, nous 0,4, demais 0,3. Preservar AGENTS.md. Permissão total implica acesso a tudo montado. Mostrar alcance antes de conectar, usar projeto versionado descartável no piloto.
- [ ] **V5.3** Rodar opencode run e ferramenta real em workspace. Medir 256K com entrada longa e reserva para 16K de saída, VRAM, RAM, offload, latência e tokens/s. 512K só depois. Em OOM reportar e oferecer recalibração explícita.

## Aceite CP5

- [ ] Editar e testar arquivo sintético, conferir diff no PC e recuperar sessão em nova VM sem baixar pesos novamente. Queda do Ollama gera erro visível e zero chamadas a outro modelo.
- [ ] Registrar versão, cenário, comando ou ação, esperado, observado e evidência sanitizada. Separar simulação de execução real.

## Revisão da interface

- [ ] **critique** — confirmar se a pessoa identifica quando pode usar “Testar agente” e o que acontece se falhar.
- [ ] **polish** — conferir espera, indisponibilidade, erro e recuperação sem perder a seleção.
- [ ] **layout** — validar teclado, janela 1280 × 720 e escala de 150% com rolagem.
- [ ] **typeset** — conferir acentos, números pt-BR, alto contraste e leitura pelo Narrador.
- [ ] **animate** — indicar progresso real e respeitar movimento reduzido. Evitar percentual inventado.
