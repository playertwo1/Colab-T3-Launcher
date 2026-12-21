import { useCallback, useEffect, useReducer, useRef } from 'react';
import { ExternalLink, LoaderCircle, Play, RefreshCw, Search, Square, RotateCcw } from 'lucide-react';
import { Aviso } from '../components/Aviso';
import { Dialogo } from '../components/Dialogo';
import { ErroAcao } from '../components/ErroAcao';
import { EstadoIndicador } from '../components/EstadoIndicador';
import { Botao } from '../components/ui/button';
import { abrirNotebook, cancelarTroca, conferirSessoes, estadoSessao, iniciarTroca, ouvirEventosTroca, retomarTroca } from '../lib/sessao';
import type { CartaoModalidade, Modalidade, PassoTroca } from '../lib/contratos-sessao';
import { ErroComando } from '../lib/comando';
import { useNavegacao } from '../estado/navegacao';
import {
  ESTADO_INICIAL_SESSAO,
  instrucaoDaResposta,
  instrucaoIniciarTroca,
  instrucaoRetomarTroca,
  motivoCartao,
  nivelDaFaixa,
  ocupadaSessao,
  podeAbrirCartao,
  podeCancelarTroca,
  podeIniciarTroca,
  podeRetomarTroca,
  precisaConfigurarDrive,
  reduzirSessao,
  resumoTrocaVisivel,
  TEXTO_CONFERENCIA_DEMORA,
  TEXTO_NAVEGADOR_MENSAGEM,
  TEXTO_NAVEGADOR_NAO,
  TEXTO_NAVEGADOR_SIM,
  TEXTO_NAVEGADOR_TITULO,
  textoIniciarTroca,
  type DialogoSessao,
  type IntencaoSessao,
  type InstrucaoSessao,
} from './estado-sessao';

const MENSAGEM_ESTADO = 'Não consegui atualizar o estado da sessão.';
const MENSAGEM_EVENTO = 'Não foi possível acompanhar a troca em tempo real. Atualize a página para ver o andamento.';
const TEXTO_NOTA_SESSAO = 'Uma VM por vez. Abrir o notebook não inicia a VM; você executa as células no navegador.';

function mensagemDe(erro: unknown, padrao: string): string {
  return erro instanceof ErroComando || erro instanceof Error ? erro.message : padrao;
}

function rotuloOperacao(intencao: IntencaoSessao): string {
  switch (intencao.tipo) {
    case 'atualizar':
      return 'Atualizando…';
    case 'conferir':
      return 'Conferindo…';
    case 'abrir':
      return 'Abrindo notebook…';
    case 'iniciarTroca':
      return 'Iniciando troca…';
    case 'retomarTroca':
      return 'Retomando troca…';
    case 'cancelarTroca':
      return 'Cancelando…';
  }
}

/** Página Sessão: cartões das duas VMs, conferência no Colab, abrir notebook e troca assistida. */
export function PaginaSessao() {
  const [estado, despachar] = useReducer(reduzirSessao, ESTADO_INICIAL_SESSAO);
  const iniciadoRef = useRef(false);
  // Trava síncrona: dois cliques antes do re-render não disparam duas operações.
  const ocupadoRef = useRef(false);
  const irPara = useNavegacao((navegacao) => navegacao.selecionar);

  const recarregar = useCallback(async () => {
    despachar({ tipo: 'estado', sessao: await estadoSessao() });
  }, []);

  /** Roda uma operação com trava: aborta se outra já estiver em curso e devolve o erro para a faixa. */
  const operar = useCallback(async (intencao: IntencaoSessao, tarefa: () => Promise<void>, manterTrava = false) => {
    if (ocupadoRef.current) {
      return;
    }
    ocupadoRef.current = true;
    despachar({ tipo: 'iniciou', intencao });
    try {
      await tarefa();
    } catch (erro: unknown) {
      despachar({ tipo: 'erro', erro: { mensagem: mensagemDe(erro, MENSAGEM_ESTADO), intencao } });
      return;
    } finally {
      ocupadoRef.current = false;
    }
    if (!manterTrava) {
      despachar({ tipo: 'terminou' });
    }
  }, []);

  const abrir = useCallback(
    (modalidade: Modalidade, confirmado: boolean) =>
      operar({ tipo: 'abrir', modalidade }, async () => {
        const resultado = await abrirNotebook(modalidade, confirmado);
        if (resultado.resultado === 'confirmacaoNecessaria' && resultado.confirmacao !== null) {
          despachar({
            tipo: 'dialogo',
            dialogo: { tipo: 'confirmarAbrir', modalidade, confirmacao: resultado.confirmacao },
          });
          return;
        }
        despachar({ tipo: 'abriu', resultado });
      }),
    [operar],
  );

  /** Executa a instrução decidida pelo estado puro (`estado-sessao.ts`). */
  const executarInstrucao = useCallback(
    (instrucao: InstrucaoSessao) => {
      switch (instrucao.tipo) {
        case 'dialogo':
          despachar({ tipo: 'dialogo', dialogo: instrucao.dialogo });
          return;
        case 'abrir':
          void abrir(instrucao.modalidade, instrucao.confirmado);
          return;
        case 'iniciarTroca':
          void operar(
            { tipo: 'iniciarTroca' },
            () => iniciarTroca(instrucao.destino).then(() => undefined),
            true,
          );
          return;
        case 'retomarTroca':
          void operar(
            { tipo: 'retomarTroca' },
            () => retomarTroca(instrucao.confirmacaoNavegador).then(() => undefined),
            true,
          );
          return;
      }
    },
    [abrir, operar],
  );

  /** Repete a ação pelo caminho certo (troca e abrir voltam a pedir confirmação quando for o caso). */
  const executar = useCallback(
    (intencao: IntencaoSessao) => {
      switch (intencao.tipo) {
        case 'atualizar':
          return operar(intencao, recarregar);
        case 'conferir':
          return operar(intencao, async () => {
            despachar({ tipo: 'conferencia', conferencia: await conferirSessoes() });
          });
        case 'abrir':
          return abrir(intencao.modalidade, false);
        case 'iniciarTroca': {
          const instrucao = instrucaoIniciarTroca(estado);
          return instrucao && executarInstrucao(instrucao);
        }
        case 'retomarTroca':
          return executarInstrucao(instrucaoRetomarTroca(estado));
        case 'cancelarTroca':
          return operar(intencao, async () => {
            const cancelamento = await cancelarTroca();
            despachar({ tipo: 'troca', troca: cancelamento.troca });
            despachar({ tipo: 'aviso', aviso: cancelamento.aviso });
          });
      }
    },
    [abrir, estado, executarInstrucao, operar, recarregar],
  );

  /** Resposta do diálogo de confirmação. Cancelar (Esc, "Voltar") nunca chama comando de troca. */
  const fecharDialogo = useCallback(() => {
    const dialogo = estado.dialogo;
    despachar({ tipo: 'dialogo', dialogo: null });
    if (dialogo?.tipo === 'confirmarAbrir') {
      despachar({
        tipo: 'aviso',
        aviso: { nivel: 'desconhecido', texto: dialogo.confirmacao.avisoSeCancelar },
      });
    }
  }, [estado.dialogo]);

  const responderDialogo = useCallback(
    (dialogo: DialogoSessao, resposta?: boolean) => {
      despachar({ tipo: 'dialogo', dialogo: null });
      executarInstrucao(instrucaoDaResposta(dialogo, resposta));
    },
    [executarInstrucao],
  );

  // Carrega o estado ao abrir (uma vez) e acompanha o evento da troca enquanto a página estiver montada.
  useEffect(() => {
    if (!iniciadoRef.current) {
      iniciadoRef.current = true;
      void operar({ tipo: 'atualizar' }, recarregar);
    }
  }, [operar, recarregar]);

  useEffect(() => {
    let ativo = true;
    const inscricao = ouvirEventosTroca(
      (evento) => {
        if (!ativo) {
          return;
        }
        if (evento.tipo === 'progresso') {
          despachar({ tipo: 'troca', troca: evento.troca });
        } else if (evento.tipo === 'terminou') {
          if (evento.troca !== null) {
            despachar({ tipo: 'troca', troca: evento.troca });
          }
          despachar({ tipo: 'aviso', aviso: evento.aviso });
          despachar({ tipo: 'terminouTroca' });
          void recarregar();
        }
      },
      () => despachar({ tipo: 'aviso', aviso: { nivel: 'erro', texto: MENSAGEM_EVENTO } }),
    );
    inscricao.catch(() => despachar({ tipo: 'aviso', aviso: { nivel: 'erro', texto: MENSAGEM_EVENTO } }));
    return () => {
      ativo = false;
      void inscricao.then((remover) => remover()).catch(() => undefined);
    };
  }, [recarregar]);

  const { sessao, operacao, conferencia, erro, troca, dialogo, direcao } = estado;
  const ocupada = ocupadaSessao(estado);
  const avisoVisivel = estado.aviso ?? sessao?.aviso ?? null;
  const cartoes = sessao?.cartoes ?? [];
  const direcoes = sessao?.direcoes ?? [];
  const passos: PassoTroca[] = troca?.passos ?? sessao?.passos ?? [];
  const semDrive = precisaConfigurarDrive(sessao);

  return (
    <section aria-labelledby="titulo-sessao" aria-busy={ocupada || undefined} className="space-y-5">
      <header>
        <h1 id="titulo-sessao" className="text-2xl font-semibold">
          Escolher uma VM
        </h1>
        <p className="mt-1 text-sm text-texto-suave">Use uma VM por vez. Abra o notebook ou faça a troca assistida.</p>
        <p className="mt-1 text-xs text-texto-suave">{TEXTO_NOTA_SESSAO}</p>
      </header>

      {erro && (
        <ErroAcao
          titulo="Não foi possível concluir a ação na sessão."
          mensagem={erro.mensagem}
          ocupado={ocupada}
          onTentar={() => executar(erro.intencao)}
        />
      )}

      {semDrive ? (
        <Aviso
          nivel={avisoVisivel ? nivelDaFaixa(avisoVisivel.nivel) : 'atencao'}
          acao={{ rotulo: 'Configurar o Google Drive', aoAcionar: () => irPara('google-drive') }}
        >
          {/* Sem a pasta do Drive nada abre nem troca: o botão leva até onde ela se configura. */}
          {avisoVisivel?.texto ?? 'Configure a pasta do Google Drive.'}
        </Aviso>
      ) : (
        avisoVisivel && <Aviso nivel={nivelDaFaixa(avisoVisivel.nivel)} papel="status">{avisoVisivel.texto}</Aviso>
      )}

      <div className="flex flex-wrap items-center gap-3">
        <Botao onClick={() => executar({ tipo: 'atualizar' })} disabled={ocupada}>
          <RefreshCw aria-hidden="true" className="size-4" />
          Atualizar
        </Botao>
        <Botao variante="fantasma" onClick={() => executar({ tipo: 'conferir' })} disabled={ocupada} aria-describedby="nota-conferir">
          <Search aria-hidden="true" className="size-4" />
          Conferir sessões no Colab
        </Botao>
        {/* Andamento na própria fileira de botões: aparece sem empurrar o conteúdo da página. */}
        <p role="status" aria-live="polite" className="flex min-h-5 items-center gap-2 text-sm">
          {operacao !== null && (
            <>
              <LoaderCircle aria-hidden="true" className="size-4 shrink-0 motion-safe:animate-spin text-andamento" />
              <span>{rotuloOperacao(operacao)}</span>
            </>
          )}
        </p>
      </div>
      <p id="nota-conferir" className="text-xs text-texto-suave">
        {TEXTO_CONFERENCIA_DEMORA}
      </p>

      {conferencia && (
        <section aria-labelledby="titulo-conferencia" className="space-y-2 rounded-lg border border-borda bg-superficie p-4">
          <h2 id="titulo-conferencia" className="text-base font-semibold">
            {conferencia.titulo}
          </h2>
          <EstadoIndicador estado={conferencia.nivel} />
          <p className="text-sm text-texto-suave">{conferencia.detalhe}</p>
          {conferencia.sessoes.length > 0 && (
            <ul className="space-y-1 text-sm">
              {conferencia.sessoes.map((sessaoColab) => (
                <li key={`${sessaoColab.nome}-${sessaoColab.endpoint}`} className="break-words">
                  {sessaoColab.nome} • {sessaoColab.hardware} • {sessaoColab.variant}
                  {sessaoColab.status ? ` • ${sessaoColab.status}` : ''}
                </li>
              ))}
            </ul>
          )}
        </section>
      )}

      <section aria-labelledby="titulo-cartoes-sessao" className="space-y-3">
        <h2 id="titulo-cartoes-sessao" className="text-base font-semibold">
          VMs
        </h2>
        {sessao === null ? (
          <p className="text-sm text-texto-suave">Lendo o estado das VMs…</p>
        ) : (
          <div className="grid gap-3 md:grid-cols-2">
            {cartoes.map((cartao) => (
              <CartaoVm
                key={cartao.modalidade}
                cartao={cartao}
                podeAbrir={podeAbrirCartao(estado, cartao)}
                ocupado={ocupada}
                aoAbrir={() => executar({ tipo: 'abrir', modalidade: cartao.modalidade })}
              />
            ))}
          </div>
        )}
      </section>

      <section aria-labelledby="titulo-troca" className="space-y-3 rounded-lg border border-borda bg-superficie p-4">
        <h2 id="titulo-troca" className="text-base font-semibold">
          Troca assistida
        </h2>
        <p className="text-sm text-texto-suave" role="status">
          {resumoTrocaVisivel(estado)}
        </p>
        {troca?.motivo && <p className="text-sm text-atencao">{troca.motivo}</p>}
        {troca?.proximaAcao && <p className="text-sm text-texto-suave">Próxima ação: {troca.proximaAcao}</p>}

        {direcoes.length > 0 && (
          <fieldset className="space-y-2">
            <legend className="text-sm text-texto-suave">Direção da troca</legend>
            {direcoes.map((opcao, indice) => (
              <label key={opcao.rotulo} className="flex items-center gap-2 text-sm">
                <input
                  type="radio"
                  className="radio-central"
                  name="direcao-troca"
                  checked={indice === direcao}
                  disabled={ocupada}
                  onChange={() => despachar({ tipo: 'direcao', indice })}
                />
                {opcao.rotulo}
              </label>
            ))}
          </fieldset>
        )}

        <div className="flex flex-wrap items-center gap-3">
          <Botao onClick={() => executar({ tipo: 'iniciarTroca' })} disabled={!podeIniciarTroca(estado)}>
            <Play aria-hidden="true" className="size-4" />
            Iniciar troca
          </Botao>
          <Botao variante="fantasma" onClick={() => executar({ tipo: 'retomarTroca' })} disabled={!podeRetomarTroca(estado)}>
            <RotateCcw aria-hidden="true" className="size-4" />
            Retomar troca
          </Botao>
          <Botao variante="fantasma" onClick={() => executar({ tipo: 'cancelarTroca' })} disabled={!podeCancelarTroca(estado)}>
            <Square aria-hidden="true" className="size-4" />
            Cancelar troca
          </Botao>
        </div>

        {passos.length > 0 && (
          <ol className="space-y-1 text-sm">
            {passos.map((passo) => (
              <li key={passo.passo} className="flex flex-wrap items-center gap-2">
                <span className="text-texto-suave">{passo.numero}.</span>
                <span>{passo.titulo}</span>
                <EstadoIndicador estado={passo.nivel} rotulo={passo.situacaoTexto} />
              </li>
            ))}
          </ol>
        )}
      </section>

      {dialogo?.tipo === 'confirmarAbrir' && (
        <Dialogo
          aberto
          titulo={dialogo.confirmacao.titulo}
          descricao={dialogo.confirmacao.mensagem}
          acoes={[
            { rotulo: dialogo.confirmacao.rotuloCancelar, variante: 'fantasma', cancelar: true, onAcionar: fecharDialogo },
            { rotulo: dialogo.confirmacao.rotuloConfirmar, onAcionar: () => responderDialogo(dialogo) },
          ]}
          aoFechar={fecharDialogo}
        />
      )}

      {dialogo?.tipo === 'confirmarIniciarTroca' && (
        <Dialogo
          aberto
          titulo={textoIniciarTroca(dialogo.direcao).titulo}
          descricao={textoIniciarTroca(dialogo.direcao).mensagem}
          acoes={[
            { rotulo: 'Voltar', variante: 'fantasma', cancelar: true, onAcionar: () => despachar({ tipo: 'dialogo', dialogo: null }) },
            { rotulo: 'Iniciar troca', onAcionar: () => responderDialogo(dialogo) },
          ]}
          aoFechar={() => despachar({ tipo: 'dialogo', dialogo: null })}
        />
      )}

      {dialogo?.tipo === 'confirmarNavegador' && (
        <Dialogo
          aberto
          titulo={TEXTO_NAVEGADOR_TITULO}
          descricao={TEXTO_NAVEGADOR_MENSAGEM}
          acoes={[
            { rotulo: TEXTO_NAVEGADOR_NAO, variante: 'fantasma', onAcionar: () => responderDialogo(dialogo, false) },
            { rotulo: TEXTO_NAVEGADOR_SIM, onAcionar: () => responderDialogo(dialogo, true) },
          ]}
          // Esc não responde pela pessoa: só fecha, e a troca continua pausada.
          aoFechar={() => despachar({ tipo: 'dialogo', dialogo: null })}
        />
      )}
    </section>
  );
}

function CartaoVm({
  cartao,
  podeAbrir,
  ocupado,
  aoAbrir,
}: {
  cartao: CartaoModalidade;
  podeAbrir: boolean;
  ocupado: boolean;
  aoAbrir: () => void;
}) {
  const motivo = motivoCartao(cartao);
  return (
    <article className="flex flex-col justify-between gap-3 rounded-lg border border-borda bg-superficie p-4">
      <div className="space-y-2">
        <h3 className="text-base font-semibold">{cartao.titulo}</h3>
        <p className="text-sm text-texto-suave">{cartao.descricao}</p>
        <EstadoIndicador estado={cartao.nivel} rotulo={cartao.situacaoTexto} />
        {motivo && <p className="text-sm text-texto-suave">{motivo}</p>}
      </div>
      <div>
        <Botao
          variante="fantasma"
          onClick={aoAbrir}
          disabled={!podeAbrir}
          aria-label={`Abrir notebook de ${cartao.titulo}`}
          aria-busy={ocupado || undefined}
        >
          <ExternalLink aria-hidden="true" className="size-4" />
          Abrir notebook
        </Botao>
      </div>
    </article>
  );
}
