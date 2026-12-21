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

## Modo de demonstração

Só em desenvolvimento e sem Tauri: rode `npm run dev` e abra `http://localhost:1420/?demo=<cenario>`.
Cenários: `normal` (tudo instalado, sessão ativa), `vazio` (primeira execução), `erros` (cada consulta falha), `lento` (4 s por chamada e linhas de log a cada 2 s) e `fechamento` (abre o diálogo de fechamento com sessão ativa).
As respostas são sintéticas (`C:\Users\exemplo\...`, sem saldo real) e vêm de `src/demo/`; ações que gastam UC só são simuladas, nada é chamado de verdade.
`npx vitest run src/demo` confere a resposta de cada comando de `src-tauri/build.rs` em cada cenário.
O módulo fica fora do `npm run build`: `main.tsx` só o importa com `import.meta.env.DEV` e o parâmetro `demo`.

## Limitações desta fase

- Core portado com testes: processos, escrita atômica, ajustes, analisadores, Drive, VM, consumo
  (histórico e monitor), adaptador colab, sessão e troca de VM, mídia, registro de falhas e diagnóstico.
  Sessão, troca e controle de VM estão ligados a comandos Tauri e à interface (sem teste real que gaste UC).
- Todas as páginas do WPF estão ligadas na interface Rust.
- O instalador NSIS (por usuário, WebView2 offline, ~288 MiB) é gerado com `npm run tauri build`; testado no perfil real, falta um Windows limpo.
- Sem permissões de shell nem plugins: a janela só chama os comandos listados em `src-tauri/build.rs`
  e escuta os eventos de consumo, VM, troca e fechamento da janela.
