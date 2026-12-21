# Central Colab (Rust + Tauri 2)

Esqueleto da nova Central em Rust, Tauri 2, React, TypeScript e Vite. Fase V1 da migração
(ver `docs/roadmap/duas-vms/DECISOES.md`, seção "Central Windows em Rust"). A versão WPF continua
em `src/CentralColab.App` como referência e recuperação.

Estrutura:

- `crates/central-core`: domínio puro (estados, diagnóstico, trait `Sistema`). Testado com `cargo test`, sem WebView.
- `src-tauri`: casca Tauri 2, comando `diagnostico_consultar` e implementação real do sistema para Windows.
- `src`: interface React (barra lateral, páginas, contrato TypeScript validado em tempo de execução).

## Como rodar

Pré-requisitos: Node 24+, Rust (MSVC) e WebView2 (já presente no Windows 11).

```sh
npm install
npm run tauri dev
```

Gerar o executável sem instalador:

```sh
npm run tauri build -- --no-bundle
```

O `CARGO_TARGET_DIR` deve apontar para a pasta de cache compartilhada; não crie `target/` dentro de `central/`.

## Testes

```sh
cargo test --workspace                      # domínio Rust e comando Tauri
cargo clippy --workspace -- -D warnings     # lint estrito
npx tsc --noEmit                            # tipos TypeScript
npx vitest run                              # contrato e comando na interface
```

## Limitações desta fase

- Core portado com testes: processos, escrita atômica, ajustes, analisadores, Drive, VM, consumo
  (histórico e monitor), adaptador colab, sessão e troca de VM, mídia, registro de falhas e diagnóstico.
  Sessão e troca ainda não estão ligadas a comandos Tauri nem à interface.
- Na interface estão ligados Diagnóstico, Consumo, Configurações, Google Drive, OpenCode e Mídia AV1. As demais páginas mostram "Ainda não migrada — use a versão WPF".
- O instalador NSIS com WebView2 offline está configurado, mas não foi gerado nesta fase.
- Sem permissões de shell nem plugins: a janela só chama os comandos listados em `src-tauri/build.rs`
  (diagnóstico, ajustes e consumo) e escuta os eventos do monitoramento de consumo.
