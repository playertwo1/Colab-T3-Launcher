# Mudanças

## 0.2.0 · MVP Gráfico (VM WSL + SSH + UC + Watchdog)

### Novo
- Interface Tauri 2 (`central/`) enxuta com **5 páginas MVP**: **Painel da VM**, **Consumo (UC)**, **OpenCode e T3**, **Diagnóstico** e **Configurações**.
- **Watchdog automático** em segundo plano (padrão 25 s, faixa 10–300 s) monitorando `colab sessions`, porta TCP local `127.0.0.1:18100` e `/v1/models`, com alertas de VM fechada, túnel caído e API sem resposta.
- Reabertura do túnel SSH em 1 clique (**Reabrir túnel SSH** / `bash ./colab-t3.sh --reconnect-tunnel`) sem recriar a VM.
- Novos campos de túnel/porta no `--status-json` (`tunnel_process_alive`, `ssh_port_open`, `local_port`, `remote_port`, `endpoint_url`, `tunnel_status`) e detecção de túnel órfão.
- Novo módulo `central-core/src/tunel.rs` para sonda TCP loopback e teste rápido de resposta do modelo.
- **Perfil 1** atualizado para **Gemma 4 26B Q4 / L4 (32K)** como padrão recomendado (`OLLAMA_FLASH_ATTENTION=1`, `OLLAMA_KV_CACHE_TYPE=q8_0`, `OLLAMA_KEEP_ALIVE=-1`, warmup com `"keep_alive": -1`), mantendo perfis 2–7 recolhíveis.
- Documentação completa do MVP (`README.md`, `docs/INSTALACAO.md`, `docs/USO-DIARIO.md`, `ROADMAP.md`) com 5 diagramas e gráficos SVG em `docs/imagens/`.

### Alterado / Simplificado
- Páginas fora do escopo do MVP (Google Drive, Mídia AV1, Sessão/Notebooks, Visão Geral e T3 antigo) removidas da UI principal, mantendo módulos Rust legados em `central-core` e chaves antigas de `ajustes.json` preservadas.
- Diagnóstico simplificado para os 4 pré-requisitos do MVP: `WSL Ubuntu`, `colab` CLI, `OpenCode` CLI e `PowerShell 7`.

### Ainda não testado de verdade
- Build do `.exe` Tauri no Windows e ciclo real com GPU L4 no Colab, queda/reabertura real do túnel SSH, Watchdog em sessão longa e uso efetivo com OpenCode/T3 Code.

## 0.1.0 · em validação

### Novo
- Central Colab para Windows, sem precisar instalar o .NET.
- Telas Visão geral, Sessão, Google Drive, Consumo, OpenCode, Mídia AV1, T3 Code, Diagnóstico, Compatibilidade e Configurações.
- Troca assistida entre as duas VMs. Ela só libera a segunda depois de confirmar o fim da primeira.
- Consumo com saldo, taxa, estimativa e alertas. Leitura que falhou aparece como desconhecida, nunca como zero.
- Ponte `central_mcp.py` para o T3 Code, com estado, conversa e tarefas por arquivo.
- Instalador por usuário, com SHA-256.

### Corrigido
- `Colab-T3.bat` não abre mais um PowerShell 7 incompleto.
- A ponte MCP antiga aceita o perfil 7.

### Ainda não testado de verdade
- L4, Google Drive real, bot do Telegram, Tailscale na VM e reprodução na TV. Veja as [evidências](docs/evidencias/).
