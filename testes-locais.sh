#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")"
bash -n colab-t3.sh remote.sh
bash -n remote.sh
bash colab-t3.sh --self-test
base="$(mktemp -d)"
export HOME="$base/home"
export TEST_ROOT="$base"
mkdir -p "$HOME/.ssh" "$HOME/.local/bin"
touch "$base/usage-calls"
touch "$HOME/.ssh/id_ed25519_colab" "$HOME/.ssh/id_ed25519_colab.pub"
cat > "$HOME/.local/bin/colab" <<'MOCK'
#!/usr/bin/env bash
case "$1" in
  usage) echo 'Saldo: simulado' >>"$TEST_ROOT/usage-calls"; echo 'Current balance: 100 UC'; echo 'Usage rate: 1.2 UC/hour'; echo 'Active assignments: 1' ;;
  sessions) [ "${FAIL_SESSIONS:-0}" = 1 ] && exit 41; echo '[projeto-alheio]'; [ ! -f "$TEST_ROOT/vm" ] || echo '[rgl-t3-gpu]' ;;
  new) echo "$*" >>"$TEST_ROOT/requests"; touch "$TEST_ROOT/vm" ;;
  stop) echo "$*" >>"$TEST_ROOT/requests"; rm -f "$TEST_ROOT/vm" ;;
  ssh)
    input="$(cat)"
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
echo '{"data":[{"id":"gemma4:26b-a4b-it-q4_K_M"}]}'
MOCK
chmod +x "$HOME/.local/bin/"*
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
PY
after_usage="$(wc -l < "$base/usage-calls" 2>/dev/null || echo 0)"
[ "$before_usage" = "$after_usage" ]
printf 'p\ns\n' | bash colab-t3.sh > "$base/stop-json.log"
grep -F 'confirmada fora da lista' "$base/stop-json.log" >/dev/null
FAIL_SESSIONS=1 bash colab-t3.sh --status-json > "$base/status-failed.json"
python3 - "$base/status-failed.json" <<'PY'
import json,sys
s=json.load(open(sys.argv[1]))
assert s['state']=='unknown' and s['session_listed'] is None
assert s['windows_api_accessible'] is None
PY
bash colab-t3.sh --status-json > "$base/status-stopped.json"
python3 - "$base/status-stopped.json" <<'PY'
import json,sys
s=json.load(open(sys.argv[1]))
assert s['state']=='stopped' and s['session_listed'] is False
PY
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
cat >/dev/null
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
PATH="$remote_bin:$PATH" MOCK_REPLY='OK final' bash remote.sh gemma4:test 21500 4096 11435 L4 >"$base/final.log" 2>&1
grep -F 'Resposta da VM: OK final' "$base/final.log" >/dev/null
echo 'PASS: inicio, status, parada, falha com limpeza e sessao alheia preservada (simulados).'
if command -v pwsh.exe >/dev/null 2>&1; then
  pwsh.exe -NoProfile -File tests/Gui.Integration.Tests.ps1
elif command -v pwsh >/dev/null 2>&1; then
  pwsh -NoProfile -File tests/Gui.Integration.Tests.ps1
else
  echo 'NOT_RUN: testes PowerShell/GUI requerem pwsh.exe no Windows.'
fi

