#!/usr/bin/env bash
# Colab G4 only. EXL3 is served by Project Maya, not Ollama.
set -euo pipefail
model=$1 minimum=$2 ctx=$3 port=$4
[[ "$model" == glm-5.3-flash-uncensored-2.51bpw && "$5" == G4 ]] || exit 1
export PATH="/usr/local/cuda/bin:$PATH"
IFS=, read -r gpu memory capability < <(nvidia-smi -i 0 --query-gpu=name,memory.total,compute_cap --format=csv,noheader,nounits)
memory=${memory// /}
echo "GPU alocada: $gpu | VRAM: $memory MiB | CUDA $capability"
[[ "$memory" =~ ^[0-9]+$ && "$memory" -ge "$minimum" && "${capability// /}" == 12.0 ]] ||
  { echo 'Falha de alocação: Maya exige G4 Blackwell 96 GB sm_120.'; exit 1; }
root=/content/colab-t3-glm53
mkdir -p "$root"
cd "$root"
base="http://127.0.0.1:$port/v1"
probe() {
  curl -fsS --max-time 4 "$base/models" 2>/dev/null |
    python3 -c 'import json,sys; sys.exit(not any(m["id"]==sys.argv[1] for m in json.load(sys.stdin)["data"]))' "$model" 2>/dev/null
}
if ! probe; then
  if curl -s --max-time 3 "$base/models" >/dev/null; then echo 'Porta ocupada por outro servidor.'; exit 1; fi
  echo 'Fase: preparando Project Maya v1.1.74 para Blackwell'
  if ! command -v ninja >/dev/null || ! command -v cmake >/dev/null; then
    apt-get update -qq
    apt-get install -y ninja-build cmake build-essential
  fi
  python3 -m pip install -q huggingface_hub jinja2 regex pyyaml tqdm requests pillow psutil 'jsonschema>=4.18,<5'
  if [ ! -d maya/.git ]; then
    git clone --depth 1 --branch v1.1.74 https://github.com/mw00/project-maya.git maya
  fi
  [[ "$(git -C maya rev-parse HEAD)" == e8d4f297f434091082e4d297ea78dea0c7be3f57 ]] || exit 1
  if [ ! -x maya/build/maya ]; then
    (
      cd maya
      python3 -c 'import setup; setup.get_llama_cpp()'
      cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DSTRATA_ENABLE_CUDA=ON \
        -DCMAKE_CUDA_ARCHITECTURES=120 -DSTRATA_NATIVE_EXPERTS=ON -DSTRATA_BUILD_TESTS=OFF \
        -DCMAKE_CUDA_COMPILER=/usr/local/cuda/bin/nvcc -DCUDAToolkit_ROOT=/usr/local/cuda \
        -DSTRATA_GGML_DIR="$PWD/third_party/llama.cpp"
      cmake --build build --target maya -j 12
    )
  fi
  if [ ! -f weights/pack/.complete ]; then
    echo 'Fase: download | GLM-5.3-Flash EXL3 2.51 bpw e DFlash2'
    python3 - <<'PY'
from huggingface_hub import snapshot_download, hf_hub_download
hf_hub_download("Anbeeld/GLM-5.3-Flash-DFlash2-GGUF", "GLM-5.3-Flash-DFlash2-Q4_K_M.gguf",
                revision="f3569acb7f9cee95e66d24442d75536eb00ab842", local_dir="draft", token=False)
snapshot_download("MikeRoz/GLM-5.3-Flash-Uncensored-2.51bpw-h6-exl3",
                  revision="d6eb7f518c1a183f09bc677c1864b5a888625e27", local_dir="weights", token=False)
PY
    echo 'Fase: preparando pesos EXL3'
    python3 maya/tools/exl3_pack.py --model "$root/weights"
    touch weights/pack/.complete
  fi
  python3 - "$model" "$port" "$ctx" <<'PY'
import json, os, sys
name, port, ctx = sys.argv[1:]
root = os.getcwd()
pack = root + "/weights/pack"
args = ["--glm-pack", pack, "--max-context", ctx, "--glm-ram-resident",
        "--vram-reserve-mib", "200", "--kv", "k8v4", "--spec-min-p", "0.95",
        "--dflash", root + "/draft/GLM-5.3-Flash-DFlash2-Q4_K_M.gguf"]
env = dict(CUDA_VISIBLE_DEVICES="0", CUDA_DEVICE_ORDER="PCI_BUS_ID", MAYA_GLM_PCIE_SHARE="0.00",
           MAYA_GLM_CPU_LANE="18", MAYA_GLM_NGRAM_DRAFT="1", MAYA_GLM_DSA_GRAPHS="1")
with open("server.json", "w") as out:
    json.dump(dict(exe=root+"/maya/build/maya", pack=pack, tokenizer=pack+"/tokenizer",
                   model=name, model_name=name, max_context=int(ctx), args=args, env=env,
                   host="127.0.0.1", port=int(port)), out)
PY
  cd maya
  nohup python3 serve/server.py --engine maya --config "$root/server.json" --host 127.0.0.1 --port "$port" \
    >"$root/server.log" 2>&1 </dev/null &
  pid=$!
fi
echo 'Fase: primeira resposta | Maya (até 600 segundos)'
deadline=$((SECONDS+600))
until probe; do
  if (( SECONDS >= deadline )) || { [ -n "${pid:-}" ] && ! kill -0 "$pid" 2>/dev/null; }; then
    tail -n 12 "$root/server.log"; exit 1
  fi
  sleep 2
done
(( SECONDS < deadline )) || exit 1
timeout "$((deadline-SECONDS))" python3 - "$base" "$model" <<'PY'
import json, re, sys, urllib.request
url, model = sys.argv[1:]
body = dict(model=model, messages=[dict(role="user", content="Answer only OK")],
            stream=False, max_tokens=512, chat_template_kwargs=dict(enable_thinking=False))
req = urllib.request.Request(url+"/chat/completions", json.dumps(body).encode(), {"Content-Type":"application/json"})
with urllib.request.urlopen(req) as response:
    choice = json.load(response)["choices"][0]
text = re.sub(r"<think>.*?</think>", "", choice["message"].get("content") or "", flags=re.S).strip()
if choice.get("finish_reason") != "stop" or not text or re.match(r"(<think|thinking\b)", text, re.I):
    sys.exit("Falha: Maya sem resposta final útil.")
print("Resposta da VM:", text[:100])
PY
