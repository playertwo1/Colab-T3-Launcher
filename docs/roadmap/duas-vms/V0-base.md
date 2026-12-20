# V0 · Validar os notebooks v3

**Em validação** · [Evidências](../../evidencias/V0.md) · [Índice](../DUAS-VMS.md) · [Decisões](DECISOES.md) · Pré-requisito — Nenhum.

![Validar os notebooks v3](telas/V0-base.svg)

## Subfases

- [x] **V0.1** Registrar hashes dos três anexos e guardar originais privados. Extrair AGENTES da célula 16 e BRIDGE_PY da 22 de OpenCode, módulo _b64 da 9 de Mídia. Gerar os notebooks de fontes revisáveis e comparar bytes.
- [x] **V0.2** Reproduzir falha da GUI com log sanitizado em conta de teste. Congelar contratos de Colab-T3-GUI.Core.psm1, colab-t3.sh, configurar-opencode.ps1 e colab_mcp.py. Inventariar menus do BAT e salvar exemplos de saída.
- [ ] **V0.3** Criar testes sem rede com Drive temporário, CLI falsa e HTTP local. Rodar AST sem magias, validar JSON e procurar segredos também em outputs e strings decodificadas.

## Aceite CP0

- [x] Regenerar duas vezes sem diferença funcional. Se faltar uma SOUL, interromper a montagem. Zero credencial ou texto privado no pacote público.
- [x] Registrar versão, cenário, comando ou ação, esperado, observado e evidência sanitizada. Separar simulação de execução real.

## Revisão da interface

- [ ] **critique** — confirmar se a pessoa identifica quando pode usar “Conferir fontes” e o que acontece se falhar.
- [ ] **polish** — conferir espera, indisponibilidade, erro e recuperação sem perder a seleção.
- [ ] **layout** — validar teclado, janela 1280 × 720 e escala de 150% com rolagem.
- [ ] **typeset** — conferir acentos, números pt-BR, alto contraste e leitura pelo Narrador.
- [ ] **animate** — indicar progresso real e respeitar movimento reduzido. Evitar percentual inventado.
