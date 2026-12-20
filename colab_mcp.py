# /// script
# requires-python = ">=3.10"
# dependencies = ["mcp>=1.26,<2"]
# ///
"""Local stdio MCP for the launcher-owned Colab VM."""

import json
import os
from pathlib import Path
import subprocess
import threading
import urllib.error
import urllib.request

from mcp.server.fastmcp import FastMCP

server = FastMCP("Colab T3")
kernel_lock = threading.Lock()
api = "http://127.0.0.1:18100/v1"
http = urllib.request.build_opener(urllib.request.ProxyHandler({}))

# The CLI owns authentication and kernel IDs in WSL. The source is piped to
# Jupyter, never interpolated into a local shell command.



def call_vm(operation: str, code: str = "", seconds: int = 30) -> dict:
    auth = os.getenv("COLAB_T3_MCP_AUTH", "oauth2")
    if auth not in {"oauth2", "adc"}:
        raise ValueError("COLAB_T3_MCP_AUTH deve ser oauth2 ou adc.")
    if not 1 <= seconds <= 180:
        raise ValueError("Use timeout entre 1 e 180 segundos.")
    command = ["wsl.exe", "-d", "Ubuntu", "--cd", str(Path(__file__).resolve().parent),
               "--", "bash", "./mcp-colab-bridge.sh", auth, operation, str(seconds)]
    with kernel_lock:
        try:
            result = subprocess.run(
                command, input=code, encoding="utf-8", errors="replace",
                capture_output=True, timeout=seconds + 45, check=False,
                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
            )
        except subprocess.TimeoutExpired:
            raise RuntimeError(
                "Tempo limite local atingido. Confira o kernel antes de repetir. "
                "O código remoto pode continuar em execução."
            ) from None
    if result.returncode:
        diagnostic = result.stderr + "\n" + result.stdout
        if "keyring" in diagnostic.lower() or "401" in diagnostic or "403" in diagnostic:
            raise RuntimeError("Confira a autenticação do Colab no WSL. Veja README.md.")
        raise RuntimeError(diagnostic.strip()[-4000:] or f"Colab saiu com código {result.returncode}.")
    return {"stdout": result.stdout[-16000:], "stderr": result.stderr[-4000:],
            "output_truncated": len(result.stdout) > 16000 or len(result.stderr) > 4000}


def request_json(path: str, payload: dict | None = None) -> dict:
    data = json.dumps(payload).encode() if payload is not None else None
    request = urllib.request.Request(api + path, data, {"Content-Type": "application/json"})
    with http.open(request, timeout=45) as response:
        return json.load(response)


@server.tool()
def colab_status() -> dict:
    """Consulta a VM registrada pelo launcher e os modelos expostos no túnel."""
    status = call_vm("status")
    try:
        status["models"] = [item["id"] for item in request_json("/models")["data"]]
    except (OSError, ValueError, KeyError):
        status["models"] = None
    return status


@server.tool()
def colab_python(code: str, timeout_s: int = 30) -> dict:
    """Executa Python na VM existente. Variáveis e imports vivem no kernel da sessão.

    Use /content para arquivos de trabalho. Envie apenas código e dados autorizados.
    O timeout pode desligar apenas o cliente. Confira o estado antes de repetir.
    """
    if not code.strip() or len(code) > 64000:
        raise ValueError("Envie entre 1 e 64000 caracteres de Python.")
    return call_vm("exec", code, timeout_s)


@server.tool()
def colab_testar_historico(model: str) -> dict:
    """Diagnóstico sintético de dois turnos na API de inferência da VM atual."""
    models = [item["id"] for item in request_json("/models")["data"]]
    if model not in models:
        raise ValueError("Escolha um dos modelos ativos no túnel.")
    first = {"role": "user", "content": "Memorize o código FOLHA-729. Responda somente OK."}
    second = {"role": "user", "content": "Qual foi o código que pedi para memorizar? Responda só com o código."}

    def answer(messages: list[dict]) -> str:
        result = request_json("/chat/completions", {
            "model": model, "messages": messages, "stream": False, "max_tokens": 512,
        })
        return (result["choices"][0]["message"].get("content") or "").strip()

    reply = answer([first])
    with_history = answer([first, {"role": "assistant", "content": reply}, second])
    return {"primeira_resposta": reply, "segunda_resposta": with_history,
            "lembrou_codigo": "FOLHA-729" in with_history.upper()}


if __name__ == "__main__":
    server.run()
