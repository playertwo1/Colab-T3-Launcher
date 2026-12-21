# Comparação de ações: Central WPF × Central Rust (CP1)

- **Data:** 21/12/2026
- **Versão:** 0.1.0
- **Commit atual:** `1655c13` (`git rev-parse --short HEAD`)
- **Simulação e execução real ficam separadas:** a coluna "Teste no EXE" só registra o que foi observado no EXE Rust (`docs/evidencias/V1.md`, seções da Central Rust). "Só simulado" indica cobertura apenas por testes automatizados. Nada aqui foi executado nesta comparação.

**Fontes:** lista do WPF em `docs/migracao/INVENTARIO-WPF.md` §1.3 (base do inventário: commit `00524af`); comandos em `central/src-tauri/build.rs`; implementações em `central/src-tauri/src/*.rs` e `central/crates/central-core/src`; páginas em `central/src/paginas/Pagina*.tsx`.

**Limite desta leitura:** o lado WPF vem do inventário, com as referências `arquivo:linha` que ele registra. Só alguns pontos foram reconferidos no código WPF (`src/CentralColab.App/Servicos/ServicoDialogoWpf.cs:61-95`). Os timeouts do Rust foram lidos nas constantes.

**Contagem:** 41 ações do WPF em 10 páginas (8 atalhos de navegação contam uma a uma). Visão geral 10 · Sessão 7 · Google Drive 5 · Consumo 1 · OpenCode 3 (1 própria + 2 herdadas) · Mídia AV1 2 (herdadas) · T3 Code 4 · Diagnóstico 2 · Compatibilidade 6 · Configurações 1.

Legenda: **Sim** = mesmo processo/efeito conferido no código. **Diferente** = explicado em uma frase, com `arquivo:linha`.

---

## 1. Visão geral (WPF: 10 · Rust: `PaginaVisaoGeral.tsx`)

| Ação WPF | Comando Rust | Processo/efeito igual? | Confirmação igual? | Timeout igual? | Teste no EXE |
|---|---|---|---|---|---|
| 8 atalhos de navegação (`ItemEstado.abrir`) | Nenhum (navegação local `selecionar`, `PaginaVisaoGeral.tsx:118`) | Sim (sem processo) | Não se aplica | Não se aplica | NOT_RUN por atalho; "Visão geral ao abrir" PASS (cartões exibidos) |
| `AcaoPrincipal` (vai a Compatibilidade) | Nenhum (`PaginaVisaoGeral.tsx:97`) | Sim | Não se aplica | Não se aplica | NOT_RUN (sem linha própria) |
| `AcaoSecundaria` (vai a Diagnóstico) | Nenhum (`PaginaVisaoGeral.tsx:101`) | Sim | Não se aplica | Não se aplica | NOT_RUN (sem linha própria) |
| *Extra Rust:* botão Atualizar | `diagnostico_consultar`, `vm_situacao`, `consumo_situacao`, `sessao_estado`, `opencode_consultar`, `midia_consultar` (`PaginaVisaoGeral.tsx:53-55`) | Diferente: não existe no WPF (o WPF só atualiza por evento das outras páginas, `VisaoGeralViewModel.cs:138-149`). Ação nova, sem processo novo além das leituras | Não se aplica | Não se aplica | PASS ("Atualizar Visão geral e abrir Google Drive em seguida", com risco anotado) |

## 2. Sessão (WPF: 7 · Rust: `PaginaSessao.tsx`)

| Ação WPF | Comando Rust | Processo/efeito igual? | Confirmação igual? | Timeout igual? | Teste no EXE |
|---|---|---|---|---|---|
| `ComandoAtualizar` (relê estado) | `sessao_estado` via `recarregar` (`PaginaSessao.tsx:68-70`, `comandos_vm.rs:113`) | Sim (só leitura, sem processo) | Não | Sem timeout no Rust; no WPF não verificado no inventário | NOT_RUN (sem linha própria; "Sessão sem pasta do Drive" PASS abre a página) |
| `ComandoConferirSessoes` (`colab sessions`) | `sessoes_conferir` (`comandos_vm.rs:122`) → `sessao/controle.rs:89` (`sessions`, via `wsl`, `controle.rs:60-62`) | Sim (mesmo comando `wsl … colab sessions`, inventário §1.3) | Não | Sim: 75 s (`central-core/src/sessao/controle.rs:18`, `TEMPO_CONSULTA`) | NOT_RUN ("Iniciar e parar VM, troca assistida, conferir sessões") |
| `ComandoAbrirOpenCode` | `sessao_abrir_notebook` (`comandos_vm.rs:128`) → `abrir_notebook` (`sessao.rs:799`) | Sim (abre por `explorer.exe`, `sessao.rs:617`) | Sim: "Abrir mesmo assim" / "Já conferi, abrir" / "Cancelar" (`sessao.rs:448-475`); sem `confirmado` não abre (`sessao.rs:828-830`) | Não se aplica | NOT_RUN (abrir não acionado; "Abrir Explorador e navegador" NOT_RUN) |
| `ComandoAbrirMidia` | `sessao_abrir_notebook` com modalidade Mídia (`comandos_vm.rs:128`) | Sim (mesma rotina) | Sim (mesmo diálogo) | Não se aplica | NOT_RUN (igual acima) |
| `ComandoIniciarTroca` | `troca_iniciar` (`comandos_vm.rs:141`) → `iniciar_troca` (`sessao.rs:893`) | Sim (mesma máquina de troca) | **Diferente:** o Rust abre diálogo "Iniciar troca" antes de chamar o comando (`estado-sessao.ts:193-196`; `PaginaSessao.tsx:380-390`). O WPF não tinha confirmação (inventário §1.3) | Não verificado no WPF; no Rust o encerramento usa 150 s (`central-core/src/sessao/controle.rs:20`) | NOT_RUN (troca real gasta UC) |
| `ComandoRetomarTroca` | `troca_retomar` (`comandos_vm.rs:151`) | Sim | **Diferente:** o Rust pergunta "Sim, nenhuma VM ligada" / "Não" só quando a troca pede (`estado-sessao.ts:199-203`; `PaginaSessao.tsx:393-403`). O WPF não confirmava (inventário §1.3) | Não se aplica | NOT_RUN |
| `ComandoCancelarTroca` | `troca_cancelar` (`comandos_vm.rs:163`) → `cancelar_troca` (`sessao.rs:980`) | Sim (sem processo; bloqueio nos passos de encerramento, `sessao.rs:324`) | Não | Não se aplica | NOT_RUN |

## 3. Google Drive (WPF: 5 · Rust: `PaginaGoogleDrive.tsx`)

| Ação WPF | Comando Rust | Processo/efeito igual? | Confirmação igual? | Timeout igual? | Teste no EXE |
|---|---|---|---|---|---|
| `ComandoProcurar` | `drive_procurar` (`drive.rs:541`) | **Diferente:** detecta o cliente com `tasklist.exe /FI "IMAGENAME eq GoogleDriveFS.exe"` (`central-core/src/drive/cliente.rs:55`); o WPF usa `Process.GetProcessesByName` (inventário §1.3). Mesmo resultado, mecanismo diferente. `cliente.rs:4` documenta a escolha | Não | **Diferente:** o WPF não tinha timeout próprio; o Rust limita o `tasklist` a 10 s (`cliente.rs:19`) | PASS ("Abrir a página Google Drive": uma busca, resultado na tela) |
| `ComandoEscolherPasta` | `drive_escolher_pasta` (`drive.rs:589`), seletor do sistema (`drive.rs:32`) | Sim (grava a raiz do Drive) | Não | Não se aplica | NOT_RUN ("Seletor de pasta, abrir Explorador e navegador") |
| `ComandoAbrirMeuDriveWeb` | `drive_abrir_link` com `MeuDriveWeb` (`drive.rs:694`, `drive.rs:699`) | Sim: URL `https://drive.google.com/drive/my-drive` (`central-core/src/drive/destinos.rs:13`) aberta por `explorer.exe` (`drive.rs:454`) | Não | Não se aplica | NOT_RUN |
| `ComandoEmitirSonda` | `drive_emitir_sonda` (`drive.rs:630`) | Sim (grava pedido na pasta de diagnóstico) | Não | Sim: prazo de 10 min (`drive.rs:40`, `PRAZO_SONDA`) | BLOCKED ("Sonda ponta a ponta": exige Drive instalado e login) |
| `ComandoVerificarSonda` | `drive_verificar_sonda` (`drive.rs:654`) | Sim | Não | Não se aplica | BLOCKED (mesma linha) |
| Abrir destinos (`AbrirDestino`) | `drive_abrir_pasta` (`drive.rs:675`) → `explorer.exe` com um argumento (`drive.rs:454`) | Sim | Não | Não se aplica | NOT_RUN |

## 4. Consumo (WPF: 1 · Rust: `PaginaConsumo.tsx`)

| Ação WPF | Comando Rust | Processo/efeito igual? | Confirmação igual? | Timeout igual? | Teste no EXE |
|---|---|---|---|---|---|
| `ComandoAtualizar` (`colab usage`) | `consumo_consultar` (`src-tauri/src/consumo.rs:496`) → `colab usage` via `wsl -d Ubuntu -- bash -lc` (`central-core/src/consumo.rs:741`, `:1289`) | Sim | Não | Sim: 75 s (`central-core/src/consumo.rs:43`; `adaptador.rs:52`, `TIMEOUT_CONSUMO`) | PASS ("Atualizar consumo sem login no Colab": "Login necessário", botões travados durante a consulta). FAIL → corrigido: trocar de página durante a consulta perdia o resultado; agora `consumo_situacao` traz a consulta em curso e o último resultado, e o término emite evento (sucesso ou falha) |
| *Extra Rust:* iniciar e parar monitoramento | `consumo_iniciar_monitoramento` (`consumo.rs:503`), `consumo_parar_monitoramento` (`consumo.rs:512`), botão em `PaginaConsumo.tsx:234` | **Diferente:** o WPF iniciava a releitura sozinho com sessão ativa (`ConsumoViewModel.cs:318`). O Rust tem botão de alternar. Se o comportamento automático também existe no Rust não foi comparado nesta passada | Não | Não verificado nesta passada | BLOCKED ("monitoramento de consumo": exige Drive e login) |

## 5. OpenCode (WPF: 3 · Rust: `PaginaOpenCode.tsx`)

| Ação WPF | Comando Rust | Processo/efeito igual? | Confirmação igual? | Timeout igual? | Teste no EXE |
|---|---|---|---|---|---|
| `ComandoAbrirPainel` (só com sinal recente e `.ts.net`) | `drive_abrir_link` com `PainelOpencode` (`drive.rs:708`) → `url_do_painel` (`drive.rs:438`; sufixo `.ts.net` em `central-core/src/vm.rs:204`) | Sim (recusa sem sinal recente ou sem `.ts.net`, `explorer.exe` em `drive.rs:454`) | Não | Não se aplica | NOT_RUN (abertura de links não acionada) |
| `ComandoAtualizar` (herdado, `PaginaVmBase.cs:61`) | `opencode_consultar` (`paginas_vm.rs:307`) via `usar-pagina-vm.ts` e `lib/vm.ts:20` | Sim (só leitura) | Não | Sim: releitura a cada 30 s só com a janela visível (`usar-pagina-vm.ts:1,53-56`; `estado-vm.ts:13`) | NOT_RUN (sem linha própria; "OpenCode e Mídia AV1 sem raiz salva" PASS) |
| `ComandoAbrirNotebook` (herdado, `PaginaVmBase.cs:69`) | `drive_abrir_link` com `NotebookOpencode` (`drive.rs:699`, `url_do_notebook`) | Sim (URL validada antes de abrir, como `ValidadorUrlNotebook`) | Não | Não se aplica | NOT_RUN |

## 6. Mídia AV1 (WPF: 2 herdadas · Rust: `PaginaMidia.tsx`)

| Ação WPF | Comando Rust | Processo/efeito igual? | Confirmação igual? | Timeout igual? | Teste no EXE |
|---|---|---|---|---|---|
| `ComandoAtualizar` (herdado) | `midia_consultar` (`paginas_vm.rs:328`) via `usar-pagina-vm.ts` | Sim (só leitura) | Não | Sim: 30 s, só com janela visível (`usar-pagina-vm.ts:1,53-56`) | NOT_RUN (sem linha própria) |
| `ComandoAbrirNotebook` (herdado) | `drive_abrir_link` com `NotebookMidia` (`PaginaMidia.tsx:83`, `drive.rs:699`) | Sim | Não | Não se aplica | NOT_RUN |

## 7. T3 Code (WPF: 4 · Rust: `PaginaT3Code.tsx`)

| Ação WPF | Comando Rust | Processo/efeito igual? | Confirmação igual? | Timeout igual? | Teste no EXE |
|---|---|---|---|---|---|
| `ComandoTestarConexao` (`uv run --script … --conferir`) | `t3code_testar` (`t3code.rs:276`) com `--conferir` (`t3code.rs:123`) | Sim (mesmos argumentos; teste em `t3code.rs:481`) | Não | Sim: 120 s (`t3code.rs:30`, `TEMPO_LIMITE_TESTE`, aplicado em `t3code.rs:137`) | PASS ("Testar conexão (--conferir, só leitura)": ponte respondeu com 6 ferramentas) |
| `ComandoCancelarTeste` | `t3code_cancelar_teste` (`t3code.rs:292`) → árvore com `taskkill /T /F` (`central-core/src/processos.rs:18-19`) | Sim (mata a árvore, como `Kill(entireProcessTree: true)`) | Não | Não se aplica | NOT_RUN no EXE; só simulado |
| `ComandoCopiarComando` (copia `uv`) | Sem comando Rust: cópia pela interface (`PaginaT3Code.tsx:132`, `lib/t3code.ts:27`) | Sim | Não | Não se aplica | PASS ("Copiar comando": `Get-Clipboard` devolveu `uv`) |
| `ComandoCopiarArgumentos` (copia `run --script "<caminho>"`) | Sem comando Rust (`PaginaT3Code.tsx:132`) | Sim | Não | Não se aplica | NOT_RUN (sem linha em V1) |

## 8. Diagnóstico (WPF: 2 · Rust: `PaginaDiagnostico.tsx`)

| Ação WPF | Comando Rust | Processo/efeito igual? | Confirmação igual? | Timeout igual? | Teste no EXE |
|---|---|---|---|---|---|
| `ComandoVerificar` (7 sondas, §1.4) | `diagnostico_consultar` (`src-tauri/src/lib.rs:26`) → sondas em `central-core/src/diagnostico.rs` (`sonda_wsl` :229, `sonda_ubuntu` :242, `sonda_colab` :300, `sonda_google_drive` :326, `sonda_tailscale` :358, `sonda_opencode` :391, `sonda_powershell7` :418). `tasklist` do Drive em :329-330 | Sim (mesmos 7 itens e comandos) | Não | Sim: 10 s por sonda (`central-core/src/diagnostico.rs:24`, `TEMPO_LIMITE_SONDA`) | PASS ("Diagnóstico com processos reais": 5 de 7 concluídos, pendências conferidas) |
| `ComandoExportar` (grava `.txt`) | `diagnostico_exportar` (`src-tauri/src/exportacao_diagnostico.rs`), diálogo de salvar aberto pelo Rust | Sim: nome padrão `diagnostico-central-colab-{yyyyMMdd-HHmmss}.txt` (UTC), filtro .txt, gravação atômica, mesmas máscaras. **Diferente:** só habilita com verificação concluída (o WPF deixava sempre habilitado) e a linha "Windows:" traz só a arquitetura | Sim (escolha do arquivo; cancelar não grava) | Não se aplica | PASS (cancelar sem erro; arquivo gravado com o nome de usuário mascarado) |

## 9. Compatibilidade (WPF: 6 · Rust: `PaginaCompatibilidade.tsx`)

| Ação WPF | Comando Rust | Processo/efeito igual? | Confirmação igual? | Timeout igual? | Teste no EXE |
|---|---|---|---|---|---|
| `ComandoIniciar` (`--gui-start`) | `vm_iniciar` (`comandos_vm.rs:54-59`, exige `confirmado`) → `--gui-start` (`central-core/src/adaptador.rs:363`), índice e `s` no stdin (`adaptador.rs:304`) | Sim | Sim: diálogo "Iniciar VM no Colab" com botões "Iniciar VM" e "Voltar" (`PaginaCompatibilidade.tsx:330-340`; `estado-compatibilidade.ts:238`) | Sim: sem timeout nos dois (WPF espera HTTP 503 por até 30 min) | PASS para "Voltar" (nada iniciado). Confirmar "Iniciar VM": NOT_RUN (gasta UC) |
| `ComandoCancelarEspera` (escreve `P`) | `vm_cancelar_espera` (`comandos_vm.rs:64`) → `adaptador.rs:421-440`, escreve `"P"` | Sim | Não | Não se aplica | NOT_RUN (sem linha própria) |
| `ComandoParar` (`--stop`, nunca `stop --all`) | `vm_parar` (`comandos_vm.rs:70`, exige `confirmado`) → `--stop` (`adaptador.rs:450`) | Sim | Sim: "Parar VM no Colab" com "Parar VM" e "Voltar" (`PaginaCompatibilidade.tsx:343-352`; `estado-compatibilidade.ts:243`) | Sim: 150 s (`adaptador.rs:50`, `TIMEOUT_PARAR`) | NOT_RUN (exige sessão real) |
| `ComandoAtualizarEstado` (`--status-json`) | `vm_status` (`comandos_vm.rs:48`) → `adaptador.rs:268` | Sim | Não | Sim: 45 s (`adaptador.rs:49`, `TIMEOUT_STATUS`) | PASS parcial (abertura lê situação e perfis); ação de atualizar sem linha própria |
| `ComandoConfigurarOpenCode` (`pwsh -NoProfile -NoExit -ExecutionPolicy Bypass -File …`) | `vm_configurar_opencode` (`comandos_vm.rs:85`) → `launcher.rs:88-112` (mesmos argumentos, `-NoExit` em `launcher.rs:103`) | **Diferente:** o Rust procura o PowerShell 7 em `Program Files\PowerShell\7` antes do PATH e recusa `pwsh` embutido sem módulos (`launcher.rs:61-80`; teste em `launcher.rs:236`). O WPF usa `pwsh.exe` do PATH (`ServicoDialogoWpf.cs:61-66`) | Não | Não há timeout nos dois | NOT_RUN (sem linha em V1) |
| `ComandoAbrirCentralAntiga` (`Colab-T3.bat`) | `vm_abrir_central_antiga` (`comandos_vm.rs:100`) → `launcher.rs:114-122`, em console novo (`launcher.rs:55`) | Sim (`ServicoDialogoWpf.cs:90-95`, `UseShellExecute`) | Não | Não há timeout nos dois | NOT_RUN (sem linha em V1) |
| *Extra Rust:* diálogo ao fechar a janela (Voltar / Manter sessão ligada / Encerrar VM e verificar) | `janela_decidir_fechamento` (`comandos_vm.rs:190`) → `janela.rs:124-145` | Sim: a janela só fecha com a parada confirmada (`janela.rs:8-9`) | Sim: mesmas três opções (`DialogoFechamentoJanela.tsx:121-123`). Rótulo "Manter sessão ligada" não consta no inventário | Não se aplica | PASS ("Fechar a janela sem VM nem troca"); NOT_RUN no diálogo com sessão ativa |

## 10. Configurações (WPF: 1 · Rust: `PaginaConfiguracoes.tsx`)

| Ação WPF | Comando Rust | Processo/efeito igual? | Confirmação igual? | Timeout igual? | Teste no EXE |
|---|---|---|---|---|---|
| `ComandoSalvar` (grava `ajustes.json`) | `ajustes_salvar` (`src-tauri/src/ajustes.rs:304`, chamado em `PaginaConfiguracoes.tsx:143`) | Sim | Não | Não se aplica | NOT_RUN (nenhum ajuste salvo na V1). Abrir sem `ajustes.json` PASS (padrões do WPF) |

Validação conferida: `ajustes.rs:155-157` usa a mesma mensagem do WPF, "O intervalo mínimo é 5 segundos.".

---

## Ações do WPF sem equivalente no Rust

Nenhuma. O Exportar diagnóstico, achado sem equivalente nesta comparação, foi portado (`diagnostico_exportar`) e testado no EXE.

## Diferenças intencionais já registradas

Registradas no inventário, não como decisões de implementação do Rust:

- **Confirmação de Iniciar e Retomar troca** (`INVENTARIO-WPF.md` §6.1): o inventário aponta que o WPF não confirma. O Rust passou a confirmar (ver seção 2). **Decisão (21/12/2026):** a troca para uma VM e liga outra, gastando UC; por isso Iniciar troca pede confirmação, e Retomar pergunta explicitamente se nenhuma VM ficou ligada no navegador antes de continuar.
- **Parar VM sem confirmação na GUI legada** (§6.1): não se aplica ao Rust, que mantém a confirmação em `ComandoParar`.
- **Rótulo do perfil 6** (§2.3): divergência de texto entre três fontes, "não corrigido (registrado)". O Rust usa o rótulo do catálogo (V1: "Maya no 6").
- **Vínculo de sessão não ligado em produção** (§2.4 e §6.1): decisão pendente ("decidir se a Rust liga o vínculo"). Não verificado no Rust nesta passada.

Diferenças não registradas como intencionais, que convém registrar ou revisar:

- Detecção do Google Drive por `tasklist`, com limite de 10 s (seção 3, `cliente.rs:4,19,55`).
- Localização do PowerShell 7 (seção 9, `launcher.rs:61-80`).
- Botão de monitoramento de consumo (seção 4).
- Botão Atualizar na Visão geral (seção 1).
