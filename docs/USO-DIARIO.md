# Uso diário

**Uma VM por vez.** Fechar a aba ou a Central não desliga a VM. O gasto só para quando a VM é encerrada.

## Começar

1. Abra **Sessão** e clique em **Abrir notebook** na VM que vai usar.
2. Se a outra VM deu sinal há pouco, a Central bloqueia. Use **Trocar de VM**.
3. No Colab, confira a GPU e rode as células em ordem.

A Central não inicia a VM dos notebooks. Quem inicia é você, no navegador.

## Programar com o OpenCode

1. Trabalhe em `Meu Drive\opencode-glimmer-colab\workspace`.
2. Comece com um projeto de teste no Git. Os agentes têm permissão total sobre o que estiver montado, inclusive o Drive.
3. Confira o resultado no PC antes de encerrar.

Se o modelo local cair, a resposta para com um aviso. Nenhum outro modelo é usado.

## Converter vídeos

1. Copie **um** vídeo para `Meu Drive\midia-av1\entrada` e espere o envio terminar.
2. Rode o inventário e leia os conflitos.
3. Converta com `LIMITE = 1`.
4. Assista no aparelho onde vai usar. Confira imagem, som, avanço e legenda.
5. Só então aumente a fila.

O original nunca é apagado. A legenda feita por IA vem identificada e pode ter erros.

## Trocar ou encerrar

1. Rode a célula **Encerrar** com `CONFIRMAR_ENCERRAMENTO = True`. Ela salva, confere e desliga.
2. Se trocar de VM, volte em **Sessão** e siga **Trocar de VM**.
3. Confira em **Gerenciar sessões**, no Colab, que a VM sumiu.

## O que a Central mostra

| Texto | Significa |
|---|---|
| Sinal recente | O notebook gravou o estado há menos de 5 minutos |
| Sem sinal recente | A VM pode ter caído ou o Drive pode estar atrasado. Confira no Colab |
| Desconhecido | Não houve leitura confiável. Não quer dizer zero nem desligado |
| Estimativa | Conta feita com a taxa e o tempo. O saldo oficial é o do Google |

## Problemas comuns

| O que aconteceu | O que fazer |
|---|---|
| A VM caiu | Abra o notebook de novo e rode em ordem. O trabalho salvo volta |
| O salvamento falhou | Não encerre. Leia a mensagem e rode a célula Salvar |
| A troca ficou interrompida | Leia a próxima ação na tela e clique em **Retomar** |
| Login necessário no Consumo | Rode `colab usage` no Ubuntu e entre na conta |
| Erro 409 no Telegram | Outro programa usa o mesmo bot. Desligue o outro |
| A janela da Central não resolve | Use **Compatibilidade → Abrir central antiga** ou `Colab-T3.bat --legacy` |
