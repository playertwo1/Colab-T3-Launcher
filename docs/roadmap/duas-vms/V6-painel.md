# V6 · Abrir painel privado

**Condicional a CP5** · [Índice](../DUAS-VMS.md) · [Decisões](DECISOES.md) · Pré-requisito — CP5 e ambiente permitido.

![Abrir painel privado](telas/V6-painel.svg)

## Subfases

- [ ] **V6.1** Validar política do ambiente antes da rede. Sem autorização compatível usar notebook ou executar serviço em máquina própria. Não ativar proxy remoto genérico. Em ambiente permitido provar userspace e publicação privada via Serve HTTPS para loopback 4096, sem Funnel.
- [ ] **V6.2** Descobrir nome real do nó efêmero, validar origem contra nó vinculado e ACL. Auth key reutilizável efêmera só em Secrets. Senha gerada uma vez, sem saída persistida. Verificar endpoint protegido da versão instalada.
- [ ] **V6.3** EXE abre URL validada no navegador padrão e oferece copiar endereço sem senha. Distinguir cliente local desligado, nó ausente, credencial inválida e serviço parado. Mídia usa painel local de progresso, sem servidor público.

## Aceite CP6

- [ ] No PC e celular testar 401 sem senha e 200 autenticado na API, conferir também a raiz. Fora da tailnet acesso falha. Revogar nó e invalidar link. Se inviável manter ação indisponível com motivo.
- [ ] Registrar versão, cenário, comando ou ação, esperado, observado e evidência sanitizada. Separar simulação de execução real.

## Revisão da interface

- [ ] **critique** — confirmar se a pessoa identifica quando pode usar “Abrir painel” e o que acontece se falhar.
- [ ] **polish** — conferir espera, indisponibilidade, erro e recuperação sem perder a seleção.
- [ ] **layout** — validar teclado, janela 1280 × 720 e escala de 150% com rolagem.
- [ ] **typeset** — conferir acentos, números pt-BR, alto contraste e leitura pelo Narrador.
- [ ] **animate** — indicar progresso real e respeitar movimento reduzido. Evitar percentual inventado.
