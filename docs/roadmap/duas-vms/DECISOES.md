# Decisões e viabilidade · duas VMs

## O que vale construir

O EXE é a central de operação. O notebook continua sendo o ponto de autorização e execução no Colab. Começar com abertura assistida, reconciliação e diagnóstico. Só promover o botão para início automático depois de comprovar que o serviço identifica e controla a mesma sessão. Sem essa prova, abrir um segundo runtime pode duplicar o consumo.

**Fluxo diário** — abrir o EXE → verificar saldo e Drive → escolher OpenCode ou Mídia → confirmar L4 no notebook → conferir o vínculo → trabalhar → salvar e conferir retorno → encerrar → confirmar ausência da sessão. Ao reabrir, reconciliar antes de oferecer nova reserva.

**Compatibilidade** — manter funções e perfis antigos em área separada. As decisões de modelo único valem para a nova VM de código. U5/U6 de Hermes ficam arquivadas. O pacote privado e o instalador são entregas distintas. WPF autocontido é a proposta inicial por permitir janela Windows independente de PowerShell. WSL permanece como adaptador da CLI enquanto necessário.

## Auditoria estática dos anexos

Base privada fornecida em 20/12/2026. A especificação ESPECIFICACAO-CODEX-DUAS-VMS.md §§1–3 orienta V0–V4 e V12, §4 orienta V5–V7, §5 orienta V8–V10 e §§6–8 valem em todas as fases. Índices de célula começam em zero.

| Fonte | Evidência | Consequência |
|---|---|---|
| opencode-glimmer-colab-v3 (1).ipynb | 28 células, 17 de código. C5 snapshot, C7 contexto 262144, C16 JSON em base64 com nous, theia, ergane, iris, temis e mnemosine | Preservar SOULs, testar restauração e medir contexto antes de dizer que cabe |
| Mesmo notebook | C18–19 usam userspace e bind 0.0.0.0, testam localhost e imprimem endereço. C22 embute a ponte com offset em memória | Um teste local não prova acesso privado. Validar cliente externo e deduplicação no reinício |
| midia-av1-colab-v3 (1).ipynb | 20 células, 10 de código. C5 limita a um item, C9 incorpora módulo em base64. C16 verifica existência, copia parcial, compara tamanho e chama os.replace | Proteger intervalo entre verificação e troca, pois um segundo escritor pode criar o destino. Validar saída existente antes de pular |
| Launcher | [GUI](../../../Colab-T3-GUI.ps1), [status](../../../colab-t3.sh), [MCP](../../../colab_mcp.py) | usage consta como not_queried. Ajuda local de colab usage confirma taxa e saldo da conta. Colab sessions e url existem. Diagnóstico da falha gráfica ainda pendente |

Verificado por análise sintática Python das 27 células de código sem comandos de shell e da ponte e módulo extraídos. Nenhuma célula executada. Base64 não protege privacidade. Não distribuir os anexos originais junto ao binário público.

## Limites que mudam o projeto

- [FAQ Colab](https://research.google.com/colaboratory/faq.html) — GPU e duração variam. Saldo positivo em plano pago não elimina as restrições gerais sobre proxies remotos e hospedagem. A FAQ não aprova nominalmente esta arquitetura. Processar mídia própria interativamente, sem streaming. Manter painel e bot condicionais, sem contornar limites.
- [CLI oficial](https://github.com/googlecolab/google-colab-cli) — verificar versão instalada e identidade da conta. A taxa é observada, o custo por tarefa é estimado. Não armazenar tokens no EXE.
- [Drive para computador](https://support.google.com/drive/answer/13401938) — distinguir arquivo offline de cópia confirmada. Uma sonda prova apenas o percurso testado. Para vídeo grande validar o próprio arquivo. Exemplo teórico de 10 GB a 20 Mb/s leva cerca de 67 minutos só de upload, antes da fila e da conversão.
- [Glimmer no Ollama](https://ollama.com/library/muse-glimmer-1.5) e [NVIDIA L4](https://www.nvidia.com/en-us/data-center/l4/) — pesos anunciados de 19 GB e placa de 24 GB justificam o piloto. Janela nominal não garante desempenho, memória de cache ou ferramentas a 256K. Medir com carga longa, sem confundir configuração com uso efetivo.
- [Tailscale Serve](https://tailscale.com/kb/1312/serve) e [API OpenCode](https://opencode.ai/docs/server/) — em host autorizado preferir serviço em loopback, publicação restrita e autenticação. Confirmar rotas na versão instalada. Não assumir que uma chave efêmera revoga a chave reutilizável.
- [Telegram Bot API](https://core.telegram.org/bots/api#getupdates) — manter um consumidor e validar o remetente. Usar Colab Secrets preferencialmente. Se precisar persistir .env como na especificação, não confiar em chmod no Drive como isolamento. Nunca imprimir senha em saída salva. Um agente com permissão total pode ler dados montados e obedecer a instruções maliciosas em arquivos. Usar conta ou escopo de dados dedicado quando possível.

## Estados e recuperação

| Sinal | Mensagem | Ação |
|---|---|---|
| Drive aberto sem confirmação | Aguardando retorno da VM | Conferir conta e testar novamente |
| UC indisponível | Última leitura às … | Atualizar ou abrir Colab |
| L4 ausente | Nenhuma reserva confirmada | Cancelar espera ou tentar depois |
| Vínculo incerto | Sessão encontrada sem identificação | Abrir sessões, sem parada automática |
| Troca de modo | Há resultados pendentes | Sincronizar e só depois encerrar |
| Painel bloqueado | Acesso remoto indisponível | Abrir notebook |
| Cópia interrompida | Original preservado | Verificar parcial e repetir coleta |
| Fechamento | A VM pode continuar consumindo UC | Manter sessão, encerrar ou voltar |
