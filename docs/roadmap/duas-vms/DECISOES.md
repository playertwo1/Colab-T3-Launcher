# Decisões e viabilidade · duas VMs

## O que vale construir

O EXE é a central de operação. O notebook continua sendo o ponto de autorização e execução no Colab. Começar com abertura assistida, reconciliação e diagnóstico. Só promover o botão para início automático depois de comprovar que o serviço identifica e controla a mesma sessão. Sem essa prova, abrir um segundo runtime pode duplicar o consumo.

**Fluxo diário** — abrir o EXE → verificar saldo e Drive → escolher OpenCode ou Mídia → confirmar L4 no notebook → conferir o vínculo → trabalhar → salvar e conferir retorno → encerrar → confirmar ausência da sessão. Ao reabrir, reconciliar antes de oferecer nova reserva.

**Compatibilidade** — manter funções e perfis antigos em área separada. As decisões de modelo único valem para a nova VM de código. U5/U6 de Hermes ficam arquivadas. O pacote privado e o instalador são entregas distintas. A versão WPF permanece disponível durante a migração. WSL permanece como adaptador da CLI enquanto necessário.

## Central Windows em Rust

Decisão de 20/12/2026. O backend da Central será escrito em Rust. Recomenda-se React com TypeScript e Vite para a interface, integrada pelo Tauri 2. As páginas de sessão, consumo e mídia precisam compartilhar tabelas, indicadores, alertas e diálogos acessíveis. React permite compor esses elementos e TypeScript ajuda a distinguir dados medidos, estimados e indisponíveis. Vite gera os arquivos locais da interface. Node.js é ferramenta de desenvolvimento.

### Responsabilidades

- **Rust** mantém o estado das operações, a exclusão entre VMs, a reconciliação após falhas e os adaptadores de processos, arquivos e credenciais. Separar o domínio da janela para testar sem WebView.
- **Tauri 2** expõe comandos específicos e eventos de progresso com identificador da operação. Validar argumentos no Rust, limitar permissões por janela e impedir execução arbitrária de shell. Ao reabrir, consultar o estado atual antes de aceitar ações.
- **React** apresenta o estado, solicita confirmações e oferece cancelamento. Testar os contratos TypeScript contra respostas do Rust, incluindo erros e campos ausentes. Manter conteúdo remoto fora da janela privilegiada.
- **Integrações existentes** preservam os contratos da CLI, MCP, notebooks Python e ponte Telegram. Manter as seis SOULs no pacote privado.

### Migração por fase

| Fase | Entrega e prova |
|---|---|
| V0 | Inventariar ações, perfis inclusive 7, formatos persistidos e cenários de teste do WPF. Usar cópias sintéticas sem credenciais. |
| V1 | Provar janela offline, navegação e uma consulta real de estado de ponta a ponta. Portar ações restantes e testar falha de dependências e cancelamento. |
| V2–V4 | Comparar Drive, UC e sessões com os mesmos casos de entrada. Testar clique duplo, reinício e exclusão entre processos, inclusive com a versão antiga aberta. |
| V5–V7 | Conferir estado do OpenCode, acesso privado e Telegram sem duplicar consumidores. |
| V8–V10 | Ler inventário, fila, colisões, legendas e relatórios reais anonimizados. Manter o piloto LIMITE=1 e o aceite no aparelho antes de liberar lotes. |
| V11 | Verificar descoberta no T3, permissões, erros e cancelamento pelo MCP. |
| V12 | Validar atualização do WPF para Tauri e retorno com cópia versionada dos ajustes. Preservar dados e manter a recuperação anterior até CP12. |

A cada fase, registrar evidências separadas por implementação. Repetir critique, polish, layout, typeset e animate nas telas migradas, com capturas reais em janela pequena, 100%, 125% e 150%, teclado e movimento reduzido. Testes anteriores do WPF servem para comparação. Só marcar aceite após repetir os critérios na nova versão.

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
