# Colab-T3 Launcher

Aplicativo desktop em **Tauri 2 + Rust + React/TypeScript** (`central/`) para cuidar graficamente de uma VM do **Google Colab** gerenciada pelo **WSL 2 (Ubuntu)** enquanto o **OpenCode** e o **T3 Code** rodam no seu PC Windows.

[Para que serve](#para-que-serve) · [Telas do MVP](#telas-da-central-colab-mvp-de-5-páginas) · [Instruções do servidor e o que fazer](#instruções-do-servidor-e-o-que-fazer-passo-a-passo) · [Perfis e GPUs](#perfis-disponíveis-e-comparativo-de-gpuvramcontexto) · [Referência técnica](#referência-técnica-avançada) · [Instalação](docs/INSTALACAO.md) · [Uso diário](docs/USO-DIARIO.md)

> **Foco atual (MVP)** — Uma interface enxuta de **5 páginas** para ligar/desligar a VM com confirmação, verificar se o túnel SSH e a porta local `127.0.0.1:18100` estão abertos, detectar automaticamente se a VM caiu (**Watchdog**), acompanhar saldo e taxa de **UC** e testar o modelo antes de abrir o OpenCode/T3 Code.

---

## Para que serve

Em vez de ficar alternando entre terminal WSL, comandos `colab sessions` / `colab usage` e testes manuais com `curl`, a **Central Colab** concentra toda a operação da VM em um painel único:

- **Seu código fica no PC:** OpenCode CLI, T3 Code, repositórios Git, skills e testes rodam localmente no Windows. Somente prompts e contexto enviados ao modelo chegam à VM.
- **Somente loopback:** o túnel SSH expõe a API do Ollama apenas em `http://127.0.0.1:18100/v1`, nunca na rede externa.
- **Zero surpresas de cobrança:** iniciar e parar a VM sempre exigem confirmação explícita; fechar a janela não desliga silenciosamente uma sessão ativa.
- **Recuperação em 1 clique:** se o túnel SSH cair mas a VM continuar ligada, o botão **Reabrir túnel SSH** (`--reconnect-tunnel`) restaura a porta `18100` sem recriar a VM.

![Arquitetura do MVP Colab-T3 Launcher](docs/imagens/arquitetura-mvp.svg)

---

## Telas da Central Colab (MVP de 5 páginas)

| Página | O que faz |
|---|---|
| **Painel da VM** | Inicia e para a VM (com confirmação), mostra GPU/VRAM/status da sessão, monitora o túnel SSH e a porta `127.0.0.1:18100`, oferece **Reabrir túnel SSH** em 1 clique, consulta UC inline, exibe o Watchdog automático e faz teste rápido de `/v1/models` e resposta do modelo. |
| **Consumo (UC)** | Acompanha saldo disponível, taxa atual, autonomia estimada e histórico gráfico a partir de `colab usage` no WSL. Se a leitura falhar, mostra **Desconhecido** (nunca zero). |
| **OpenCode e T3** | Mostra o endpoint `http://127.0.0.1:18100/v1`, o modelo padrão, testa porta/modelo, aciona `./configurar-opencode.ps1` e entrega snippets prontos para colar. |
| **Diagnóstico** | Confere os 4 pré-requisitos do MVP no PC/WSL: `WSL Ubuntu`, `colab` CLI, `OpenCode` CLI e `PowerShell 7`. |
| **Configurações** | Ajustes locais da central (preservando chaves legadas de `ajustes.json` para compatibilidade). |

![Prévia da tela Painel da VM com dados ilustrativos](docs/imagens/tela-painel-vm.svg)

![Prévia da tela Consumo (UC) com histórico de saldo e dados ilustrativos](docs/imagens/tela-consumo-uc.svg)

> As prévias acima usam dados ilustrativos equivalentes ao modo demonstração (`?demo=normal`).

---

## Instruções do servidor e o que fazer (passo a passo)

### Passo 1 — Instalar os pré-requisitos

**No Windows (PowerShell):**

- **WSL 2 com Ubuntu** (`wsl --install -d Ubuntu`)
- **PowerShell 7** (`pwsh`)
- **OpenSSH** (cliente SSH nativo do Windows)
- **OpenCode CLI** e **T3 Code**

**No Ubuntu (WSL 2):**

Instale as dependências usadas por `colab-t3.sh` e `remote.sh` (incluindo `gnome-keyring` e `dbus` para desbloqueio do cofre OAuth no terminal):

```bash
sudo apt-get update && sudo apt-get install -y curl flock python3 openssh-client iproute2 gnome-keyring dbus-x11
```

Instale o [`uv`](https://docs.astral.sh/uv/) e o [`google-colab-cli`](https://github.com/googlecolab/google-colab-cli) (comando `colab` no `~/.local/bin`):

```bash
curl -LsSf https://astral.sh/uv/install.sh | sh
uv tool install google-colab-cli
```

Confira se tudo responde:

```bash
for bin in colab curl ssh flock python3 ss; do command -v "$bin" && echo "OK: $bin" || echo "FALTA: $bin"; done
```

---

### Passo 2 — Autenticar no Google Colab (uma vez no Ubuntu)

No terminal do Ubuntu (WSL 2), faça login pelo fluxo oficial do CLI e confirme o acesso às sessões e ao saldo de UC:

```bash
colab sessions
colab usage
```

> OAuth é manual: nunca compartilhe códigos nem tokens. Se o cofre do Ubuntu pedir desbloqueio ao rodar fora da GUI, use `Colab-T3.bat --legacy` e pressione **V** para concluir a autenticação interativa.

---

### Passo 3 — Abrir a Central Colab (ou gerar o `.exe`)

Dentro da pasta `central/`:

```bash
cd central
npm ci
```

Escolha como deseja executar:

| Objetivo | Comando | Quando usar |
|---|---|---|
| **Explorar a UI sem gastar UC** | `npm run dev` e abra `http://localhost:5173/?demo=normal` | Testar telas, Watchdog e fluxo simulado (sem chamar Colab real). |
| **Desenvolvimento desktop (Tauri)** | `npm run tauri dev` | Testar a janela nativa conectada ao backend Rust. |
| **Gerar executável Windows (`.exe`)** | `npm run tauri build` | Gerar o binário/instalador para uso diário no Windows. |
| **Fallback por terminal no Windows** | `Colab-T3.bat --legacy` | Autenticação interativa ou contingência sem a GUI. |

> A interface WinForms antiga também existe como referência histórica, mas o foco ativo do MVP é a central Tauri 2 em `central/`.

---

### Passo 4 — Como o servidor da VM sobe (Perfil 1 padrão)

Ao clicar em **Iniciar VM** no **Painel da VM** e confirmar o diálogo:

1. `colab-t3.sh` verifica se já existe sessão ativa (`rgl-t3-gpu`) e solicita a GPU do perfil selecionado (padrão: **Perfil 1 — Gemma 4 26B Q4 / L4 (32K)**).
2. Caso o Colab devolva **HTTP 503** (GPU temporariamente indisponível), o launcher aguarda **30 s** e tenta novamente por até **30 minutos**. Durante a espera você pode clicar em **Cancelar espera** (ou pressionar **P** no modo `--legacy`).
3. Com a VM alocada, `remote.sh` sobe o servidor **Ollama** apenas em loopback remoto (`127.0.0.1:11435`) com as otimizações padrão para a L4:
   - `OLLAMA_HOST=127.0.0.1:11435`
   - `OLLAMA_CONTEXT_LENGTH=32768`
   - `OLLAMA_NO_CLOUD=1`
   - `OLLAMA_NUM_PARALLEL=1`
   - `OLLAMA_FLASH_ATTENTION=1`
   - `OLLAMA_KV_CACHE_TYPE=q8_0`
   - `OLLAMA_KEEP_ALIVE=-1` (warmup com `"keep_alive": -1`)
4. `colab-t3.sh` abre o túnel SSH local `127.0.0.1:18100 → 127.0.0.1:11435` via `open_ssh_tunnel()`.
5. O status **PRONTO** só é liberado depois de: resposta real do modelo na VM (não vazia e sem começar por `Thinking`) **e** modelo visível em `http://127.0.0.1:18100/v1/models` no Windows.

```mermaid
sequenceDiagram
    actor U as Usuário (Windows)
    participant App as Central Colab (Tauri 2)
    participant WSL as WSL 2 · colab-t3.sh
    participant VM as Colab VM (L4 · remote.sh)
    participant OC as OpenCode / T3 Code

    U->>App: Clica em "Iniciar VM" (Perfil 1) e confirma
    App->>WSL: Inicia reserva da sessão rgl-t3-gpu
    WSL->>VM: Solicita GPU L4 (retry 503 a cada 30 s, até 30 min)
    WSL->>VM: Executa remote.sh (Ollama · Flash Attn · KV q8_0 · keep_alive=-1)
    VM-->>WSL: Warmup OK + modelo carregado na GPU
    WSL->>VM: Abre túnel SSH (127.0.0.1:18100 -> 127.0.0.1:11435)
    App->>WSL: Sonda TCP 18100 + GET /v1/models
    App-->>U: Status PRONTO + inicia Watchdog (25 s)
    OC->>VM: Prompts via http://127.0.0.1:18100/v1
```

---

### Passo 5 — Conectar OpenCode e T3 Code no PC

Com a VM em **PRONTO**:

1. Na página **OpenCode e T3** da Central Colab, clique em **Testar porta** e **Testar resposta do modelo** para confirmar `http://127.0.0.1:18100/v1`.
2. Execute o configurador automático no PowerShell 7 (ou clique no botão de configuração da página):

   ```powershell
   ./configurar-opencode.ps1
   ```

   Ele cria backup local da configuração existente e mescla o provedor `ollama` preservando os demais provedores.
3. No **T3 Code**, abra **Settings > Providers > OpenCode**, deixe **Server URL** vazio, atualize o provedor e selecione o modelo `ollama/gemma4:26b-a4b-it-q4_K_M` em uma nova conversa.
4. Validação rápida pelo terminal do Windows:

   ```powershell
   opencode models
   opencode run -m ollama/gemma4:26b-a4b-it-q4_K_M "Responda apenas: Gemma conectado."
   ```

**Configuração manual (se houver conflito no script):**

Localize o arquivo com `opencode debug paths config` e mescle na chave `provider`:

```json
{
  "provider": {
    "ollama": {
      "npm": "@ai-sdk/openai-compatible",
      "name": "Ollama (Colab)",
      "options": { "baseURL": "http://127.0.0.1:18100/v1", "apiKey": "ollama" },
      "models": {
        "gemma4:26b-a4b-it-q4_K_M": {
          "name": "Gemma 4 26B Q4 / L4 (32K)",
          "limit": { "context": 32768, "output": 8192 }
        },
        "gemma4:26b-a4b-it-q8_0": { "name": "Gemma 4 26B Q8 (Colab A100)" },
        "qwen3-coder-next:q4_K_M": { "name": "Qwen3-Coder-Next 80B (Colab H100)" },
        "gemma4:12b-it-q4_K_M": { "name": "Gemma 4 12B Q4 (Colab G4)" },
        "qwen3-coder:30b-a3b-q4_K_M": { "name": "Qwen3-Coder 30B Q4 (Colab L4)" }
      }
    }
  }
}
```

> `ollama` é apenas um placeholder exigido pelo formato OpenAI-compatible, não uma chave secreta.

---

### Passo 6 — Monitorar saúde, porta SSH e UC (Watchdog)

O **Watchdog** inicia automaticamente quando a VM sobe e para ao confirmar o desligamento. O intervalo padrão é **25 s** (configurável entre **10 e 300 s**), pausando automaticamente enquanto operações como iniciar, parar ou reabrir túnel estão em execução.

![Fluxo do Watchdog automático e recuperação em 1 clique](docs/imagens/fluxo-watchdog-recuperacao.svg)

```mermaid
stateDiagram-v2
    [*] --> Parada
    Parada --> Iniciando: Iniciar VM (confirmado)
    Iniciando --> Pronta: Warmup OK + túnel 18100 + /v1/models
    Iniciando --> Parada: Cancelada / erro antes da sessão
    Pronta --> TunelCaido: Porta 18100 fechada (sessão ainda ativa)
    TunelCaido --> Pronta: Reabrir túnel SSH (--reconnect-tunnel)
    Pronta --> ApiSemResposta: Porta aberta, /v1/models falhou
    ApiSemResposta --> Pronta: Modelo voltou a responder
    Pronta --> QuedaInesperada: Sumiu de colab sessions sem parar
    TunelCaido --> QuedaInesperada: Sumiu de colab sessions
    Pronta --> Parada: Parar VM (confirmado)
    QuedaInesperada --> Iniciando: Iniciar nova VM
```

#### O que aconteceu → O que fazer

| Sintoma / Alerta | Causa provável | O que fazer |
|---|---|---|
| **Tudo OK** (verde) | VM ativa, porta `18100` aberta e `/v1/models` OK | Pode programar no OpenCode / T3 Code. |
| **Túnel SSH caiu** (âmbar) | Processo SSH morreu ou WSL oscilou; VM segue ligada | Clique em **Reabrir túnel SSH** no alerta (ou rode `bash ./colab-t3.sh --reconnect-tunnel`). Não recria a VM. |
| **API sem resposta** (âmbar) | Porta aberta, mas Ollama não respondeu a `/v1/models` | Clique em **Testar modelo** e **Atualizar estado**. Se persistir, pare e inicie a VM novamente. |
| **VM fechou inesperadamente** (vermelho) | Colab encerrou a sessão por tempo/cota/inatividade | Clique em **Iniciar VM** (com confirmação) para alocar nova sessão. |
| **HTTP 503 ao iniciar** | GPU temporariamente indisponível na região | Aguarde o retry automático (30 s, até 30 min) ou clique em **Cancelar espera**. |
| **UC mostra "Desconhecido" / Login necessário** | Sessão OAuth do `colab` expirou ou cofre está travado | Rode `colab usage` no Ubuntu WSL (ou `Colab-T3.bat --legacy` → **V**). |
| **Conflito ao configurar OpenCode** | Já existe um provedor `ollama` diferente | Rode `opencode debug paths config` e mescle manualmente o JSON acima. |

---

### Passo 7 — Encerrar a VM corretamente (parar a cobrança)

1. No **Painel da VM**, clique em **Parar VM** e confirme.
2. Aguarde a confirmação de que `rgl-t3-gpu` **saiu** de `colab sessions` (fechar a janela ou perder conexão não garante desligamento).
3. Em caso de dúvida ou travamento, confira e pare manualmente pelo Ubuntu WSL:

```bash
colab sessions
colab stop -s rgl-t3-gpu
colab sessions
```

> Confira cuidadosamente o nome da sessão (`rgl-t3-gpu`) antes de parar qualquer VM manualmente.

---

## Perfis disponíveis e comparativo de GPU/VRAM/Contexto

Os perfis estão definidos em [colab-t3.sh](colab-t3.sh) (fonte única validada em tempo de teste pelo núcleo Rust). O **Perfil 1** fica em destaque no **Painel da VM** e os perfis **2 a 7** ficam recolhidos como opções secundárias. O aplicativo nunca troca o perfil por conta própria.

![Comparativo de VRAM mínima e contexto dos 7 perfis de GPU](docs/imagens/grafico-perfis-gpu.svg)

| # | Perfil | GPU | Modelo | VRAM mínima | Contexto | Observação |
|---:|---|---|---|---:|---:|---|
| **1** | **Gemma 4 26B Q4 / L4 (32K)** | **L4** | `gemma4:26b-a4b-it-q4_K_M` | **21.500 MiB** | **32.768** | **Padrão MVP** (`FLASH_ATTENTION=1`, KV `q8_0`, `keep_alive=-1`) |
| 2 | Gemma 4 26B Q8 / A100 | A100 | `gemma4:26b-a4b-it-q8_0` | 35.000 MiB | 4.096 | Maior precisão (exige A100) |
| 3 | Qwen3-Coder-Next 80B Q4 / H100 | H100 | `qwen3-coder-next:q4_K_M` | 70.000 MiB | 8.192 | Modelo maior para código (exige H100) |
| 4 | Gemma 4 12B Q4 / G4 | G4 | `gemma4:12b-it-q4_K_M` | 13.000 MiB | 4.096 | Opção leve |
| 5 | Qwen3-Coder 30B Q4 / L4 | L4 | `qwen3-coder:30b-a3b-q4_K_M` | 21.500 MiB | 4.096 | ~19 GB no disco da VM ([tag Ollama](https://ollama.com/library/qwen3-coder:30b-a3b-q4_K_M)) |
| 6 | GLM-5.3-Flash EXL3 / G4 96 GB (Maya) | G4 | `glm-5.3-flash-uncensored-2.51bpw` | 94.000 MiB | 131.072 | **Experimental:** usa [Project Maya v1.1.74](https://github.com/mw00/project-maya/tree/v1.1.74), >100 GB download/compilação |
| 7 | Muse Glimmer 1.5 30B Q4 / L4 (256K) | L4 | `muse-glimmer-1.5:30b-q4_K` | 21.500 MiB | 262.144 | **Experimental:** Ollama 0.40.25+, KV `q4_0`; [notebook de teste](docs/muse-glimmer-1.5-colab.ipynb) |

> Para **trocar de perfil**, sempre pare a sessão anterior antes de iniciar a nova.

---

## Referência técnica avançada

### Contrato `--status-json` e `--reconnect-tunnel`

```bash
# Consulta estruturada (stdout = JSON único; diagnósticos = stderr; não executa colab usage)
wsl.exe -d Ubuntu --cd <pasta> -- bash ./colab-t3.sh --status-json

# Reabre apenas o túnel SSH loopback mantendo a VM ligada
wsl.exe -d Ubuntu --cd <pasta> -- bash ./colab-t3.sh --reconnect-tunnel
```

O JSON retornado por `--status-json` inclui perfil/modelo, `requested_gpu`, `actual_gpu`, `vram_total_mib`, `ollama_processor`, `telemetry_status`, `phase`, `last_read` e os campos de túnel: `tunnel_process_alive`, `ssh_port_open`, `local_port` (`18100`), `remote_port` (`11435`), `endpoint_url` (`http://127.0.0.1:18100/v1`) e `tunnel_status` (`unknown`, `orphan`, `inactive`, `open`, `port_only`, `closed`). `usage.status` fica `not_queried` para não acionar OAuth de consumo sem pedido explícito.

### Ponte MCP opcional (`colab-t3`)

Se quiser também executar código Python no kernel remoto da VM via MCP no OpenCode/T3:

```powershell
./configurar-opencode.ps1 -AtivarMcp
# Ou, com ADC configurado para a mesma conta da VM:
./configurar-opencode.ps1 -AtivarMcp -McpAdc
```

Reabra o OpenCode no T3 para carregar `colab_status`, `colab_python` e `colab_testar_historico` (requer `uv` no Windows e acesso autenticado ao Colab no Ubuntu). Para outro cliente MCP stdio, use `uv run --script <caminho-absoluto>/colab_mcp.py`. O MCP executa código com os privilégios do kernel remoto: autorize apenas agentes confiáveis e salve resultados importantes fora da VM antes de encerrá-la.

### Diagnóstico de histórico de conversa

Variáveis/arquivos do kernel, histórico no T3 e contexto da inferência são estados distintos. Se suspeitar de perda de contexto, chame `colab_testar_historico` com a tag ativa: ele envia dois pedidos sintéticos incluindo os turnos anteriores no segundo. Se passar e o erro continuar no T3, confira o histórico enviado pelo cliente e o limite de contexto do perfil.

### Verificações locais (sem iniciar Colab real)

```bash
# Scripts WSL, perfis, status JSON e simulação de queda/reabertura do túnel
bash testes-locais.sh

# Testes do núcleo Rust (Linux-safe)
cd central/src-tauri
cargo test -p central-core --lib -- analisadores tunel adaptador consumo ajustes diagnostico sessao vm
cargo test -p central-app --lib -- watchdog janela reabrir_tunel verificar_silencioso_detecta_queda_da_vm consumo comum launcher::testes ajustes

# Testes unitários, checagem TypeScript e build do frontend
cd ..
npm test && npm run build
```

> Os testes locais usam mocks e **não** validam autenticação real, alocação de GPU L4, latência ou cobrança no Colab. Em ambiente Linux, testes específicos de Win32/caminhos Windows (`drive::localizador`, `powershell`, `processos`, `t3code::testes::info_com_e_sem_launcher` e `TravaInicioSessao`) são esperados apenas no Windows.

### Plano de validação real na L4

1. Confirmar Perfil 1 (L4), modelo `gemma4:26b-a4b-it-q4_K_M`, contexto efetivo `32768` e sessão `rgl-t3-gpu` antes de medir.
2. Testar queda e recuperação do túnel SSH pelo botão **Reabrir túnel SSH** e validar alerta do Watchdog.
3. Registrar TTFT, tokens/s e estabilidade com prompts sintéticos (separando aquecimento inicial das rodadas aquecidas).
4. Conferir leitura de saldo/taxa em **Consumo (UC)** ou `colab usage`.
5. Parar explicitamente a sessão e confirmar sua ausência em `colab sessions`.

### Fora do escopo do MVP (referência futura)

As frentes anteriores foram retiradas da interface principal do MVP, mas permanecem documentadas como referência (e os módulos base em `central-core` + chaves legadas de `ajustes.json` foram preservados):

- Duas VMs / troca automática de modo ([docs/roadmap/DUAS-VMS.md](docs/roadmap/DUAS-VMS.md))
- Sincronização com Google Drive
- Conversão de mídia AV1 / Whisper
- Notebooks abertos pelo navegador e Tailscale

---

## Documentação e referências

- [Instalação completa do MVP](docs/INSTALACAO.md)
- [Guia de uso diário e solução de problemas](docs/USO-DIARIO.md)
- [Roadmap do MVP e histórico](ROADMAP.md)
- [Mudanças (CHANGELOG)](CHANGELOG.md)
- [Referências oficiais consolidadas](REFERENCIAS.md)
- Fontes oficiais: [Google Colab FAQ](https://research.google.com/colaboratory/faq.html) · [Planos e preços](https://colab.google/pricing/) · [Google Colab CLI](https://github.com/googlecolab/google-colab-cli) · [T3 Code · OpenCode](https://github.com/pingdotgg/t3code/blob/main/docs/user/providers-opencode.md) · [OpenCode · Ollama](https://opencode.ai/docs/providers/#ollama) · [Ollama API](https://github.com/ollama/ollama/blob/main/docs/api.md#generate-a-chat-completion) · [Tags Gemma 4](https://ollama.com/library/gemma4/tags)
