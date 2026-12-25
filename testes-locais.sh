#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
bash -n colab-t3.sh remote.sh
bash -n remote.sh
bash -n remote-maya.sh
bash colab-t3.sh --self-test
base="$(mktemp -d)"
export HOME="$base/home"
export TEST_ROOT="$base"
mkdir -p "$HOME/.ssh" "$HOME/.local/bin"
touch "$base/usage-calls"
touch "$HOME/.ssh/id_ed25519_colab" "$HOME/.ssh/id_ed25519_colab.pub"
ssh-keygen -q -t ed25519 -N '' -f "$base/mock_host_key"
cat > "$HOME/.local/bin/colab" <<'MOCK'
#!/usr/bin/env bash
case "$1" in
  usage) echo 'Saldo: simulado' >>"$TEST_ROOT/usage-calls"; echo 'Current balance: 100 UC'; echo 'Usage rate: 1.2 UC/hour'; echo 'Active assignments: 1' ;;
  sessions) [ "${FAIL_SESSIONS:-0}" = 1 ] && exit 41; echo '[projeto-alheio]'; [ ! -f "$TEST_ROOT/vm" ] || echo '[rgl-t3-gpu]' ;;
  new)
    echo "$*" >>"$TEST_ROOT/requests"
    if [ -f "$TEST_ROOT/http" ]; then
      echo "Backend returned HTTP $(cat "$TEST_ROOT/http") while allocating L4" >&2
      if [ -f "$TEST_ROOT/repeat" ]; then rm "$TEST_ROOT/repeat"; else rm "$TEST_ROOT/http"; fi
      exit 1
    fi
    touch "$TEST_ROOT/vm" ;;
  stop) echo "$*" >>"$TEST_ROOT/requests"; rm -f "$TEST_ROOT/vm" ;;
  ssh)
    if [[ "$*" == *"ssh_host_ed25519_key.pub"* ]]; then
      cat "$TEST_ROOT/mock_host_key.pub"
      exit 0
    fi
    input="$(cat)"
    if [[ "$*" == *muse-glimmer-1.5* ]]; then
      [[ "$*" == *'muse-glimmer-1.5:30b-q4_K 21500 262144 11435 L4'* && "$input" == *'OLLAMA_KV_CACHE_TYPE=q4_0'* && "$input" == *'actual != int(context)'* ]] || exit 1
      echo MUSE_256K_MOCK
    fi
    if [[ "$*" == *glm-5.3-flash* ]]; then
      [[ "$input" == *'--engine maya'* && "$input" != *'ollama pull'* ]] || exit 1
      echo 'MAYA_MOCK'
    fi
    if [[ "$input" == *"GPU_NAME=%s"* ]]; then
      printf 'GPU_NAME=Mock NVIDIA L4\nVRAM_MIB=23034\nOLLAMA_PS_BEGIN\nNAME ID SIZE PROCESSOR UNTIL\ngemma4:26b-a4b-it-q4_K_M abc 16 GiB 100%% GPU 4 minutes from now\nOLLAMA_PS_END\n'
    else
      printf 'Fase: diagnóstico de alocação | GPU solicitada: L4\nGPU alocada: Mock NVIDIA L4 | VRAM: 23034 MiB | VRAM mínima: 21500 MiB\nFase: download | modelo já está no disco da VM\nFase: primeira resposta | aguardando texto útil do modelo\nResposta da VM: OK\nFase: diagnóstico de divisão | ollama ps\n'
    fi
    [ ! -f "$TEST_ROOT/reject" ] ;;
  *) exit 2 ;;
esac
MOCK
cat > "$HOME/.local/bin/ssh" <<'MOCK'
#!/usr/bin/env bash
if [[ "$*" == *"-N"* ]]; then
 touch "$TEST_ROOT/tunnel"
 trap 'rm -f "$TEST_ROOT/tunnel"; exit 0' TERM
 while true; do sleep 0.1; done
fi
MOCK
cat > "$HOME/.local/bin/curl.exe" <<'MOCK'
#!/usr/bin/env bash
[ -f "$TEST_ROOT/tunnel" ] || exit 7
printf '{"data":[{"id":"%s"}]}\n' "${MOCK_MODEL:-gemma4:26b-a4b-it-q4_K_M}"
MOCK
printf '#!/bin/sh\nexit 0\n' > "$HOME/.local/bin/ss"
chmod +x "$HOME/.local/bin/"*
printf '403' > "$base/http"
printf 'i\n1\ns\n' | bash colab-t3.sh > "$base/403"
[ "$(wc -l < "$base/requests")" = 1 ]
printf '503' > "$base/http"
if { printf '1\ns\n'; sleep 1; printf P; } | bash colab-t3.sh --gui-start > "$base/cancel"; then exit 1; fi
grep -F 'Reserva cancelada' "$base/cancel"
[ "$(wc -l < "$base/requests")" = 2 ]
printf '503' > "$base/http"
touch "$base/repeat"
sed 's/if cancel_requested 1; then/if cancel_requested 0; then/' colab-t3.sh > "$base/fast.sh"
cp remote.sh "$base/"
printf 'i\n1\ns\np\ns\n' | bash "$base/fast.sh" > "$base/retry"
grep -F 'tentativa 3' "$base/retry"
[ "$(grep -Fc 'Nova tentativa em 30s.' "$base/retry")" = 2 ]
grep -F 'PRONTO:' "$base/retry"
[ "$(grep -c '^new ' "$base/requests")" = 5 ]
echo 'PASS: HTTP 403 sem retry, cancelamento e dois 503 com intervalo fixo de 30s (simulado).'
if printf '1\ns\nP' | bash colab-t3.sh --gui-start > "$base/cancel-success"; then exit 1; fi
grep -F 'VM deste lancador confirmada' "$base/cancel-success"
[ ! -f "$base/vm" ]
printf 'i\n1\ns\nv\np\ns\n' | bash colab-t3.sh > "$base/log"
grep -F 'PRONTO:' "$base/log"
grep -F 'API Windows: PASS' "$base/log"
grep -F 'VM deste lancador confirmada' "$base/log"
[ ! -e "$base/vm" ]
grep -Fxq 'new -s rgl-t3-gpu --gpu L4' "$base/requests"
grep -Fxq 'stop -s rgl-t3-gpu' "$base/requests"
sleep 0.4
[ ! -e "$base/tunnel" ]
printf 'i\n1\ns\n' | bash colab-t3.sh > "$base/start-for-json.log"
grep -F 'PRONTO:' "$base/start-for-json.log" >/dev/null
(
  exec 7>"$HOME/.local/state/colab-t3/menu.lock"
  flock -n 7
  bash colab-t3.sh --status-json | grep -q '"session_listed": true'
  bash colab-t3.sh --stop | grep -F 'VM deste lancador confirmada'
  [ ! -f "$base/vm" ]
)
echo 'PASS: status e parada com a trava de inicio ocupada.'
printf 'i\n1\ns\n' | bash colab-t3.sh > "$base/restart-for-json.log"
before_usage="$(wc -l < "$base/usage-calls" 2>/dev/null || echo 0)"
bash colab-t3.sh --status-json > "$base/status.json"
python3 - "$base/status.json" <<'PY'
import json,sys
s=json.load(open(sys.argv[1]))
assert s['state']=='ready' and s['session_listed'] is True
assert s['actual_gpu']=='Mock NVIDIA L4' and s['vram_total_mib']==23034
assert '100% GPU' in s['ollama_processor']
assert s['usage']['status']=='not_queried' and s['usage']['balance'] is None
assert s['last_read'] and s['requested_gpu']=='L4'
assert s['phase']=='ready'
assert s['tunnel_process_alive'] is True
assert s['ssh_port_open'] is True
assert s['local_port']==18100 and s['remote_port']==11435
assert s['endpoint_url']=='http://127.0.0.1:18100/v1'
assert s['tunnel_status']=='open'
assert s['profile']=='Gemma 4 26B Q4 / L4 (32K)'
PY
after_usage="$(wc -l < "$base/usage-calls" 2>/dev/null || echo 0)"
[ "$before_usage" = "$after_usage" ]
kill "$(cat "$HOME/.local/state/colab-t3/tunnel.pid")" 2>/dev/null || true
sleep 0.3
rm -f "$base/tunnel"
bash colab-t3.sh --status-json > "$base/status-tunnel-down.json"
python3 - "$base/status-tunnel-down.json" <<'PY'
import json,sys
s=json.load(open(sys.argv[1]))
assert s['session_listed'] is True
assert s['tunnel_process_alive'] is False
assert s['ssh_port_open'] is False
assert s['tunnel_status']=='closed'
PY
bash colab-t3.sh --reconnect-tunnel > "$base/reconnect.log"
grep -F 'TUNEL_REABERTO: http://127.0.0.1:18100/v1' "$base/reconnect.log" >/dev/null
bash colab-t3.sh --status-json > "$base/status-reconnected.json"
python3 - "$base/status-reconnected.json" <<'PY'
import json,sys
s=json.load(open(sys.argv[1]))
assert s['state']=='ready' and s['session_listed'] is True
assert s['tunnel_process_alive'] is True and s['ssh_port_open'] is True
assert s['tunnel_status']=='open'
PY
echo 'PASS: campos SSH/porta no status-json e reabertura do tunel (--reconnect-tunnel).'
printf 'p\ns\n' | bash colab-t3.sh > "$base/stop-json.log"
grep -F 'confirmada fora da lista' "$base/stop-json.log" >/dev/null
FAIL_SESSIONS=1 bash colab-t3.sh --status-json > "$base/status-failed.json"
python3 - "$base/status-failed.json" <<'PY'
import json,sys
s=json.load(open(sys.argv[1]))
assert s['state']=='unknown' and s['session_listed'] is None
assert s['windows_api_accessible'] is None
assert s['tunnel_status']=='unknown'
PY
bash colab-t3.sh --status-json > "$base/status-stopped.json"
python3 - "$base/status-stopped.json" <<'PY'
import json,sys
s=json.load(open(sys.argv[1]))
assert s['state']=='stopped' and s['session_listed'] is False
assert s['tunnel_status']=='inactive'
PY
: > "$base/requests"
printf 'i\n5\ns\np\ns\n' | MOCK_MODEL='qwen3-coder:30b-a3b-q4_K_M' bash colab-t3.sh > "$base/qwen30"
grep -F 'PRONTO:' "$base/qwen30" | grep -F 'qwen3-coder:30b-a3b-q4_K_M'
printf 'i\n6\ns\np\ns\n' | MOCK_MODEL=glm-5.3-flash-uncensored-2.51bpw bash colab-t3.sh > "$base/glm"
grep -F MAYA_MOCK "$base/glm"
grep -F 'PRONTO:' "$base/glm" | grep -F 'glm-5.3-flash-uncensored-2.51bpw'
grep '^new ' "$base/requests" | tail -1 | grep -F -- '--gpu G4'
grep -Fxq 'new -s rgl-t3-gpu --gpu L4' "$base/requests"
[ ! -e "$base/vm" ]
printf 'i\n7\ns\np\ns\n' | MOCK_MODEL=muse-glimmer-1.5:30b-q4_K bash colab-t3.sh > "$base/muse"
grep -F MUSE_256K_MOCK "$base/muse"
grep -F 'PRONTO:' "$base/muse" | grep -F 'muse-glimmer-1.5:30b-q4_K'
grep '^new ' "$base/requests" | tail -1 | grep -F -- '--gpu L4'
[ ! -e "$base/vm" ]
touch "$base/reject"
printf 'i\n3\ns\ns\n' | bash colab-t3.sh > "$base/fail"
grep -F 'Inicio incompleto.' "$base/fail"
[ ! -e "$base/vm" ]
grep -Fxq 'new -s rgl-t3-gpu --gpu H100' "$base/requests"
printf 'i\n4\ns\ns\n' | bash colab-t3.sh > "$base/g4"
grep -Fxq 'new -s rgl-t3-gpu --gpu G4' "$base/requests"
! grep -Fxq 'new -s rgl-t3-gpu --gpu T4' "$base/requests"
[ ! -e "$base/vm" ]
! grep -q 'projeto-alheio' "$base/requests"
remote_bin="$base/remote-bin"
mkdir -p "$remote_bin"
cat > "$remote_bin/nvidia-smi" <<'MOCK'
#!/usr/bin/env bash
case "$*" in *name*) echo 'Mock NVIDIA L4' ;; *) echo '23034' ;; esac
MOCK
cat > "$remote_bin/zstd" <<'MOCK'
#!/usr/bin/env bash
exit 0
MOCK
cat > "$remote_bin/curl" <<'MOCK'
#!/usr/bin/env bash
exit 0
MOCK
cat > "$remote_bin/ollama" <<'MOCK'
#!/usr/bin/env bash
case "$1" in show|pull) exit 0 ;; ps) echo 'gemma4 100% GPU' ;; *) exit 0 ;; esac
MOCK
cat > "$remote_bin/python3" <<'MOCK'
#!/usr/bin/env bash
payload="$(cat)"
if [[ "${CHECK_OLLAMA_ENV:-0}" = 1 ]]; then
  [ "${OLLAMA_FLASH_ATTENTION:-}" = 1 ] || { echo 'Faltou OLLAMA_FLASH_ATTENTION=1' >&2; exit 1; }
  [ "${OLLAMA_KV_CACHE_TYPE:-}" = "${EXPECT_KV:-q8_0}" ] || { echo "KV inesperado: ${OLLAMA_KV_CACHE_TYPE:-}" >&2; exit 1; }
  [ "${OLLAMA_KEEP_ALIVE:-}" = -1 ] || { echo 'Faltou OLLAMA_KEEP_ALIVE=-1' >&2; exit 1; }
fi
if [[ "${MOCK_REPLY:-OK}" == Thinking* ]]; then
  echo 'Falha na fase primeira resposta: resposta vazia ou somente Thinking.' >&2
  exit 1
fi
echo "Resposta da VM: ${MOCK_REPLY:-OK}"
MOCK
chmod +x "$remote_bin/"*
if PATH="$remote_bin:$PATH" MOCK_REPLY='Thinking: deliberando' bash remote.sh gemma4:test 21500 4096 11435 L4 >"$base/thinking.log" 2>&1; then
  echo 'Resposta somente Thinking foi aceita indevidamente.' >&2
  exit 1
fi
grep -F 'somente Thinking' "$base/thinking.log" >/dev/null
PATH="$remote_bin:$PATH" CHECK_OLLAMA_ENV=1 EXPECT_KV=q8_0 MOCK_REPLY='OK final' bash remote.sh gemma4:26b-a4b-it-q4_K_M 21500 32768 11435 L4 >"$base/final.log" 2>&1
grep -F 'Resposta da VM: OK final' "$base/final.log" >/dev/null
grep -F '"keep_alive": -1' remote.sh >/dev/null
grep -F 'OLLAMA_KV_CACHE_TYPE=q4_0' remote.sh >/dev/null
echo 'PASS: inicio, status, parada, falha com limpeza, flags Ollama e sessao alheia preservada (simulados).'
ps7=''
for c in pwsh.exe pwsh; do
  # Um pwsh sem a pasta Modules abre, mas nao carrega Join-Path nem Add-Type.
  if command -v "$c" >/dev/null 2>&1 && "$c" -NoProfile -Command 'try { $null = Join-Path a b -ErrorAction Stop } catch { exit 1 }' >/dev/null 2>&1; then ps7="$c"; break; fi
done
if [ -n "$ps7" ]; then
  "$ps7" -NoProfile -ExecutionPolicy Bypass -File tests/Gui.Integration.Tests.ps1
else
  echo 'NOT_RUN: testes da GUI antiga exigem um PowerShell 7 completo.'
fi
