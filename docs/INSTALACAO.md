# Instalar a Central Colab

Precisa do Windows 10 1809 ou mais novo, de 64 bits. O .NET já vem dentro do instalador.

## 1. Instalador

O instalador ainda não está publicado em Releases. Gere no seu PC com o [.NET SDK 10](https://dotnet.microsoft.com/download) e o [Inno Setup 6](https://jrsoftware.org/isinfo.php):

```powershell
powershell -ExecutionPolicy Bypass -File packaging\gerar-instalador.ps1
```

O resultado fica em `artefatos\`, com o SHA-256 ao lado. O arquivo não tem assinatura digital, então o SmartScreen pode avisar. A instalação é só para o seu usuário e não pede administrador.

## 2. O que mais instalar

A janela abre sem nenhum destes. **Diagnóstico → Verificar instalação** mostra o que falta.

| Programa | Para quê | Necessário |
|---|---|---|
| [Google Drive para computador](https://www.google.com/drive/download/) | Trocar arquivos com as VMs e ler o estado delas | Sim |
| WSL 2 com Ubuntu e [Colab CLI](https://github.com/googlecolab/google-colab-cli) | Consumo, lista de sessões e modo Compatibilidade | Para essas telas |
| [uv](https://docs.astral.sh/uv/) | Ponte com o T3 Code | Só com o T3 |
| [Tailscale](https://tailscale.com/download/windows) | Painel privado | Só com o painel |
| PowerShell 7 | Janela antiga | Não |

Use **streaming** no Google Drive. O espelhamento copia o Drive inteiro para o disco.

Para o consumo aparecer, entre na sua conta uma vez pelo Ubuntu, com `colab usage`.

## 3. Primeira configuração

1. Em **Google Drive**, escolha a pasta Meu Drive.
2. Em **Configurações**, cole o endereço de cada notebook do Colab.
3. Em **Sessão**, escolha qual VM abrir.

Os dois notebooks não estão neste repositório porque contêm material pessoal.

## 4. T3 Code (opcional)

Em **T3 Code**, use **Testar conexão** e copie o comando para as configurações de MCP do T3 Code. A Central não altera os arquivos do T3.

| Ferramenta | O que faz | Precisa de |
|---|---|---|
| `central_estado` | Mostra o último estado das duas VMs | Pasta do Drive |
| `opencode_enviar`, `opencode_situacao`, `opencode_cancelar` | Conversa com o OpenCode da VM | Painel privado ligado |
| `tarefa_criar`, `tarefa_resultado` | Troca uma tarefa por arquivo | Você roda a célula no notebook |

## Atualizar, voltar e remover

- **Atualizar:** rode o instalador novo por cima.
- **Voltar:** rode o instalador antigo por cima.
- **Remover:** Windows → Aplicativos instalados → Central Colab.

Nenhum dos três mexe no Drive nem em `%LOCALAPPDATA%\CentralColab`, onde ficam ajustes e histórico.
