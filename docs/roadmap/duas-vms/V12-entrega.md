# V12 · Atualizar e recuperar

**Não iniciada** · [Índice](../DUAS-VMS.md) · [Decisões](DECISOES.md) · Pré-requisito — Todos os fluxos habilitados aprovados.

![Atualizar e recuperar](telas/V12-entrega.svg)

## Subfases

- [ ] **V12.1** Gerar pacote win-x64 autocontido com EXE Tauri, frontend local e WebView2 de versão fixa incluído. Atualizar esse runtime a cada entrega de segurança. Testar em Windows limpo sem internet, WebView2 pré-instalado, Node.js ou .NET. Documentar tamanho e distinguir o pacote completo do EXE isolado. Consultar [distribuição Windows do Tauri](https://v2.tauri.app/distribute/windows-installer/). Publicar build e instalador com versão, assinatura quando disponível e SHA-256. Validar upgrade, rollback e desinstalação preservando Drive, ajustes e credenciais. Descrever dependências externas.
- [ ] **V12.2** Gerar duas-vms-colab.zip privado com dois notebooks autônomos, ponte, INSTALACAO-PC.md, scripts PS1 idempotentes de instalação e verificação, LEIA-ME.txt e CHANGELOG.md. Separar distribuição pública das SOULs pessoais.
- [ ] **V12.3** Repetir jornadas em Windows limpo, tela pequena e DPI alto. Relatar PASS, FAIL, BLOCKED ou NOT_RUN por Windows, CLI, L4, Drive, celular, Telegram, player e T3. Registrar versões e custo observado.

## Aceite CP12

- [ ] Instalar, usar cada modo em sequência, recuperar após falha e desinstalar sem perda. Nenhuma chave, saída sensível ou log privado nos artefatos. Identificar integrações indisponíveis antes de distribuir.
- [ ] Registrar versão, cenário, comando ou ação, esperado, observado e evidência sanitizada. Separar simulação de execução real.

## Revisão da interface

- [ ] **critique** — confirmar se a pessoa identifica quando pode usar “Exportar diagnóstico” e o que acontece se falhar.
- [ ] **polish** — conferir espera, indisponibilidade, erro e recuperação sem perder a seleção.
- [ ] **layout** — validar teclado, janela 1280 × 720 e escala de 150% com rolagem.
- [ ] **typeset** — conferir acentos, números pt-BR, alto contraste e leitura pelo Narrador.
- [ ] **animate** — indicar progresso real e respeitar movimento reduzido. Evitar percentual inventado.
