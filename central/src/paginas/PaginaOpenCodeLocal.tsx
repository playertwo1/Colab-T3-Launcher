import { useCallback, useEffect, useState } from 'react';
import { Bot, Check, Copy, LoaderCircle, PlugZap, Send, Settings } from 'lucide-react';
import { Aviso } from '../components/Aviso';
import { EstadoIndicador } from '../components/EstadoIndicador';
import { Botao } from '../components/ui/button';
import { configurarOpenCode, sondarPortaVm, testarModeloVm } from '../lib/controle-vm';
import type { ResultadoTesteModelo, SondaPorta } from '../lib/contratos-controle-vm';
import {
  COMANDO_LISTAR_MODELOS,
  COMANDO_TESTAR_OPENCODE,
  ENDPOINT_LOCAL_PADRAO,
  MODELO_PADRAO_MVP,
  SNIPPET_OPENCODE_JSON,
  modeloPreferidoDaSonda,
  resumoDaPorta,
} from './estado-opencode-local';

function mensagemDe(erro: unknown, padrao: string): string {
  return erro instanceof Error && erro.message.trim() !== '' ? erro.message : padrao;
}

function BlocoCopia({
  titulo,
  conteudo,
  copiado,
  onCopiar,
}: {
  titulo: string;
  conteudo: string;
  copiado: boolean;
  onCopiar: () => void;
}) {
  return (
    <div className="space-y-2 rounded-lg border border-borda bg-superficie p-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h3 className="text-sm font-medium">{titulo}</h3>
        <Botao variante="fantasma" onClick={onCopiar}>
          {copiado ? <Check aria-hidden="true" className="size-4 text-ok" /> : <Copy aria-hidden="true" className="size-4" />}
          {copiado ? 'Copiado' : 'Copiar'}
        </Botao>
      </div>
      <pre className="overflow-x-auto rounded-md border border-borda bg-fundo p-3 font-mono text-xs text-texto">
        <code>{conteudo}</code>
      </pre>
    </div>
  );
}

/**
 * Página OpenCode e T3 Code do MVP: testa a porta SSH local (`127.0.0.1:18100`), envia um prompt
 * rápido de validação, configura o OpenCode CLI automaticamente e oferece snippets para o T3 Code.
 */
export function PaginaOpenCodeLocal() {
  const [sonda, setSonda] = useState<SondaPorta | null>(null);
  const [sondando, setSondando] = useState(false);
  const [testandoModelo, setTestandoModelo] = useState(false);
  const [resultadoModelo, setResultadoModelo] = useState<ResultadoTesteModelo | null>(null);
  const [configurando, setConfigurando] = useState(false);
  const [aviso, setAviso] = useState<{ nivel: 'ok' | 'erro'; texto: string } | null>(null);
  const [copiadoId, setCopiadoId] = useState<string | null>(null);

  const copiar = useCallback((id: string, texto: string) => {
    void navigator.clipboard
      ?.writeText(texto)
      .then(() => {
        setCopiadoId(id);
        window.setTimeout(() => setCopiadoId((atual) => (atual === id ? null : atual)), 1800);
      })
      .catch(() => setAviso({ nivel: 'erro', texto: 'Não foi possível copiar para a área de transferência.' }));
  }, []);

  const verificarPorta = useCallback(async () => {
    setSondando(true);
    setAviso(null);
    try {
      setSonda(await sondarPortaVm());
    } catch (erro: unknown) {
      setAviso({ nivel: 'erro', texto: mensagemDe(erro, 'Não foi possível testar a porta local.') });
    } finally {
      setSondando(false);
    }
  }, []);

  const testarModelo = useCallback(async () => {
    setTestandoModelo(true);
    setAviso(null);
    try {
      const modelo = modeloPreferidoDaSonda(sonda);
      setResultadoModelo(await testarModeloVm(modelo));
    } catch (erro: unknown) {
      setAviso({ nivel: 'erro', texto: mensagemDe(erro, 'Não foi possível testar o modelo.') });
    } finally {
      setTestandoModelo(false);
    }
  }, [sonda]);

  const configurar = useCallback(async () => {
    setConfigurando(true);
    setAviso(null);
    try {
      await configurarOpenCode();
      setAviso({
        nivel: 'ok',
        texto: 'Configurador do OpenCode aberto no PowerShell 7. Conclua a janela e atualize o T3 Code.',
      });
    } catch (erro: unknown) {
      setAviso({ nivel: 'erro', texto: mensagemDe(erro, 'Não foi possível abrir o configurador do OpenCode.') });
    } finally {
      setConfigurando(false);
    }
  }, []);

  useEffect(() => {
    void verificarPorta();
  }, [verificarPorta]);

  const statusPorta = resumoDaPorta(sonda);

  return (
    <section aria-labelledby="titulo-opencode-t3" className="space-y-5">
      <header>
        <h1 id="titulo-opencode-t3" className="text-2xl font-semibold">
          OpenCode e T3 Code
        </h1>
        <p className="mt-1 text-sm text-texto-suave">
          Teste a ponte local em <code>{ENDPOINT_LOCAL_PADRAO}</code>, configure o OpenCode e use o modelo no T3 Code
        </p>
      </header>

      {aviso && (
        <Aviso nivel={aviso.nivel} papel={aviso.nivel === 'erro' ? 'alert' : 'status'}>
          {aviso.texto}
        </Aviso>
      )}

      <div className="grid gap-4 md:grid-cols-2">
        <section aria-labelledby="titulo-teste-porta" className="space-y-3 rounded-lg border border-borda bg-superficie p-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 id="titulo-teste-porta" className="flex items-center gap-2 text-base font-semibold">
              <PlugZap aria-hidden="true" className="size-4" />
              Porta local SSH (18100)
            </h2>
            <EstadoIndicador estado={statusPorta.nivel} rotulo={statusPorta.rotulo} />
          </div>
          <p className="text-sm text-texto-suave">
            {sonda ? sonda.detalhe : 'Clique abaixo para checar se o túnel SSH está encaminhando a API do Ollama.'}
          </p>
          {sonda && sonda.modelos.length > 0 && (
            <div className="text-sm">
              <p className="text-texto-suave">Modelos expostos:</p>
              <ul className="mt-1 list-disc pl-5 font-mono text-xs">
                {sonda.modelos.map((modelo) => (
                  <li key={modelo}>{modelo}</li>
                ))}
              </ul>
            </div>
          )}
          <div className="flex flex-wrap gap-2">
            <Botao variante="fantasma" disabled={sondando} onClick={() => void verificarPorta()}>
              {sondando ? (
                <LoaderCircle aria-hidden="true" className="size-4 motion-safe:animate-spin" />
              ) : (
                <PlugZap aria-hidden="true" className="size-4" />
              )}
              {sondando ? 'Testando…' : 'Testar porta'}
            </Botao>
            <Botao disabled={testandoModelo} onClick={() => void testarModelo()}>
              {testandoModelo ? (
                <LoaderCircle aria-hidden="true" className="size-4 motion-safe:animate-spin" />
              ) : (
                <Send aria-hidden="true" className="size-4" />
              )}
              {testandoModelo ? 'Enviando…' : 'Testar resposta do modelo'}
            </Botao>
          </div>
        </section>

        <section aria-labelledby="titulo-teste-modelo" className="space-y-3 rounded-lg border border-borda bg-superficie p-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 id="titulo-teste-modelo" className="flex items-center gap-2 text-base font-semibold">
              <Bot aria-hidden="true" className="size-4" />
              Resposta do modelo
            </h2>
            {resultadoModelo && (
              <EstadoIndicador
                estado={resultadoModelo.sucesso ? 'ok' : 'erro'}
                rotulo={
                  resultadoModelo.sucesso
                    ? resultadoModelo.latenciaMs !== null
                      ? `OK · ${resultadoModelo.latenciaMs} ms`
                      : 'OK'
                    : 'Falhou'
                }
              />
            )}
          </div>
          {resultadoModelo ? (
            <div className="space-y-2 text-sm">
              <p className="text-texto-suave">{resultadoModelo.detalhe}</p>
              <p className="font-mono text-xs text-texto-suave">Modelo: {resultadoModelo.modelo}</p>
              {resultadoModelo.resposta && (
                <p className="rounded-md border border-borda bg-fundo p-2 font-mono text-xs">{resultadoModelo.resposta}</p>
              )}
            </div>
          ) : (
            <p className="text-sm text-texto-suave">
              Envia um prompt curto (&quot;Responda apenas: OK.&quot;) para <code>{modeloPreferidoDaSonda(sonda)}</code> via{' '}
              <code>/v1/chat/completions</code>.
            </p>
          )}
          <div className="pt-1">
            <Botao variante="fantasma" disabled={configurando} onClick={() => void configurar()}>
              <Settings aria-hidden="true" className="size-4" />
              {configurando ? 'Abrindo…' : 'Configurar OpenCode automaticamente'}
            </Botao>
          </div>
        </section>
      </div>

      <section aria-labelledby="titulo-passos-t3" className="space-y-2 rounded-lg border border-borda bg-superficie p-4">
        <h2 id="titulo-passos-t3" className="text-base font-semibold">
          Como usar no T3 Code
        </h2>
        <ol className="list-decimal space-y-1 pl-5 text-sm text-texto-suave">
          <li>Deixe a VM ligada e a porta 18100 aberta no Painel da VM.</li>
          <li>
            Rode <strong>Configurar OpenCode automaticamente</strong> acima (ou mescle o trecho JSON abaixo no seu{' '}
            <code>opencode.json</code> global).
          </li>
          <li>
            No T3 Code, abra <strong>Settings &gt; Providers &gt; OpenCode</strong>, deixe <strong>Server URL</strong> vazio e atualize o provedor.
          </li>
          <li>
            Em uma conversa nova, escolha o modelo <code>ollama/{MODELO_PADRAO_MVP}</code> (Gemma 4 26B Q4 / L4 32K).
          </li>
        </ol>
      </section>

      <div className="space-y-3">
        <BlocoCopia
          titulo="1. Listar modelos reconhecidos pelo OpenCode CLI"
          conteudo={COMANDO_LISTAR_MODELOS}
          copiado={copiadoId === 'models'}
          onCopiar={() => copiar('models', COMANDO_LISTAR_MODELOS)}
        />
        <BlocoCopia
          titulo="2. Testar conversa rápida pelo terminal"
          conteudo={COMANDO_TESTAR_OPENCODE}
          copiado={copiadoId === 'run'}
          onCopiar={() => copiar('run', COMANDO_TESTAR_OPENCODE)}
        />
        <BlocoCopia
          titulo="3. Bloco manual para opencode.json"
          conteudo={SNIPPET_OPENCODE_JSON}
          copiado={copiadoId === 'json'}
          onCopiar={() => copiar('json', SNIPPET_OPENCODE_JSON)}
        />
      </div>
    </section>
  );
}
