# Inventário do Central Windows (WPF)

Documento da fase V0 de `docs/roadmap/duas-vms/DECISOES.md#central-windows-em-rust`.
Registra o que o código WPF faz hoje, para orientar a migração para Rust + Tauri 2.

- Base: commit `00524af` (`main`), leitura apenas, sem execução de testes.
- Convenção de caminhos: `<launcher>` = raiz do repositório; `%LOCALAPPDATA%` = pasta local do usuário; `<usuario>` = nome da conta Windows.
- Caminhos `arquivo:linha` apontam para `src/CentralColab.App/...` e `src/CentralColab.Core/...` quando não indicado outro.
- Exemplos de dados são **sintéticos** (valores inventados). Nenhum token, e-mail ou caminho pessoal foi copiado.
- Itens marcados como **não verificado** não foram lidos linha a linha nesta passada.

---

## 1. Páginas, comandos e efeitos

### 1.1 Catálogo

`Paginas/CatalogoPaginas.cs` monta as páginas. Ordem visual (`CatalogoPaginas.cs:125-127`):

- **Principais:** Visão geral, Sessão, Google Drive, Consumo, OpenCode, Mídia AV1, T3 Code, Diagnóstico.
- **Rodapé:** Compatibilidade, Configurações.

Total: **10 páginas**. Todas herdam de `Pagina` (`Paginas/Pagina.cs`), exceto Mídia AV1 e OpenCode, que herdam de `PaginaVmBase` (`Paginas/PaginaVmBase.cs:9`).

`SessaoViewModel` é criada sem `lerVinculo` (`CatalogoPaginas.cs:52-59`), então usa o padrão `() => null`. Ver seção 2.3.

### 1.2 Metadados das páginas

| # | Página | Slug | Ícone (`\uE…`) | Arquivo:linha (metadados) | Subtítulo |
|---|---|---|---|---|---|
| 1 | Visão geral | `visao-geral` | `E80F` | `VisaoGeralViewModel.cs:43-47` | Resumo atual da VM Colab, consumo de unidades e dependências locais |
| 2 | Escolher uma VM (Sessão) | `sessao` | `E8AB` | `SessaoViewModel.cs:201-205` | Use uma VM por vez. Abra o notebook ou faça a troca assistida. |
| 3 | Google Drive | `google-drive` | `E753` | `GoogleDriveViewModel.cs:92-96` | Localização da pasta Meu Drive, atalhos e sonda ponta a ponta |
| 4 | Consumo | `consumo` | `E823` | `ConsumoViewModel.cs:45-49` | Unidades de computação, taxa de uso e estimativas da conta Colab |
| 5 | OpenCode | `opencode` | `E756` | `OpenCodeViewModel.cs:23-26` | Estado gravado pelo notebook no Google Drive (somente leitura) |
| 6 | Mídia AV1 | `midia-av1` | `E768` | `MidiaViewModel.cs:32-35` | Estado da VM e relatório de conversão gravados no Google Drive (somente leitura) |
| 7 | T3 Code | `t3-code` | `E943` | `T3CodeViewModel.cs:42-46` | Ligue os agentes do T3 Code às suas VMs |
| 8 | Diagnóstico | `diagnostico` | `E9D9` | `DiagnosticoViewModel.cs:30-44` | Verificação das dependências locais para uso do Colab |
| 9 | Compatibilidade | `compatibilidade` | `E770` | `CompatibilidadeViewModel.cs:44-48` | Controle direto da VM Colab, escolha de perfil e registro de execução |
| 10 | Configurações | `configuracoes` | `E713` | `ConfiguracoesViewModel.cs:37-42` | Notebooks, alertas de consumo e preferências locais do aplicativo |

### 1.3 Ações (ICommand) por página

Tipos: `Comando` (síncrono, `Comum/ComandoAssincrono.cs:5`) e `ComandoAssincrono` (`Comum/ComandoAssincrono.cs:31`, bloqueia execução dupla via `_executando`).

**Visão geral** (`VisaoGeralViewModel.cs`)

| Ação | Linha | Efeito | Processo externo | Confirmação | Cancel./timeout |
|---|---|---|---|---|---|
| 8 atalhos de navegação (`ItemEstado.abrir`) | 68-117 | Troca de página (`navegar`) | Nenhum | Não | — |
| `AcaoPrincipal` | 130 | Vai para Compatibilidade | Nenhum | Não | — |
| `AcaoSecundaria` | 132 | Vai para Diagnóstico | Nenhum | Não | — |

Resumos atualizam por eventos das outras páginas (`VisaoGeralViewModel.cs:138-149`). Google Drive: estado de erro/atenção tem prioridade (`VisaoGeralViewModel.cs:362-371`).

**Sessão** (`SessaoViewModel.cs`) — 7 comandos

| Comando | Linha | Efeito | Processo externo | Confirmação | Cancel./timeout |
|---|---|---|---|---|---|
| `ComandoAtualizar` | 243 | Relê o estado das VMs | Não confirmado nesta leitura | Não | Não verificado |
| `ComandoConferirSessoes` | 248 | Consulta sessões ativas do Colab | `wsl.exe -d Ubuntu -e bash -lc "exec colab \"$@\"" colab sessions` (`Core/Sessao/ControleSessaoColab.cs:14`) | Não | Timeout 75 s; texto "pode levar até 75 segundos" (`SessaoViewModel.cs:599-672`) |
| `ComandoAbrirOpenCode` | 259 | Abre o notebook OpenCode no navegador | `ServicoSistemaWindows.AbrirUrl` (https) | Só se a outra VM estiver sem sinal ou ilegível: "Abrir mesmo assim" / "Cancelar" (548-553) ou "Já conferi, abrir" / "Cancelar" (566-570) | — |
| `ComandoAbrirMidia` | 264 | Abre o notebook Mídia AV1 | Igual acima | Igual acima | — |
| `ComandoIniciarTroca` | 272 | Inicia a troca assistida OpenCode ↔ Mídia (`Core/Sessao/MaquinaTrocaVm.cs:164`) | Pode chamar `colab stop -s <endpoint>` (só se correlação permitir) | **Nenhuma confirmação encontrada** | Ver 2.4 |
| `ComandoRetomarTroca` | 277 | Retoma troca pendente (`MaquinaTrocaVm.cs:196`) | Igual acima | **Nenhuma confirmação encontrada** | — |
| `ComandoCancelarTroca` | 282 | Cancela antes do encerramento (`MaquinaTrocaVm.cs:216`) | Nenhum | Não | Bloqueado após `EncerrandoSessao` (`SessaoViewModel.cs:1052-1066`) |

Bloqueios de abertura: outra VM "Recente" bloqueia (538-544); troca pendente bloqueia (529-535). Confirmação de ausência da VM do navegador: "Confirmar no navegador" / "Sim, nenhuma VM ligada" / "Não" (844-877).

**Google Drive** (`GoogleDriveViewModel.cs`) — 5 comandos

| Comando | Linha | Efeito | Processo externo | Confirmação | Cancel./timeout |
|---|---|---|---|---|---|
| `ComandoProcurar` | 134 | Procura a pasta Meu Drive e o cliente Drive | `Process.GetProcessesByName("GoogleDriveFS")` (~597) | Não | Sem timeout próprio |
| `ComandoEscolherPasta` | 139 | Escolhe a raiz do Drive (grava `raiz_drive`, `GoogleDriveViewModel.cs:280`) | `OpenFolderDialog` | Não | — |
| `ComandoAbrirMeuDriveWeb` | 144 | Abre `https://drive.google.com/drive/my-drive` | `AbrirUrl` | Não | — |
| `ComandoEmitirSonda` | 146 | Grava `pedido-{id}.json` na pasta diagnóstico | Nenhum | Não | Prazo 10 min (`PrazoPadraoSonda`) |
| `ComandoVerificarSonda` | 151 | Lê `resposta-{id}.json` e valida hash | Nenhum | Não | — |

Abrir destinos (`AbrirDestino`) chama `explorer.exe <caminho>` (`IServicoSistema.cs`, `ServicoSistemaWindows.AbrirPasta`).

**Consumo** (`ConsumoViewModel.cs`) — 1 comando

| Comando | Linha | Efeito | Processo externo | Confirmação | Cancel./timeout |
|---|---|---|---|---|---|
| `ComandoAtualizar` | 62 | Consulta unidades e saldo | `wsl.exe -d Ubuntu -- bash -lc "colab usage"` (`Core/Adaptador/ColabAdaptador.cs`, `ConsultarConsumoAsync`) | Não | Timeout 75 s no adaptador |

Polling só enquanto a sessão estiver confirmada ativa (`ConsumoViewModel.cs:318`, `IniciarPollingSeNecessario`), intervalo `intervalo_consulta_segundos` (padrão 30 s, mínimo 5 s). Janela de leitura recente = `max(5 min; 3 × intervalo)` (`LeituraEhRecente`).

**OpenCode** (`OpenCodeViewModel.cs`) — 1 próprio + 2 herdados

| Comando | Linha | Efeito | Processo externo | Confirmação | Cancel./timeout |
|---|---|---|---|---|---|
| `ComandoAbrirPainel` | 34 (`AbrirPainel` 130) | Abre o painel OpenCode | `AbrirUrl` (só se Recente e `https://…ts.net`, porta padrão, sem userinfo) | Não | — |
| `ComandoAtualizar` (herdado) | `PaginaVmBase.cs:61` | Relê `vm.json` | Nenhum | Não | Polling 30 s só visível (`PaginaVmBase.cs:14, 261`) |
| `ComandoAbrirNotebook` (herdado) | `PaginaVmBase.cs:69` | Valida URL (`ValidadorUrlNotebook`) e abre | `AbrirUrl` | Não | — |

**Mídia AV1** (`MidiaViewModel.cs`) — 0 próprios + 2 herdados (mesmos de `PaginaVmBase` acima). Lê `_relatorio.json` e `_conversao.jsonl` (`MidiaViewModel.cs:136`).

**T3 Code** (`T3CodeViewModel.cs`) — 4 comandos

| Comando | Linha | Efeito | Processo externo | Confirmação | Cancel./timeout |
|---|---|---|---|---|---|
| `ComandoTestarConexao` | 80 | Executa o diagnóstico do MCP | `uv run --script <launcher>\central_mcp.py --conferir` (cwd `<launcher>`, args em `T3CodeViewModel.cs:197-204`, saída UTF-8) | Não | `TempoLimiteTeste` 120 s (linha 20) |
| `ComandoCancelarTeste` | 85 | Cancela o teste em andamento | Mata a árvore do processo (`Kill(entireProcessTree: true)`) | Não | — |
| `ComandoCopiarComando` | 89 | Copia `uv` para a área de transferência | Nenhum | Não | — |
| `ComandoCopiarArgumentos` | 93 | Copia `run --script "<caminho>"` | Nenhum | Não | — |

Erros tratados em `ProcessarResultado` (280-388): `uv` ausente (orienta `winget install astral-sh.uv`), tempo esgotado, código ≠ 0, JSON inválido.

**Diagnóstico** (`DiagnosticoViewModel.cs`) — 2 comandos

| Comando | Linha | Efeito | Processo externo | Confirmação | Cancel./timeout |
|---|---|---|---|---|---|
| `ComandoVerificar` | 53 (`VerificarAsync` 79) | Roda 7 sondas (lista em 1.4) | Ver 1.4 | Não | 10 s por sonda |
| `ComandoExportar` | 63 (`ExportarDiagnostico` 145) | Grava relatório `.txt` | `SaveFileDialog` (nome padrão `diagnostico-central-colab-{yyyyMMdd-HHmmss}.txt`) | Sim, escolha do arquivo; cancelar não grava (teste 380) | — |

**Compatibilidade** (`CompatibilidadeViewModel.cs`) — 6 comandos

| Comando | Linha | Efeito | Processo externo | Confirmação | Cancel./timeout |
|---|---|---|---|---|---|
| `ComandoIniciar` | 64 (`IniciarVmAsync`) | Reserva GPU e sobe a VM do perfil escolhido | `wsl.exe -d Ubuntu --cd <launcher> -- bash ./colab-t3.sh --gui-start`; stdin recebe `"<índice>\n"` e `"s\n"` (`Core/Adaptador/ColabAdaptador.cs`, `IniciarAsync`) | **Sim:** "Iniciar VM no Colab" / "Iniciar VM" / "Voltar" (209-213) | Sem timeout (espera HTTP 503 por até 30 min, `colab-t3.sh` `reserve_gpu`) |
| `ComandoCancelarEspera` | 69 (`CancelarEsperaAsync` 316) | Cancela a reserva | Escreve `"P"` no stdin (`CancelarReservaAsync`) | Não | — |
| `ComandoParar` | 74 (`PararVmAsync` 333) | Para a VM | `wsl.exe … ./colab-t3.sh --stop` (timeout 150 s; nunca `stop --all`) | **Sim:** "Parar VM no Colab" / "Parar VM" / "Voltar" (348-352) | 150 s |
| `ComandoAtualizarEstado` | 79 (`AtualizarEstadoAsync` 436) | Consulta estado | `wsl.exe … ./colab-t3.sh --status-json` (timeout 45 s) | Não | 45 s |
| `ComandoConfigurarOpenCode` | 84 | Abre a configuração do OpenCode | `pwsh.exe -NoProfile -NoExit -ExecutionPolicy Bypass -File <launcher>\configurar-opencode.ps1` (`Servicos/ServicoDialogoWpf.cs`) | Não | Não há timeout |
| `ComandoAbrirCentralAntiga` | 88 | Abre a versão antiga | Executa `Colab-T3.bat` (`ServicoDialogoWpf.cs`) | Não | Não há timeout |

Ao fechar o app (`PrincipalViewModel.cs` ~105-140, `MainWindow.xaml.cs:42-61`): se houver operação em andamento ou sessão ativa, pergunta **Voltar / ManterLigada / EncerrarEVerificar**; sem confirmação, mostra "Encerramento não confirmado".

**Configurações** (`ConfiguracoesViewModel.cs`) — 1 comando

| Comando | Linha | Efeito | Processo externo | Confirmação | Cancel./timeout |
|---|---|---|---|---|---|
| `ComandoSalvar` | 55 (`Salvar` 272, `SalvarConfiguracoes` 173) | Grava `ajustes.json` (`TentarAtualizar`, 245) | Nenhum | Não | Desabilitado em modo captura (55) |

Validações (181-221): "Informe um número inteiro de segundos.", "O intervalo mínimo é 5 segundos.", "URL ou ID do notebook inválido.", "Corrija os campos destacados antes de salvar.".

### 1.4 Sondas do Diagnóstico (`Core/Diagnostico/VerificadorDiagnostico.cs`)

| Item | Comando | Obrigatório | Saída esperada |
|---|---|---|---|
| WSL | `wsl.exe --status` | sim | código 0 |
| Ubuntu (WSL) | `wsl.exe -l -q` | sim | lista UTF-16 (`Encoding.Unicode`, linhas 87 e 105) |
| colab (Ubuntu) | `wsl.exe -d Ubuntu -- bash -lc "command -v colab"` | sim | caminho; ausente → "Instale o google-colab-cli no Ubuntu via uv/pip." |
| Google Drive | `tasklist.exe /FI "IMAGENAME eq GoogleDriveFS.exe" /NH` | sim | linha com o processo |
| Tailscale | `tailscale version` | sim | versão |
| OpenCode | `cmd.exe /d /c opencode --version` | sim | versão |
| PowerShell 7 | `pwsh.exe -NoProfile -Command ...` | **não** (opcional) | versão |

Sanitização (`SanitizarTexto`): `%USERPROFILE%` → `<usuario>`; URL de painel `.ts.net` → `<painel-ts.net>`; e-mail → `<email>`; token longo (regex `RegexTokenLongo`, `DiagnosticoViewModel.cs`) → `<token>`. Caminho do projeto permanece legível (teste 483).

---

## 2. Perfis (VMs e modos)

### 2.1 Tabela de perfis

Fontes: `colab-t3.sh` (tabela `profile()`, linhas 12-23; fonte autoritativa), `Core/Perfis/CatalogoPerfis.cs` (espelho, 36 linhas; teste `CatalogoPerfisTests.cs:10` garante igualdade com o `.sh`), `Colab-T3-GUI.ps1` (`$profiles`, linhas 6-13, legado).

| Índice | Nome | GPU | Modelo (Ollama) | VRAM mínima (MiB) | Contexto | Observação |
|---|---|---|---|---|---|---|
| 1 | Gemma 4 26B Q4 | L4 | `gemma4:26b-a4b-it-q4_K_M` | 21500 | 4096 | — |
| 2 | Gemma 4 26B Q8 | A100 | `gemma4:26b-a4b-it-q8_0` | 35000 | 4096 | — |
| 3 | Qwen3-Coder-Next 80B Q4 | H100 | `qwen3-coder-next:q4_K_M` | 70000 | 8192 | — |
| 4 | Gemma 4 12B Q4 | G4 | `gemma4:12b-it-q4_K_M` | 13000 | 4096 | — |
| 5 | Qwen3-Coder 30B Q4 | L4 | `qwen3-coder:30b-a3b-q4_K_M` | 21500 | 4096 | — |
| 6 | GLM-5.3-Flash Uncensored EXL3 2.51 bpw | G4 (96 GB) | `glm-5.3-flash-uncensored-2.51bpw` | 94000 | 131072 | **Maya experimental**: usa `remote-maya.sh` (`colab-t3.sh:137`) |
| **7** | **Muse Glimmer 1.5 30B Q4** | **L4** | **`muse-glimmer-1.5:30b-q4_K`** | **21500** | **262144** | **256K experimental** (ver 2.2) |

Menu: `Perfil [1-7]:` (`colab-t3.sh:327`). `mcp-colab-bridge.sh:8` aceita `^[1-7]$`. `colab-t3.sh --self-test` imprime os perfis 1-7 e "PASS: sintaxe do preparador e perfis; nenhuma GPU iniciada." (linhas 28-33).

### 2.2 O que é o perfil 7

**Perfil 7 = Muse Glimmer 1.5 30B Q4 / L4 (256K experimental).** Identificado em:

- `colab-t3.sh` (caso `7)` na tabela `profile()`).
- `Core/Perfis/CatalogoPerfis.cs` (índice 7).
- `Colab-T3-GUI.ps1` (sétimo item de `$profiles`).
- `README.md:118`: "**Perfil 7: Muse Glimmer 1.5 30B Q4 / L4 (256K experimental).**" (Ollama ≥ 0.40.25, contexto 262144, Flash Attention, KV q4_0, uma requisição por vez).
- `CHANGELOG.md:15`: "A ponte MCP antiga aceita o perfil 7."
- `configurar-opencode.ps1`: modelo `muse-glimmer-1.5:30b-q4_K` (~linha 51), contexto 262144.
- `central_mcp.py:30`: `MODELO` = `muse-glimmer-1.5`.
- `testes-locais.sh:140-142`: `printf 'i\n7\ns\np\ns\n' | MOCK_MODEL=muse-glimmer-1.5:30b-q4_K bash colab-t3.sh` espera `PRONTO`.

Tratamento especial em `remote.sh`:

- Exige L4; senão aborta com "Perfil Muse 256K exige uma L4. Nada foi baixado." (linhas 10-13).
- Ativa Flash Attention e KV q4_0 (linhas 22-25).
- Exige Ollama ≥ 0.40.25 (linhas 38-46).
- Verifica contexto carregado = 262144 e 100 % na GPU; senão "Muse 256K nao confirmado integralmente na GPU..." (linhas 58-80).

Não existe "menu numerado 7" no `.bat`: o `7` é o índice aceito no prompt.

### 2.3 Divergências a tratar na migração

- **Rótulo do perfil 6** difere em três fontes: `colab-t3.sh` / `CatalogoPerfis` dizem "...EXL3 2.51 bpw / G4 96 GB (Maya experimental)"; `Colab-T3-GUI.ps1` diz "...2.51 bpw / G4 (Maya experimental)"; `configurar-opencode.ps1` diz "GLM-5.3-Flash Uncensored (Colab G4 / Maya)". Não corrigido (registrado).
- **Vínculo de sessão não ligado em produção** (ver 2.4).

### 2.4 Vínculo de sessão e troca assistida

`ArmazenamentoVinculoSessao` e `VinculoSessao.Criar` são usados **somente em testes** (`SessaoTestes.cs:29-30, 83`; `TrocaAssistidaTestes.cs:100`). `SessaoViewModel._lerVinculo` cai em `() => null` e `CatalogoPaginas` não passa leitor. Consequência no app: a correlação é sempre `NaoVinculada`, `PermiteParar` é falso, e `PassosTrocaAssistida.EncerrarSessaoAsync` retorna Ok com "O notebook pediu o desligamento da VM." Ou seja, na troca o encerramento depende do notebook, não do `colab stop`.

Passos da troca (`Core/Sessao/MaquinaTrocaVm.cs:136-143`): NaoIniciada → AguardandoFimLoteOuCheckpoint → SincronizandoEConfirmando → ParandoPonteTelegram → EncerrandoSessao → ConfirmandoAusencia → LiberandoNovaReserva → Concluida (também Interrompida e Cancelada). Ponte Telegram é pulada para Mídia (`PassosTrocaAssistida.cs`). Conversão em andamento bloqueia ("Há um vídeo em conversão.").

---

## 3. Formatos persistidos

Todos em `%LOCALAPPDATA%\CentralColab\` salvo indicação. Escrita atômica = `EscritaAtomicaArquivo` (arquivo temporário `.{nome}.{guid}.tmp`, `FileOptions.WriteThrough`, `File.Move(overwrite: true)`).

| # | Arquivo | Quem escreve | Quem lê | Formato | Esquema | Atômico |
|---|---|---|---|---|---|---|
| 3.1 | `ajustes.json` | App (`ArmazenamentoAjustes`, `Core/Ajustes/ArmazenamentoAjustes.cs`) | App; `central_mcp.py` (`raiz_drive`, UTF-8 com BOM tolerado) | JSON identado | `versao_esquema = 1` | **Sim** |
| 3.2 | `consumo.jsonl` | App (`HistoricoConsumoJsonl.cs:64`) | App | JSONL, uma linha por leitura, append-only com trava | Sem versão | Não (append com trava); linhas corrompidas são contadas e ignoradas |
| 3.3 | `troca.json` | App (`MaquinaTrocaVm`) | App | JSON | Sem versão | **Sim** (escrita); leitura direta |
| 3.4 | `vinculo-sessao.json` | Somente testes | Somente testes | JSON | Sem versão | Escrita sim, leitura direta |
| 3.5 | `logs\falhas.log` | App (`Comum/RegistroFalhas.cs`) | Usuário | Texto UTF-8, append | — | Não |
| 3.6 | `<raiz>\opencode-glimmer-colab\logs\vm.json` | Notebook OpenCode | App (`Core/Vm/EstadoVm.cs`); `central_mcp.py` | JSON | Sem versão | Escrita externa |
| 3.7 | `<raiz>\midia-av1\estado\vm.json` | Notebook Mídia | App; `central_mcp.py` | JSON | Sem versão | Escrita externa |
| 3.8 | `<raiz>\opencode-glimmer-colab\logs\ultimo-sync.json` | Google Drive / notebook | App (`Core/Drive/LeitorUltimoSync.cs`) | JSON | Sem versão | Externa |
| 3.9 | `<raiz>\opencode-glimmer-colab\diagnostico\pedido-{id}.json` e `resposta-{id}.json` | App grava `pedido`; notebook grava `resposta` | App (`Core/Drive/SondaDrive.cs`) | JSON | Sem versão | Pedido atômico; app remove só os próprios |
| 3.10 | `<raiz>\midia-av1\estado\_relatorio.json` e `_conversao.jsonl` | Notebook Mídia | App (`Core/Midia/LeitorRelatorioMidia.cs`) | JSON + JSONL | Sem versão | Externa; limite 50 MiB |
| 3.11 | Arquivo de diagnóstico `.txt` | App (escolha do usuário, `ServicoSalvarArquivoWpf`) | Usuário | Texto UTF-8 sem BOM, sanitizado | — | Não |
| 3.12 | Mutex de instância única (não é arquivo) | App | — | Mutex nomeado `Local\CentralColab.App.{identidade}` (`Comum/InstanciaUnica.cs:17`) | — | — |
| 3.13 | Mutex de início | App | — | `Local\CentralColab.InicioSessao` (`Core/Sessao/TravaInicioSessao.cs`) | — | — |

Arquivos do lado WSL (não do app, mas lidos/escritos pelo fluxo): `~/.local/state/colab-t3/{runtime, ready, phase, tunnel.pid}`, `~/.ssh/known_hosts` (fixado no primeiro início), `stop.lock`, `menu.lock`, `mcp-kernel.lock` (`colab-t3.sh`, `mcp-colab-bridge.sh`).

Arquivos externos ao app mas criados pelo setup: `opencode.json` (e backup `opencode.json.bak-<yyyyMMdd-HHmmss-fff>`), escrito por `configurar-opencode.ps1` com escrita atômica.

Tarefas do MCP: `<raiz>\opencode-glimmer-colab\tarefas\{id}.pedido.json` e `{id}.resultado.json` (escritos por `central_mcp.py`; resultado vinculado por SHA-256).

### 3.1 `ajustes.json` — campos

| Campo | Tipo | Padrão | Observação |
|---|---|---|---|
| `versao_esquema` | int | 1 | |
| `raiz_drive` | string ou null | null | Escolhido pelo usuário; nunca trocado sozinho (teste `LocalizadorDrive_DriveAusente…`) |
| `notebook_opencode` | string ou null | null | URL https ou ID |
| `notebook_midia` | string ou null | null | URL https ou ID |
| `alertas_consumo` | objeto | `ativos=true` | `ativos` bool, `saldo_minimo` decimal ou null, `taxa_horaria_maxima` decimal ou null (`AlertasConsumoAjustes.Ativos = true`, `AjustesUsuario.cs:9`) |
| `intervalo_consulta_segundos` | int | 30 | mínimo 5 |
| (extras) | qualquer | — | Preservados (`JsonExtensionData`); chaves com `senha`, `password`, `token`, `secret`, `segredo`, `apikey`, `api_key`, `credencial`, `credential` são recusadas |

O WPF também grava o campo calculado `"IntervaloConsulta": "HH:MM:SS"` (propriedade `AjustesUsuario.IntervaloConsulta`, `AjustesUsuario.cs:50`, igual a `max(5 s; intervalo_consulta_segundos)`); o leitor deve aceitar esse campo sem tratá-lo como fonte de verdade.

Corrompido: renomeado para `ajustes.corrompido-{yyyyMMdd-HHmmssfff}[-n].json`; retorna padrão com aviso.

**Exemplo sintético:**

```json
{
  "versao_esquema": 1,
  "raiz_drive": "C:\\Usuarios\\<usuario>\\Meu Drive",
  "notebook_opencode": "https://colab.research.google.com/drive/EXEMPLO_ID_0001",
  "notebook_midia": "EXEMPLO_ID_0002",
  "alertas_consumo": { "ativos": true, "saldo_minimo": 10.0, "taxa_horaria_maxima": 2.5 },
  "intervalo_consulta_segundos": 30
}
```

### 3.2 `consumo.jsonl` — campos (uma linha por leitura)

| Campo | Tipo | Observação |
|---|---|---|
| `instanteUtc` | string ISO-8601 UTC | |
| `estado` | string (nome do enum) | `Disponivel`, `AutenticacaoNecessaria`, `Indisponivel`, `FormatoDesconhecido` |
| `saldo` | decimal ou null | |
| `taxaHoraria` | decimal ou null | |
| `atribuicoesAtivas` | int ou null | |
| `mensagem` | string | Sanitizada (URL → `[URL-REMOVIDA]`, e-mail → `[EMAIL-REMOVIDO]`) |

**Exemplo sintético:**

```json
{"instanteUtc":"2026-05-10T14:00:00Z","estado":"Disponivel","saldo":42.5,"taxaHoraria":1.2,"atribuicoesAtivas":1,"mensagem":""}
```

### 3.3 `troca.json` — campos

Enums são gravados como **inteiro** (índice na ordem declarada no C#), como o `System.Text.Json`
grava um enum sem conversor. Gravado com `WriteIndented` (2 espaços).

| Campo | Tipo |
|---|---|
| `id_troca` | string (32 hex) |
| `origem`, `destino` | inteiro: `ModalidadeVm` (0 = `OpenCode`, 1 = `Midia`) |
| `estado_atual` | inteiro: índice de `EstadoPassoTroca` (tabela abaixo) |
| `proximo_passo` | inteiro ou null: índice de `EstadoPassoTroca` |
| `passos_concluidos` | array de inteiros: índices de `EstadoPassoTroca` |
| `motivo` | string ou null |
| `proxima_acao` | string ou null |
| `atualizado_em` | string ISO-8601 com offset, formato `DateTimeOffset` do STJ (ex.: `2026-05-10T14:05:00+00:00`) |
| `nova_reserva_liberada` | bool |

Tabela de `EstadoPassoTroca` (`src/CentralColab.Core/Sessao/MaquinaTrocaVm.cs:7-19`):

| Índice | Valor | Índice | Valor |
|---|---|---|---|
| 0 | `NaoIniciada` | 5 | `ConfirmandoAusencia` |
| 1 | `AguardandoFimLoteOuCheckpoint` | 6 | `LiberandoNovaReserva` |
| 2 | `SincronizandoEConfirmando` | 7 | `Concluida` |
| 3 | `ParandoPonteTelegram` | 8 | `Interrompida` |
| 4 | `EncerrandoSessao` | 9 | `Cancelada` |

**Exemplo sintético:**

```json
{"id_troca":"troca-EXEMPLO-01","origem":0,"destino":1,"estado_atual":4,"proximo_passo":5,"passos_concluidos":[1,2],"motivo":null,"proxima_acao":"Confirmar no navegador","atualizado_em":"2026-05-10T14:05:00+00:00","nova_reserva_liberada":false}
```

(Origem 0 = `OpenCode`; destino 1 = `Midia`; estado 4 = `EncerrandoSessao`; próximo passo 5 = `ConfirmandoAusencia`; passos concluídos 1 = `AguardandoFimLoteOuCheckpoint` e 2 = `SincronizandoEConfirmando`.)

### 3.4 `vinculo-sessao.json` — campos (somente testes)

Enums são gravados como **inteiro** (índice na ordem declarada no C#), sem conversor de enum.

| Campo | Tipo |
|---|---|
| `modalidade` | inteiro: `ModalidadeVm` (0 = `OpenCode`, 1 = `Midia`; `VinculoSessao.cs:8-12`) |
| `marcador` | hex (16 bytes aleatórios) |
| `id_remoto` | string ou null |
| `endpoint_remoto` | string ou null (regex `\A[A-Za-z0-9][A-Za-z0-9._:-]*\z`) |
| `nome_sessao` | string ou null |
| `criado_em` | string ISO-8601 com offset, formato `DateTimeOffset` do STJ (ex.: `2026-05-10T14:00:00-03:00`) |
| `origem` | inteiro: `OrigemVinculoSessao` (0 = `Cli`, 1 = `NotebookAssistido`; `VinculoSessao.cs:14-18`) |

**Exemplo sintético:**

```json
{"modalidade":0,"marcador":"0f3a9c12e4b87d65a1c2e3f4a5b6c7d8","id_remoto":"EXEMPLO-ID","endpoint_remoto":"rgl-t3-gpu","nome_sessao":"rgl-t3-gpu","criado_em":"2026-05-10T14:00:00-03:00","origem":0}
```

### 3.5 `falhas.log` — formato

Texto UTF-8 sem BOM, CRLF, uma entrada por bloco terminada por linha vazia (`RegistroFalhas.cs:59-93`). Cabeçalho `[instante] origem=<origem>`, depois `  excecao[n]=<tipo>` para cada exceção interna e a pilha recuada 4 espaços (ou `    (sem pilha disponível)`); sem exceção, `  excecao=desconhecida`. **Não grava a mensagem** da exceção. Exemplo sintético:

```
[2026-05-10T14:10:00.0000000-03:00] origem=Pagina.Atualizar
  excecao[0]=System.InvalidOperationException
    em CentralColab.App.Paginas.ExemploViewModel.Metodo() ...
```

### 3.6 `vm.json` (OpenCode e Mídia) — campos

| Campo | Tipo | Observação |
|---|---|---|
| `modo` | string | `opencode` ou `midia` |
| `geracao_id` | string | |
| `inicio_utc`, `atualizacao_utc` | ISO-8601 UTC | |
| `fase` | string | `encerrado` encerra |
| `contexto` | int | |
| `modelo` | string | |
| `servicos` | objeto de bool | chaves `ollama`, `opencode`, `painel`, `telegram` |
| `painel_url` | string | deve ser https, `.ts.net`, sem userinfo |
| `item_atual` | string | |
| `encoder` | string | |
| `totais` | objeto de int | |

Situações do app (`EstadoVm`): Ausente, Ilegivel, SemSinalRecente, Recente (≤ 5 min), Encerrada.

**Exemplo sintético:**

```json
{"modo":"opencode","geracao_id":"EXEMPLO-GER-01","inicio_utc":"2026-05-10T13:00:00Z","atualizacao_utc":"2026-05-10T14:00:00Z","fase":"ativo","contexto":262144,"modelo":"muse-glimmer-1.5:30b-q4_K","servicos":{"ollama":true,"opencode":true,"painel":true,"telegram":false},"painel_url":"https://exemplo-vm.exemplo.ts.net:8443/","item_atual":"","encoder":"","totais":{}}
```

### 3.7 `ultimo-sync.json` — campos

`quando` (ISO-8601), `motivo`, `resultado` (Ok, Parcial, Erro), `geracao`, `detalhe`. Ausente → "Ausente"; relógio adiantado gera aviso.

**Exemplo sintético:**

```json
{"quando":"2026-05-10T13:55:00Z","motivo":"agendado","resultado":"Ok","geracao":"EXEMPLO-GER-01","detalhe":""}
```

### 3.8 `pedido-{id}.json` / `resposta-{id}.json` (sonda Drive)

- `pedido`: `{"id": "sonda-EXEMPLO01", "nonce": "<hex 16 bytes>", "criado_em": "<ISO-8601>"}`.
- `resposta`: `{"id": "sonda-EXEMPLO01", "geracao": "EXEMPLO-GER-01", "sha256": "<hex>", "respondido_em": "<ISO-8601>"}`.
- ID: `^[A-Za-z0-9_-]{1,64}$`. Estados: Aguardando, Confirmada, SemRetorno, Rejeitada (IdDivergente, HashDivergente, OutraGeracao).

### 3.9 `_relatorio.json` e `_conversao.jsonl` (Mídia)

- `_relatorio.json`: `{"resumo": {…}, "itens": [{"tipo", "titulo", "ano", "temporada", "episodio", "codec_video", "largura", "altura", "tamanho_bytes", "estado_saida", "tem_legenda_pt_br", "origem", "destino", "colisao_destino"}]}`.
- `_conversao.jsonl`: `{"ok", "origem_rel", "destino", "tamanho_antes", "tamanho_depois", "economia_bytes", "economia_pct", "encoder", "duracao_s", "erro", "legenda_pt_br": {"fonte": "…"}, "timestamp"}`.

Problemas (`ProblemaMidia`): Falha, Conflito, SaidaDanificada, SemLegendaPtBr. Linha truncada é ignorada e contada como ilegível.

**Exemplo sintético de linha do JSONL:**

```json
{"ok":true,"origem_rel":"entrada/EXEMPLO-01.mkv","destino":"biblioteca/EXEMPLO-01.mkv","tamanho_antes":1000,"tamanho_depois":600,"economia_bytes":400,"economia_pct":40.0,"encoder":"exemplo","duracao_s":12.5,"erro":null,"legenda_pt_br":{"fonte":"conversao"},"timestamp":"2026-05-10T14:00:00Z"}
```

### 3.10 Relatório de diagnóstico `.txt`

Texto UTF-8 sem BOM, com linhas por item (WSL, Ubuntu, colab, Google Drive, Tailscale, OpenCode, PowerShell 7), sanitizado (seção 1.4). **Exemplo sintético:**

```
Diagnóstico Central Colab — 2026-05-10 14:20:00
WSL: OK
Ubuntu (WSL): OK
colab (Ubuntu): Ausente — Instale o google-colab-cli no Ubuntu via uv/pip.
Google Drive: OK
Tailscale: OK
OpenCode: Ausente
PowerShell 7 (opcional): OK
```

---

## 4. Contratos externos (saídas de CLI e scripts)

### 4.1 `colab-t3.sh --status-json` → `AnalisadorStatusColab` (`Core/Status/AnalisadorStatusColab.cs`)

- Formato: uma linha JSON com `state`. A **última linha válida vence**.
- Chaves: `session_registered`, `session_listed`, `state`, `profile_index`, `profile`, `model`, `requested_gpu`, `actual_gpu`, `vram_total_mib`, `ollama_processor`, `telemetry_status`, `windows_api_accessible`, `last_read`, `phase`, `usage` (`status`, `balance`, `hourly_rate`, `active_assignments`).
- Mapeamento de `EstadoSessao`: `session_listed` nulo → Desconhecido (**nunca** Parada); `false` → Parada confirmada; senão `ready` → Pronta, `starting` → Iniciando, `unregistered` → NaoRegistrada, `stopped` → Parada.
- Erros: linha sem JSON, JSON sem `state`, código ≠ 0, silêncio → Desconhecido. Timeout 45 s.

**Exemplo sintético:**

```json
{"session_registered":true,"session_listed":true,"state":"ready","profile_index":7,"profile":"Muse Glimmer 1.5 30B Q4 / L4 (256K experimental)","model":"muse-glimmer-1.5:30b-q4_K","requested_gpu":"L4","actual_gpu":"L4","vram_total_mib":23034,"ollama_processor":"100% GPU","telemetry_status":"ok","windows_api_accessible":true,"last_read":"2026-05-10T14:00:00Z","phase":"PRONTO","usage":{"status":"disponivel","balance":42.5,"hourly_rate":1.2,"active_assignments":1}}
```

### 4.2 Saída de `--gui-start` (linhas de fase) → `TradutorFaseColab` (`StatusColab.cs:62-111`)

| Linha (regex) | Fase exibida |
|---|---|
| `^Fase:\s*(.+)$` | o texto após `Fase:` |
| `^GPU alocada:` | "GPU real e VRAM verificadas" |
| `^Baixando\s` | "download do modelo" |
| `aguardando texto útil` ou `Aguardando a primeira resposta` | "primeira resposta do modelo" |
| `^Resposta da VM:` | "resposta de texto validada" |
| `^PRONTO:` | "pronto: resposta final e API Windows acessível" |
| `Falha`, `Falhou`, `NAO CONFIRMADO`, `erro` | "falha ou confirmação necessária" |
| `confirmada fora da lista` | "parada confirmada" |

Erros: `ColabAdaptador` retorna "WSL não encontrado para iniciar o Colab." ou "Falha ao iniciar o perfil no Colab."; cancelamento tardio: "O cancelamento chegou tarde..."; reserva cancelada: "Reserva cancelada...".

### 4.3 `colab sessions` → `AnalisadorSessoesColab` (`Core/Sessao/AnalisadorSessoesColab.cs`)

- Linha esperada: `[nome] endpoint | Hardware: X | Shape: Y | Variant: Z` com `| Status: W` opcional.
- Lista vazia: frases "no active sessions", "no sessions", "nenhuma sessão", "nenhuma sessao".
- Linha não reconhecida → Desconhecido; silêncio → Desconhecido; código ≠ 0 → Desconhecido. Nunca vira "nenhuma sessão" por engano.

**Exemplo sintético:**

```
[rgl-t3-gpu] rgl-t3-gpu-EXEMPLO | Hardware: L4 | Shape: standard | Variant: gpu | Status: active
```

### 4.4 `colab usage` → `AnalisadorConsumoColab` (`Core/Consumo/AnalisadorConsumoColab.cs`)

- Linhas: `^Current balance:\s*(N) compute units`, `^Usage rate:\s*(N)\s*/\s*hr`, `^Active assignments:\s*(N)`.
- Disponível quando as três estão presentes. Autenticação necessária quando há "Keyring", "To authorize colab-cli", "authorization code", 401 ou 403. Indisponível com "failed to fetch compute-unit info" ou código ≠ 0. Caso contrário, FormatoDesconhecido.
- Linhas com "Warning" viram avisos. Mais de uma atribuição ativa gera aviso.
- Saída é sanitizada por `SanitizadorSaidaColab` (URL e e-mail).

**Exemplo sintético:**

```
Current balance: 42.5 compute units
Usage rate: 1.2 / hr
Active assignments: 1
```

### 4.5 `colab-t3.sh --stop` → `ColabAdaptador.PararAsync`

- Confirmada somente com código 0 **e** `session_listed` = false (teste `ColabAdaptadorTests.cs:46`). Nunca usa `stop --all`.
- Timeout 150 s. Em seguida consulta o status para confirmar.
- Erro: "VM deste lancador confirmada fora da lista de sessoes." é a mensagem de sucesso no shell.

### 4.6 `colab stop -s <endpoint>` → `ControleSessaoColab.PararVinculadaAsync`

- Argumentos: `["stop","-s",<endpoint>]`, timeout 150 s. Endpoint validado pela regex acima. Só é chamado quando a correlação for `Vinculada`.

### 4.7 `colab new -s rgl-t3-gpu --gpu <gpu>` (dentro de `reserve_gpu`)

- `COLAB_CLI_ASSIGN_RETRIES=0`. Em HTTP 503 repete a cada 30 s por até 30 min. Cancela com `P`.
- Saída esperada no shell: escreve `runtime` = `"<índice> <alias>"`, `ready` = `"<alias> <modelo>"`, `phase`.

### 4.8 `uv run --script central_mcp.py --conferir` → `T3CodeViewModel` (`ProcessarResultado`, 280-388)

Última linha de stdout deve ser JSON com `ferramentas` (array de string), `aviso` (string) e `estado` (objeto com `opencode.situacao`, etc.). Erros: `uv` ausente, tempo esgotado (120 s), código ≠ 0, JSON inválido.

**Exemplo sintético (última linha):**

```json
{"ferramentas":["central_estado","opencode_enviar"],"aviso":"","estado":{"opencode":{"situacao":"Recente"}}}
```

### 4.9 Saída do Diagnóstico (UTF-16 em `wsl -l`)

`wsl.exe` emite UTF-16 nas sondas WSL (`Encoding.Unicode`, `VerificadorDiagnostico.cs:87, 105`). Outras sondas usam a codificação padrão.

### 4.10 `ExecutorProcesso` (`Core/Processos/ExecutorProcesso.cs`)

- Entrada e saída padrão UTF-8 sem BOM (`Utf8SemBom`), salvo `CodificacaoSaida`/`CodificacaoEntrada` informadas.
- Estados: `Concluido`, `TempoEsgotado`, `Cancelado`, `ExecutavelAusente`, `FalhaAoIniciar`. Timeout e cancelamento matam a árvore (`Kill(entireProcessTree: true)`). Stdout e stderr são drenados em paralelo; espera de drenagem de 5 s.

### 4.11 Sonda `ConsultarConsumoAsync` (consumo)

- Comando: `wsl.exe -d Ubuntu -- bash -lc "colab usage"` com stdin fechado (`ColabAdaptadorTests.cs:73`). Timeout 75 s.

---

## 5. Cenários de teste

Contagem por análise estática (nenhum teste foi executado, para não criar artefatos `bin/obj`).

- **Core (`tests/CentralColab.Core.Tests`):** 67 métodos (53 `[Fact]` + 14 `[Theory]`), 54 linhas `[InlineData]`. Estimativa de casos executados: ≈ **107**.
- **App (`tests/CentralColab.App.Tests`):** 69 métodos (64 `[Fact]` + 5 `[Theory]`), 21 linhas `[InlineData]`. Estimativa: ≈ **85**.
- **Python (`tests/test_central_mcp.py`):** 5 funções (≈ 12 itens com parametrização; 1 deles com `skipif` sem `OPENCODE_BIN`).
- **PowerShell (`tests/Gui.Integration.Tests.ps1`):** 1 script, 14 chamadas `Assert-True` (20 execuções: uma dentro de laço de 7 iterações). Sem Pester.
- Total de métodos C#: **136**.

Agrupamento por área. A correspondência com as fases V1..V12 não foi verificada contra os documentos de evidência.

### 5.1 Core (`tests/CentralColab.Core.Tests`)

| Arquivo | Teste (linha) | Tipo | O que prova |
|---|---|---|---|
| `AdaptadorAuditoriaTestes.cs` | `Cancelamento_tardio_nao_esconde_vm_ligada` (14) | T | Cancelamento tardio mantém aviso de VM ligada |
| | `Tempo_esgotado_preserva_o_motivo_da_cli` (33) | T | Tempo esgotado não perde o motivo |
| `AjustesTestes.cs` | `Carregar_ArquivoInexistente_RetornaPadraoSemAviso` (26) | F | Ausência usa padrão |
| | `SalvarECarregar_PreservaTodosCamposEExtrasFuturos` (41) | F | Round-trip e campos futuros |
| | `Carregar_AjustesCorrompidos_PreservaBackupERetornaPadraoComAviso` (81) | T | Corrompido vira backup e padrão |
| | `Salvar_ComCampoExtraSensivel_Recusa` (103) | T | Segredos não são gravados |
| `CatalogoPerfisTests.cs` | `Todos_CorrespondeExatamenteAoProfileDoColabT3Sh` (10) | F | Perfis iguais ao `.sh` |
| | `ObterPorIndice_InexistenteRetornaNulo` (35) | F | Índice inválido |
| `ColabAdaptadorTests.cs` | `IniciarAsync_EscreveIndiceES_MantemStdinAberto_EBloqueiaCliqueDuplo` (12) | F | Protocolo de stdin e bloqueio de clique duplo |
| | `PararAsync_SoConfirmaComCodigoZeroESessionListedFalse_NuncaUsaAll` (46) | F | Parada só com confirmação, sem `--all` |
| | `ConsultarConsumoAsync_UsaBashLcComStdinFechado` (73) | F | Comando de consumo |
| `ConsumoTests.cs` | `Calculadora_20MinA4Virgula2UcHora_IgualA1Virgula4Uc` (11) | F | Estimativa de unidades |
| | `Analisar_ZeroReal_EhDisponivelComSaldoZero` (26) | F | Zero real é zero |
| | `Analisar_AvisoKeyringSeguidoDeTresLinhasValidas_EhDisponivel` (44) | F | Aviso não impede leitura |
| | `Analisar_FailedToFetchComCodigoZero_NuncaEhSaldoZero` (62) | F | Falha nunca vira zero |
| | `Analisar_AutenticacaoVencida_RetornaAutenticacaoNecessariaESanitiza` (77) | T | Autenticação vencida |
| | `Sanitizador_RemoveUrlOAuthEEmail` (88) | F | Sanitização |
| | `Calculadora_Recarga_DuasSessoes_ELacuna` (98) | F | Recarga e lacuna |
| | `MonitorConsumo_AlertaUmaVezPorCruzamento_LeituraAntigaERecuoExponencial` (114) | F | Alerta uma vez, recuo |
| | `HistoricoJsonl_AppendUtcEIgnoraLinhaCorrompidaComContagem` (149) | F | Histórico e linha corrompida |
| `DiagnosticoTests.cs` | `VerificarAsync_RetornaSeteItens_ComUtf16NoWslL_EIsolaFalhas` (11) | F | Sete itens, UTF-16 e isolamento de falha |
| `DriveTestes.cs` | `EstadosSeparados_AppAbertoSemVm_PermaneceDesconhecido` (28) | F | App aberto sem VM = desconhecido |
| | `InspetorAtributos_PastaOuArquivoOffline_ClassificaSomenteNaNuvemSemAbrir` (62) | T | Arquivo na nuvem não é aberto |
| | `LocalizadorDrive_DriveAusenteEEscolhaUsuarioSumiu_NaoTrocaSozinho` (74) | F | Não troca raiz sozinho |
| | `LocalizadorDrive_UnidadeLenta_NaoTravaERetornaOutraCandidata` (93) | F | Timeout por unidade |
| | `DestinosDrive_ValidaCaminhosENaoCriaSemPedidoExplicito` (110) | F | Caminhos válidos |
| | `DestinosDrive_JunctionParaForaDaRaiz_Rejeita` (127) | F | Junction recusada |
| | `SondaDrive_IdInvalido_Rejeita` (167) | F | ID inválido |
| | `SondaDrive_SondaAntigaOutraGeracaoParcialEConfirmada` (178) | F | Confirmação por geração |
| | `LeitorUltimoSync_AusenteParcialERelogioAdiantado` (227) | F | Estados do último sync |
| | `VerificadorArquivoDrive_ConfereSha256TamanhoEProgresso` (251) | F | Hash, tamanho e progresso |
| `EstadoVmTestes.cs` | `ClassificaAusenteRecenteAntigaEncerradaEIlegivel` (25) | F | Situações da VM |
| | `LeCamposDaMidiaEMantemAusentesComoDesconhecidos` (36) | F | Campos ausentes = desconhecido |
| | `PainelSoAceitaHttpsDaRedeTailscale` (52) | T | Painel só https `.ts.net` |
| `ExecutorProcessoTests.cs` | `ExecutarAsync_ComSaidaGrandeEmStdoutEStderr_DrenaEmParaleloSemTravamento` (10) | F | Sem travamento com saída grande |
| | `ExecutarAsync_QuandoTempoEsgota_RetornaTempoEsgotado` (34) | F | Timeout |
| | `ExecutarAsync_QuandoCancelado_RetornaCancelado` (50) | F | Cancelamento |
| | `ExecutarAsync_ExecutavelInexistente_RetornaExecutavelAusenteSemExcecao` (67) | F | Executável ausente |
| `LeitorRelatorioMidiaTestes.cs` | `ArquivosAusentes_RetornaTotaisNulosSemFalhar` (24) | F | Arquivos ausentes |
| | `JsonlTruncado_IgnoraUltimaLinhaEContaComoIlegivel` (39) | F | JSONL truncado |
| | `RepeticaoMesmoDestino_ValeAUltima` (63) | F | Repetição |
| | `CamposNulos_PermanecemDesconhecidosEEconomiaSoSomaComAmbosTamanhos` (83) | F | Nulos e economia |
| | `ConflitosESemLegenda_SaoContadosEListados` (115) | F | Conflitos e legenda |
| | `Legenda_obtida_na_conversao_tira_o_item_da_pendencia` (143) | F | Legenda resolvida |
| | `ArquivoAcimaDoLimite_EhIgnoradoComAviso` (159) | F | Limite de 50 MiB |
| `SessaoTestes.cs` | `VinculoSessao_SalvaCarregaELimpa` (26) | F | Vínculo (somente teste) |
| | `AnalisadorSessoes_ReconheceFormatosERecusaLinhasInvalidas` (51) | F | Formato de sessões |
| | `Correlacionador_NomeReutilizadoBloqueiaParadaENuncaUsaStopAll` (81) | F | Nome reutilizado bloqueia parada |
| | `TravaInicioSessao_DuasInstancias_SegundaBloqueada` (111) | F | Trava de instância |
| | `TravaInicioSessao_TravaAbandonada_RecuperadaComSeguranca` (125) | F | Trava abandonada |
| | `CoordenadorInicio_L4IndisponivelNaoDisparaSegundaReserva` (149) | F | Sem segunda reserva |
| | `MaquinaTroca_QuedaDeRedeEmCadaPasso_InterrompeSemPularERetoma` (187) | T | Queda em cada passo |
| | `MaquinaTroca_RetomarAntesDeEncerrarSalvaDeNovoENaoSobrescrevePendente` (216) | F | Retomada |
| | `MaquinaTroca_RetomarDepoisDeEncerrarNaoRepeteEncerramento` (230) | F | Sem encerrar duas vezes |
| | `MaquinaTroca_CancelarAntesDoEncerramentoMantemSessao` (240) | F | Cancelamento |
| | `ValidadorUrlNotebook_ValidaHostsEsquemaEId` (267) | T | URL do notebook |
| `StatusTests.cs` | `AnalisarLinhas_SessionListedNulo_EhDesconhecidoJamaisParada` (9) | F | Nulo nunca é parada |
| | `AnalisarLinha_SessionListedFalse_EhConfirmadaParada` (31) | F | Falso é parada confirmada |
| | `TraduzirLinha_RetornaFaseEsperada` (55) | T | Tradução de fases |
| `TrocaAssistidaTestes.cs` | `Libera_quando_o_notebook_encerrou_e_o_colab_nao_lista_sessao` (36) | F | Liberação |
| | `Lista_vazia_sozinha_nao_prova_que_a_vm_do_navegador_acabou` (50) | T | Lista vazia não basta |
| | `Conversao_em_andamento_interrompe_a_troca` (61) | F | Conversão bloqueia |
| | `Bot_ligado_ou_desconhecido_impede_a_troca` (73) | T | Bot impede troca |
| | `Consulta_sem_resposta_so_libera_com_confirmacao_da_pessoa` (84) | T | Confirmação humana |
| | `Outra_sessao_ativa_bloqueia_e_nunca_e_parada` (97) | F | Não para outra sessão |
| | `Parada_usa_apenas_o_endereco_vinculado_como_argumento_literal` (110) | F | Argumento literal |
| | `Endereco_suspeito_nunca_chega_a_cli` (124) | T | Endereço suspeito |

### 5.2 App (`tests/CentralColab.App.Tests`)

| Arquivo | Teste (linha) | Tipo | O que prova |
|---|---|---|---|
| `AjustesCompartilhadosTestes.cs` | `Gravacao_que_falha_mantem_o_valor_anterior_e_nao_avisa_mudanca` (11) | F | Falha de gravação mantém valor |
| | `Endereco_que_nao_e_https_nao_e_aberto` (33) | F | Só https |
| `DriveConfigAlertasTests.cs` | `GoogleDrive_RaizNaoEncontrada_SinalizaSemConfirmarSincronizacao` (44) | F | Raiz não encontrada |
| | `GoogleDrive_SondaSemResposta_PermaneceDesconhecido` (72) | F | Sonda sem resposta |
| | `GoogleDrive_SondaComRespostaCorreta_Confirma` (105) | F | Sonda confirma |
| | `GoogleDrive_AbrirDestinoAusente_NaoCriaPasta` (142) | F | Não cria pasta |
| | `GoogleDrive_ModoCaptura_NaoProcuraNemGrava` (161) | F | Modo captura sem efeito |
| | `Ponto_decimal_e_recusado_em_vez_de_virar_milhar` (188) | T | Formato pt-BR |
| | `Ultimo_salvamento_com_falha_nao_aparece_como_concluido` (206) | T | Falha não aparece como concluída |
| | `Configuracoes_NotebookInvalido_NaoSalvaEMantemDigitado` (227) | F | Validação de notebook |
| | `Configuracoes_FalhaAoGravar_MantemValorDigitado` (252) | F | Falha ao gravar |
| | `Configuracoes_ValoresValidosPtBrEVazio_SalvaCorretamente` (280) | F | Valores válidos |
| | `Consumo_AlertaDisparaApenasComLeituraRealERecente` (306) | F | Alerta só com leitura real |
| | `Consumo_LeituraAusente_NuncaDisparaAlertaNemViraZero` (366) | F | Ausente nunca vira zero |
| `SessaoViewModelTests.cs` | `CatalogoPaginas_PosicionaSessaoLogoAposVisaoGeral` (109) | F | Ordem |
| | `AbrirNotebook_OutraVmRecente_BloqueiaComMotivoENaoAbre` (134) | F | Bloqueio |
| | `AbrirNotebook_OutraVmSemSinalRecente_ExigeConfirmacaoERecusaNaoAbre` (155) | F | Confirmação |
| | `AbrirNotebook_OutraVmIlegivel_ExigeConfirmacaoERecusaNaoAbre` (180) | F | Confirmação |
| | `ConferirSessoes_ConsultaDesconhecida_NuncaViraNenhumaSessao` (200) | F | Desconhecido ≠ nenhuma |
| | `TrocaCompleta_LiberaNovaReservaEAbreDestino` (226) | F | Troca feliz |
| | `TrocaInterrompida_MostraMotivoEProximaAcaoERetomaAteConcluir` (257) | F | Retomada |
| | `TrocaPendenteDeExecucaoAnterior_ApareceAoAbrir` (297) | F | Pendência |
| | `CancelarDepoisDoEncerramento_ViraAvisoENaoLanca` (331) | F | Cancelamento tardio |
| | `VmReabertaQueCaiu_SoLiberaComConfirmacaoDaPessoa` (371) | F | Confirmação |
| | `ConferirSessoes_ListaVaziaNaoApareceComoConfirmada` (401) | F | Lista vazia |
| | `ModoCaptura_NaoTocaDiscoProcessoOuDialogo` (413) | F | Modo captura |
| `T3CodeVisaoDiagnosticoTests.cs` | `T3Code_EstadoInicialEModoCaptura_NaoExecutaNada` (83) | F | Estado inicial |
| | `T3Code_SucessoComPainelAtivo_AtualizaResumoEFormasDeUso` (106) | F | Sucesso |
| | `T3Code_SucessoComAvisoEEstadoNulo_MostraAtencaoEFormasIndisponiveis` (135) | F | Aviso e nulo |
| | `T3Code_OpenCodeSemSinalOuSemPainel_ConversaFicaEmAtencao` (165) | T | Atenção |
| | `T3Code_UvAusente_OrientaWinget` (182) | F | Orientação |
| | `T3Code_TempoEsgotadoECodigoDiferenteDeZeroEJsonInvalido_ExibemErro` (199) | F | Erros |
| | `T3Code_CliqueDuploBloqueadoECancelamentoFunciona` (225) | F | Clique duplo |
| | `T3Code_CopiarComandoEArgumentos_UsaAreaDeTransferencia` (253) | F | Cópia |
| | `T3Code_LauncherAusente_DesabilitaTesteEArgumentos` (270) | F | Launcher ausente |
| | `VisaoGeral_MostraResumosReaisENavegaSemDispararProcessos` (280) | F | Sem processos ao navegar |
| | `Diagnostico_ExportarCancelado_NaoGravaArquivo` (380) | F | Cancelar não grava |
| | `Diagnostico_ExportarMascaraDadosSensiveisETrataFalhaDeGravacao` (392) | F | Máscara e falha |
| | `Diagnostico_SanitizarTexto_MascaraTokenEstiloTelegram` (440) | F | Token estilo Telegram |
| | `Diagnostico_SanitizarTexto_MascaraChaveComHifenEDigito_MasNaoPalavraLongaSemDigito` (452) | F | Máscara com hífen |
| | `Diagnostico_SanitizarTexto_MascaraSegredoTelegramSemDigito` (463) | F | Segredo sem dígito |
| | `Diagnostico_SanitizarTexto_PreservaUrlHorarioECaminho` (475) | F | Preserva URL e horário |
| | `Diagnostico_SanitizarTexto_CaminhoDoProjetoFicaLegivel` (483) | F | Caminho legível |
| | `T3Code_Subtitulo_DescreveLigacaoAsVms` (494) | F | Subtítulo |
| | `VisaoGeral_GoogleDrive_ErroDeSyncVenceRaizOk` (520) | F | Pior estado |
| | `VisaoGeral_GoogleDrive_EscolhePiorEstadoConhecidoEmEmpateMantemOrdem` (541) | T | Empate |
| | `VisaoGeral_GoogleDrive_TodosDesconhecidosContinuamDesconhecidos` (567) | F | Desconhecido |
| `ViewModelsTests.cs` | `CliqueDuploAoIniciar_DisparaApenasUmaOperacao` (20) | F | Clique duplo |
| | `CancelamentoDuranteEspera_SolicitaCancelamentoEAtualizaFase` (53) | F | Cancelamento |
| | `FalhaAoIniciar_ExibeErroEAtualizaResumo` (84) | F | Falha ao iniciar |
| | `ConsumoIndisponivel_MostraDesconhecidoENuncaZero` (110) | F | Indisponível |
| | `ConsumoLoginNecessario_ExibeAvisoEDesconhecido` (137) | F | Login |
| | `FalhaTardiaComVmLigada_AvisaEExigeConfirmacaoAoFechar` (161) | F | Confirmação ao fechar |
| | `ConsultaPeriodica_AlteraListaNaThreadDaInterface` (183) | F | Thread de UI |
| | `ConsumoValido_MostraEstimativaEFormatoPtBr` (214) | F | Formato |
| | `FechamentoComEncerramentoNaoConfirmado_NaoPermiteFecharEInformaUsuario` (242) | F | Fechamento |
| | `LauncherAusente_ExibeErroEDesabilitaAcoes` (278) | F | Launcher ausente |
| | `Diagnostico_MapeiaItensEOQueFazerQuandoFalta` (296) | F | Itens |
| | `Registro_LimitaA500LinhasESanitizaUrlsEEmails` (315) | F | Limite de 500 |
| `VmsViewModelsTests.cs` | `OpenCode_SemRaizConfigurada_AvisaParaConfigurarNoGoogleDrive` (49) | F | Sem raiz |
| | `OpenCode_EstadoAusente_MostraDesconhecidoEBloqueiaPainel` (63) | F | Ausente |
| | `OpenCode_SinalAntigo_BloqueiaPainelENaoPareceVmLigada` (84) | F | Sinal antigo |
| | `OpenCode_PainelForaDeTsNet_BloqueadoMesmoComSinalRecente` (118) | F | Fora de `.ts.net` |
| | `OpenCode_PainelTsNetComSinalRecente_HabilitadoEAbre` (144) | F | Abre |
| | `NotebookInvalido_NaoAbre` (177) | T | URL inválida |
| | `NotebookValido_AbrePeloServicoSistema` (193) | F | Abre |
| | `Midia_CamposNulosMostramDesconhecido_ELeRelatorio` (212) | F | Campos nulos |
| | `ModoCaptura_NaoLeDisco` (256) | F | Modo captura |
| | `Polling_SoAtivoEnquantoVisivelEParaNoDispose` (282) | F | Polling |

### 5.3 Python — `tests/test_central_mcp.py`

| Função (linha) | Parametrização | O que prova |
|---|---|---|
| `test_estado_distingue_ausente_antigo_e_encerrado` (43) | — | Estados da VM |
| `test_comando_de_vm_trocada_ou_parada_nao_sai_do_pc` (54) | 3 casos | Comando não sai do PC |
| `test_senha_nunca_vai_para_endereco_fora_do_tailscale` (64) | 6 URLs | Senha só vai ao Tailscale |
| `test_tarefa_so_aceita_resultado_do_mesmo_pedido` (74) | — | Resultado vinculado ao pedido |
| `test_conversa_com_opencode_real` (117) | `skipif` sem `OPENCODE_BIN` | Conversa com `opencode serve` real e modelo falso HTTP |

### 5.4 PowerShell — `tests/Gui.Integration.Tests.ps1`

Script simples com `Assert-True` (sem Pester). Confere: GUI lê stdout/stderr de forma incremental; não usa `ReadToEndAsync`; "Atualizar" usa `--status-json`; `refreshAfterStart`; parser, fases e status com dados e falhas simulados. Imprime "PASS: parser/status/fases da GUI PowerShell com dados e falhas simulados."

### 5.5 Testes de raiz (fora de `tests/`)

- `testes-locais.sh`: harness com mocks de `colab`. PASS nas linhas 78, 100 e 190; NOT_RUN na linha 199 (GUI antiga precisa de PowerShell 7).

---

## 6. Ordem sugerida de portagem para Rust

Ordem por dependência (módulos sem dependência primeiro):

1. **Processos** (`Core/Processos`): `ExecutorProcesso` e contratos. Base de tudo; testes `ExecutorProcessoTests` são o critério inicial.
2. **Escrita atômica e ajustes** (`EscritaAtomicaArquivo`, `Core/Ajustes`): necessária para todo estado persistido.
3. **Analisadores puros**: `AnalisadorStatusColab`, `TradutorFaseColab`, `AnalisadorConsumoColab`, `SanitizadorSaidaColab`, `AnalisadorSessoesColab`, `ValidadorUrlNotebook`, `CatalogoPerfis`. Sem I/O; testes `StatusTests`, `ConsumoTests`, `SessaoTestes` (validador), `CatalogoPerfisTests`.
4. **Drive e VM** (`Core/Drive`, `Core/Vm`): `EstadoVm`, `LocalizadorDrive`, `DestinosDrive`, `SondaDrive`, `LeitorUltimoSync`, `VerificadorArquivoDrive`, `EstadoDrive`. Testes `DriveTestes`, `EstadoVmTestes`.
5. **Consumo**: `HistoricoConsumoJsonl`, `MonitorConsumo`. Testes de histórico e alerta em `ConsumoTests`.
6. **Adaptador colab**: `ColabAdaptador` e `ContratosAdaptador` (usa 1 a 4). Testes `ColabAdaptadorTests`, `AdaptadorAuditoriaTestes`.
7. **Sessão e troca**: `ControleSessaoColab`, `CorrelacionadorSessao`, `TravaInicioSessao`, `CoordenadorInicioSessao`, `MaquinaTrocaVm`, `PassosTrocaAssistida`, `VinculoSessao`. Testes `SessaoTestes`, `TrocaAssistidaTestes`.
8. **Mídia**: `LeitorRelatorioMidia`. Testes `LeitorRelatorioMidiaTestes`.
9. **Diagnóstico**: `VerificadorDiagnostico`. Testes `DiagnosticoTests`.
10. **Registro de falhas e modo captura** (`RegistroFalhas`, `ModoCaptura`): usados pelo app; portar com o shell.
11. **Interface** (App WPF → Tauri + React): páginas e comandos (seções 1 e 2) por último, após os módulos acima terem paridade de teste.

Testes Python (`test_central_mcp.py`) e o script de GUI são de contrato: portar junto com a ponte MCP e com o shell, não com o Core.

### 6.1 Pontos de atenção para a migração

- Vínculo de sessão não está ligado em produção (2.4). Decidir se a Rust liga o vínculo ou mantém o comportamento atual.
- Divergência de rótulo do perfil 6 (2.3).
- Confirmação ausente em "Iniciar troca" e "Retomar troca" (1.3, Sessão).
- A GUI legada para "Parar VM" roda sem confirmação; o WPF pede confirmação (`CompatibilidadeViewModel.cs:348-352`).
- A ponte Telegram não está no repositório; o app só lê a chave `telegram` em `vm.json.servicos`.
