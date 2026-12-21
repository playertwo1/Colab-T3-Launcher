import { useCallback, useEffect, useReducer, useRef, useState } from 'react';
import { Bot, Gauge, LoaderCircle, Play, RefreshCw, Square, Settings, SquareTerminal, X } from 'lucide-react';
import { Aviso } from '../components/Aviso';
import { Dialogo } from '../components/Dialogo';
import { ErroAcao } from '../components/ErroAcao';
import { EstadoIndicador } from '../components/EstadoIndicador';
import { Botao } from '../components/ui/button';
import {
  abrirCentralAntiga,
  cancelarEsperaVm,
  configurarOpenCode,
  consultarStatusVm,
  iniciarVm,
  listarPerfisVm,
  ouvirEventosVm,
  pararVm,
  situacaoVm,
} from '../lib/controle-vm';
import { linhaSaldoDialogo, resumoParaDecisao } from '../lib/apresentacao-consumo';
import { situacaoConsumo } from '../lib/consumo';
import type { SituacaoConsumo } from '../lib/contratos-consumo';
import { formatarInteiroPtBr } from '../lib/formatacao';
import { useNavegacao } from '../estado/navegacao';
import {
  ESTADO_INICIAL_COMPATIBILIDADE,
  blocoEspera,
  comandoAposConfirmar,
  detalhePerfil,
  instrucaoIniciar,
  instrucaoParar,
  MENSAGEM_EVENTO_VM,
  motivoControlesDesligados,
  perfilSelecionado,
  podeAtualizarStatus,
  podeIniciar,
  podeParar,
  podeUsarOpenCode,
  ocupadaCompat,
  reduzirCompatibilidade,
  resumoApresentado,
  situacaoPerfis,
  statusEhAnterior,
  TEXTO_NOTA_COMPATIBILIDADE,
  textoDialogoIniciar,
  textoDialogoParar,
  vmJaLigada,
  type AcaoCompat,
  type DialogoCompat,
  type IntencaoCompat,
} from './estado-compatibilidade';
import { nivelDaFaixa } from './estado-sessao';
import { criarOperadorCompat, tarefaCarregarAbertura } from './controle-operacao-compat';

const MENSAGEM_PADRAO: Record<IntencaoCompat['tipo'], string> = {
  situacao: 'Não foi possível ler a situação da VM.',
  perfis: 'Não foi possível ler os perfis de VM.',
  iniciar: 'Não foi possível iniciar a VM.',
  parar: 'Não foi possível parar a VM.',
  status: 'Não foi possível consultar o estado da VM. Tente de novo.',
  cancelarEspera: 'Não foi possível cancelar a espera.',
  configurarOpencode: 'Não foi possível abrir a configuração do OpenCode.',
  centralAntiga: 'Não foi possível abrir a central antiga.',
};

const ROTULO_OPERACAO: Partial<Record<IntencaoCompat['tipo'], string>> = {
  iniciar: 'Iniciando VM…',
  parar: 'Parando VM…',
  status: 'Consultando o estado…',
  cancelarEspera: 'Cancelando a espera…',
  situacao: 'Lendo a situação da VM…',
  perfis: 'Lendo os perfis…',
};

type LeituraConsumoPagina = { tipo: 'lendo' } | { tipo: 'lida'; situacao: SituacaoConsumo } | { tipo: 'falhou' };

/** Relógio local em ms. Atualiza a cada `intervaloMs`; a página só o usa para idade e tempo decorrido. */
function useAgora(intervaloMs: number): number {
  const [agora, setAgora] = useState(() => Date.now());
  useEffect(() => {
    setAgora(Date.now());
    const id = window.setInterval(() => setAgora(Date.now()), intervaloMs);
    return () => window.clearInterval(id);
  }, [intervaloMs]);
  return agora;
}

/**
 * Compatibilidade: controle direto da VM Colab (perfil, iniciar, parar, cancelar espera, estado)
 * e o registro da execução. Uma operação por vez; a página reabre no estado que o Rust informa.
 */
export function PaginaCompatibilidade() {
  const [estado, despachar] = useReducer(reduzirCompatibilidade, ESTADO_INICIAL_COMPATIBILIDADE);
  const iniciadoRef = useRef(false);
  const registroRef = useRef<HTMLDivElement>(null);
  const irPara = useNavegacao((navegacao) => navegacao.selecionar);
  // Saldo e taxa vêm de `consumo_situacao` (última leitura guardada). Esta página nunca dispara `colab usage`.
  const [consumo, setConsumo] = useState<LeituraConsumoPagina>({ tipo: 'lendo' });
  const [inicioEspera, setInicioEspera] = useState<number | null>(null);

  // Um operador por página: uma chamada ao Rust por vez (trava síncrona) e sempre um `terminou`.
  const [operador] = useState(() => criarOperadorCompat(despachar, (intencao) => MENSAGEM_PADRAO[intencao.tipo]));
  const operar = useCallback(
    (intencao: IntencaoCompat, tarefa: () => Promise<AcaoCompat[]>) => operador.operar(intencao, tarefa),
    [operador],
  );

  /** Repete a intenção pelo caminho seguro: iniciar e parar voltam a abrir a confirmação. */
  const executar = useCallback(
    (intencao: IntencaoCompat) => {
      switch (intencao.tipo) {
        case 'situacao':
          return operar(intencao, async () => [{ tipo: 'situacaoLida', situacao: await situacaoVm() }]);
        case 'perfis':
          return operar(intencao, async () => [{ tipo: 'perfisLidos', perfis: (await listarPerfisVm()).perfis }]);
        case 'iniciar':
          return despachar({ tipo: 'dialogo', dialogo: instrucaoIniciar(estado) });
        case 'parar':
          return despachar({ tipo: 'dialogo', dialogo: instrucaoParar(estado) });
        case 'status':
          return operar(intencao, async () => [{ tipo: 'statusLido', resultado: await consultarStatusVm() }]);
        case 'cancelarEspera':
          return operar(intencao, async () => [{ tipo: 'cancelamentoLido', cancelamento: await cancelarEsperaVm() }]);
        case 'configurarOpencode':
          return operar(intencao, async () => {
            await configurarOpenCode();
            return [];
          });
        case 'centralAntiga':
          return operar(intencao, async () => {
            await abrirCentralAntiga();
            return [];
          });
      }
    },
    [estado, operar],
  );

  /** Resposta do diálogo: só "Iniciar VM"/"Parar VM" chegam aqui e só então o comando sai. */
  const confirmar = useCallback(
    (dialogo: DialogoCompat) => {
      despachar({ tipo: 'dialogo', dialogo: null });
      const comando = comandoAposConfirmar(dialogo, estado);
      if (comando === null) {
        return;
      }
      if (comando.tipo === 'iniciar' && comando.perfil !== undefined) {
        const perfil = comando.perfil;
        void operar({ tipo: 'iniciar' }, async () => [
          { tipo: 'reservaIniciada', operacao: await iniciarVm(perfil, true), perfil },
        ]);
        return;
      }
      void operar({ tipo: 'parar' }, async () => [{ tipo: 'pararLido', resultado: await pararVm(true) }]);
    },
    [estado, operar],
  );

  // Ao abrir: restaura a operação, a fase, o registro e os perfis numa só operação (vm_situacao + vm_perfis).
  useEffect(() => {
    if (!iniciadoRef.current) {
      iniciadoRef.current = true;
      void operar({ tipo: 'situacao' }, tarefaCarregarAbertura({ situacao: situacaoVm, perfis: listarPerfisVm }));
    }
  }, [operar]);

  useEffect(() => {
    let ativo = true;
    situacaoConsumo().then(
      (situacao) => ativo && setConsumo({ tipo: 'lida', situacao }),
      () => ativo && setConsumo({ tipo: 'falhou' }),
    );
    return () => {
      ativo = false;
    };
  }, []);

  // Acompanha `vm://progresso` enquanto a página estiver montada.
  useEffect(() => {
    let ativo = true;
    const inscricao = ouvirEventosVm(
      (evento) => {
        if (ativo) {
          despachar({ tipo: 'evento', evento });
        }
      },
      () => despachar({ tipo: 'aviso', aviso: { nivel: 'erro', texto: MENSAGEM_EVENTO_VM } }),
    );
    inscricao.catch(() => despachar({ tipo: 'aviso', aviso: { nivel: 'erro', texto: MENSAGEM_EVENTO_VM } }));
    return () => {
      ativo = false;
      void inscricao.then((remover) => remover()).catch(() => undefined);
    };
  }, []);

  // Rola o registro até a última linha; leitor de tela não é avisado a cada linha (ver o log abaixo).
  useEffect(() => {
    const registro = registroRef.current;
    if (registro) {
      registro.scrollTop = registro.scrollHeight;
    }
  }, [estado.linhas.length]);

  const ocupada = ocupadaCompat(estado);
  const perfil = perfilSelecionado(estado);
  const reservando = estado.operacaoVm?.tipo === 'iniciar';
  // Início da reserva no relógio local: anotado quando ela começa (ou, se já corria ao abrir, quando a página soube dela).
  const esperando = reservando || estado.operacao?.tipo === 'iniciar';
  useEffect(() => {
    setInicioEspera((anterior) => (esperando ? (anterior ?? Date.now()) : null));
  }, [esperando]);
  const agora = useAgora(esperando ? 1000 : 30_000);
  const espera = blocoEspera(estado, inicioEspera, agora);
  const operacaoRotulo = estado.operacao
    ? (ROTULO_OPERACAO[estado.operacao.tipo] ?? 'Aguarde…')
    : estado.operacaoVm && !reservando
      ? 'Operação em andamento na VM…'
      : null;
  const resumoConsumo = resumoParaDecisao(consumo.tipo === 'lida' ? consumo.situacao : null, agora);
  const dialogoIniciar =
    estado.dialogo === 'iniciar' && perfil !== null
      ? textoDialogoIniciar(perfil, { linhaSaldo: linhaSaldoDialogo(resumoConsumo), vmJaLigada: vmJaLigada(estado) })
      : null;
  const resumoVm = resumoApresentado(estado);
  const statusAnterior = statusEhAnterior(estado);
  const situacaoDosPerfis = situacaoPerfis(estado);
  const motivoDesligados = motivoControlesDesligados(estado);
  // Sem o launcher a página não resolve nada sozinha: o Diagnóstico diz onde ele deveria estar.
  const acaoLauncher =
    estado.situacao?.launcherDisponivel === false
      ? { rotulo: 'Ver no Diagnóstico', aoAcionar: () => irPara('diagnostico') }
      : undefined;

  return (
    <section aria-labelledby="titulo-compatibilidade" aria-busy={ocupada || undefined} className="space-y-5">
      <header>
        <h1 id="titulo-compatibilidade" className="text-2xl font-semibold">
          Compatibilidade
        </h1>
        <p className="mt-1 text-sm text-texto-suave">Controle direto da VM Colab, escolha de perfil e registro de execução</p>
        <p className="mt-1 text-xs text-texto-suave">{TEXTO_NOTA_COMPATIBILIDADE}</p>
      </header>

      {espera && (
        <div className="flex flex-wrap items-center gap-x-6 gap-y-3 rounded-lg border border-andamento/60 bg-superficie p-4 text-sm">
          <div role="status" aria-live="polite" className="flex items-center gap-3">
            <LoaderCircle aria-hidden="true" className="size-5 shrink-0 motion-safe:animate-spin text-andamento" />
            <span>
              Reservando a VM no Colab: <strong className="font-semibold">{espera.perfil}</strong>
            </span>
          </div>
          <p className="text-texto-suave">
            Tempo decorrido{' '}
            <span className="font-mono tabular-nums text-texto">{espera.tempo ?? '--:--'}</span>
            {espera.desdeAbertura && ' (desde que esta página abriu)'}
          </p>
          <Botao
            variante="fantasma"
            className="ml-auto"
            disabled={!espera.podeCancelar}
            onClick={() => executar({ tipo: 'cancelarEspera' })}
          >
            <X aria-hidden="true" className="size-4" />
            {espera.cancelamentoSolicitado ? 'Cancelamento pedido' : 'Cancelar espera'}
          </Botao>
        </div>
      )}

      {estado.erro && (
        <ErroAcao
          titulo="Não foi possível concluir a ação na VM."
          mensagem={estado.erro.mensagem}
          ocupado={ocupada}
          onTentar={() => executar(estado.erro?.intencao ?? { tipo: 'situacao' })}
        />
      )}

      {estado.aviso && (
        <Aviso nivel={nivelDaFaixa(estado.aviso.nivel)} acao={acaoLauncher}>
          {estado.aviso.texto}
        </Aviso>
      )}
      {estado.situacao?.launcherDisponivel === false && !estado.aviso && (
        <Aviso nivel="erro" acao={acaoLauncher}>
          O lançador do Colab não foi encontrado. Os controles desta página estão desligados.
        </Aviso>
      )}

      <section aria-labelledby="titulo-fase" className="space-y-2 rounded-lg border border-borda bg-superficie p-4">
        <h2 id="titulo-fase" className="text-base font-semibold">
          Fase atual
        </h2>
        <p className="text-sm" aria-live="polite">
          {estado.fase}
        </p>
        {resumoVm && <EstadoIndicador estado={resumoVm.nivel} rotulo={resumoVm.rotulo} />}
        {estado.status && (
          <>
            {statusAnterior && (
              <p className="text-xs text-texto-suave">Os valores abaixo são da leitura anterior e serão lidos de novo quando a operação terminar.</p>
            )}
            <dl className={`grid gap-2 text-sm md:grid-cols-2 ${statusAnterior ? 'text-texto-suave' : ''}`}>
              <div>
                <dt className="text-texto-suave">Estado</dt>
                <dd>{estado.status.estadoTexto}</dd>
              </div>
              <div>
                <dt className="text-texto-suave">GPU</dt>
                <dd>{estado.status.gpuTexto}</dd>
              </div>
              <div>
                <dt className="text-texto-suave">VRAM</dt>
                <dd>{estado.status.vramTexto}</dd>
              </div>
              <div>
                <dt className="text-texto-suave">Ollama</dt>
                <dd>{estado.status.ollamaTexto}</dd>
              </div>
            </dl>
          </>
        )}
      </section>

      {situacaoDosPerfis === 'falhou' && (
        <section aria-labelledby="titulo-perfis-falha" className="space-y-2 rounded-lg border border-erro/60 bg-superficie p-4">
          <h2 id="titulo-perfis-falha" className="text-base font-semibold">
            Perfil da VM
          </h2>
          <p className="text-sm text-erro">{motivoDesligados}</p>
          <Botao
            variante="fantasma"
            disabled={ocupada}
            onClick={() => executar(estado.erro?.intencao ?? { tipo: 'situacao' })}
          >
            Tentar de novo
          </Botao>
        </section>
      )}

      <fieldset
        className="space-y-2"
        hidden={situacaoDosPerfis === 'falhou'}
        disabled={ocupada || estado.perfis.length === 0}
      >
        <legend className="text-base font-semibold">Perfil da VM</legend>
        {estado.perfis.length === 0 ? (
          <p className="text-sm text-texto-suave">
            {situacaoDosPerfis === 'vazio' ? 'Nenhum perfil de VM foi encontrado.' : 'Lendo os perfis…'}
          </p>
        ) : (
          <div className="grid gap-2 md:grid-cols-2">
            {estado.perfis.map((item) => (
              <label
                key={item.indice}
                className={`flex items-start gap-3 rounded-lg border p-3 text-sm ${
                  item.indice === estado.perfilIndice
                    ? 'opcao-escolhida border-destaque bg-superficie-elevada'
                    : 'border-borda bg-superficie'
                } ${ocupada ? 'cursor-not-allowed' : 'cursor-pointer'}`}
              >
                <input
                  type="radio"
                  name="perfil-vm"
                  className="radio-central mt-0.5"
                  checked={item.indice === estado.perfilIndice}
                  onChange={() => despachar({ tipo: 'selecionar', indice: item.indice })}
                />
                <span className="min-w-0 space-y-1">
                  <span className="block font-medium">
                    {item.indice}. {item.nome}
                  </span>
                  <span className="block break-words text-texto-suave">{detalhePerfil(item)}</span>
                </span>
              </label>
            ))}
          </div>
        )}
      </fieldset>

      {/*
        Decisão (saldo + iniciar, parar, atualizar): fica presa ao rodapé da área de conteúdo, para
        aparecer sem rolar mesmo com os sete perfis acima. `-mx-6` e `-bottom-6` compensam o padding do <main>: a barra encosta no rodapé, sem fresta por onde o conteúdo apareça.
      */}
      <section
        aria-labelledby="titulo-decisao"
        className="barra-fixa barra-decisao sticky -bottom-6 z-10 -mx-6 space-y-3 border-t border-borda bg-fundo px-6 py-3"
      >
        <div className="flex flex-wrap items-start justify-between gap-x-6 gap-y-2">
          <div className="min-w-0 flex-1 space-y-1">
            <h2 id="titulo-decisao" className="text-base font-semibold">
              Saldo antes de decidir
            </h2>
            {consumo.tipo === 'lendo' ? (
              <p className="text-sm text-texto-suave">Lendo a última leitura de consumo…</p>
            ) : (
              <>
                <dl className="flex flex-wrap gap-x-6 gap-y-1 text-sm">
                  <div>
                    <dt className="inline text-texto-suave">Saldo disponível: </dt>
                    <dd className="inline font-medium">{resumoConsumo.saldo}</dd>
                  </div>
                  <div>
                    <dt className="inline text-texto-suave">Taxa de consumo atual: </dt>
                    <dd className="inline font-medium">{resumoConsumo.taxa}</dd>
                  </div>
                  <div>
                    <dt className="inline text-texto-suave">Leitura: </dt>
                    <dd className="inline font-medium">
                      {consumo.tipo === 'falhou' ? 'Não foi possível ler' : resumoConsumo.idade}
                    </dd>
                  </div>
                </dl>
                {resumoConsumo.aviso && <p className="text-xs text-atencao">{resumoConsumo.aviso}</p>}
                <p className="text-xs text-texto-suave">
                  O Colab só informa a taxa da VM ligada; por isso não há taxa por perfil. Esta leitura não consulta o Colab agora.
                </p>
              </>
            )}
          </div>
          <Botao variante="fantasma" onClick={() => irPara('consumo')}>
            <Gauge aria-hidden="true" className="size-4" />
            Atualizar no Consumo
          </Botao>
        </div>

        <div className="flex flex-wrap items-center gap-3">
          <Botao onClick={() => executar({ tipo: 'iniciar' })} disabled={!podeIniciar(estado)}>
            <Play aria-hidden="true" className="size-4" />
            Iniciar VM no Colab
          </Botao>
          <Botao variante="fantasma" onClick={() => executar({ tipo: 'parar' })} disabled={!podeParar(estado)}>
            <Square aria-hidden="true" className="size-4" />
            Parar VM
          </Botao>
          <Botao variante="fantasma" onClick={() => executar({ tipo: 'status' })} disabled={!podeAtualizarStatus(estado)}>
            <RefreshCw aria-hidden="true" className="size-4" />
            Atualizar estado
          </Botao>
          {/* Andamento da operação na própria barra: aparece sem empurrar o conteúdo da página. */}
          <p role="status" aria-live="polite" className="flex min-h-5 items-center gap-2 text-sm">
            {operacaoRotulo && (
              <>
                <LoaderCircle aria-hidden="true" className="size-4 shrink-0 motion-safe:animate-spin text-andamento" />
                <span>{operacaoRotulo}</span>
              </>
            )}
          </p>
        </div>
      </section>

      <div className="flex flex-wrap items-center gap-3">
        <Botao variante="fantasma" onClick={() => executar({ tipo: 'configurarOpencode' })} disabled={!podeUsarOpenCode(estado)}>
          <Settings aria-hidden="true" className="size-4" />
          Configurar OpenCode
        </Botao>
        <Botao variante="fantasma" onClick={() => executar({ tipo: 'centralAntiga' })} disabled={!podeUsarOpenCode(estado)}>
          <Bot aria-hidden="true" className="size-4" />
          Abrir central antiga
        </Botao>
      </div>

      {/* Registro: sem aria-live, para não inundar o leitor de tela a cada linha. A fase acima é anunciada. */}
      <section aria-labelledby="titulo-registro" className="space-y-2">
        <h2 id="titulo-registro" className="flex items-center gap-2 text-base font-semibold">
          <SquareTerminal aria-hidden="true" className="size-4" />
          Registro de execução
        </h2>
        <div
          ref={registroRef}
          role="log"
          aria-live="off"
          aria-relevant="additions"
          tabIndex={0}
          aria-label="Registro de execução"
          className="max-h-72 overflow-y-auto rounded-lg border border-borda bg-superficie p-3 font-mono text-xs"
        >
          {estado.linhas.length === 0 ? (
            <p className="text-texto-suave">Nenhuma linha registrada ainda.</p>
          ) : (
            estado.linhas.map((linha, indice) => (
              <p key={`${indice}-${linha}`} className="break-words whitespace-pre-wrap">
                {linha}
              </p>
            ))
          )}
        </div>
        {estado.linhas.length > 0 && (
          <p className="text-xs text-texto-suave">{formatarInteiroPtBr(estado.linhas.length)} linhas nesta execução.</p>
        )}
      </section>

      {dialogoIniciar && (
        <Dialogo
          aberto
          titulo={dialogoIniciar.titulo}
          descricao={dialogoIniciar.mensagem}
          acoes={[
            { rotulo: 'Voltar', variante: 'fantasma', cancelar: true, onAcionar: () => despachar({ tipo: 'dialogo', dialogo: null }) },
            { rotulo: 'Iniciar VM', onAcionar: () => confirmar('iniciar') },
          ]}
          aoFechar={() => despachar({ tipo: 'dialogo', dialogo: null })}
        />
      )}

      {estado.dialogo === 'parar' && (
        <Dialogo
          aberto
          titulo={textoDialogoParar().titulo}
          descricao={textoDialogoParar().mensagem}
          acoes={[
            { rotulo: 'Voltar', variante: 'fantasma', cancelar: true, onAcionar: () => despachar({ tipo: 'dialogo', dialogo: null }) },
            { rotulo: 'Parar VM', onAcionar: () => confirmar('parar') },
          ]}
          aoFechar={() => despachar({ tipo: 'dialogo', dialogo: null })}
        />
      )}
    </section>
  );
}

