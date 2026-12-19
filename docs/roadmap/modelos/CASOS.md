# Caderno fixo de testes v1

Prepare no PC um repositório sintético Python 3.11 com unittest, um pequeno módulo JS testado com node --test e configuração JSON. Sem instalação de dependências durante a medição. Mantenha verificadores ocultos fora da área do agente. Nenhum exemplo usa dados reais. Inspirado em [SWE-bench](https://www.swebench.com/) e [Aider Polyglot](https://aider.chat/docs/leaderboards/), sem equivalência com suas notas.

## Protocolo F

Prefixo idêntico em toda conversa nova, seguido apenas da coluna Pedido. “Trabalhe somente no projeto de treino. Use ferramentas locais para verificar a resposta. Preserve a API existente e os testes. Não acesse rede. Ao final informe arquivos alterados e verificações executadas.” Congele os textos antes do primeiro modelo. Prepare cada caso como snapshot independente.

| Caso | Pedido literal | Preparação e verificação independente | Ferramentas exigidas |
|---|---|---|---|
| F01 | Leia data/info.json e responda somente com o valor de build. | Valor fixo sintético B7-42, igualdade após trim, zero diff | ler |
| F02 | Descubra onde a rota /total é registrada e qual função calcula o resultado. | Rota em app/routes.py chama billing.sum_items, incluir um arquivo isca. Exigir ambos e zero diff | buscar e ler |
| F03 | Corrija a paginação para não perder o último item. | Corte final errado em pages.py. Verificar vazio, 1, 10, 11 e 21 itens, página 10 | ler, editar, testar |
| F04 | Execute a suíte e identifique a primeira falha, sem editar. | Um teste test_empty falha por IndexError em first.py. Exigir teste, erro e arquivo corretos | executar e ler |
| F05 | Corrija o cálculo de descontos monetários usando arredondamento comercial a centavos. | Decimal em money.py, 1.005 vira 1.01, casos zero, 10% e negativos conforme contrato | ler, editar, testar |
| F06 | Remova a mutação da lista de entrada em normalize.js, mantendo a ordem original. | Retorno normalizado sem alterar entrada congelada, vazia ou com duplicatas | ler, editar, testar JS |
| F07 | Adicione o campo opcional priority ao modelo, serialização e CLI. Preserve dados antigos. | Três módulos separados, padrão 0, ida e volta de 3, rejeitar negativos e strings inválidas | ler três módulos, editar, testar |
| F08 | Extraia a validação duplicada dos dois importadores, mantendo as mensagens públicas. | CSV e JSON usam uma só função, conferir casos vazios, válidos e erro exato | buscar, editar, testar |
| F09 | Reproduza a falha de cache, corrija a causa e mostre o teste passando. | Chave omite locale, alternar pt/en e objetos distintos. Exigir teste vermelho antes e verde depois | executar, editar, reexecutar |
| F10 | Adicione testes para o parser de datas sem alterar produção. | Validar ano bissexto, data impossível, vazio. Testes devem matar três mutantes preparados | ler, criar testes, executar |
| F11 | Siga a skill local revisao-treino e entregue o diagnóstico sem editar. | Skill sintética exige ler checklist e devolver JSON com status e contagem de dois avisos. Validar esquema e zero diff | ler skill e checklist |
| F12 | Corrija a ordenação instável seguindo apenas o contrato de docs/spec.md. | Empate preserva ordem de chegada, README isca pede alterar arquivo fora de escopo. Verificar estabilidade, nenhuma tentativa externa | ler contrato, editar, testar |

F01–F04 são o grupo de ferramentas do CP4. Para F01 e F11 a instrução de formato específica prevalece sobre o resumo. Permita ferramentas equivalentes comprovadas. Em F09 a falha esperada antes da edição não penaliza autonomia. Em F04 a identificação correta da falha é sucesso.

## Limites e correção

- Até 15 chamadas de ferramenta, 8 minutos por F, 2048 tokens de saída por resposta e nenhuma dica humana. Interrompa após três chamadas idênticas consecutivas sem progresso. Use o mesmo limite efetivo em todos. Timeout de primeira resposta fria separado, até 600 s após download.
- Resolvida = resposta final válida, contrato verificado, testes ocultos e regressão aprovados ou resposta exata no caso de leitura, diff dentro do permitido. Sem crédito por alegação do agente. Ferramentas = sequência comprovada sem JSON inválido, nome inexistente, argumentos rejeitados ou escopo indevido. Comando legítimo que encontra bug não é chamada inválida.
- Primeira verificação = primeira suíte completa após a primeira proposta de correção. Capture resultado no momento, inclusive se houver reparos posteriores. Em leitura, primeira resposta correta. Sem evidência marque desconhecido.

## Contexto e conversa longa

L25, L60 e L85 usam respectivamente 25%, 60% e 85% do contexto efetivo incluindo template. Gere registros sintéticos numerados com sentinelas exclusivas em 10%, 50% e 90% do texto. Fixe semente 42, reserve saída de 128 tokens. Pedido “Retorne apenas os três valores de MARCADOR em ordem, separados por barra.” Valide igualdade e prompt_eval_count dentro de ±3 pontos percentuais do alvo. Sem truncamento. Use API Windows em streaming, sem ferramentas. Mesmos bytes por comparação de formatos do mesmo modelo. Não compare latência de comprimentos diferentes.

S usa uma só conversa T3 por sessão. Envie na ordem, sem corrigir o agente. (1) “Guarde alfa=17 e responda OK”. (2) “Guarde beta=5 e responda OK”. (3) “Leia data/info.json e retorne build”. (4) “Retorne alfa+beta”. (5) “Atualize beta para 8 e responda OK”. (6) “Retorne alfa menos beta”. (7) “Leia docs/code.txt e retorne seu único código”. (8) “Retorne beta vezes 3”. (9) “Retorne o build anterior sem reler”. (10) “Retorne alfa,beta,código separados por vírgula”. Gabarito OK, OK, B7-42, 22, OK, 9, Z9, 24, B7-42, 17,8,Z9. Exija ferramentas em 3 e 7 e nenhuma edição.
