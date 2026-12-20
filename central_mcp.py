# /// script
# requires-python = ">=3.10"
# dependencies = ["mcp>=1.26,<2"]
# ///
"""MCP local (stdio) entre o T3 Code e a Central Colab.

Três níveis, do mais simples ao mais completo:
1. central_estado: lê no Google Drive o estado gravado pelos notebooks. Não executa nada.
2. opencode_*: conversa com o OpenCode da VM pelo painel privado da rede Tailscale.
3. tarefa_*: troca de tarefas por arquivo quando o painel não é permitido. Quem executa é a
   pessoa, rodando uma célula do notebook.

Todo comando leva a geração da VM. Se a VM foi trocada ou perdeu o sinal, ele é recusado.
"""
import base64
import hashlib
import json
import os
from datetime import datetime, timezone
from pathlib import Path
import re
import secrets
import sys
import urllib.error
import urllib.parse
import urllib.request

PASTAS = {"opencode": ("opencode-glimmer-colab", "logs"), "midia": ("midia-av1", "estado")}
AGENTES = ("build", "plan", "nous", "theia", "ergane", "iris", "temis", "mnemosine")
MODELO = {"providerID": "ollama", "modelID": "muse-glimmer-1.5"}
IDADE_MAXIMA_S = 300
MAX_TEXTO = 64000
ID_SESSAO = re.compile(r"ses_[A-Za-z0-9]{1,64}")
ID_TAREFA = re.compile(r"[0-9]{8}-[0-9]{6}-[0-9a-f]{8}")


class _SemRedirecionar(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *_):  # a senha nunca segue para outro endereço
        return None


_http = urllib.request.build_opener(urllib.request.ProxyHandler({}), _SemRedirecionar)


def _agora():
    return datetime.now(timezone.utc)


def _raiz() -> Path:
    ajustes = Path(os.environ["LOCALAPPDATA"]) / "CentralColab" / "ajustes.json"
    try:
        valor = json.loads(ajustes.read_text("utf-8-sig")).get("raiz_drive")
    except (OSError, ValueError, AttributeError):
        valor = None
    if not valor or not Path(valor).is_dir():
        raise RuntimeError("Escolha a pasta do Google Drive na Central Colab e confira se o Drive está aberto.")
    return Path(valor)


def _ler_vm(modo: str) -> dict:
    caminho = _raiz().joinpath(*PASTAS[modo], "vm.json")
    if not caminho.exists():
        return {"situacao": "ausente"}
    try:
        vm = json.loads(caminho.read_text("utf-8"))
        idade = (_agora() - datetime.fromisoformat(vm["atualizacao_utc"].replace("Z", "+00:00"))).total_seconds()
        if vm["modo"] != modo or not vm["geracao_id"]:
            raise ValueError
    except (OSError, ValueError, KeyError, TypeError, AttributeError):
        return {"situacao": "ilegivel"}
    situacao = "encerrada" if vm.get("fase") == "encerrado" else "recente" if idade <= IDADE_MAXIMA_S else "sem_sinal_recente"
    return {"situacao": situacao, "idade_s": max(0, int(idade)), **vm}


def _exigir_vm(geracao_id: str) -> dict:
    vm = _ler_vm("opencode")
    if vm["situacao"] != "recente":
        raise RuntimeError(f"A VM do OpenCode não está dando sinal (situação: {vm['situacao']}). Nada foi enviado.")
    if vm["geracao_id"] != geracao_id:
        raise RuntimeError("Este comando é de outra VM. Chame central_estado e use o geracao_id atual. Nada foi enviado.")
    return vm


def _painel(vm: dict) -> str:
    url = urllib.parse.urlsplit(vm.get("painel_url") or "")
    if url.scheme != "https" or not (url.hostname or "").endswith(".ts.net") or url.username or url.port not in (None, 443):
        raise RuntimeError("O painel privado não está publicado nesta VM. Use tarefa_criar, que funciona pelo Drive.")
    return f"https://{url.hostname}"


def _senha() -> tuple[str, str]:
    arquivo = _raiz() / PASTAS["opencode"][0] / "opencode-data" / "server.env"
    try:
        dados = dict(linha.split("=", 1) for linha in arquivo.read_text("utf-8").splitlines() if "=" in linha)
        return dados["OPENCODE_SERVER_USERNAME"], dados["OPENCODE_SERVER_PASSWORD"]
    except (OSError, KeyError, ValueError):
        raise RuntimeError("Não encontrei a senha do painel no seu Drive. Rode a célula do OpenCode no notebook.") from None


def _api(vm: dict, metodo: str, caminho: str, dados: dict | None = None, timeout: int = 30):
    usuario, senha = _senha()
    pedido = urllib.request.Request(
        _painel(vm) + caminho, method=metodo, data=None if dados is None else json.dumps(dados).encode(),
        headers={"Content-Type": "application/json",
                 "Authorization": "Basic " + base64.b64encode(f"{usuario}:{senha}".encode()).decode()})
    try:
        with _http.open(pedido, timeout=timeout) as resposta:
            corpo = resposta.read()
            return json.loads(corpo) if corpo.strip() else None
    except urllib.error.HTTPError as erro:
        raise RuntimeError(f"O OpenCode respondeu HTTP {erro.code}.") from None
    except (OSError, ValueError) as erro:
        raise RuntimeError(f"Não consegui falar com o painel ({type(erro).__name__}). Confira o Tailscale neste PC.") from None


def _validar_pedido(texto: str, agente: str) -> None:
    if not texto.strip() or len(texto) > MAX_TEXTO:
        raise ValueError(f"Envie entre 1 e {MAX_TEXTO} caracteres.")
    if agente not in AGENTES:
        raise ValueError("Agente desconhecido. Use: " + ", ".join(AGENTES))


def _validar_sessao(sessao_id: str) -> str:
    if not ID_SESSAO.fullmatch(sessao_id):
        raise ValueError("sessao_id inválido.")
    return sessao_id


def _ocupadas(vm: dict) -> dict:
    return {sid: s.get("type") for sid, s in (_api(vm, "GET", "/session/status") or {}).items() if s.get("type") != "idle"}


# ---- nível 1 ----
def central_estado() -> dict:
    """Estado das duas VMs (OpenCode e mídia) gravado pelos notebooks no Google Drive. Não executa nada.

    "ausente" significa que nunca houve sessão. Sem sinal recente não prova que a VM foi desligada.
    """
    return {modo: _ler_vm(modo) for modo in PASTAS}


# ---- nível 2 ----
def opencode_enviar(geracao_id: str, texto: str, agente: str = "build", sessao_id: str = "") -> dict:
    """Envia uma mensagem ao OpenCode da VM e volta na hora. Acompanhe com opencode_situacao.

    geracao_id vem de central_estado. Sem sessao_id, abre uma conversa nova. Recusa se já houver
    um turno em andamento, para dois agentes não escreverem no mesmo workspace.
    """
    _validar_pedido(texto, agente)
    vm = _exigir_vm(geracao_id)
    if ocupadas := _ocupadas(vm):
        raise RuntimeError(f"Já há um turno em andamento ({', '.join(ocupadas)}). Espere ou use opencode_cancelar.")
    sessao = _validar_sessao(sessao_id) if sessao_id else _api(vm, "POST", "/session", {"title": "T3 Code"})["id"]
    _api(vm, "POST", f"/session/{sessao}/prompt_async",
         {"model": MODELO, "agent": agente, "parts": [{"type": "text", "text": texto}]})
    return {"sessao_id": sessao, "geracao_id": geracao_id, "enviado": True}


def opencode_situacao(geracao_id: str, sessao_id: str) -> dict:
    """Diz se o turno terminou e traz a última resposta, as ferramentas usadas e o erro, se houver."""
    vm = _exigir_vm(geracao_id)
    sessao = _validar_sessao(sessao_id)
    estado = _ocupadas(vm).get(sessao, "parado")
    mensagens = _api(vm, "GET", f"/session/{sessao}/message") or []
    # Um turno com ferramentas gera várias mensagens do assistente depois do mesmo pedido.
    turno = []
    for mensagem in reversed(mensagens):
        if mensagem["info"].get("role") == "user":
            break
        turno.insert(0, mensagem)
    partes = [p for m in turno for p in m.get("parts", [])]
    texto = "\n".join(p.get("text", "") for p in partes if p.get("type") == "text").strip()
    return {
        "situacao": estado,
        "resposta": texto[-16000:],
        "cortada": len(texto) > 16000,
        "ferramentas": [{"nome": p.get("tool"), "estado": (p.get("state") or {}).get("status")}
                        for p in partes if p.get("type") == "tool"],
        "erro": next((m["info"]["error"].get("name") for m in reversed(turno) if m["info"].get("error")), None),
    }


def opencode_cancelar(geracao_id: str, sessao_id: str) -> dict:
    """Interrompe o turno em andamento dessa conversa. O que já foi gravado em arquivo permanece."""
    vm = _exigir_vm(geracao_id)
    _api(vm, "POST", f"/session/{_validar_sessao(sessao_id)}/abort", {})
    return {"cancelamento_enviado": True, "situacao": _ocupadas(vm).get(sessao_id, "parado")}


# ---- nível 3 ----
def _pasta_tarefas() -> Path:
    return _raiz() / PASTAS["opencode"][0] / "tarefas"


def _hash(dados: dict) -> str:
    return hashlib.sha256(json.dumps(dados, ensure_ascii=False, sort_keys=True).encode()).hexdigest()


def _gravar_novo(caminho: Path, dados: dict) -> None:
    caminho.parent.mkdir(parents=True, exist_ok=True)
    tmp = caminho.with_name(f".{caminho.name}.{secrets.token_hex(4)}.tmp")
    tmp.write_text(json.dumps(dados, ensure_ascii=False, indent=2), "utf-8")
    os.replace(tmp, caminho)


def tarefa_criar(texto: str, agente: str = "build") -> dict:
    """Grava uma tarefa no Drive para a pessoa executar no notebook. Nada roda sozinho.

    Peça à pessoa para rodar a célula "Executar tarefa do PC" com o tarefa_id devolvido.
    """
    _validar_pedido(texto, agente)
    tarefa = {"id": f"{_agora():%Y%m%d-%H%M%S}-{secrets.token_hex(4)}", "criada_utc": _agora().isoformat(timespec="seconds"),
              "agente": agente, "texto": texto}
    _gravar_novo(_pasta_tarefas() / f"{tarefa['id']}.pedido.json", tarefa | {"sha256": _hash(tarefa)})
    return {"tarefa_id": tarefa["id"], "proximo_passo": "Rodar no notebook a célula Executar tarefa do PC com este id."}


def tarefa_resultado(tarefa_id: str) -> dict:
    """Lê o resultado de uma tarefa executada no notebook e confere se ele responde ao mesmo pedido."""
    if not ID_TAREFA.fullmatch(tarefa_id):
        raise ValueError("tarefa_id inválido.")
    pasta = _pasta_tarefas()
    try:
        pedido = json.loads((pasta / f"{tarefa_id}.pedido.json").read_text("utf-8"))
    except (OSError, ValueError):
        raise RuntimeError("Não encontrei essa tarefa no Drive.") from None
    arquivo = pasta / f"{tarefa_id}.resultado.json"
    if not arquivo.exists():
        return {"situacao": "aguardando", "detalhe": "Ainda não há resultado no Drive deste PC."}
    try:
        resultado = json.loads(arquivo.read_text("utf-8"))
        confere = resultado.pop("sha256") == _hash(resultado) and resultado["pedido_sha256"] == pedido["sha256"]
    except (OSError, ValueError, KeyError, AttributeError):
        return {"situacao": "ilegivel", "detalhe": "O resultado ainda pode estar sendo sincronizado."}
    return {"situacao": "falhou" if "erro" in resultado else "concluida", **resultado} if confere else {
        "situacao": "rejeitada", "detalhe": "O resultado não corresponde a este pedido e foi ignorado."}


FERRAMENTAS = (central_estado, opencode_enviar, opencode_situacao, opencode_cancelar, tarefa_criar, tarefa_resultado)

if __name__ == "__main__":
    from mcp.server.fastmcp import FastMCP

    servidor = FastMCP("Central Colab")
    for ferramenta in FERRAMENTAS:
        servidor.tool()(ferramenta)
    if sys.argv[1:] == ["--conferir"]:  # usado pela Central Colab; não executa nada na VM
        try:
            estado, aviso = central_estado(), None
        except RuntimeError as erro:
            estado, aviso = None, str(erro)
        print(json.dumps({"ferramentas": [f.__name__ for f in FERRAMENTAS], "estado": estado, "aviso": aviso}))
    else:
        servidor.run()
