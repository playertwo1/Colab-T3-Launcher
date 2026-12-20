# Colab-T3 Launcher

**Arquitetura de destino** — backend Rust, desktop Tauri 2 e frontend React com TypeScript e Vite. [Migração e critérios de aceite](docs/roadmap/duas-vms/DECISOES.md#central-windows-em-rust). O WPF existente serve de referência até a validação da nova versão.

**Prioridade atual · [Central Windows EXE e duas VMs](docs/roadmap/DUAS-VMS.md)** — iniciar em V0. [Galeria de referências](docs/roadmap/duas-vms/TELAS.md).

[Prompt para Claude executar V0 a V12 em sequência](docs/roadmap/duas-vms/EXECUCAO.md)

## Histórico de planejamento

Os planos abaixo ficam como referência de compatibilidade. A sequência V substitui a prioridade anterior e exclui Hermes do novo escopo.

1. **[Launcher Windows e uso diário no T3](docs/roadmap/LAUNCHER.md)** — começar em U0. Primeiro entregar a jornada de escolher, iniciar, acompanhar, usar e parar pela janela.
2. [Hermes na VM](docs/roadmap/launcher/U5.md) e [continuidade entre VMs](docs/roadmap/launcher/U6.md) — salvar no PC e restaurar em outra máquina.
3. [Refinamento da interface](docs/roadmap/launcher/U7.md) e [release Windows .exe](docs/roadmap/launcher/U8.md) — iniciar junto de U0 e validar com o Hermes integrado.
4. [Escolha de modelos para programação no T3](docs/roadmap/MODELOS.md) — M0–M6. Avaliar os candidatos e devolver os perfis medidos ao launcher em U4.

5. [Trabalhos pesados e agente local](docs/roadmap/TRABALHOS.md) — proposta transversal para U2–U6 com diagnóstico, recuperação de lotes e validação do agente.

[Prompt atualizado para Agy ou Claude](docs/roadmap/modelos/EXECUCAO.md). As etapas são planejadas, sem nova validação real.
