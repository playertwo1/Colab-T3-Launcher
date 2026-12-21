import { useCallback, useEffect, useReducer, useRef, useState } from 'react';
import { Bot, LoaderCircle, Play, RefreshCw, Square, Settings, SquareTerminal, X } from 'lucide-react';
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
import { formatarInteiroPtBr } from '../lib/formatacao';
import {
  ESTADO_INICIAL_COMPATIBILIDADE,
  comandoAposConfirmar,
  detalhePerfil,
  instrucaoIniciar,
  instrucaoParar,
  MENSAGEM_EVENTO_VM,
  perfilSelecionado,
  podeAtualizarStatus,
  podeCancelarEspera,
  podeIniciar,
  podeParar,
  podeUsarOpenCode,
  ocupadaCompat,
  reduzirCompatibilidade,
  TEXTO_NOTA_COMPATIBILIDADE,
  textoDialogoIniciar,
  textoDialogoParar,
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

/**
 * Compatibilidade: controle direto da VM Colab (perfil, iniciar, parar, cancelar espera, estado)
 * e o registro da execução. Uma operação por vez; a página reabre no estado que o Rust informa.
 */
export function PaginaCompatibilidade() {
  const [estado, despachar] = useReducer(reduzirCompatibilidade, ESTADO_INICIAL_COMPATIBILIDADE);
  const iniciadoRef = useRef(false);
  const registroRef = useRef<HTMLDivElement>(null);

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
  const operacaoRotulo = estado.operacao
    ? (ROTULO_OPERACAO[estado.operacao.tipo] ?? 'Aguarde…')
    : estado.operacaoVm?.tipo === 'iniciar'
      ? 'Reservando a VM no Colab… Acompanhe a fase acima.'
      : estado.operacaoVm
        ? 'Operação em andamento na VM…'
        : null;
  const dialogoIniciar = estado.dialogo === 'iniciar' && perfil !== null ? textoDialogoIniciar(perfil) : null;

  return (
    <section aria-labelledby="titulo-compatibilidade" aria-busy={ocupada || undefined} className="space-y-5">
      <header>
        <h1 id="titulo-compatibilidade" className="text-2xl font-semibold">
          Compatibilidade
        </h1>
        <p className="mt-1 text-sm text-texto-suave">Controle direto da VM Colab, escolha de perfil e registro de execução</p>
        <p className="mt-1 text-xs text-texto-suave">{TEXTO_NOTA_COMPATIBILIDADE}</p>
      </header>

      {operacaoRotulo && (
        <div role="status" aria-live="polite" className="flex items-center gap-3 rounded-lg border border-borda bg-superficie p-4 text-sm">
          <LoaderCircle aria-hidden="true" className="size-5 motion-safe:animate-spin text-andamento" />
          <span>{operacaoRotulo}</span>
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

      {estado.aviso && <Aviso nivel={nivelDaFaixa(estado.aviso.nivel)}>{estado.aviso.texto}</Aviso>}
      {estado.situacao?.launcherDisponivel === false && !estado.aviso && (
        <Aviso nivel="erro">O lançador do Colab não foi encontrado. Os controles desta página estão desligados.</Aviso>
      )}

      <section aria-labelledby="titulo-fase" className="space-y-2 rounded-lg border border-borda bg-superficie p-4">
        <h2 id="titulo-fase" className="text-base font-semibold">
          Fase atual
        </h2>
        <p className="text-sm" aria-live="polite">
          {estado.fase}
        </p>
        {estado.situacao?.resumo && <EstadoIndicador estado={estado.situacao.nivelResumo} rotulo={estado.situacao.resumo} />}
        {estado.status && (
          <dl className="grid gap-2 text-sm md:grid-cols-2">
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
        )}
      </section>

      <fieldset className="space-y-2" disabled={ocupada || estado.perfis.length === 0}>
        <legend className="text-base font-semibold">Perfil da VM</legend>
        {estado.perfis.length === 0 ? (
          <p className="text-sm text-texto-suave">Lendo os perfis…</p>
        ) : (
          <div className="grid gap-2 md:grid-cols-2">
            {estado.perfis.map((item) => (
              <label
                key={item.indice}
                className={`flex cursor-pointer items-start gap-3 rounded-lg border p-3 text-sm ${
                  item.indice === estado.perfilIndice ? 'border-destaque' : 'border-borda'
                } bg-superficie`}
              >
                <input
                  type="radio"
                  name="perfil-vm"
                  className="mt-1"
                  checked={item.indice === estado.perfilIndice}
                  onChange={() => despachar({ tipo: 'selecionar', indice: item.indice })}
                />
                <span className="space-y-1">
                  <span className="block font-medium">
                    {item.indice}. {item.nome}
                  </span>
                  <span className="block text-texto-suave">{detalhePerfil(item)}</span>
                  <span className="block text-texto-suave">{item.resumo}</span>
                </span>
              </label>
            ))}
          </div>
        )}
      </fieldset>

      <div className="flex flex-wrap items-center gap-3">
        <Botao onClick={() => executar({ tipo: 'iniciar' })} disabled={!podeIniciar(estado)}>
          <Play aria-hidden="true" className="size-4" />
          Iniciar VM no Colab
        </Botao>
        <Botao variante="fantasma" onClick={() => executar({ tipo: 'parar' })} disabled={!podeParar(estado)}>
          <Square aria-hidden="true" className="size-4" />
          Parar VM
        </Botao>
        {podeCancelarEspera(estado) && (
          <Botao variante="fantasma" onClick={() => executar({ tipo: 'cancelarEspera' })}>
            <X aria-hidden="true" className="size-4" />
            Cancelar espera
          </Botao>
        )}
        <Botao variante="fantasma" onClick={() => executar({ tipo: 'status' })} disabled={!podeAtualizarStatus(estado)}>
          <RefreshCw aria-hidden="true" className="size-4" />
          Atualizar estado
        </Botao>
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

