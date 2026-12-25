# Instalar a Central Colab (MVP)

Guia prático para preparar o PC Windows e o Ubuntu (WSL 2) para subir, monitorar e usar a VM do Google Colab com **OpenCode** e **T3 Code**.

> Para a visão geral e diagramas da arquitetura, veja o [README principal](../README.md).

## 1. Requisitos no Windows

| Programa | Para quê | Obrigatório |
|---|---|---|
| Windows 10/11 (64 bits) | Sistema operacional da Central Colab e clientes locais | Sim |
| **WSL 2 com Ubuntu** | Executa `colab-t3.sh`, `colab` CLI e abre o túnel SSH `18100` | Sim |
| **PowerShell 7 (`pwsh`)** | Executa `configurar-opencode.ps1` e integrações locais | Sim |
| **OpenSSH** (cliente) | Cliente SSH nativo no Windows | Sim |
| **OpenCode CLI** | Agente local que conversa com o modelo via `127.0.0.1:18100/v1` | Sim |
| **T3 Code** | Interface para conversar com o OpenCode | Recomendado |
| **Node.js 22+ e Rust** | Somente para rodar `npm run dev` ou compilar o `.exe` com Tauri 2 | Para build |
| [`uv`](https://docs.astral.sh/uv/) | Somente se quiser ativar a ponte MCP opcional (`colab-t3`) | Opcional |

A página **Diagnóstico** dentro da Central Colab checa automaticamente os 4 itens principais (`WSL Ubuntu`, `colab` CLI, `OpenCode` CLI e `PowerShell 7`).

> **Fora do MVP:** Google Drive para computador, Tailscale e notebooks abertos no navegador não são mais necessários para o fluxo principal.

## 2. Requisitos dentro do Ubuntu (WSL 2)

Abra o terminal do Ubuntu e instale as ferramentas de sistema:

```bash
sudo apt-get update && sudo apt-get install -y curl flock python3 openssh-client iproute2 gnome-keyring dbus-x11
```

Instale o `uv` e o [`google-colab-cli`](https://github.com/googlecolab/google-colab-cli):

```bash
curl -LsSf https://astral.sh/uv/install.sh | sh
uv tool install google-colab-cli
```

Valide que os binários estão no `PATH`:

```bash
for bin in colab curl ssh flock python3 ss; do command -v "$bin" && echo "OK: $bin" || echo "FALTA: $bin"; done
```

## 3. Primeira autenticação no Google Colab

Ainda no Ubuntu (WSL 2), faça login pelo fluxo oficial:

```bash
colab sessions
colab usage
```

- OAuth é manual: nunca compartilhe códigos de autorização nem tokens.
- Se o cofre do Ubuntu (`gnome-keyring`) estiver bloqueado em execuções não interativas, abra `Colab-T3.bat --legacy` no Windows e pressione **V** para desbloquear uma vez.

## 4. Executar ou compilar a Central Colab (Tauri 2)

Na pasta `central/` do repositório:

```bash
cd central
npm ci
```

Opções de execução:

- **Prévia rápida sem gastar UC (modo demo):**
  ```bash
  npm run dev
  ```
  Abra `http://localhost:5173/?demo=normal` no navegador.
- **Aplicativo desktop em desenvolvimento:**
  ```bash
  npm run tauri dev
  ```
- **Gerar o executável Windows (`.exe` / instalador):**
  ```bash
  npm run tauri build
  ```
  Os artefatos ficam em `central/src-tauri/target/release/bundle/`.
- **Contingência por terminal no Windows:** execute `Colab-T3.bat --legacy`.

> A versão antiga .NET/WPF/Inno Setup (`packaging/gerar-instalador.ps1`) fica preservada apenas como referência histórica.

## 5. Configurar o OpenCode e o T3 Code

Com a VM ligada e em **PRONTO**:

```powershell
./configurar-opencode.ps1
```

- O script cria backup da configuração anterior e adiciona o provedor `ollama` apontando para `http://127.0.0.1:18100/v1`, com limite de contexto `32768` e saída `8192` para `gemma4:26b-a4b-it-q4_K_M`.
- No **T3 Code**: acesse **Settings > Providers > OpenCode**, deixe **Server URL** vazio, atualize o estado do provedor e escolha `ollama/gemma4:26b-a4b-it-q4_K_M`.
- Para ativar opcionalmente o MCP `colab-t3` (kernel remoto), use `./configurar-opencode.ps1 -AtivarMcp` (ou `-McpAdc` com ADC configurado para a mesma conta da VM).

## 6. Teste rápido de sanidade

```powershell
opencode models
opencode run -m ollama/gemma4:26b-a4b-it-q4_K_M "Responda apenas: Gemma conectado."
```

## Atualizar ou remover

- **Atualizar:** execute `git pull`, depois `npm ci` e `npm run tauri build` dentro de `central/`.
- **Ajustes locais:** permanecem em `%LOCALAPPDATA%\CentralColab` (incluindo chaves legadas preservadas em `ajustes.json`).
- **Remover:** desinstale **Central Colab** em Aplicativos instalados do Windows; isso não altera seus repositórios nem sua conta Google.
