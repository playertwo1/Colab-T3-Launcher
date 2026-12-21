# V1 · Instalar e abrir o EXE

**Em validação** · [Evidências](../../evidencias/V1.md) · [Índice](../DUAS-VMS.md) · [Decisões](DECISOES.md) · Pré-requisito — CP0.

![Instalar e abrir o EXE](telas/V1-windows.svg)

## Subfases

- [ ] **V1.1** Provar backend Rust, Tauri 2, React, TypeScript e Vite com instalador win-x64 por usuário e interface local. Empacotar adaptadores versionados. Janela deve iniciar sem PowerShell, WSL ou internet. Oferecer diagnóstico de dependências sem elevar o app.
- [ ] **V1.2** Migrar Iniciar, Parar VM, Cancelar espera L4, Atualizar, Configurar OpenCode, logs, fases, GPU, VRAM, Ollama e seis perfis incluindo Maya em Compatibilidade. Respeitar confirmações, conta e ausência de troca automática.
- [ ] **V1.3** Revalidar em Rust o fluxo comprovado em WPF. Processo WSL assíncrono com argumentos separados, stdout e stderr drenados, timeout e reconciliação. Fechar janela oferece manter sessão ou encerrar com verificação. Preservar BAT como recuperação.

## Aceite CP1

- [ ] Em Windows limpo abrir pelo menu Iniciar e exibir dependências ausentes. Simular processo lento e clique duplo, garantir uma operação e janela responsiva. Comparar cada ação antiga.
- [ ] Registrar versão, cenário, comando ou ação, esperado, observado e evidência sanitizada. Separar simulação de execução real.

## Revisão da interface

- [x] **critique** — confirmar se a pessoa identifica quando pode usar “Verificar instalação” e o que acontece se falhar.
- [x] **polish** — conferir espera, indisponibilidade, erro e recuperação sem perder a seleção.
- [x] **layout** — validar teclado, janela 1280 × 720 e escala de 150% com rolagem.
- [ ] **typeset** — conferir acentos, números pt-BR, alto contraste e leitura pelo Narrador. Falta: Narrador e tema de contraste real no EXE.
- [x] **animate** — indicar progresso real e respeitar movimento reduzido. Evitar percentual inventado.
