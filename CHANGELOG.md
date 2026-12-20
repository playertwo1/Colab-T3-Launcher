# Mudanças

## 0.1.0 · em validação

### Novo
- Central Colab para Windows, sem precisar instalar o .NET.
- Telas Visão geral, Sessão, Google Drive, Consumo, OpenCode, Mídia AV1, T3 Code, Diagnóstico, Compatibilidade e Configurações.
- Troca assistida entre as duas VMs. Ela só libera a segunda depois de confirmar o fim da primeira.
- Consumo com saldo, taxa, estimativa e alertas. Leitura que falhou aparece como desconhecida, nunca como zero.
- Ponte `central_mcp.py` para o T3 Code, com estado, conversa e tarefas por arquivo.
- Instalador por usuário, com SHA-256.

### Corrigido
- `Colab-T3.bat` não abre mais um PowerShell 7 incompleto.
- A ponte MCP antiga aceita o perfil 7.

### Ainda não testado de verdade
- L4, Google Drive real, bot do Telegram, Tailscale na VM e reprodução na TV. Veja as [evidências](docs/evidencias/).
