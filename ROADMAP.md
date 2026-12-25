# Colab-T3 Launcher — Roadmap

**Prioridade atual · MVP gráfico de gerenciamento da VM (Colab + WSL + OpenCode/T3)** — implementado na central Tauri 2 em `central/` (backend Rust + frontend React/TypeScript/Vite).

## Escopo do MVP

1. **Painel da VM (`painel-vm`)** — iniciar/parar VM via WSL com confirmação, leitura de sessão (`colab sessions`), status do túnel SSH e porta local `127.0.0.1:18100`, reabertura do túnel em 1 clique (`--reconnect-tunnel`), consulta de UC inline e teste rápido de `/v1/models` e modelo.
2. **Watchdog automático** — monitoramento periódico configurável (padrão 25 s, limites 10–300 s) para detectar VM encerrada, queda do túnel SSH ou API sem resposta.
3. **Perfil 1 padrão** — **Gemma 4 26B Q4 / L4 (32K)** (`OLLAMA_FLASH_ATTENTION=1`, `OLLAMA_KV_CACHE_TYPE=q8_0`, `OLLAMA_KEEP_ALIVE=-1`), mantendo perfis 2–7 recolhíveis.
4. **Fluxo enxuto de 5 páginas** — `Painel da VM`, `Consumo (UC)`, `OpenCode e T3`, `Diagnóstico` e `Configurações`.
5. **Próxima validação manual (Windows)** — gerar o executável Windows (`npm run tauri build` dentro de `central/`) e validar ciclo real com WSL2, Colab L4, Watchdog, queda/reabertura do túnel SSH, consulta de UC e uso com OpenCode/T3 Code.

## Fora do MVP / Histórico de planejamento

Os planos abaixo permanecem no repositório apenas como referência futura e de compatibilidade (módulos Rust legados em `central-core` e chaves de `ajustes.json` foram preservados):

1. **[Central Windows EXE e duas VMs](docs/roadmap/DUAS-VMS.md)** — V0–V12 (inclui Google Drive, Mídia AV1/Whisper e troca entre duas VMs). [Galeria de referências](docs/roadmap/duas-vms/TELAS.md) · [Execução](docs/roadmap/duas-vms/EXECUCAO.md).
2. **[Launcher Windows e uso diário no T3](docs/roadmap/LAUNCHER.md)** — U0–U8.
3. **[Hermes na VM](docs/roadmap/launcher/U5.md)** e **[continuidade entre VMs](docs/roadmap/launcher/U6.md)**.
4. **[Refinamento da interface](docs/roadmap/launcher/U7.md)** e **[release Windows .exe](docs/roadmap/launcher/U8.md)**.
5. **[Escolha de modelos para programação no T3](docs/roadmap/MODELOS.md)** — M0–M6.
6. **[Trabalhos pesados e agente local](docs/roadmap/TRABALHOS.md)**.

As etapas acima são referências históricas ou futuras, sem nova validação real nesta revisão.
