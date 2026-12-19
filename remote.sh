#!/usr/bin/env bash
set -euo pipefail
model="$1"; minimum="$2"; ctx="$3"; port="$4"; requested_gpu="${5:-unknown}"
echo "Fase: diagnóstico de alocação | GPU solicitada: $requested_gpu"
gpu_name="$(nvidia-smi --query-gpu=name --format=csv,noheader | head -n 1 | tr -d '\r')"
memory="$(nvidia-smi --query-gpu=memory.total --format=csv,noheader,nounits | head -n 1 | tr -d '[:space:]')"
echo "GPU alocada: ${gpu_name:-indisponível} | VRAM: ${memory:-?} MiB | VRAM mínima: $minimum MiB"
[[ "$memory" =~ ^[0-9]+$ ]] && (( memory >= minimum )) ||
  { echo "Falha de alocação: GPU alocada tem ${memory:-?} MiB; perfil $requested_gpu exige pelo menos $minimum MiB. Nada foi baixado."; exit 1; }
if ! command -v zstd >/dev/null; then
  apt-get update
  apt-get install -y zstd
fi
if ! command -v ollama >/dev/null; then
  curl -fsSL https://ollama.com/install.sh | sh
fi
export OLLAMA_HOST="127.0.0.1:$port" OLLAMA_CONTEXT_LENGTH="$ctx" OLLAMA_NO_CLOUD=1 OLLAMA_NUM_PARALLEL=1
url="http://$OLLAMA_HOST"
if ! curl -fsS --max-time 3 "$url/api/tags" >/dev/null 2>&1; then
  nohup ollama serve >/tmp/colab-t3-ollama.log 2>&1 </dev/null &
fi
for ((i=0;i<30;i++)); do
  curl -fsS --max-time 3 "$url/api/tags" >/dev/null 2>&1 && break
  sleep 1
done
if ! curl -fsS --max-time 3 "$url/api/tags" >/dev/null; then
  tail -n 30 /tmp/colab-t3-ollama.log || :
  exit 1
fi
if ! ollama show "$model" >/dev/null 2>&1; then
  echo "Fase: download | iniciando ollama pull $model"
  echo "Baixando $model no disco da VM..."
  ollama pull "$model" || { echo "Falha na fase download: ollama pull $model terminou com erro."; exit 1; }
else echo "Fase: download | modelo já está no disco da VM"; fi
ollama show "$model" >/dev/null
echo "Modelo instalado na VM: $model"
echo "Fase: primeira resposta | aguardando texto útil do modelo (até 600 segundos)"
python3 - "$url" "$model" "$ctx" <<'PY'
import json, sys, urllib.request
url, model, context = sys.argv[1:]
req = urllib.request.Request(url + "/api/chat", data=json.dumps({
    "model": model, "messages": [{"role":"user", "content":"Responda somente: OK."}],
    "stream": False, "think": False, "options": {"num_ctx": int(context), "num_predict": 96}
}).encode(), headers={"Content-Type":"application/json"})
try:
    with urllib.request.urlopen(req, timeout=600) as res:
        reply = json.load(res)
except TimeoutError:
    raise SystemExit("Sem resposta do modelo apos 10 minutos; inicializacao nao confirmada.")
answer = reply.get("message", {}).get("content", "").strip()
if not answer or answer.strip().lower().startswith("thinking"):
    raise SystemExit("Falha na fase primeira resposta: resposta vazia ou somente Thinking.")
print("Resposta da VM:", answer[:140])
PY
echo "Fase: diagnóstico de divisão | ollama ps"
ollama ps || echo "Diagnóstico Ollama indisponível: ollama ps falhou."

