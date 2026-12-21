import { useCallback, useEffect, useReducer, useRef } from 'react';
import { Copy, LoaderCircle, Play, Square } from 'lucide-react';
import { Aviso } from '../components/Aviso';
import { ErroAcao } from '../components/ErroAcao';
import { ListaEstado } from '../components/ListaEstado';
import { Botao } from '../components/ui/button';
import { cancelarTestePonteT3Code, consultarInfoT3Code, copiarTextoT3Code, testarPonteT3Code } from '../lib/t3code';
import { TEXTO_AINDA_NAO_VERIFICADO } from './estado-vm';
import {
  ESTADO_INICIAL_T3CODE,
  motivoArgumentosIndisponivelT3,
  motivoTesteIndisponivelT3,
  podeCancelarT3,
  podeCopiarArgumentosT3,
  podeCopiarComandoT3,
  podeTestarT3,
  reduzirT3Code,
  SUBTITULO_T3_CODE,
  TEXTO_CONFIGURACAO_AGUARDANDO,
  TEXTO_INSTRUCAO_T3,
  TEXTO_NOTA_ESCOPO_T3,
  TEXTO_CANCELAR_FALHOU,
  TEXTO_TESTANDO_T3,
} from './estado-t3code';

function mensagemDe(erro: unknown, padrao: string): string {
  return erro instanceof Error && erro.message.trim() !== '' ? erro.message : padrao;
}

interface PropsCampoCopia {
  id: string;
  rotulo: string;
  valor: string;
  textoBotao: string;
  desabilitado: boolean;
  motivo: string | null;
  aoCopiar: () => void;
}

/** Texto que a pessoa pode copiar. Fica visível e selecionável mesmo quando a cópia falha. */
function CampoCopia({ id, rotulo, valor, textoBotao, desabilitado, motivo, aoCopiar }: PropsCampoCopia) {
  return (
    <div className="space-y-2 rounded-lg border border-borda bg-superficie p-4">
      <p id={`rotulo-${id}`} className="text-sm text-texto-suave">
        {rotulo}
      </p>
      <code aria-labelledby={`rotulo-${id}`} className="block select-all break-all text-sm text-texto">
        {valor}
      </code>
      <Botao
        variante="fantasma"
        onClick={aoCopiar}
        disabled={desabilitado}
        aria-describedby={motivo ? `motivo-${id}` : undefined}
      >
        <Copy aria-hidden="true" className="size-4" />
        {textoBotao}
      </Botao>
      {motivo && (
        <p id={`motivo-${id}`} className="text-xs text-texto-suave">
          {motivo}
        </p>
      )}
    </div>
  );
}

/**
 * T3 Code: copia o comando e os argumentos para o T3 Code e testa a ponte deste PC (`uv run --script
 * central_mcp.py --conferir`). Nada roda antes de o usuário clicar. Uma operação por vez, sem clique duplo.
 */
export function PaginaT3Code() {
  const [estado, despachar] = useReducer(reduzirT3Code, ESTADO_INICIAL_T3CODE);
  const iniciadoRef = useRef(false);
  // Trava síncrona: dois cliques antes do re-render não disparam dois testes.
  const ocupadoRef = useRef(false);
  const cancelandoRef = useRef(false);
  const testandoRef = useRef(false);

  const lerConfiguracao = useCallback(async () => {
    if (ocupadoRef.current) {
      return;
    }
    ocupadoRef.current = true;
    despachar({ tipo: 'iniciou', operacao: 'info' });
    try {
      despachar({ tipo: 'infoLida', info: await consultarInfoT3Code() });
    } catch (erro: unknown) {
      despachar({ tipo: 'infoFalhou', mensagem: mensagemDe(erro, 'Não foi possível ler a configuração do T3 Code. Tente de novo.') });
    } finally {
      ocupadoRef.current = false;
      despachar({ tipo: 'terminou' });
    }
  }, []);

  const testar = useCallback(async () => {
    if (ocupadoRef.current || !podeTestarT3(estado)) {
      return;
    }
    ocupadoRef.current = true;
    testandoRef.current = true;
    cancelandoRef.current = false;
    despachar({ tipo: 'iniciou', operacao: 'testar' });
    try {
      despachar({ tipo: 'testeConcluido', desfecho: await testarPonteT3Code() });
    } catch (erro: unknown) {
      despachar({ tipo: 'testeFalhou', mensagem: mensagemDe(erro, 'Não foi possível testar a ponte. Tente de novo.') });
    } finally {
      ocupadoRef.current = false;
      testandoRef.current = false;
      cancelandoRef.current = false;
      despachar({ tipo: 'terminou' });
    }
  }, [estado]);

  const cancelar = useCallback(async () => {
    // Cancelar não usa a trava do teste: ela é justamente o que está em curso. Repetir é inofensivo.
    if (cancelandoRef.current || !podeCancelarT3(estado)) {
      return;
    }
    cancelandoRef.current = true;
    try {
      await cancelarTestePonteT3Code();
    } catch {
      cancelandoRef.current = false;
      despachar({ tipo: 'avisoErro', texto: TEXTO_CANCELAR_FALHOU });
    }
  }, [estado]);

  const copiar = useCallback(async (alvo: 'comando' | 'argumentos', texto: string) => {
    try {
      await copiarTextoT3Code(texto);
      despachar({ tipo: 'copiou', alvo });
    } catch {
      despachar({ tipo: 'copiaFalhou', alvo });
    }
  }, []);

  // Ao abrir: só lê a configuração (launcher, comando e argumentos). Nenhum teste roda sozinho.
  useEffect(() => {
    if (!iniciadoRef.current) {
      iniciadoRef.current = true;
      void lerConfiguracao();
    }
  }, [lerConfiguracao]);

  // Sair da página cancela o teste em curso, como o `Dispose` do WPF. O cancelamento é do Rust,
  // então a vaga do teste volta sozinha quando a execução termina.
  useEffect(
    () => () => {
      if (testandoRef.current) {
        void cancelarTestePonteT3Code().catch(() => undefined);
      }
    },
    [],
  );

  const ocupado = estado.operacao !== null;
  const testando = estado.operacao === 'testar';
  const info = estado.info;
  const motivoTeste = motivoTesteIndisponivelT3(estado);
  const motivoArgumentos = motivoArgumentosIndisponivelT3(estado);
  const linhasResumo = [
    { rotulo: 'Resultado', valor: estado.resumo.texto, estado: estado.resumo.estado },
    {
      rotulo: 'Ferramentas da ponte',
      valor: estado.ferramentas === null ? TEXTO_AINDA_NAO_VERIFICADO : String(estado.ferramentas),
      estado: estado.ferramentas === null ? ('desconhecido' as const) : ('ok' as const),
    },
  ];

  return (
    <section aria-labelledby="titulo-t3code" aria-busy={ocupado || undefined} className="space-y-5">
      <header>
        <h1 id="titulo-t3code" className="text-2xl font-semibold">
          T3 Code
        </h1>
        <p className="mt-1 text-sm text-texto-suave">{SUBTITULO_T3_CODE}</p>
        <p className="mt-1 text-xs text-texto-suave">{TEXTO_NOTA_ESCOPO_T3}</p>
      </header>

      {estado.erroInfo && (
        <ErroAcao
          titulo="Não foi possível ler a configuração do T3 Code."
          mensagem={estado.erroInfo}
          ocupado={ocupado}
          onTentar={() => void lerConfiguracao()}
        />
      )}

      <section aria-labelledby="titulo-configurar-t3" className="space-y-3">
        <h2 id="titulo-configurar-t3" className="text-base font-semibold">
          Configurar no T3 Code
        </h2>
        <p className="text-sm text-texto-suave">{TEXTO_INSTRUCAO_T3}</p>
        {info?.aviso && <Aviso nivel="atencao">{info.aviso.texto}</Aviso>}
        <div className="grid gap-3 md:grid-cols-2">
          <CampoCopia
            id="comando"
            rotulo="Comando"
            valor={info ? info.comando : TEXTO_CONFIGURACAO_AGUARDANDO}
            textoBotao="Copiar comando"
            desabilitado={!podeCopiarComandoT3(estado)}
            motivo={info ? null : TEXTO_CONFIGURACAO_AGUARDANDO}
            aoCopiar={() => void copiar('comando', info?.comando ?? '')}
          />
          <CampoCopia
            id="argumentos"
            rotulo="Argumentos"
            valor={info?.argumentos ?? TEXTO_CONFIGURACAO_AGUARDANDO}
            textoBotao="Copiar argumentos"
            desabilitado={!podeCopiarArgumentosT3(estado)}
            motivo={motivoArgumentos}
            aoCopiar={() => void copiar('argumentos', info?.argumentos ?? '')}
          />
        </div>
      </section>

      <section aria-labelledby="titulo-teste-t3" className="space-y-3">
        <h2 id="titulo-teste-t3" className="text-base font-semibold">
          Teste da ponte
        </h2>
        <div className="flex flex-wrap items-center gap-3">
          <Botao
            onClick={() => void testar()}
            disabled={!podeTestarT3(estado)}
            aria-busy={testando || undefined}
            aria-describedby={motivoTeste ? 'motivo-teste-t3' : undefined}
          >
            {testando ? (
              <LoaderCircle aria-hidden="true" className="size-4 motion-safe:animate-spin" />
            ) : (
              <Play aria-hidden="true" className="size-4" />
            )}
            {testando ? 'Testando…' : 'Testar conexão'}
          </Botao>
          <Botao variante="fantasma" onClick={() => void cancelar()} disabled={!podeCancelarT3(estado)}>
            <Square aria-hidden="true" className="size-4" />
            Cancelar teste
          </Botao>
        </div>
        {motivoTeste && (
          <p id="motivo-teste-t3" className="text-xs text-texto-suave">
            {motivoTeste}
          </p>
        )}

        {testando && <Aviso nivel="info">{TEXTO_TESTANDO_T3}</Aviso>}
        {estado.erroTeste && (
          <ErroAcao
            titulo="Não foi possível testar a ponte."
            mensagem={estado.erroTeste}
            ocupado={ocupado}
            onTentar={() => void testar()}
          />
        )}
        {estado.aviso && (
          <Aviso nivel={estado.aviso.nivel} papel={estado.aviso.nivel === 'erro' ? 'alert' : 'status'}>
            {estado.aviso.texto}
          </Aviso>
        )}
      </section>

      <section aria-labelledby="titulo-resumo-t3" className="space-y-3">
        <h2 id="titulo-resumo-t3" className="text-base font-semibold">
          Resumo
        </h2>
        <ListaEstado linhas={linhasResumo} />
      </section>

      <section aria-labelledby="titulo-formas-t3" className="space-y-3">
        <h2 id="titulo-formas-t3" className="text-base font-semibold">
          Formas de uso
        </h2>
        <ListaEstado linhas={estado.formas.map((forma) => ({ rotulo: forma.rotulo, valor: forma.valor, estado: forma.estado }))} />
      </section>
    </section>
  );
}
