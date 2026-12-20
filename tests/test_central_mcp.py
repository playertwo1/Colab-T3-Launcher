"""Uso: python -X utf8 -m pytest tests/test_central_mcp.py

Com OPENCODE_BIN apontando para o OpenCode 1.19.6, inclui a conversa real com um modelo falso.
"""
from datetime import datetime, timedelta, timezone
import http.server
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import threading
import time

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import central_mcp as c

G = "geracao-1"


@pytest.fixture
def drive(tmp_path, monkeypatch):
    raiz = tmp_path / "Meu Drive"
    raiz.mkdir()
    (tmp_path / "CentralColab").mkdir()
    (tmp_path / "CentralColab" / "ajustes.json").write_text(json.dumps({"raiz_drive": str(raiz)}), "utf-8")
    monkeypatch.setenv("LOCALAPPDATA", str(tmp_path))
    return raiz


def vm(raiz, idade_s=0, **campos):
    pasta = raiz / "opencode-glimmer-colab" / "logs"
    pasta.mkdir(parents=True, exist_ok=True)
    quando = datetime.now(timezone.utc) - timedelta(seconds=idade_s)
    dados = {"modo": "opencode", "geracao_id": G, "atualizacao_utc": quando.strftime("%Y-%m-%dT%H:%M:%SZ"), "fase": "pronto",
             "painel_url": "https://vm.exemplo.ts.net/"} | campos
    (pasta / "vm.json").write_text(json.dumps(dados), "utf-8")


def test_estado_distingue_ausente_antigo_e_encerrado(drive):
    assert c.central_estado()["opencode"] == {"situacao": "ausente"}
    vm(drive, idade_s=3600)
    assert c.central_estado()["opencode"]["situacao"] == "sem_sinal_recente"
    vm(drive, fase="encerrado")
    assert c.central_estado()["opencode"]["situacao"] == "encerrada"
    vm(drive, modo="midia")
    assert c.central_estado()["opencode"] == {"situacao": "ilegivel"}


@pytest.mark.parametrize("campos, geracao", [({}, "outra"), ({"idade_s": 3600}, G), ({"fase": "encerrado"}, G)])
def test_comando_de_vm_trocada_ou_parada_nao_sai_do_pc(drive, monkeypatch, campos, geracao):
    vm(drive, **campos)
    monkeypatch.setattr(c, "_api", lambda *a, **k: pytest.fail("chamou a rede"))
    for chamada in (lambda: c.opencode_enviar(geracao, "oi"), lambda: c.opencode_cancelar(geracao, "ses_1")):
        with pytest.raises(RuntimeError):
            chamada()


@pytest.mark.parametrize("url", [None, "http://vm.x.ts.net", "https://exemplo.com", "https://ts.net.exemplo.com",
                                 "https://u:s@vm.x.ts.net", "https://vm.x.ts.net:8443"])
def test_senha_nunca_vai_para_endereco_fora_do_tailscale(drive, monkeypatch, url):
    vm(drive, painel_url=url)
    pasta = drive / "opencode-glimmer-colab" / "opencode-data"
    pasta.mkdir(parents=True)
    (pasta / "server.env").write_text("OPENCODE_SERVER_USERNAME=u\nOPENCODE_SERVER_PASSWORD=s\n", "utf-8")
    monkeypatch.setattr(c._http, "open", lambda *a, **k: pytest.fail("chamou a rede"))
    with pytest.raises(RuntimeError):
        c.opencode_enviar(G, "oi")


def test_tarefa_so_aceita_resultado_do_mesmo_pedido(drive):
    tid = c.tarefa_criar("faça algo")["tarefa_id"]
    assert c.tarefa_resultado(tid)["situacao"] == "aguardando"
    pasta = drive / "opencode-glimmer-colab" / "tarefas"
    pedido = json.loads((pasta / f"{tid}.pedido.json").read_text("utf-8"))
    for origem, esperado in ((pedido["sha256"], "concluida"), ("0" * 64, "rejeitada")):
        r = {"id": tid, "pedido_sha256": origem, "resposta": "pronto"}
        (pasta / f"{tid}.resultado.json").write_text(json.dumps(r | {"sha256": c._hash(r)}), "utf-8")
        assert c.tarefa_resultado(tid)["situacao"] == esperado
    with pytest.raises(ValueError):
        c.tarefa_resultado("../../segredo")


class ModeloFalso(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_POST(self):
        corpo = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if "LENTO" in json.dumps(corpo["messages"][-1]):
            time.sleep(30)
        try:
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.end_headers()
            for delta, fim in (({"role": "assistant", "content": "resposta real"}, None), ({}, "stop")):
                self.wfile.write(("data: " + json.dumps({"id": "x", "object": "chat.completion.chunk", "created": 1, "model": corpo["model"],
                                  "choices": [{"index": 0, "delta": delta, "finish_reason": fim}]}) + "\n\n").encode())
            self.wfile.write(b"data: [DONE]\n\n")
        except OSError:
            pass


def esperar(condicao, segundos=60):
    fim = time.monotonic() + segundos
    while time.monotonic() < fim:
        if condicao():
            return True
        time.sleep(0.3)
    return False


@pytest.mark.skipif(not os.getenv("OPENCODE_BIN"), reason="defina OPENCODE_BIN")
def test_conversa_com_opencode_real(drive, tmp_path, monkeypatch):
    modelo = http.server.ThreadingHTTPServer(("127.0.0.1", 0), ModeloFalso)
    threading.Thread(target=modelo.serve_forever, daemon=True).start()
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        porta = s.getsockname()[1]
    cfg = tmp_path / "cfg" / "opencode"
    (cfg / "node_modules").mkdir(parents=True)
    (cfg / "package-lock.json").write_text(json.dumps({"packages": {"": {"dependencies": {"@opencode-ai/plugin": "1.19.6"}}}}))
    (cfg / "opencode.json").write_text(json.dumps({
        "autoupdate": False, "share": "disabled", "enabled_providers": ["ollama"], "model": "ollama/muse-glimmer-1.5",
        "provider": {"ollama": {"npm": "@ai-sdk/openai-compatible",
                                "options": {"baseURL": f"http://127.0.0.1:{modelo.server_port}/v1"},
                                "models": {"muse-glimmer-1.5": {}}}}}))
    ws = tmp_path / "ws"
    ws.mkdir()
    env = {k: v for k, v in os.environ.items() if not k.startswith("OPENCODE") and not k.endswith(("_API_KEY", "_TOKEN"))}
    env |= {f"XDG_{k}_HOME": str(tmp_path / v) for k, v in dict(CONFIG="cfg", DATA="d", STATE="s", CACHE="k").items()}
    env |= {"OPENCODE_SERVER_USERNAME": "u", "OPENCODE_SERVER_PASSWORD": "senha"}
    pasta = drive / "opencode-glimmer-colab" / "opencode-data"
    pasta.mkdir(parents=True)
    (pasta / "server.env").write_text("OPENCODE_SERVER_USERNAME=u\nOPENCODE_SERVER_PASSWORD=senha\n", "utf-8")
    vm(drive)
    monkeypatch.setattr(c, "_painel", lambda _: f"http://127.0.0.1:{porta}")
    with open(tmp_path / "log", "w") as log:
        proc = subprocess.Popen([os.environ["OPENCODE_BIN"], "serve", "--hostname", "127.0.0.1", "--port", str(porta)],
                                cwd=ws, env=env, stdout=log, stderr=log)
    try:
        def no_ar():
            try:
                return c._api(c._ler_vm("opencode"), "GET", "/agent") is not None
            except RuntimeError:
                return False
        assert esperar(no_ar, 90)

        sid = c.opencode_enviar(G, "oi")["sessao_id"]
        assert esperar(lambda: c.opencode_situacao(G, sid)["resposta"] == "resposta real")
        assert esperar(lambda: c.opencode_situacao(G, sid)["situacao"] == "parado", 20)

        c.opencode_enviar(G, "LENTO", sessao_id=sid)
        assert esperar(lambda: c.opencode_situacao(G, sid)["situacao"] != "parado", 15)
        with pytest.raises(RuntimeError, match="em andamento"):
            c.opencode_enviar(G, "segundo agente")
        c.opencode_cancelar(G, sid)
        assert esperar(lambda: c.opencode_situacao(G, sid)["situacao"] == "parado", 15)
    finally:
        proc.kill()
        proc.wait(10)
        modelo.shutdown()
