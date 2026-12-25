#!/usr/bin/env bash
set -uo pipefail
export PATH="$HOME/.local/bin:$PATH"
cd -- "$(dirname -- "$0")"
dir="$PWD"
state="$HOME/.local/state/colab-t3"
name=rgl-t3-gpu
port=18100
remoteport=11435
key="$HOME/.ssh/id_ed25519_colab"

profile() {
  case "$1" in
    1) label='Gemma 4 26B Q4 / L4 (32K)'; gpu=L4; model=gemma4:26b-a4b-it-q4_K_M; minimum=21500; ctx=32768 ;;
    2) label='Gemma 4 26B Q8 / A100'; gpu=A100; model=gemma4:26b-a4b-it-q8_0; minimum=35000; ctx=4096 ;;
    3) label='Qwen3-Coder-Next 80B Q4 / H100'; gpu=H100; model=qwen3-coder-next:q4_K_M; minimum=70000; ctx=8192 ;;
    4) label='Gemma 4 12B Q4 / G4'; gpu=G4; model=gemma4:12b-it-q4_K_M; minimum=13000; ctx=4096 ;;
    5) label='Qwen3-Coder 30B Q4 / L4'; gpu=L4; model=qwen3-coder:30b-a3b-q4_K_M; minimum=21500; ctx=4096 ;;
    6) label='GLM-5.3-Flash Uncensored EXL3 2.51 bpw / G4 96 GB (Maya experimental)'; gpu=G4; model=glm-5.3-flash-uncensored-2.51bpw; minimum=94000; ctx=131072 ;;
    7) label='Muse Glimmer 1.5 30B Q4 / L4 (256K experimental)'; gpu=L4; model=muse-glimmer-1.5:30b-q4_K; minimum=21500; ctx=262144 ;;
    *) return 1 ;;
  esac
}
case "${1:-}" in
  --status-json)
    # GUI contract: one JSON object on stdout; diagnostics stay on stderr.
    ;;
  --self-test)
    bash -n "$dir/remote.sh" || exit 1
    for n in 1 2 3 4 5 6 7; do profile "$n" || exit 1; printf '%s: %s %s %s MiB\n' "$n" "$gpu" "$model" "$minimum"; done
    ! profile 9 || exit 1
    echo 'PASS: sintaxe do preparador e perfis; nenhuma GPU iniciada.'
    exit 0 ;;
esac
for bin in colab curl ssh flock python3 ss; do
  command -v "$bin" >/dev/null || { echo "Falta $bin no Ubuntu."; exit 1; }
done
cli="$(command -v colab)"
if [ "${1:-}" != --bus ] && [ "${1:-}" != --stop ] && [ "${1:-}" != --status-json ] && [ "${1:-}" != --reconnect-tunnel ] && [ -x "$HOME/.local/share/uv/tools/google-colab-cli/bin/python" ]; then
  python="$HOME/.local/share/uv/tools/google-colab-cli/bin/python"
  if ! timeout 3 "$python" -c 'import secretstorage as s; b=s.dbus_init(); raise SystemExit(int(s.Collection(b).is_locked()))' >/dev/null 2>&1; then
    command -v gnome-keyring-daemon >/dev/null && command -v dbus-run-session >/dev/null ||
      { echo 'Instale gnome-keyring e dbus no Ubuntu; consulte README.'; exit 1; }
    exec dbus-run-session -- bash "$dir/colab-t3.sh" --bus
  fi
fi
auth_ready=0
keyring_state() {
  timeout 2 "$HOME/.local/share/uv/tools/google-colab-cli/bin/python" -c '
import secretstorage as s
try:
    bus = s.dbus_init()
    if s.check_service_availability(bus):
        print("locked" if s.Collection(bus).is_locked() else "unlocked")
    else:
        print("unavailable")
except Exception:
    print("unavailable")
' 2>/dev/null
}
ensure_auth() {
  [ "$auth_ready" = 0 ] || return 0
  if [ "${1:-}" = --bus ]; then
    local vault vault_state attempt
    # On the private bus, probing Secret Service first can activate a locked daemon.
    if [ "$auth_ready" = 0 ]; then
      # The GUI pipes menu choices, never a keyring password.
      if [ ! -t 0 ]; then
        echo 'Cofre sem desbloqueio confirmado. Abra Colab-T3.bat --legacy e use V para verificar o acesso nesse terminal.' >&2
        exit 1
      fi
      printf 'Senha do cofre do Ubuntu (a usada para criar o cofre, nao a do Google; nada aparece ao digitar): ' >&2
      IFS= read -rs vault || { echo; echo 'Sem entrada; abra em um terminal normal.'; return 1; }
      echo
      vault="${vault%$'\r'}"
      export GNOME_KEYRING_CONTROL
      GNOME_KEYRING_CONTROL="$(mktemp -d)" || { unset vault; return 1; }
      if ! printf '%s' "$vault" | gnome-keyring-daemon --unlock -C "$GNOME_KEYRING_CONTROL" >/dev/null 2>&1; then
        unset vault
        echo 'O Ubuntu nao conseguiu pedir o desbloqueio do cofre. Reabra o menu e tente de novo.'
        return 1
      fi
      unset vault
      gnome-keyring-daemon --start --components=secrets -C "$GNOME_KEYRING_CONTROL" >/dev/null 2>&1 ||
        { echo 'Servico do cofre indisponivel. Reabra o menu.'; return 1; }
      for attempt in 1 2 3 4 5; do
        vault_state="$(keyring_state)"
        [ "$vault_state" = unlocked ] && break
        sleep 0.3
      done
      case "$vault_state" in
        unlocked) ;;
        locked) echo 'O cofre continua bloqueado. Reabra o menu antes de tentar novamente.'; exit 1 ;;
        *) echo 'Servico do cofre indisponivel nesta sessao. Reabra o Colab-T3.bat --legacy e tente novamente.'; return 1 ;;
      esac
    fi
  fi
  if [ "${1:-}" = --status-json ]; then echo 'Status sem consulta de saldo/consumo; usando colab sessions.' >&2
  else echo 'Saldo/consumo nao consultado automaticamente. O CLI pode autenticar ao listar ou operar sessoes.'; fi
  auth_ready=1
}
mode="${1:-}"

umask 077
mkdir -p "$state" || exit 1
run_fingerprint() {
  local id cmd
  [ -f "$state/tunnel.pid" ] || return 1
  read -r id < "$state/tunnel.pid" || return 1
  [[ "$id" =~ ^[0-9]+$ ]] && [ -r "/proc/$id/cmdline" ] || return 1
  cmd="$(tr '\0' '\n' < "/proc/$id/cmdline")" || return 1
  [[ "$cmd" == *"HostKeyAlias=$alias"* && "$cmd" == *"127.0.0.1:$port:127.0.0.1:$remoteport"* ]] || return 1
  printf '%s\n' "$id"
}
stop_tunnel() {
  local id
  id="$(run_fingerprint)" && kill "$id" 2>/dev/null || :
  rm -f -- "$state/tunnel.pid"
}
read_state() {
  [ -f "$state/runtime" ] || return 1
  read -r idx alias < "$state/runtime" || return 1
  [[ "$alias" =~ ^rgl-t3-[0-9]+-[0-9]+$ ]] || return 1
  profile "$idx"
}
ready_record_matches() {
  local recorded_alias recorded_model
  [ -r "$state/ready" ] || return 1
  read -r recorded_alias recorded_model < "$state/ready" || return 1
  [ "$recorded_alias" = "$alias" ] && [ "$recorded_model" = "$model" ]
}
write_phase() { printf '%s\n' "$1" > "$state/phase"; }
record_ready() { printf '%s %s\n' "$alias" "$model" > "$state/ready"; write_phase ready; }
run_remote_setup() {
  local rc latest
  local script=remote.sh
  if [ "$idx" = 6 ]; then script=remote-maya.sh; fi
  "$cli" ssh -s "$name" -i "$key" -- bash -s "$model" "$minimum" "$ctx" "$remoteport" "$gpu" < "$dir/$script" | tee "$state/remote.log"
  rc=${PIPESTATUS[0]}
  latest="$(grep '^Fase:' "$state/remote.log" | tail -n 1)" || :
  [ -z "$latest" ] || write_phase "$latest"
  return "$rc"
}
list_sessions() {
  local output
  if ! output="$("$cli" sessions)"; then
    echo 'Nao consegui consultar as sessoes do Colab.' >&2
    return 1
  fi
  printf '%s\n' "$output"
}
has_ours() { grep -Fq "[$name]" <<< "$1"; }
ready() {
  local json
  command -v curl.exe >/dev/null || { echo 'curl.exe do Windows nao esta disponivel no WSL.' >&2; return 1; }
  json="$(curl.exe -fsS --max-time 5 "http://127.0.0.1:$port/v1/models")" || return 1
  python3 -c 'import json,sys; assert any(x.get("id")==sys.argv[1] for x in json.load(sys.stdin).get("data",[])), "modelo nao encontrado"' "$model" <<<"$json"
}
json_status() {
  local sessions='' session_state='unknown' session_json='null' api=false registered=false is_ready=false
  local tunnel_alive=false port_open=false
  local telemetry='' telemetry_status='unavailable' actual_gpu='' vram_mib='' ollama_ps='' phase_value=''
  local idx_arg='' label_arg='' model_arg='' requested_arg='' last_read
  last_read="$(date --iso-8601=seconds)"
  if sessions="$("$cli" sessions 2>/dev/null)"; then
    session_state='ok'
    if has_ours "$sessions"; then session_json=true; else session_json=false; fi
  fi
  [ ! -f "$state/runtime" ] || registered=true
  [ ! -r "$state/phase" ] || IFS= read -r phase_value < "$state/phase"
  if read_state; then
    if run_fingerprint >/dev/null; then tunnel_alive=true; fi
    if [ "$session_json" = true ]; then
      idx_arg="$idx"; label_arg="$label"; model_arg="$model"; requested_arg="$gpu"
      if [ "$tunnel_alive" = true ] && ready >/dev/null 2>&1; then api=true; fi
      if [ "$api" = true ] && ready_record_matches; then is_ready=true; fi
      if [ -r "$key" ] && telemetry="$("$cli" ssh -s "$name" -i "$key" -- bash -s "$remoteport" 2>/dev/null <<'REMOTE'
set +e
name="$(nvidia-smi --query-gpu=name --format=csv,noheader 2>/dev/null | head -n 1 | tr -d '\r')"
mem="$(nvidia-smi --query-gpu=memory.total --format=csv,noheader,nounits 2>/dev/null | head -n 1 | tr -d '[:space:]')"
if [ -n "$name" ]; then printf 'GPU_NAME=%s\n' "$name"; fi
if [[ "$mem" =~ ^[0-9]+$ ]]; then printf 'VRAM_MIB=%s\n' "$mem"; fi
if command -v ollama >/dev/null 2>&1; then printf 'OLLAMA_PS_BEGIN\n'; OLLAMA_HOST="127.0.0.1:$1" ollama ps 2>/dev/null; printf 'OLLAMA_PS_END\n'; fi
REMOTE
)"; then
        telemetry_status='available'
        actual_gpu="$(sed -n 's/^GPU_NAME=//p' <<<"$telemetry" | head -n 1)"
        vram_mib="$(sed -n 's/^VRAM_MIB=//p' <<<"$telemetry" | head -n 1)"
        ollama_ps="$(sed -n '/^OLLAMA_PS_BEGIN$/,/^OLLAMA_PS_END$/{ /^OLLAMA_PS_BEGIN$/d; /^OLLAMA_PS_END$/d; p; }' <<<"$telemetry")"
      fi
    fi
  fi
  if [ "$api" = true ] || ss -H -ltn "sport = :$port" 2>/dev/null | grep -q .; then
    port_open=true
  fi
  python3 - "$session_state" "$session_json" "$registered" "$api" "$is_ready" "$idx_arg" "$label_arg" "$model_arg" "$requested_arg" "$actual_gpu" "$vram_mib" "$ollama_ps" "$telemetry_status" "$last_read" "$phase_value" "$tunnel_alive" "$port_open" "$port" "$remoteport" <<'PY'
import json, re, sys
(
    session_state, session_listed, registered, api, validated, idx, label, model,
    requested, actual, vram, ollama_ps, telemetry_status, last_read, phase_value,
    tunnel_alive_s, port_open_s, local_port_s, remote_port_s,
) = sys.argv[1:]
listed = None if session_listed == 'null' else session_listed == 'true'
is_registered = registered == 'true'
listed_here = listed is True
tunnel_alive = tunnel_alive_s == 'true'
port_open = port_open_s == 'true'
api_ok = api == 'true'
local_port = int(local_port_s)
remote_port = int(remote_port_s)
if listed is None:
    tunnel_status = 'unknown'
elif not listed:
    tunnel_status = 'orphan' if (tunnel_alive or port_open) else 'inactive'
elif tunnel_alive and api_ok:
    tunnel_status = 'open'
elif port_open and not api_ok:
    tunnel_status = 'port_only'
else:
    tunnel_status = 'closed'
state = 'unknown' if listed is None else ('stopped' if not listed else ('unregistered' if not is_registered or not idx else ('ready' if api_ok and validated == 'true' else 'starting')))
processor = next((line.strip() for line in ollama_ps.splitlines() if re.search(r'\b(CPU|GPU)\b', line, re.I) and not re.search(r'^\s*NAME\b', line, re.I)), None)
try: vram_value = int(vram) if vram else None
except ValueError: vram_value = None
print(json.dumps({
    'session_registered': is_registered, 'session_listed': listed, 'state': state,
    'profile_index': int(idx) if idx else None, 'profile': label or None, 'model': model or None,
    'requested_gpu': requested or None, 'actual_gpu': actual or None, 'vram_total_mib': vram_value,
    'ollama_processor': processor, 'telemetry_status': telemetry_status,
    'windows_api_accessible': api_ok if listed_here else None,
    'tunnel_process_alive': tunnel_alive,
    'ssh_port_open': port_open,
    'local_port': local_port,
    'remote_port': remote_port,
    'endpoint_url': f'http://127.0.0.1:{local_port}/v1',
    'tunnel_status': tunnel_status,
    'last_read': last_read,
    'phase': ('ready' if validated == 'true' and api_ok else (phase_value or 'starting')) if listed_here else ('sessao parada confirmada' if listed is False else 'consulta de sessoes falhou'),
    'usage': {'status': 'not_queried', 'balance': None, 'hourly_rate': None, 'active_assignments': None}
}, ensure_ascii=False))
PY
}
close_confirmed() (
  exec 8>"$state/stop.lock"
  flock -n 8 || { echo 'Parada ja em andamento. Consulte o status.'; return 1; }
  local expected="$alias"
  read_state && [ "$alias" = "$expected" ] || { echo 'Registro mudou. Confira o status.'; return 1; }
  local ls
  ls="$(list_sessions)" || return 1
  if has_ours "$ls"; then
    "$cli" stop -s "$name" || return 1
  fi
  ls="$(list_sessions)" || return 1
  if has_ours "$ls"; then echo 'A VM ainda aparece ativa; tente Parar novamente.'; return 1; fi
  stop_tunnel
  rm -f -- "$state/runtime" "$state/ready" "$state/phase" "$state/remote.log"
  echo 'VM deste lancador confirmada fora da lista de sessoes.'
)
cancel_requested() {
  local key rc
  if [ -t 0 ] || [ "$mode" = --gui-start ]; then
    if IFS= read -rsn1 -t "$1" key; then
      [[ "$key" == [pP] ]]
    else
      rc=$?
      (( rc == 1 )) # EOF: launcher closed
    fi
  else
    sleep "$1"
    return 1
  fi
}
reserve_gpu() {
  local attempt=1 delay=30 deadline=$((SECONDS+1800)) pid result cancelled=0 remaining
  while :; do
    if (( attempt > 1 )); then
      ls="$(list_sessions)" || return 1
      if has_ours "$ls"; then
        echo 'Sessao encontrada apos falha. Nao vou repetir nem encerrar uma sessao sem confirmacao de origem.'
        return 1
      fi
      if (( SECONDS >= deadline )); then echo 'Limite de 30 min atingido.'; return 1; fi
      if cancel_requested 0.05; then echo 'Reserva cancelada.'; return 1; fi
    fi
    echo "Reserva $gpu | tentativa $attempt | P cancela as tentativas."
    result="$(mktemp)" || return 1
    COLAB_CLI_ASSIGN_RETRIES=0 "$cli" new -s "$name" --gpu "$gpu" >"$result" 2>&1 &
    pid=$!
    while kill -0 "$pid" 2>/dev/null; do
      if cancel_requested 0.25; then
        cancelled=1
        echo 'Cancelamento solicitado. Aguardando resultado para nao deixar VM ligada.'
        break
      fi
    done
    if wait "$pid"; then
      cat "$result"; rm -f -- "$result"
      created=1
      printf '%s %s\n' "$idx" "$alias" > "$state/runtime" || return 1
      if (( cancelled )) || cancel_requested 0.05; then echo 'Reserva cancelada.'; return 1; fi
      return 0
    fi
    cat "$result"
    if (( cancelled )) || ! grep -Eiq 'HTTP[[:space:]]+503([^0-9]|$)' "$result"; then
      rm -f -- "$result"
      echo 'Sem novas tentativas. Confira as sessoes com V.'
      return 1
    fi
    rm -f -- "$result"
    remaining=$((deadline-SECONDS))
    if (( remaining <= delay )); then echo 'Limite de repeticao de 30 min. Confira as sessoes com V.'; return 1; fi
    echo "HTTP 503 | $gpu indisponivel. Nova tentativa em ${delay}s. Pressione P para cancelar."
    for ((remaining=delay; remaining>0; remaining--)); do
      if cancel_requested 1; then echo 'Reserva cancelada. Confira as sessoes com V.'; return 1; fi
    done
    attempt=$((attempt+1))
  done
}
menu_start() (
  exec 9>"$state/menu.lock"
  flock -n 9 || { echo 'Inicio em andamento. Status e Parar seguem disponiveis.'; exit 1; }
  local idx alias ls created=0 can_exit=0 t args
  # Subshell: cleanup somente para VM criada nesta tentativa e se o start falhar.
  cleanup() {
    local code="$?"
    trap - EXIT
    if [ "$created" = 1 ] && [ "$can_exit" = 0 ]; then
      echo 'Inicio incompleto. Tentando encerrar a VM criada nesta tentativa...'
      close_confirmed || echo 'NAO CONFIRMADO: use Parar ou encerre a sessao no Colab.'
    fi
    return "$code"
  }
  trap cleanup EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM
  ls="$(list_sessions)" || exit 1
  if has_ours "$ls"; then
    read_state || { echo "Sessao $name existe, mas nao pertence a esta instalacao. Nao vou altera-la."; exit 1; }
    rm -f -- "$state/ready" "$state/phase" "$state/remote.log"
    write_phase 'preparando VM e consultando GPU alocada'
    echo "Reutilizando: $label"
    if run_fingerprint >/dev/null; then
      run_remote_setup || { echo 'A VM reaproveitada segue ativa. Use P se nao for usar.'; exit 1; }
      for t in {1..600}; do
        [ -f "$state/runtime" ] || exit 1
        if run_fingerprint >/dev/null && ready 2>/dev/null; then
          record_ready || { echo 'Nao consegui registrar a validacao final.'; exit 1; }
          echo "PRONTO: resposta da VM + API Windows | $model | http://127.0.0.1:$port/v1"
          can_exit=1; exit 0
        fi
        sleep 1
      done
      echo 'Falha na fase túnel/API: a API local do Windows não ficou acessível em 600 segundos.'
      exit 1
    fi
    stop_tunnel
  else
    if read_state; then stop_tunnel; rm -f -- "$state/runtime" "$state/ready" "$state/phase" "$state/remote.log"; fi
    read -r -p 'Perfil [1-7]: ' idx
    idx="${idx%$'\r'}"
    profile "$idx" || { echo 'Perfil invalido.'; exit 1; }
    echo "$label pode consumir unidades do Colab enquanto a VM estiver ligada."
    read -r -p 'Reservar essa GPU com retry de 503 por ate 30 min (P cancela)? [s/N] ' t
    t="${t%$'\r'}"
    [[ "$t" == [sS] ]] || exit 0
    alias="rgl-t3-$(date +%s)-$RANDOM"
    reserve_gpu || exit 1
    echo 'Reserva confirmada. Preparando VM.'
    write_phase 'reserva confirmada; preparando VM'
  fi
  rm -f -- "$state/ready"
  command -v curl.exe >/dev/null || { echo 'O curl do Windows nao esta visivel no Ubuntu.'; exit 1; }
  # Nao disputa a porta de outro processo.
  if curl.exe -fsS --max-time 2 "http://127.0.0.1:$port/v1/models" >/dev/null 2>&1 || \
      ss -H -ltn "sport = :$port" | grep -q .; then
    echo "Porta $port ocupada. Feche o tunel antigo antes de continuar."
    exit 1
  fi
  mkdir -p "$HOME/.ssh"
  if [ ! -f "$key" ]; then ssh-keygen -t ed25519 -f "$key" || exit 1; fi
  if [ ! -f "$key.pub" ]; then echo "Falta a parte publica em $key.pub."; exit 1; fi
  run_remote_setup || exit 1
  [ -f "$state/runtime" ] || exit 1
  if [ "$mode" = --gui-start ]; then
    open_ssh_tunnel batch || exit 1
  else
    open_ssh_tunnel ask || exit 1
  fi
  write_phase 'tunel loopback aberto; aguardando API Windows'
  for t in {1..600}; do
    [ -f "$state/runtime" ] || exit 1
    if run_fingerprint >/dev/null && ready 2>/dev/null; then
      record_ready || { echo 'Nao consegui registrar a validacao final.'; exit 1; }
      echo "PRONTO: resposta da VM + API Windows | $model | http://127.0.0.1:$port/v1"
      echo 'No T3: Providers > OpenCode, Server URL vazio. Selecione o modelo numa conversa nova.'
      can_exit=1
      exit 0
    fi
    sleep 1
  done
  tail -n 8 "$state/tunnel.log"
  echo 'A API nao chegou ao Windows.'
  stop_tunnel
  exit 1
)
open_ssh_tunnel() {
  local auth_mode="${1:-batch}" host_pub
  local -a args
  args=(-i "$key" -o IdentitiesOnly=yes -o "HostKeyAlias=$alias" -o "UserKnownHostsFile=$state/known_hosts"
        -o "ProxyCommand=$cli ssh --proxy-mode -s $name -i $key" -o ConnectTimeout=20
        -o ServerAliveInterval=20 -o ServerAliveCountMax=3)
  echo 'O SSH pode pedir confirmacao da chave ao conectar pela primeira vez a esta VM.'
  write_phase 'validando chave SSH e abrindo tunel loopback'
  if [ "$auth_mode" = batch ]; then
    # GUI pipes cannot display /dev/tty prompts. Pin the VM key from the
    # authenticated Colab session, never replace an existing binding.
    if ! ssh-keygen -F "$alias" -f "$state/known_hosts" >/dev/null 2>&1; then
      echo 'Consultando chave publica da VM pelo Colab...'
      host_pub="$(timeout 30 "$cli" ssh -s "$name" -i "$key" -- cat /etc/ssh/ssh_host_ed25519_key.pub </dev/null)" || return 1
      [[ "$host_pub" != *$'\n'* && "$host_pub" =~ ^ssh-ed25519[[:space:]]+([A-Za-z0-9+/=]+) ]] ||
        { echo 'Chave SSH inesperada. Conexao recusada.'; return 1; }
      host_pub="ssh-ed25519 ${BASH_REMATCH[1]}"
      ssh-keygen -lf - <<<"$host_pub" || return 1
      printf '%s %s\n' "$alias" "$host_pub" >> "$state/known_hosts" || return 1
    fi
    args+=(-o BatchMode=yes -o HostKeyAlgorithms=ssh-ed25519)
    ssh "${args[@]}" -o StrictHostKeyChecking=yes root@colab true </dev/null || return 1
  else
    ssh "${args[@]}" -o StrictHostKeyChecking=ask root@colab true || return 1
  fi
  nohup ssh "${args[@]}" -o StrictHostKeyChecking=yes -o ExitOnForwardFailure=yes \
    -N -L "127.0.0.1:$port:127.0.0.1:$remoteport" root@colab </dev/null >"$state/tunnel.log" 2>&1 9>&- &
  printf '%s\n' "$!" > "$state/tunnel.pid"
}
menu_reconnect_tunnel() (
  exec 9>"$state/menu.lock"
  flock -n 9 || { echo 'Operacao em andamento.'; exit 1; }
  local ls idx alias label gpu model minimum ctx t
  ls="$(list_sessions)" || exit 1
  if ! has_ours "$ls"; then
    stop_tunnel
    echo "Sessao $name nao encontrada no Colab. A VM pode ter sido encerrada."
    exit 1
  fi
  read_state || { echo "Sessao $name existe, mas nao pertence a esta instalacao. Nao vou altera-la."; exit 1; }
  stop_tunnel
  command -v curl.exe >/dev/null || { echo 'O curl do Windows nao esta visivel no Ubuntu.'; exit 1; }
  if curl.exe -fsS --max-time 2 "http://127.0.0.1:$port/v1/models" >/dev/null 2>&1 || \
      ss -H -ltn "sport = :$port" 2>/dev/null | grep -q .; then
    echo "Porta $port ocupada. Feche o tunel antigo antes de continuar."
    exit 1
  fi
  mkdir -p "$HOME/.ssh"
  if [ ! -f "$key" ]; then ssh-keygen -t ed25519 -f "$key" || exit 1; fi
  if [ ! -f "$key.pub" ]; then echo "Falta a parte publica em $key.pub."; exit 1; fi
  open_ssh_tunnel batch || exit 1
  write_phase 'tunel loopback reaberto; aguardando API Windows'
  for t in {1..30}; do
    [ -f "$state/runtime" ] || exit 1
    if run_fingerprint >/dev/null && ready 2>/dev/null; then
      record_ready || { echo 'Nao consegui registrar a validacao final.'; exit 1; }
      echo "TUNEL_REABERTO: http://127.0.0.1:$port/v1 | $model"
      exit 0
    fi
    sleep 1
  done
  tail -n 8 "$state/tunnel.log"
  echo "Tunel SSH aberto, mas a API nao respondeu em 127.0.0.1:$port."
  stop_tunnel
  exit 1
)
menu_status() {
  local ls
  ls="$(list_sessions)" || return 1
  if has_ours "$ls"; then
    grep -F "[$name]" <<<"$ls"
    if read_state; then
      echo "Perfil: $label"
      if run_fingerprint >/dev/null && ready 2>/dev/null; then echo 'API Windows: PASS'; else echo 'API Windows: INDISPONIVEL'; fi
    else echo 'A sessao nao esta registrada pelo lancador.'; fi
  else echo 'VM deste lancador: desligada.'; fi
  echo 'Consumo/saldo nao consultado automaticamente. Para consultar, execute: colab usage'
}
menu_stop() {
  if read_state; then close_confirmed
  else echo 'Sem VM registrada neste lancador. Nenhuma outra sessao sera encerrada.'; fi
}
menu_configure() {
  local conf winps
  conf="$(wslpath -w "$dir/configurar-opencode.ps1")" || return 1
  if command -v pwsh.exe >/dev/null; then
    pwsh.exe -NoProfile -File "$conf"
    return $?
  fi
  winps='/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
  if [[ ! -x "$winps" ]]; then
    echo 'Nao encontrei o PowerShell do Windows. Rode configurar-opencode.ps1 no PowerShell 7.' >&2
    return 1
  fi
  "$winps" -NoProfile -File "$conf"
}
while true; do
  if [ "$mode" = --stop ]; then menu_stop; exit $?; fi
  if [ "$mode" = --gui-start ]; then ensure_auth "$mode" && menu_start; exit $?; fi
  if [ "$mode" = --reconnect-tunnel ]; then menu_reconnect_tunnel; exit $?; fi
  if [ "$mode" = --status-json ]; then json_status; exit $?; fi
  printf '\n=== Colab no T3 Code ===\n[I] Iniciar  [V] Ver status  [P] Parar  [C] Configurar OpenCode  [S] Sair\n'
  printf '> '
  read -r cmd || exit 0
  cmd="${cmd%$'\r'}"
  case "$cmd" in
    I|i)
      for n in 1 2 3 4 5 6 7; do profile "$n"; echo "$n. $label"; done
      if ensure_auth "$mode"; then menu_start || echo 'Inicio nao concluido.'; fi ;;
    V|v) ensure_auth "$mode" && menu_status ;;
    P|p) ensure_auth "$mode" && menu_stop ;;
    C|c) menu_configure || echo 'Configuracao do OpenCode nao concluida.' ;;
    S|s) echo 'Sair nao desliga a VM. Para desligar, volte e escolha Parar.'; exit 0 ;;
    *) echo 'Opcao invalida.' ;;
  esac
done
