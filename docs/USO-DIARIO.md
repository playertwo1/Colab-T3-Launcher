# Uso diário (MVP)

Rotina recomendada para ligar a VM do Google Colab via WSL, acompanhar saúde/túnel/UC pela **Central Colab** e programar no **OpenCode** / **T3 Code** sem surpresas de cobrança.

> **Importante:** fechar a janela do app **não** garante que a VM foi desligada. A cobrança de UC só para depois que `rgl-t3-gpu` sai de `colab sessions`.

## 1. Começar uma sessão

1. Abra a **Central Colab** na página **Painel da VM**.
2. Confira se o **Perfil 1 — Gemma 4 26B Q4 / L4 (32K)** está selecionado (padrão recomendado; os perfis 2–7 ficam recolhidos em **Outros perfis**).
3. Clique em **Iniciar VM** e confirme no diálogo.
4. Acompanhe o log em tempo real até ver **PRONTO**.
   - Se aparecer **HTTP 503**, o launcher tenta de novo a cada **30 s** por até **30 minutos**. Use **Cancelar espera** se quiser desistir.
   - Assim que a VM sobe, o **Watchdog** (padrão **25 s**, ajustável de **10 a 300 s**) liga automaticamente.

## 2. Checar saúde antes de abrir o T3 Code

Na grade do **Painel da VM**, confirme os 4 cartões:

- **Sessão da VM:** `Pronta` (GPU L4 alocada e `100% GPU` no Ollama).
- **Túnel SSH e porta 18100:** `Aberto` (`127.0.0.1:18100 → 11435` com API `/v1/models` respondendo).
- **Consumo (UC):** clique em **Atualizar UC** quando quiser consultar saldo e taxa atual (ou abra **Consumo (UC)** para o gráfico).
- **OpenCode e T3:** clique em **Testar modelo** para validar uma resposta curta antes de começar uma tarefa longa.

## 3. Programar no OpenCode e no T3 Code

- Abra seu repositório local normalmente no Windows (seus arquivos nunca sobem para a VM).
- No **T3 Code**, selecione o provedor **OpenCode** e o modelo `ollama/gemma4:26b-a4b-it-q4_K_M`.
- Se ainda não configurou o provedor, vá em **OpenCode e T3** ou rode `./configurar-opencode.ps1` no PowerShell 7.

## 4. Trocar de perfil

1. Clique em **Parar VM** e aguarde a confirmação de parada.
2. Expanda **Outros perfis (2 a 7)** no **Painel da VM** e escolha o novo perfil.
3. Clique em **Iniciar VM** novamente e confirme.

O aplicativo nunca troca o perfil ou a GPU por conta própria.

## 5. Encerrar ao terminar

1. No **Painel da VM**, clique em **Parar VM** e confirme.
2. Aguarde a mensagem confirmando que a sessão saiu da lista `colab sessions`.
3. Se houver qualquer dúvida, confira no terminal do Ubuntu (WSL):

```bash
colab sessions
# Apenas se rgl-t3-gpu ainda aparecer ativa:
colab stop -s rgl-t3-gpu
colab sessions
```

## 6. Problemas comuns → O que fazer

| O que aconteceu | O que fazer |
|---|---|
| **Túnel SSH caiu** (VM ainda está ligada) | Clique em **Reabrir túnel SSH** no banner de alerta ou no cartão da porta `18100`. Em terminal: `bash ./colab-t3.sh --reconnect-tunnel`. |
| **API sem resposta** (porta aberta, Ollama parado) | Clique em **Testar modelo** e depois em **Atualizar estado**. Se continuar sem responder, pare e inicie a VM novamente. |
| **VM fechou inesperadamente** | O Watchdog dispara alerta vermelho. Clique em **Iniciar VM** para abrir uma nova sessão (trabalho no seu PC está intacto). |
| **UC aparece como "Desconhecido" / Login necessário** | Rode `colab usage` no Ubuntu WSL para renovar o OAuth (ou `Colab-T3.bat --legacy` → **V**). "Desconhecido" nunca significa saldo zero. |
| **HTTP 503 repetindo na reserva** | GPU temporariamente disputada no Colab. Aguarde o retry de 30 s ou cancele e tente mais tarde / outro perfil. |
| **OpenCode não lista o modelo** | Teste a porta na página **OpenCode e T3** e rode `./configurar-opencode.ps1` + `opencode models`. |
| **Precisa de terminal / cofre travado** | Execute `Colab-T3.bat --legacy` no Windows. |
