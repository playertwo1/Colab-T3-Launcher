# Projeto do avaliador Python e painel offline

**Estado** — especificação para implementação futura no CP0. Nenhum comando abaixo existe por força deste documento.

## Entregas do executor

- [ ] Criar tools/benchmark/avaliar.py em Python 3.11+, com módulos independentes para validação, métricas, [nota](M6.md) e relatório. Preferir biblioteca padrão, Decimal para UC e arredondamento final ROUND_HALF_UP. Nenhuma chamada de rede, alocação, autenticação ou execução de modelo.
- [ ] Ler manifesto.json, configuracoes.json, tentativas.jsonl e sessoes.json conforme [contrato](REGISTRO.md). Congelar pesos, critérios, casos e versões em regras-v1.json com SHA-256. Proibir alteração retroativa. Nunca juntar digests ou perfis sob uma média por família.
- [ ] Implementar três comandos futuros, executados na raiz do projeto.

```text
python tools/benchmark/avaliar.py validar --entrada dados/lote01
python tools/benchmark/avaliar.py pontuar --entrada dados/lote01 --regras regras-v1.json --saida relatorios/lote01
python tools/benchmark/avaliar.py comparar --entrada relatorios/lote01 --saida relatorios/lote01/painel.html
```

- [ ] Validar chaves, amostras e vinculação de sessões antes de somar. Erro estrutural retorna 2, lote válido incompleto retorna 3 com diagnóstico e intervalo, completo retorna 0 mesmo que modelos reprovem. Não sobrescrever evidência de entrada. Dados fixture em diretório separado com marca SIMULAÇÃO, proibidos no ranking real.
- [ ] Gerar ranking.csv em UTF-8, resultados.json com parcelas e denominadores, pendencias.csv, resumo.md e painel.html autocontido. Ordenar por elegibilidade e nota decrescente, incompletos separados. Registrar hash dos dados, versão da regra e comando. Mesma entrada deve reproduzir os números.
- [ ] No painel oferecer filtros de GPU real, família, digest, quantização, KV, contexto, fase e sessão. Tabela ordenável com 0–100, n, mediana, p95, TPS, UC/sucesso e vetos. Barras empilhadas das sete parcelas, gráfico de custo × acertos, mapa de falhas por caso e curva contexto × VRAM. Ao selecionar duas configurações, mostrar diferenças e avisar quais variáveis mudaram. Desabilitar comparação de hardware se mais de uma variável controlada mudar.
- [ ] Ficha individual mostra pontos ganhos e perdidos por dimensão, falhas por motivo, sessões, tentativas e evidências sanitizadas. Exibir “indisponível” para nulos, distinção textual além da cor, nenhuma CDN. Escapar HTML e neutralizar fórmulas de planilha na exportação. Interface do launcher fica fora do escopo desta ferramenta.

## Testes de aceite antes do primeiro gasto

Criar no mínimo 24 testes automatizados offline, um por item abaixo. Guardar fixtures sintéticas e resultado esperado calculado independentemente.

| Grupo | Seis verificações |
|---|---|
| Entrada | chave duplicada, amostra ausente, digest divergente, sessão inexistente, número negativo de tokens, mistura fixture/real |
| Métricas | ns para TPS, duração zero indefinida, TTFT ignora thinking, separação frio/quente, p95 de 1 a 20 igual a 19, saldo ausente não vira zero |
| Notas | teto 100, piso 0 com falhas comprovadas, exemplo 80 de M6, saturação das duas rampas, custo de sessão contado uma vez, intervalo sem custo |
| Decisão | veto por escopo, veto por OOM, empate de 3 pontos, 79,9 experimental, HTML escapado, reprodução idêntica das parcelas |

**Caso de ouro** — dois perfis sintéticos completos com 72/72 acertos, ferramentas e autonomia perfeitas, 117/117 válidas, 30/30 S, contexto 16K aprovado, TTFT 2 s e TPS 40. Custos 0,1 e 0,2 UC por sucesso dão respectivamente 100 e 95. Remover a medição de custo do segundo deixa ambos sem referência comparável, intervalo 90–100. Testar ainda o veto com nota alta. O piso zero é teste unitário das parcelas com entradas nulas em desempenho normalizado, sem atribuir nota a lote incompleto.

**Aceite** — 24/24 ou mais, caso de ouro aprovado, revisão manual de uma ficha, HTML aberto sem internet, sem dados privados e sem gasto de UC.
