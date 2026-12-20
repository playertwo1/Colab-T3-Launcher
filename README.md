# Colab-T3 Launcher

Controle uma sessão do Google Colab pelo Windows e use o OpenCode no T3. O projeto atual integra scripts Windows, Ubuntu no WSL e uma ponte MCP. A próxima versão reunirá **programação com Glimmer** e **conversão de mídia AV1** em um aplicativo Windows.

[Primeiro uso](#requisitos-e-primeiro-uso) · [Roadmap V0–V12](docs/roadmap/DUAS-VMS.md) · [13 telas](docs/roadmap/duas-vms/TELAS.md) · [Prompt para Claude](docs/roadmap/duas-vms/EXECUCAO.md)

> **Estado do projeto** — A interface WinForms tem uma falha relatada. Para usar o menu atual, execute `Colab-T3.bat --legacy` no Windows. O novo EXE ainda está em planejamento. As imagens abaixo são referências de design com dados fictícios.

## Qual modo escolher?

![Proposta da central Windows com escolha entre OpenCode e Mídia AV1](docs/roadmap/duas-vms/telas/V4-sessao.svg)

| Quero… | Hoje | Na central planejada |
|---|---|---|
| Programar no T3 | Configurar OpenCode no menu e selecionar o perfil | Usar Glimmer com seis subagentes e restaurar a sessão |
| Consultar gastos | Executar `colab usage` no Ubuntu autenticado | Acompanhar saldo, taxa e estimativa com horário da leitura |
| Processar arquivos | Executar Python pelo MCP em uma sessão existente | Analisar a fila, converter um arquivo piloto e conferir o resultado |
| Recuperar um trabalho | Salvar os arquivos importantes fora da VM antes de parar | Conferir o retorno pelo Drive e retomar itens pendentes |

## Como os dados vão circular

```mermaid
flowchart TB
    PC["Windows · Central Colab"] --> C{"Escolher uma sessão"}
    C --> A["OpenCode · Glimmer"]
    C --> B["Mídia · AV1"]
    A <-->|Projetos e sessões| D[("Google Drive")]
    D -->|Entrada| B
    B -->|MKV verificado| D
    D <-->|Sincronização| PC
    T["T3 Code"] -->|Ferramentas MCP| PC
```

**Uma L4 por vez.** Antes de trocar de modo, a central deverá concluir a cópia pendente, confirmar a parada da sessão atual e só então permitir outra reserva. Fechar a janela não garante que a cobrança parou.

| Sincronização | Unidades de computação |
|---|---|
| [![Checagem do Drive](docs/roadmap/duas-vms/telas/V2-drive.svg)](docs/roadmap/duas-vms/V2-drive.md) | [![Saldo e taxa da conta](docs/roadmap/duas-vms/telas/V3-consumo.svg)](docs/roadmap/duas-vms/V3-consumo.md) |
| Drive aberto não garante que o arquivo chegou. A confirmação deve vir da outra ponta. | A 4,2 UC/h, 20 minutos equivalem a 1,4 UC estimadas. Outras sessões podem alterar o saldo. |

## Duas jornadas de uso planejadas

### Programar com o OpenCode

Abra o projeto em `opencode-glimmer-colab/workspace/`, confira o modelo e rode uma tarefa pequena. Revise o diff no PC e confirme o último backup antes de desligar. A inferência acontece na VM do Google. Um agente com permissão total pode acessar os dados montados.

![Glimmer com contexto solicitado e medição pendente](docs/roadmap/duas-vms/telas/V5-opencode.svg)

### Converter mídia própria

Coloque um arquivo em `midia-av1/entrada/`. Confirme o upload, revise conflitos e teste primeiro com `LIMITE=1`. Confira imagem, áudio e legendas no aparelho de destino antes de ampliar a fila. O MKV verificado volta para `midia-av1/biblioteca/`. A VM preserva o original.

![Validação do primeiro arquivo AV1](docs/roadmap/duas-vms/telas/V9-conversao.svg)

O acesso por Tailscale e Telegram depende da compatibilidade com as [regras do Colab](https://research.google.com/colaboratory/faq.html) e de testes reais. Consulte [limites, alternativas e critérios de validação](docs/roadmap/duas-vms/DECISOES.md).

---

## Operação da versão atual

## Usar a VM como máquina externa pelo MCP

Inicie a VM normalmente pelo launcher. Ative a integração local com PowerShell 7 na pasta do projeto.

```powershell
./configurar-opencode.ps1 -AtivarMcp
```

Reabra a sessão do OpenCode no T3 para carregar o MCP `colab-t3`. Ele oferece `colab_status`, `colab_python` e `colab_testar_historico`. Requer `uv` no Windows e acesso autenticado ao Colab no Ubuntu WSL. Para outro agente com MCP stdio, configure o comando `uv run --script <caminho-absoluto>/colab_mcp.py`.

1. Chame `colab_status` para conferir se a VM registrada está ativa.
2. Chame `colab_python` com `contador = 40`, depois com `contador += 2; print(contador)`. A segunda chamada deve imprimir 42 quando o mesmo kernel permanece ativo.
3. Use `/content` para arquivos de trabalho. Assuma que a VM e o kernel são temporários. Guarde resultados importantes fora da VM antes de encerrá-la.

O MCP executa Python com os privilégios do kernel remoto. Autorize somente agentes e código de confiança e envie apenas dados que possam ir ao Colab. O launcher continua controlando criação e parada. Um timeout do cliente pode deixar o cálculo remoto em execução.

O modo padrão usa OAuth2 no WSL. Se o cofre só estiver desbloqueado no D-Bus privado do launcher, o processo MCP pode não ter acesso. Com ADC já configurado para a **mesma conta** da VM, use `./configurar-opencode.ps1 -AtivarMcp -McpAdc`. Consulte a [skill oficial do operador Colab](https://github.com/googlecolab/google-colab-cli/blob/main/skills/colab-operator/SKILL.md) para a configuração de ADC. O MCP não importa nem exporta credenciais.

### Histórico da conversa

Variáveis e arquivos do kernel, histórico no T3 e contexto da inferência são estados distintos. A API de chat usa o array `messages` de cada requisição. Continue na mesma conversa do T3. Para diagnosticar, chame `colab_testar_historico` com a tag ativa. Essa sonda envia dois pedidos sintéticos e inclui os turnos anteriores no segundo. Se ela passar e o mesmo exercício falhar numa conversa curta do T3, investigue o histórico enviado pelo cliente. Em conversas longas, confira a compactação e o limite do perfil. O configurador informa ao OpenCode os limites de 4K, 8K ou 131K dos perfis existentes, preservando limites já definidos.

Os forks [SebastianGilPinzon](https://github.com/SebastianGilPinzon/colab-mcp) e [cool-colab-mcp](https://github.com/henrik253/cool-colab-mcp) atuam sobre notebooks conectados pelo navegador. A integração deste launcher usa o kernel da VM da CLI e anuncia as ferramentas desde a conexão stdio.

## Perfil 6 · GLM-5.3-Flash Uncensored na G4 (experimental)

Escolha o sexto perfil na janela ou no menu I. Atualize o OpenCode em Configurar OpenCode ou C. No T3 escolha OpenCode e o modelo `ollama/glm-5.3-flash-uncensored-2.51bpw`. O prefixo identifica o provedor local compartilhado. Este perfil usa [Project Maya v1.1.74](https://github.com/mw00/project-maya/tree/v1.1.74) em vez de Ollama na VM. O endpoint Windows continua em `http://127.0.0.1:18100/v1`. Pare a sessão anterior antes de trocar o perfil.

Configuração inspirada no [launcher de referência](https://github.com/alesha-pro/tools/tree/main/colab-g4-glm53). Usa [EXL3 2,51 bpw](https://huggingface.co/MikeRoz/GLM-5.3-Flash-Uncensored-2.51bpw-h6-exl3), DFlash2, KV k8v4 e contexto de 131072 tokens. Requer G4 Blackwell 96 GB, sm_120. Compilar e baixar mais de 100 GB na VM pode consumir tempo e UC antes da primeira resposta. Sem troca automática de GPU. A divisão CPU/GPU do Ollama não se aplica ao Maya. Validação real de compilação, memória, resposta e ferramentas do T3 pendente.

Após cada HTTP 503, o launcher aguarda 30 segundos antes de tentar reservar a mesma GPU novamente, por até 30 minutos. No terminal pressione **P** sem Enter ou use **Cancelar** na janela durante a reserva. Uma solicitação já enviada precisa terminar para que o launcher possa encerrar uma VM recém-criada. Confira **V** se houver dúvida. Outros erros não ativam repetição.

Launcher Windows para usar modelos Ollama em uma VM temporária do Google Colab como provedor OpenCode no T3 Code. O OpenCode, as skills, os repositórios e os testes de código permanecem no PC; somente prompts e contexto enviados ao modelo chegam à VM. Use dados públicos ou sintéticos.

> **Estado:** o launcher verifica GPU alocada, VRAM e divisão informada pelo Ollama; disponibilidade e desempenho dependem do Colab.

## Requisitos e primeiro uso

No Windows, instale WSL 2 com Ubuntu, OpenCode CLI, PowerShell 7 e OpenSSH. No Ubuntu, instale o Google Colab CLI (`colab`), `uv`, `curl`, `flock`, `python3` e `ssh`; autentique-se pelo fluxo oficial quando solicitado. O cofre do Ubuntu pode pedir desbloqueio. OAuth é manual: não compartilhe códigos nem credenciais.

`Colab-T3.bat` abre a GUI WinForms em português. Use **--legacy** ou **--console** para abrir o menu de terminal; o atalho **C** também abre esse menu e permite configurar o OpenCode. Se `pwsh.exe` ou a GUI falhar ao iniciar, o launcher recorre ao menu legado.

A GUI encaminha operações ao WSL sem bloquear a janela, mostra as fases enquanto chegam e atualiza os dados de estado/telemetria. Fluxos de autenticação que exigem entrada interativa devem ser concluídos pelo menu legado (`Colab-T3.bat --legacy`).

1. Execute `Colab-T3.bat` e escolha **C** para adicionar a configuração do provedor Ollama ao OpenCode, preservando os provedores existentes. O script cria backup local da configuração. No T3 Code, abra **Settings > Providers > OpenCode**, deixe **Server URL** vazio e atualize o estado do provedor.
2. Escolha **I** e um perfil. O launcher consulta sessões e pede confirmação antes de reservar uma VM; não consulta saldo/consumo automaticamente. Se quiser conferir esses dados antes, execute `colab usage` no Ubuntu com o CLI instalado. Não há troca automática de GPU. A disponibilidade, custo e limites do Colab variam.
3. Aguarde **PRONTO**, que exige resposta do modelo na VM e modelo visível pela API local do Windows. No T3, selecione o modelo correspondente em uma conversa OpenCode nova.
4. Use **V** para consultar sessão/telemetria e **P** para parar. Para saldo/consumo, execute `colab usage` manualmente. Aguarde a confirmação de que a VM deixou a lista de sessões. Sair, fechar a janela ou perder conexão não garante que a VM foi desligada. Se necessário, use `colab stop -s rgl-t3-gpu` e confira com `colab sessions`; confira cuidadosamente o nome antes de parar qualquer sessão.

### Status e telemetria

`wsl.exe -d Ubuntu --cd <pasta> -- bash ./colab-t3.sh --status-json` imprime um objeto JSON em stdout, sem menu; diagnósticos ficam em stderr. O status consulta `colab sessions`, mas não executa `colab usage`, não pede OAuth para buscar saldo e não lê credenciais. `session_listed` é `null` e `state` é `unknown` se a lista falhar; somente uma lista bem-sucedida sem a sessão permite `stopped`.

O objeto inclui perfil/modelo, `requested_gpu`, `actual_gpu`, `vram_total_mib`, `ollama_processor`, `telemetry_status`, acesso à API de loopback, fase e `last_read`. A telemetria vem de `nvidia-smi` e `ollama ps` via CLI SSH; se a consulta remota falhar, os valores ficam indisponíveis, sem estimativa. `usage.status` fica `not_queried`: `colab usage` pode exibir saldo/consumo da conta e deve ser executado manualmente no CLI instalado quando o usuário quiser consultar esses dados.

Durante a inicialização, o terminal apresenta em tempo real as fases de alocação/VRAM, download, primeira resposta, diagnóstico CPU/GPU e túnel/API. `PRONTO` só é emitido depois de resposta final não vazia que não comece com `Thinking`, e modelo visível pela API local do Windows. O túnel permanece em `127.0.0.1`; a porta não é publicada na rede.

**Perfil 7: Muse Glimmer 1.5 30B Q4 / L4 (256K experimental).** Use [a variante GGUF Q4](https://ollama.com/library/muse-glimmer-1.5:30b-q4_K) (~19 GB no disco da VM) com [Ollama 0.40.25 ou mais recente](https://github.com/ollama/ollama/releases/tag/v0.40.25). Na VM: 262144 tokens, Flash Attention, cache KV q4_0 e uma requisicao por vez. O launcher exige resposta curta, contexto efetivo e modelo inteiramente na GPU antes de dizer PRONTO. Isso nao valida leitura de um prompt de 256K, nem desempenho no T3. Se nao couber, nao troca de GPU nem reduz o contexto sozinho. Use **Configurar OpenCode** ou **C** e escolha o modelo `ollama/muse-glimmer-1.5:30b-q4_K`. Pare a sessao anterior antes de trocar de perfil.

Para testar diretamente na VM, sem Windows ou T3, envie o [notebook do Muse Glimmer](docs/muse-glimmer-1.5-colab.ipynb) ao Colab e selecione uma L4. Ele valida código, ferramenta simulada e recuperação de marcadores com contexto longo.

**Perfil 5: Qwen3-Coder 30B Q4 na L4.** O modelo ocupa cerca de 19 GB no disco da VM ([tag no Ollama](https://ollama.com/library/qwen3-coder:30b-a3b-q4_K_M)); o contexto inicial e de 4096 tokens.

Perfis e tags estão definidos em `colab-t3.sh`; requisitos de VRAM são checados por `remote.sh` antes do download. Os modelos são baixados para armazenamento temporário da VM. Os tamanhos de contexto configurados são pontos de partida, não garantias para repositórios grandes.

## Configuração manual

Se o script **C** detectar conflito, localize a configuração com `opencode debug paths config` e mescle o provedor abaixo na chave legada `provider`, preservando os dados existentes. Não sobrescreva um provedor Ollama já configurado sem decidir qual servidor deve usar.

```json
{
  "provider": {
    "ollama": {
      "npm": "@ai-sdk/openai-compatible",
      "name": "Ollama (Colab)",
      "options": { "baseURL": "http://127.0.0.1:18100/v1", "apiKey": "ollama" },
      "models": {
        "gemma4:26b-a4b-it-q4_K_M": { "name": "Gemma 4 26B Q4 (Colab L4)" },
        "gemma4:26b-a4b-it-q8_0": { "name": "Gemma 4 26B Q8 (Colab A100)" },
        "qwen3-coder-next:q4_K_M": { "name": "Qwen3-Coder-Next 80B (Colab H100)" },
        "gemma4:12b-it-q4_K_M": { "name": "Gemma 4 12B Q4 (Colab G4)" },
        "qwen3-coder:30b-a3b-q4_K_M": { "name": "Qwen3-Coder 30B Q4 (Colab L4)" }
      }
    }
  }
}
```

`ollama` é um placeholder, não uma chave. A configuração de OpenCode pode ser atualizada conforme o formato da versão instalada; confirme as instruções oficiais antes de alterar manualmente.

## Verificações locais

Execute `bash testes-locais.sh` no Ubuntu/WSL. Os testes usam comandos simulados para verificar sintaxe, perfis, inicialização, status JSON, hardware/CPU-GPU simulados, falha de listagem, parada, limpeza após falha e preservação de sessão alheia. Em Windows com PowerShell 7 também executam testes offline do parser/fases da GUI. Não iniciam Colab e não validam autenticação, hardware real, integração T3/OpenCode nem desempenho.

## Plano de validação L4

Após os testes locais, validar em uma sessão explicitamente iniciada e monitorada, usando exclusivamente prompt sintético:

1. Confirmar o perfil L4, o modelo e a quantização instalados, o contexto efetivo e a sessão correta antes de medir.
2. Fazer uma comparação controlada com a mesma versão do modelo, quantização, contexto e prompt; registrar temperatura e demais opções relevantes. Repetir rodadas e reportar mediana e dispersão.
3. Registrar TTFT (tempo até o primeiro token), tokens por segundo e estabilidade (erros, timeouts e memória), distinguindo aquecimento inicial de rodadas aquecidas.
4. Comparar CPU e GPU apenas se ambos forem ambientes disponíveis e comparáveis. Não presumir que o runtime oferece CPU/GPU específico nem que há equivalência de hardware.
5. Se precisar de saldo/consumo, execute `colab usage` explicitamente no CLI instalado; mantenha esse dado da conta separado da telemetria local do Ollama.
6. Parar a sessão explicitamente e confirmar sua ausência em `colab sessions`; registrar o resultado da parada.

**L4:** esta integração local usa mocks nos testes. GPU real, Gemma 4 no runtime, medição comparativa, saldo/consumo de conta e parada em sessão Colab devem ser validados separadamente; esta revisão não inicia sessão real.

## Referências oficiais e de projeto

- [Google Colab FAQ: limites e disponibilidade dinâmica](https://research.google.com/colaboratory/faq.html)
- [Google Colab: planos e preços](https://colab.google/pricing/)
- [Google Colab CLI: repositório e documentação de uso/SSH](https://github.com/googlecolab/google-colab-cli)
- [T3 Code: provedor OpenCode](https://github.com/pingdotgg/t3code/blob/main/docs/user/providers-opencode.md)
- [OpenCode: skills](https://opencode.ai/docs/skills/) e [provedor Ollama](https://opencode.ai/docs/providers/#ollama)
- [Ollama: API de chat](https://github.com/ollama/ollama/blob/main/docs/api.md#generate-a-chat-completion) e [tags Gemma 4](https://ollama.com/library/gemma4/tags)
- [OpenUsage PR #82](https://github.com/playertwo1/openusage/pull/82)

Os preços/benefícios regionais, disponibilidade de GPU, comandos CLI e compatibilidade mudam. As referências foram consultadas em 2026-12-19; verifique-as antes de cada sessão. A PR do OpenUsage é referência de implementação, não prova de telemetria funcionando neste launcher.

Consulte [REFERENCIAS.md](REFERENCIAS.md) para o resumo das fontes, implicações e limites da pesquisa.
