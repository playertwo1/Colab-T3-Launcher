#!/usr/bin/env bash
set -eu
state="$HOME/.local/state/colab-t3"
cli="$HOME/.local/bin/colab"
[ -x "$cli" ] || { echo 'CLI Colab ausente no WSL.' >&2; exit 1; }
read -r profile alias < "$state/runtime" ||
  { echo 'Inicie uma VM pelo launcher primeiro.' >&2; exit 1; }
[[ "$profile" =~ ^[1-7]$ && "$alias" =~ ^rgl-t3-[0-9]+-[0-9]+$ ]] || exit 1
exec 8>"$state/mcp-kernel.lock"
flock -n 8 || { echo 'Kernel ocupado por outra chamada MCP.' >&2; exit 1; }
# Route only to the launcher session. Disable interactive prompts on stdio.
sessions="$(timeout 20 "$cli" "--auth=$1" sessions </dev/null)"
if ! grep -q '^\[rgl-t3-gpu\][[:space:]]' <<<"$sessions"; then
  echo 'Sessão do launcher ausente no servidor.' >&2; exit 1
fi
[ "$(cat "$state/runtime")" = "$profile $alias" ] || exit 1
if [ "$2" = status ]; then
  printf 'Perfil %s | sessão rgl-t3-gpu ativa\n' "$profile"
else
  exec timeout "$(($3 + 20))" "$cli" "--auth=$1" exec -s rgl-t3-gpu --timeout "$3"
fi
