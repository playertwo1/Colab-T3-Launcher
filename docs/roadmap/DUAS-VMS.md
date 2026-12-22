# Duas VMs · Central Colab para Windows

**Arquitetura de destino** — backend Rust, desktop Tauri 2 e frontend React com TypeScript e Vite. [Migração e critérios de aceite](duas-vms/DECISOES.md#central-windows-em-rust). O WPF existente serve de referência até a validação da nova versão.

[Executar todas as fases com Claude](duas-vms/EXECUCAO.md)

**22/12/2026 · V0, V1 e V2 em validação.** Uma L4 por vez. [Decisões, riscos e fontes](duas-vms/DECISOES.md) · [Galeria das telas](duas-vms/TELAS.md)

| Fase | Resultado | Aceite | Estado |
|---|---|---|---|
| V0 | [Validar os notebooks v3](duas-vms/V0-base.md) | CP0 | Em validação · [evidências](../evidencias/V0.md) |
| V1 | [Instalar e abrir o EXE](duas-vms/V1-windows.md) | CP1 | Em validação · [evidências](../evidencias/V1.md) |
| V2 | [Conferir a sincronização](duas-vms/V2-drive.md) | CP2 | Em validação · [evidências](../evidencias/V2.md) |
| V3 | [Acompanhar unidades de computação](duas-vms/V3-consumo.md) | CP3 | Não iniciada |
| V4 | [Escolher uma VM](duas-vms/V4-sessao.md) | CP4 | Não iniciada |
| V5 | [Programar com Glimmer](duas-vms/V5-opencode.md) | CP5 | Não iniciada |
| V6 | [Abrir painel privado](duas-vms/V6-painel.md) | CP6 | Condicional a CP5 |
| V7 | [Controlar a conversa](duas-vms/V7-telegram.md) | CP7 | Condicional a CP5 |
| V8 | [Organizar a entrada](duas-vms/V8-fila.md) | CP8 | Não iniciada |
| V9 | [Converter um arquivo AV1](duas-vms/V9-conversao.md) | CP9 | Não iniciada |
| V10 | [Revisar legendas e capa](duas-vms/V10-legendas.md) | CP10 | Não iniciada |
| V11 | [Conectar ao T3 Code](duas-vms/V11-t3.md) | CP11 | Não iniciada |
| V12 | [Atualizar e recuperar](duas-vms/V12-entrega.md) | CP12 | Não iniciada |

- Ler a fase atual e registrar evidência antes de marcar o checkpoint. V2 e V3 podem avançar em paralelo, assim como V5 e V8 em simulação.
- Uma única VM real, sem apagar originais ou compartilhar credenciais. Sem Hermes ou OpenClaw.
- CP6 e CP7 podem ser bloqueados por política. Registrar a limitação e manter notebook assistido. Não declarar aceite completo nesse caso.
- Atualizar índice e fase juntos. Não publicar o material privado.
