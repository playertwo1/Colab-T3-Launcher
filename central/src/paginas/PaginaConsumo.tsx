import { useCallback, useEffect, useMemo, useReducer, useRef } from 'react';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { LoaderCircle, Play, RefreshCw, Square } from 'lucide-react';
import { Aviso } from '../components/Aviso';
import { EstadoIndicador } from '../components/EstadoIndicador';
import { GraficoSaldoConsumo } from '../components/GraficoSaldoConsumo';
import { Botao } from '../components/ui/button';
import { itensConsumo, orientacaoLogin, pontosSaldo, resumoSaldo } from '../lib/apresentacao-consumo';
import { consultarConsumo, historicoConsumo, iniciarMonitoramento, ouvirEventosConsumo, pararMonitoramento } from '../lib/consumo';
import type { EventoConsumo } from '../lib/contratos-consumo';
import type { EstadoItem } from '../lib/contratos';
import { formatarInteiroPtBr } from '../lib/formatacao';
import {
  carregarInicioConsumo,
  ESTADO_INICIAL_CONSUMO,
  LIMITE_HISTORICO,
  mensagemDeFalha,
  podeAlternarMonitoramento,
  podeAtualizar,
  reduzirConsumo,
  rotuloMonitoramento,
  textoMonitoramento,
  type AcaoTentar,
  type OperacaoConsumo,
} from './estado-consumo';

const MSG_INICIO = 'Não foi possível ler a situação do consumo. Tente de novo.';
const MSG_CONSULTA = 'Não foi possível consultar o consumo. Tente de novo.';
const MSG_MONITORAMENTO = 'Não foi possível alterar o monitoramento de consumo. Tente de novo.';
const MSG_EVENTO_INVALIDO = 'Um evento de consumo chegou fora do formato esperado e foi ignorado.';
const MSG_GRAFICO = 'Não foi possível atualizar o gráfico do histórico.';
const MSG_ESCUTA = 'Não foi possível acompanhar as atualizações de consumo em tempo real.';

const CLASSE_ESTADO: Record<EstadoItem, string> = {
  ok: 'text-texto',
  atencao: 'text-atencao',
  erro: 'text-erro',
  andamento: 'text-andamento',
  desconhecido: 'text-texto-suave',
};

/**
 * Consumo de UC: saldo, taxa, estimativas e histórico. Lê via Rust (contratos validados em
 * `lib/contratos-consumo.ts`). Antes de qualquer número, a tela mostra "Desconhecido".
 */
export function PaginaConsumo() {
  const [estado, despachar] = useReducer(reduzirConsumo, ESTADO_INICIAL_CONSUMO);
  // Trava síncrona: dois cliques antes do re-render não disparam duas operações.
  const ocupadoRef = useRef(false);

  const carregarInicio = useCallback(async () => {
    despachar({ tipo: 'recarregando' });
    try {
      const { situacao, historico } = await carregarInicioConsumo();
      despachar({ tipo: 'carregado', situacao, historico });
    } catch (erro: unknown) {
      despachar({ tipo: 'erro', erro: { mensagem: mensagemDeFalha(erro, MSG_INICIO), tentar: 'inicio' } });
    }
  }, []);

  async function executar(
    operacao: OperacaoConsumo,
    tentar: AcaoTentar,
    padrao: string,
    tarefa: () => Promise<void>,
  ) {
    if (ocupadoRef.current) {
      return;
    }
    ocupadoRef.current = true;
    despachar({ tipo: 'iniciou', operacao });
    try {
      await tarefa();
    } catch (erro: unknown) {
      despachar({ tipo: 'erro', erro: { mensagem: mensagemDeFalha(erro, padrao), tentar } });
    } finally {
      ocupadoRef.current = false;
      despachar({ tipo: 'terminou' });
    }
  }

  function atualizarAgora() {
    return executar('consultar', 'consultar', MSG_CONSULTA, async () => {
      const atualizacao = await consultarConsumo();
      despachar({ tipo: 'atualizacao', atualizacao });
    });
  }

  function iniciar() {
    return executar('iniciar', 'iniciar', MSG_MONITORAMENTO, async () => {
      despachar({ tipo: 'situacao', situacao: await iniciarMonitoramento() });
    });
  }

  function parar() {
    return executar('parar', 'parar', MSG_MONITORAMENTO, async () => {
      despachar({ tipo: 'situacao', situacao: await pararMonitoramento() });
    });
  }

  function alternarMonitoramento() {
    return estado.monitorando ? parar() : iniciar();
  }

  function tentarNovamente(tentar: AcaoTentar) {
    if (tentar === 'inicio') {
      void carregarInicio();
    } else if (tentar === 'consultar') {
      void atualizarAgora();
    } else if (tentar === 'iniciar') {
      void iniciar();
    } else {
      void parar();
    }
  }

  // Assina as coletas e o fim das consultas avulsas, e solta o listener ao desmontar. Ignora o
  // desmonte que chega antes do `listen` terminar de registrar. Vem antes da carga inicial: o
  // listener já registrado não perde o término de uma consulta que estava em curso ao abrir a página.
  useEffect(() => {
    let ativo = true;
    let remover: UnlistenFn | undefined;

    const aoReceber = (evento: EventoConsumo) => {
      despachar({ tipo: 'evento', evento });
      if (evento.tipo === 'atualizado' || evento.tipo === 'consultaAvulsa') {
        historicoConsumo(LIMITE_HISTORICO)
          .then((historico) => {
            if (ativo) {
              despachar({ tipo: 'historico', historico });
            }
          })
          .catch(() => {
            if (ativo) {
              despachar({ tipo: 'aviso', mensagem: MSG_GRAFICO });
            }
          });
      }
    };

    ouvirEventosConsumo(aoReceber, () => {
      if (ativo) {
        despachar({ tipo: 'aviso', mensagem: MSG_EVENTO_INVALIDO });
      }
    })
      .then((desligar) => {
        if (ativo) {
          remover = desligar;
        } else {
          desligar();
        }
      })
      .catch(() => {
        if (ativo) {
          despachar({ tipo: 'aviso', mensagem: MSG_ESCUTA });
        }
      });

    return () => {
      ativo = false;
      remover?.();
    };
  }, []);

  useEffect(() => {
    void carregarInicio();
  }, [carregarInicio]);

  const itens = useMemo(() => itensConsumo(estado.atualizacao), [estado.atualizacao]);
  const pontos = useMemo(() => pontosSaldo(estado.registros), [estado.registros]);
  const resumo = useMemo(() => resumoSaldo(pontos), [pontos]);
  const erro = estado.erro;
  const ocupado = estado.operacao !== null;
  const ajudaAtualizar = estado.monitorando
    ? 'Com o monitoramento ativo, a leitura avulsa fica desligada. Pare o monitoramento para consultar agora.'
    : 'Leitura avulsa: consulta o saldo agora, sem deixar o monitoramento ligado.';

  return (
    <section aria-labelledby="titulo-consumo" aria-busy={ocupado || undefined} className="space-y-5">
      <header>
        <h1 id="titulo-consumo" className="text-2xl font-semibold">
          Consumo
        </h1>
        <p className="mt-1 text-sm text-texto-suave">
          Unidades de computação, taxa de uso e estimativas da conta Colab
        </p>
        <p className="mt-1 text-xs text-texto-suave">
          Os valores só são atualizados quando você solicita ou, havendo sessão ativa confirmada, em consultas periódicas
          com recuo automático em falhas. Estimativas não substituem a fatura oficial.
        </p>
      </header>

      {estado.carregandoInicio && (
        <div role="status" aria-live="polite" className="flex items-center gap-3 rounded-lg border border-borda bg-superficie p-4 text-sm">
          <LoaderCircle aria-hidden="true" className="size-5 motion-safe:animate-spin text-andamento" />
          <span>Carregando consumo…</span>
        </div>
      )}

      {erro && (
        <div role="alert" className="space-y-3 rounded-lg border border-erro/60 bg-superficie p-4">
          <p className="font-medium text-erro">
            {erro.tentar === 'inicio' ? 'Não foi possível carregar o consumo.' : 'Não foi possível concluir a ação no consumo.'}
          </p>
          <p className="text-sm text-texto-suave">{erro.mensagem}</p>
          {orientacaoLogin(null, erro.mensagem) && <p className="text-sm">{orientacaoLogin(null, erro.mensagem)}</p>}
          <Botao variante="fantasma" disabled={ocupado} onClick={() => tentarNovamente(erro.tentar)}>
            Tentar de novo
          </Botao>
        </div>
      )}

      {!estado.carregandoInicio && (
        <>
          {estado.atualizacao?.aviso && <Aviso nivel="atencao">{estado.atualizacao.aviso.texto}</Aviso>}
          {orientacaoLogin(estado.atualizacao?.estadoLeitura ?? null, null) && !erro && (
            <Aviso nivel="info">{orientacaoLogin(estado.atualizacao?.estadoLeitura ?? null, null)}</Aviso>
          )}
          {estado.aviso && <Aviso nivel="atencao">{estado.aviso}</Aviso>}

          <div className="space-y-3">
            <div className="flex flex-wrap items-center gap-3">
              <Botao
                onClick={() => void atualizarAgora()}
                disabled={!podeAtualizar(estado)}
                aria-busy={estado.operacao === 'consultar' || undefined}
                aria-describedby="ajuda-atualizar"
              >
                {estado.operacao === 'consultar' ? (
                  <LoaderCircle aria-hidden="true" className="size-4 motion-safe:animate-spin" />
                ) : (
                  <RefreshCw aria-hidden="true" className="size-4" />
                )}
                {estado.operacao === 'consultar' ? 'Atualizando…' : 'Atualizar consumo'}
              </Botao>

              <Botao
                variante="fantasma"
                onClick={() => void alternarMonitoramento()}
                disabled={!podeAlternarMonitoramento(estado)}
                aria-busy={(estado.operacao === 'iniciar' || estado.operacao === 'parar') || undefined}
              >
                {estado.monitorando ? (
                  <Square aria-hidden="true" className="size-4" />
                ) : (
                  <Play aria-hidden="true" className="size-4" />
                )}
                {estado.operacao === 'iniciar'
                  ? 'Iniciando…'
                  : estado.operacao === 'parar'
                    ? 'Parando…'
                    : rotuloMonitoramento(estado)}
              </Botao>
            </div>
            <p id="ajuda-atualizar" className="text-xs text-texto-suave">
              {ajudaAtualizar}
            </p>
            <p role="status" aria-live="polite" className="text-sm">
              {textoMonitoramento(estado)}
            </p>
          </div>

          <section aria-labelledby="titulo-valores" className="space-y-3">
            <h2 id="titulo-valores" className="text-base font-semibold">
              Saldo e estimativas
            </h2>
            <dl className="grid gap-3 md:grid-cols-2">
              {itens.map((item) => (
                <div key={item.rotulo} className="rounded-lg border border-borda bg-superficie p-4">
                  <dt className="text-sm text-texto-suave">{item.rotulo}</dt>
                  <dd className={`mt-1 break-words text-base font-medium ${CLASSE_ESTADO[item.estado]}`}>
                    {item.rotulo === 'Estado da leitura' ? (
                      <EstadoIndicador estado={item.estado} rotulo={item.valor} />
                    ) : (
                      item.valor
                    )}
                  </dd>
                </div>
              ))}
            </dl>
            {estado.atualizacao && (
              <p className="text-xs text-texto-suave">
                Sessões ativas e estimativas são lidas do Colab. &ldquo;(antiga)&rdquo; marca valores de uma leitura
                anterior, e &ldquo;(estimativa)&rdquo; marca valores calculados pela Central.
              </p>
            )}
          </section>

          <section aria-labelledby="titulo-historico" className="rounded-lg border border-borda bg-superficie p-4">
            <h2 id="titulo-historico" className="text-base font-semibold">
              Histórico do saldo
            </h2>
            {pontos.length > 0 ? (
              <div className="mt-3">
                <GraficoSaldoConsumo pontos={pontos} resumo={resumo} />
              </div>
            ) : (
              <p className="mt-2 text-sm text-texto-suave">{resumo}</p>
            )}
            {estado.linhasCorrompidas > 0 && (
              <p className="mt-3 text-xs text-atencao">
                {estado.linhasCorrompidas === 1
                  ? '1 linha do histórico está corrompida e foi ignorada.'
                  : `${formatarInteiroPtBr(estado.linhasCorrompidas)} linhas do histórico estão corrompidas e foram ignoradas.`}
              </p>
            )}
          </section>
        </>
      )}
    </section>
  );
}
