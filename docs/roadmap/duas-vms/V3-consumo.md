# V3 · Acompanhar unidades de computação

**Não iniciada** · [Índice](../DUAS-VMS.md) · [Decisões](DECISOES.md) · Pré-requisito — CP1.

![Acompanhar unidades de computação](telas/V3-consumo.svg)

## Subfases

- [ ] **V3.1** Integrar colab usage via mesmo contexto de autenticação WSL. Versionar parser pelas saídas reais sanitizadas, preservar usage de --status-json e horário UTC. Atualizar sob demanda e em intervalo moderado com recuo em erro.
- [ ] **V3.2** Exibir saldo e taxa da conta, sessões concorrentes e idade. Estimar por soma de taxa × horas de cada intervalo válido. Separar delta de saldo, recargas e lacunas. Não atribuir total à VM se houver outras sessões.
- [ ] **V3.3** Alerta configurável de saldo e tempo. Sem taxa positiva ocultar autonomia. Aviso de leitura antiga após duas coletas perdidas. Não encerrar por estimativa.

## Aceite CP3

- [ ] Fixture de 20 min a 4,2 resulta em 1,4 UC. Testar zero, decimal, autenticação vencida, recarga e duas sessões. Comparar leitura real com painel Google no mesmo instante.
- [ ] Registrar versão, cenário, comando ou ação, esperado, observado e evidência sanitizada. Separar simulação de execução real.

## Revisão da interface

- [ ] **critique** — confirmar se a pessoa identifica quando pode usar “Atualizar consumo” e o que acontece se falhar.
- [ ] **polish** — conferir espera, indisponibilidade, erro e recuperação sem perder a seleção.
- [ ] **layout** — validar teclado, janela 1280 × 720 e escala de 150% com rolagem.
- [ ] **typeset** — conferir acentos, números pt-BR, alto contraste e leitura pelo Narrador.
- [ ] **animate** — indicar progresso real e respeitar movimento reduzido. Evitar percentual inventado.
