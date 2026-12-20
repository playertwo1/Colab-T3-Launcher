# Trabalhos pesados e agente local

Proposta para U2–U6. O primeiro teste de valor é fechar o T3 durante um lote, reabrir, localizar a mesma execução e receber no Windows um resultado íntegro.

## Onde executar

- **Trabalho pesado** — o PC prepara uma tarefa finita, o Colab processa os dados autorizados e o PC guarda resultados e checkpoints. Começar com embeddings em lote ou transcrição de arquivos públicos. Para build Windows, dependências privadas ou acesso a dispositivos USB, manter a execução local.
- **Agente no PC com GPU remota** — OpenCode no T3 lê o repositório, pede inferência ao modelo servido pela VM e aplica alterações e testes no PC. Trechos enviados ao modelo saem do computador. Exibir destino e conteúdo antes do primeiro envio. O MCP de cálculo é opcional e independente do provedor de inferência.
- **Tudo local** — apontar o agente para um servidor de inferência no PC e desabilitar ferramentas remotas. Validar com rede externa bloqueada e modelo já baixado. Uma URL localhost pode ser um túnel, por isso mostrar o destino efetivo.
- **Hermes na VM** — manter como opção de U5 com workspace descartável. Restaurar em U6 apenas dados escolhidos, sem credenciais ou permissões herdadas. Para serviço permanente, usar máquina própria ou VM dedicada.

A [FAQ do Colab](https://research.google.com/colaboratory/faq.html) distingue proibições gerais das restrições adicionais em runtimes gerenciados gratuitos, incluindo controle remoto por SSH e uso predominante de outra interface web. Conferir plano, saldo e atividade antes de habilitar cada modo. Plano pago não garante disponibilidade. Não contornar ociosidade, cotas ou encerramentos. Oferecer notebook interativo quando a execução pretendida não couber no plano.

## O que aproveitar dos sete projetos

Leitura de código, exemplos e documentação, sem executar os projetos externos. Links para arquivos na revisão corrente de cada repositório.

- [danbarua/mighty-colab](https://github.com/danbarua/mighty-colab/blob/HEAD/examples/finetune_run.py) · [README](https://github.com/danbarua/mighty-colab#readme) — Especificação de job, resultado remoto separado do retorno da CLI e da limpeza. Registrar os três resultados mesmo quando a coleta falha.
- [deucebucket/colab-runtime-mcp](https://github.com/deucebucket/colab-runtime-mcp/blob/HEAD/src/colab_mcp/session.py) · [README](https://github.com/deucebucket/colab-runtime-mcp#readme) — Reconexão do kernel e detecção de VM perdida. Após queda, consultar a tentativa original antes de decidir repetir.
- [henrik253/cool-colab-mcp](https://github.com/henrik253/cool-colab-mcp/blob/HEAD/demo/three_notebooks/demo_test.py) · [README](https://github.com/henrik253/cool-colab-mcp#readme) — O teste do plano de três notebooks exige destinos de upload isolados e distingue CPU de T4. Aplicar o isolamento já com uma VM.
- [404F0X/better_colab_MCP](https://github.com/404F0X/better_colab_MCP/blob/HEAD/src/colab_mcp/colabctl.py) · [README](https://github.com/404F0X/better_colab_MCP#readme) — colabctl identifica processos e seleciona abas do Edge via CDP. Adotar o diagnóstico do alvo, mantendo a CLI WSL como transporte.
- [kamalrana22/colab-mcp](https://github.com/kamalrana22/colab-mcp/blob/HEAD/src/colab_mcp/session.py) · [README](https://github.com/kamalrana22/colab-mcp#readme) — Registro de instâncias com PID, host, porta e início. Conferir proprietário e horário antes de oferecer limpeza. PID pode ser reutilizado.
- [shinshin86/colab-mcp-go](https://github.com/shinshin86/colab-mcp-go/blob/HEAD/internal/doctor/doctor.go) · [README](https://github.com/shinshin86/colab-mcp-go#readme) — O doctor verifica estado, token, porta, proprietário, saúde e logs separadamente. Distinguir porta aberta de modelo pronto.
- [DiveshJ8/dev-agents](https://github.com/DiveshJ8/dev-agents/blob/HEAD/dev_agents/mcp/colab_server.py) · [README](https://github.com/DiveshJ8/dev-agents#readme) — Ferramentas para gerar notebook, empacotar app e orientar conexão a runtime local. Exportar uma reprodução legível. Gerar um link não comprova execução.

Os dois projetos com session.py usam um transporte FastMCP com WebSocket. As melhorias de conexão deles precisam ser traduzidas para consultas de estado na nossa CLI. Instalar dois servidores concorrentes criaria mais de um dono da sessão.

## Plano de entrega e aceite

### 1. Identidade e diagnóstico em U2

Reutilizar [json_status do launcher](../../colab-t3.sh), que já reúne sessão, API, GPU observada, memória total e Ollama. Preservar o contrato da GUI e acrescentar memória livre em campo separado. Primeiro ensaio sem GPU real — alimentar a GUI com uma sessão listada e telemetria indisponível, depois simular uma nova geração sob o mesmo nome. A janela deve distinguir ausência de medição de zero de memória e impedir que a tentativa antiga seja enviada à nova VM.

Hoje [a ponte](../../mcp-colab-bridge.sh) relê perfil e alias, procura rgl-t3-gpu e serializa chamadas com flock. O nome pode ser reutilizado. [O MCP](../../colab_mcp.py) oferece status, Python e teste de histórico. O [README](../../README.md) alerta que timeout pode deixar código rodando.

Adicionar diagnóstico por camada no launcher e MCP. Mostrar WSL, CLI, autenticação acessível ao processo, identidade da sessão, resposta do kernel, GPU e VRAM livres, disco, túnel e inferência curta. Omitir tokens. Registrar geração aleatória por alocação em arquivo na VM e no PC, mais ID do provedor quando disponível. Validar a geração no próprio comando antes de agir. Separar reinício do kernel de troca de VM.

**Aceite** — simular cofre indisponível, kernel ocupado, porta de outro processo e recriação com mesmo nome. Nenhum caso pode mostrar “pronto” nem encerrar processo alheio.

### 2. Um lote recuperável em U3 e U4

1. Na janela, escolher pasta, script, argumentos, entradas, saídas esperadas, tempo máximo e recurso. Exibir arquivos e bytes antes de enviar. Lista explícita, sem links, caminhos absolutos, travessia, segredos ou envio automático do repositório.
2. Criar manifesto local com job_id, tentativa, geração, hashes, versões e limites. Usar /content/colab-t3/jobs/<id>/<tentativa> e pasta local exclusiva. Medir transferência de ida e volta na CLI instalada antes de escolher o transporte. Se indisponível, validar primeiro com dados sintéticos gerados na VM.
3. Submeter uma vez com marcador exclusivo na VM. Retornar ID imediatamente. Testar se o processo autorizado sobrevive ao fim da chamada e se o status continua consultável. Se falhar, limitar o modo a blocos curtos com checkpoint. Nunca reter o lock durante todo o lote.
4. Propor ferramentas colab_job_submit, colab_job_status, colab_job_logs, colab_job_cancel e colab_job_fetch. Compartilhar implementação com a GUI. Logs paginados por posição, com limite de bytes. Cancelar apenas o processo identificado pela tentativa e confirmar término.
5. Persistir estados preparado → enviado → executando → coletando → concluído. Em falha de comunicação marcar desconhecido e reconciliar por ID. Se a geração mudou, marcar VM perdida. Repetição explícita cria nova tentativa. Copiar para arquivo parcial, verificar tamanho e SHA-256 e só então publicar localmente. Separar falha de cálculo, transferência e desligamento.
6. Copiar checkpoints por bloco para fora da VM durante a execução. Exibir último bloco salvo no PC. Se o PC estiver desligado, indicar a lacuna de proteção. Antes de parar, avisar sobre saídas pendentes e permitir coleta. Parada automática somente se escolhida e sem outro consumidor ativo.

**Aceite** — processar dez blocos numerados, desconectar após o terceiro, reconectar e conferir dez resultados únicos contra uma execução local. Corromper uma cópia e repetir só a coleta. Em outro ensaio, perder a VM e restaurar do último bloco verificado. Medir tempo total incluindo fila, preparação e cópia, além de unidades consumidas quando disponíveis. Comparar com o mesmo lote local.

### 3. Agente de programação em U3–U6

Usar perfis medidos em [MODELOS](MODELOS.md). Na janela separar “onde o agente atua”, “onde o modelo roda” e “onde o cálculo roda”. Para uma única GPU, enfileirar lote e inferência se faltar VRAM. Não descarregar um modelo em uso sem decisão do operador.

**Aceite** — em projeto descartável, pedir ao agente que leia dois arquivos, proponha um patch, aplique após aprovação e rode um teste local. Conferir chamadas reais de ferramenta, diff e resultado. Reiniciar apenas o kernel e depois trocar a VM. Verificar separadamente histórico local, contexto reenviado e arquivos recuperados. Bloquear envio de um segredo sintético. Registrar modelo, latência, memória e falhas por cenário.

## Decisão de implementação

Priorizar diagnóstico e lote sintético antes de multi-VM, automação de navegador ou novos modelos. O critério para expandir é recuperar o trabalho sem duplicação e demonstrar ganho no tempo total ou capacidade de processar algo que não cabe no PC. Todos os aceites acima ainda estão pendentes.
