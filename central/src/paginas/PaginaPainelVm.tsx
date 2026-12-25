import { useCallback, useEffect, useReducer, useRef, useState } from 'react';
import {
  Activity,
  Bot,
  Check,
  Copy,
  Gauge,
  LoaderCircle,
  Pause,
  Play,
  PlugZap,
  RefreshCw,
  Send,
  Square,
  SquareTerminal,
  Terminal,
  X,
} from 'lucide-react';
import { Aviso } from '../components/Aviso';
import { Dialogo } from '../components/Dialogo';
import { ErroAcao } from '../components/ErroAcao';
import { EstadoIndicador } from '../components/EstadoIndicador';
import { Botao } from '../components/ui/button';
import { useNavegacao } from '../estado/navegacao';
import { linhaSaldoDialogo, resumoParaDecisao } from '../lib/apresentacao-consumo';
import { consultarConsumo, situacaoConsumo } from '../lib/consumo';
import type { SituacaoConsumo } from '../lib/contratos-consumo';
import type {
  ResultadoTesteModelo,
  SituacaoWatchdog,
  SondaPorta,
} from '../lib/contratos-controle-vm';
import {
  abrirCentralAntiga,
  cancelarEsperaVm,
  consultarStatusVm,
  iniciarVm,
  iniciarWatchdogVm,
  listarPerfisVm,
  ouvirEventosVm,
  ouvirEventosWatchdog,
  pararVm,
  pararWatchdogVm,
  reabrirTunelVm,
  situacaoVm,
  situacaoWatchdogVm,
  sondarPortaVm,
  testarModeloVm,
} from '../lib/controle-vm';
import { formatarDataHoraPtBr, formatarInteiroPtBr, formatarNumeroPtBr } from '../lib/formatacao';
import { nivelDaFaixa } from './apresentacao-aviso';
import { criarOperadorCompat, tarefaCarregarAbertura } from './controle-operacao-compat';
import {
  ESTADO_INICIAL_COMPATIBILIDADE,
  MENSAGEM_EVENTO_VM,
  TEXTO_NOTA_COMPATIBILIDADE,
  blocoEspera,
  comandoAposConfirmar,
  detalhePerfil,
  instrucaoIniciar,
  instrucaoParar,
  motivoControlesDesligados,
  ocupadaCompat,
  perfilPrincipal,
  perfilSelecionado,
  perfisSecundarios,
  podeAtualizarStatus,
  podeIniciar,
  podeParar,
  podeReabrirTunel,
  podeUsarOpenCode,
  reduzirCompatibilidade,
  resumoApresentado,
  situacaoPerfis,
  statusEhAnterior,
  textoDialogoIniciar,
  textoDialogoParar,
  vmJaLigada,
  type AcaoCompat,
  type DialogoCompat,
  type IntencaoCompat,
} from './estado-compatibilidade';
import { ENDPOINT_LOCAL_PADRAO, MODELO_PADRAO_MVP, modeloPreferidoDaSonda, resumoDaPorta } from './estado-opencode-local';

const MENSAGEM_PADRAO: Record<IntencaoCompat['tipo'], string> = {
  situacao: 'Não foi possível ler a situação da VM.',
  perfis: 'Não foi possível ler os perfis de VM.',
  iniciar: 'Não foi possível iniciar a VM.',
  parar: 'Não foi possível parar a VM.',
  reabrirTunel: 'Não foi possível reabrir o túnel SSH.',
  status: 'Não foi possível consultar o estado da VM. Tente de novo.',
  cancelarEspera: 'Não foi possível cancelar a espera.',
  configurarOpencode: 'Não foi possível abrir a configuração do OpenCode.',
  centralAntiga: 'Não foi possível abrir o menu de terminal.',
};

const ROTULO_OPERACAO: Partial<Record<IntencaoCompat['tipo'], string>> = {
  iniciar: 'Iniciando VM…',
  parar: 'Parando VM…',
  reabrirTunel: 'Reabrindo túnel SSH…',
  status: 'Consultando o estado…',
  cancelarEspera: 'Cancelando a espera…',
  situacao: 'Lendo a situação da VM…',
  perfis: 'Lendo os perfis…',
};

type LeituraConsumoPagina = { tipo: 'lendo' } | { tipo: 'lida'; situacao: SituacaoConsumo } | { tipo: 'falhou' };

function useAgora(intervaloMs: number): number {
  const [agora, setAgora] = useState(() => Date.now());
  useEffect(() => {
    setAgora(Date.now());
    const id = window.setInterval(() => setAgora(Date.now()), intervaloMs);
    return () => window.clearInterval(id);
  }, [intervaloMs]);
  return agora;
}

function mensagemDe(erro: unknown, padrao: string): string {
  return erro instanceof Error && erro.message.trim() !== '' ? erro.message : padrao;
}

function rotuloSimNao(valor: boolean | null | undefined, sim: string, nao: string): string {
  if (valor === true) return sim;
  if (valor === false) return nao;
  return 'Desconhecido';
}

/**
 * Painel principal do MVP: controla a VM do Colab via WSL, monitora saúde/porta SSH/API com
 * watchdog automático, permite reabrir o túnel SSH em 1 clique, mostra UC sob demanda e valida
 * o endpoint local para OpenCode e T3 Code.
 */
export function PaginaPainelVm() {
  const [estado, despachar] = useReducer(reduzirCompatibilidade, ESTADO_INICIAL_COMPATIBILIDADE);
  const iniciadoRef = useRef(false);
  const registroRef = useRef<HTMLDivElement>(null);
  const irPara = useNavegacao((navegacao) => navegacao.selecionar);

  const [consumo, setConsumo] = useState<LeituraConsumoPagina>({ tipo: 'lendo' });
  const [consultandoUc, setConsultandoUc] = useState(false);
  const [erroUc, setErroUc] = useState<string | null>(null);

  const [watchdog, setWatchdog] = useState<SituacaoWatchdog | null>(null);
  const [alternandoWatchdog, setAlternandoWatchdog] = useState(false);
  const [sondaManual, setSondaManual] = useState<SondaPorta | null>(null);
  const [sondandoPorta, setSondandoPorta] = useState(false);

  const [testandoModelo, setTestandoModelo] = useState(false);
  const [testeModelo, setTesteModelo] = useState<ResultadoTesteModelo | null>(null);
  const [copiado, setCopiado] = useState(false);
  const [inicioEspera, setInicioEspera] = useState<number | null>(null);

  const [operador] = useState(() => criarOperadorCompat(despachar, (intencao) => MENSAGEM_PADRAO[intencao.tipo]));
  const operar = useCallback(
    (intencao: IntencaoCompat, tarefa: () => Promise<AcaoCompat[]>) => operador.operar(intencao, tarefa),
    [operador],
  );

  const checarPorta = useCallback(async () => {
    setSondandoPorta(true);
    try {
      setSondaManual(await sondarPortaVm());
    } catch {
      // Sonda é complementar; erros de status aparecem na faixa principal.
    } finally {
      setSondandoPorta(false);
    }
  }, []);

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
        case 'reabrirTunel':
          return operar(intencao, async () => {
            const resultado = await reabrirTunelVm();
            void checarPorta();
            return [{ tipo: 'reabrirTunelLido', resultado }];
          });
        case 'status':
          return operar(intencao, async () => {
            const resultado = await consultarStatusVm();
            void checarPorta();
            return [{ tipo: 'statusLido', resultado }];
          });
        case 'cancelarEspera':
          return operar(intencao, async () => [{ tipo: 'cancelamentoLido', cancelamento: await cancelarEsperaVm() }]);
        case 'configurarOpencode':
          return Promise.resolve();
        case 'centralAntiga':
          return operar(intencao, async () => {
            await abrirCentralAntiga();
            return [];
          });
      }
    },
    [checarPorta, estado, operar],
  );

  const confirmar = useCallback(
    (dialogo: DialogoCompat) => {
      despachar({ tipo: 'dialogo', dialogo: null });
      const comando = comandoAposConfirmar(dialogo, estado);
      if (comando === null) return;
      if (comando.tipo === 'iniciar' && comando.perfil !== undefined) {
        const perfil = comando.perfil;
        void operar({ tipo: 'iniciar' }, async () => [
          { tipo: 'reservaIniciada', operacao: await iniciarVm(perfil, true), perfil },
        ]);
        return;
      }
      void operar({ tipo: 'parar' }, async () => {
        const resultado = await pararVm(true);
        void checarPorta();
        return [{ tipo: 'pararLido', resultado }];
      });
    },
    [checarPorta, estado, operar],
  );

  const atualizarUcAgora = useCallback(async () => {
    setConsultandoUc(true);
    setErroUc(null);
    try {
      const atualizacao = await consultarConsumo();
      setConsumo({
        tipo: 'lida',
        situacao: {
          versaoContrato: 1,
          monitorando: consumo.tipo === 'lida' ? consumo.situacao.monitorando : false,
          operacao: atualizacao.operacao,
          consultando: false,
          ultima: atualizacao,
        },
      });
    } catch (erro: unknown) {
      setErroUc(mensagemDe(erro, 'Não foi possível consultar o saldo de UC agora.'));
    } finally {
      setConsultandoUc(false);
    }
  }, [consumo]);

  const alternarWatchdog = useCallback(async () => {
    setAlternandoWatchdog(true);
    try {
      if (watchdog?.ativo) {
        setWatchdog(await pararWatchdogVm());
      } else {
        setWatchdog(await iniciarWatchdogVm());
      }
    } catch (erro: unknown) {
      despachar({ tipo: 'aviso', aviso: { nivel: 'erro', texto: mensagemDe(erro, 'Não foi possível alterar o monitoramento.') } });
    } finally {
      setAlternandoWatchdog(false);
    }
  }, [watchdog?.ativo]);

  const rodarTesteModelo = useCallback(async () => {
    setTestandoModelo(true);
    try {
      const sondaAtual = sondaManual ?? watchdog?.sondaPorta ?? null;
      const modeloAtivo = estado.status?.modelo ?? modeloPreferidoDaSonda(sondaAtual);
      setTesteModelo(await testarModeloVm(modeloAtivo));
    } catch (erro: unknown) {
      setTesteModelo({
        versaoContrato: 1,
        sucesso: false,
        modelo: estado.status?.modelo ?? MODELO_PADRAO_MVP,
        resposta: null,
        latenciaMs: null,
        detalhe: mensagemDe(erro, 'Não foi possível testar a resposta do modelo.'),
      });
    } finally {
      setTestandoModelo(false);
    }
  }, [estado.status?.modelo, sondaManual, watchdog?.sondaPorta]);

  const copiarEndpoint = useCallback((url: string) => {
    void navigator.clipboard
      ?.writeText(url)
      .then(() => {
        setCopiado(true);
        window.setTimeout(() => setCopiado(false), 1600);
      })
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    if (!iniciadoRef.current) {
      iniciadoRef.current = true;
      void operar({ tipo: 'situacao' }, tarefaCarregarAbertura({ situacao: situacaoVm, perfis: listarPerfisVm }));
      void situacaoWatchdogVm().then(setWatchdog).catch(() => undefined);
      void checarPorta();
    }
  }, [checarPorta, operar]);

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

  useEffect(() => {
    let ativo = true;
    const inscricaoVm = ouvirEventosVm(
      (evento) => {
        if (ativo) despachar({ tipo: 'evento', evento });
      },
      () => despachar({ tipo: 'aviso', aviso: { nivel: 'erro', texto: MENSAGEM_EVENTO_VM } }),
    );
    const inscricaoWatchdog = ouvirEventosWatchdog((situacao) => {
      if (ativo) {
        setWatchdog(situacao);
        if (situacao.sondaPorta) {
          setSondaManual(situacao.sondaPorta);
        }
      }
    });
    inscricaoVm.catch(() => despachar({ tipo: 'aviso', aviso: { nivel: 'erro', texto: MENSAGEM_EVENTO_VM } }));
    inscricaoWatchdog.catch(() => undefined);
    return () => {
      ativo = false;
      void inscricaoVm.then((remover) => remover()).catch(() => undefined);
      void inscricaoWatchdog.then((remover) => remover()).catch(() => undefined);
    };
  }, []);

  useEffect(() => {
    const registro = registroRef.current;
    if (registro) registro.scrollTop = registro.scrollHeight;
  }, [estado.linhas.length]);

  const ocupada = ocupadaCompat(estado);
  const perfil = perfilSelecionado(estado);
  const principal = perfilPrincipal(estado.perfis);
  const secundarios = perfisSecundarios(estado.perfis);
  const secundarioEscolhido = secundarios.find((item) => item.indice === estado.perfilIndice) ?? null;

  const reservando = estado.operacaoVm?.tipo === 'iniciar';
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

  const statusExibido = watchdog?.statusVm ?? estado.status;
  const sondaExibida = sondaManual ?? watchdog?.sondaPorta ?? null;
  const resumoPorta = resumoDaPorta(sondaExibida);
  const endpointAtual = statusExibido?.endpointUrl ?? sondaExibida?.endpointUrl ?? ENDPOINT_LOCAL_PADRAO;
  const modeloAlvo = statusExibido?.modelo ?? modeloPreferidoDaSonda(sondaExibida);

  const resumoConsumo = resumoParaDecisao(consumo.tipo === 'lida' ? consumo.situacao : null, agora);
  const ultimaConsumo = consumo.tipo === 'lida' ? consumo.situacao.ultima : null;
  const autonomiaTexto =
    ultimaConsumo?.leitura.autonomiaHoras != null
      ? `${formatarNumeroPtBr(ultimaConsumo.leitura.autonomiaHoras, 1)} h`
      : '—';

  const dialogoIniciar =
    estado.dialogo === 'iniciar' && perfil !== null
      ? textoDialogoIniciar(perfil, { linhaSaldo: linhaSaldoDialogo(resumoConsumo), vmJaLigada: vmJaLigada(estado) })
      : null;
  const resumoVm = resumoApresentado(estado);
  const statusAnterior = statusEhAnterior(estado);
  const situacaoDosPerfis = situacaoPerfis(estado);
  const motivoDesligados = motivoControlesDesligados(estado);
  const acaoLauncher =
    estado.situacao?.launcherDisponivel === false
      ? { rotulo: 'Ver no Diagnóstico', aoAcionar: () => irPara('diagnostico') }
      : undefined;

  const alertaWatchdog = watchdog?.alerta ?? null;
  const mostrarReabrirNoAlerta =
    alertaWatchdog !== null &&
    (alertaWatchdog.tipo === 'tunelCaiu' || alertaWatchdog.tipo === 'apiSemResposta') &&
    podeReabrirTunel(estado);

  return (
    <section aria-labelledby="titulo-painel-vm" aria-busy={ocupada || undefined} className="space-y-5">
      <header className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 id="titulo-painel-vm" className="text-2xl font-semibold">
            Painel da VM
          </h1>
          <p className="mt-1 text-sm text-texto-suave">
            Controle a VM no WSL, monitore porta SSH (18100), saúde da sessão e consumo de UC
          </p>
          <p className="mt-1 text-xs text-texto-suave">{TEXTO_NOTA_COMPATIBILIDADE}</p>
        </div>

        <div className="flex flex-wrap items-center gap-2 rounded-lg border border-borda bg-superficie px-3 py-2 text-xs">
          <EstadoIndicador
            estado={watchdog?.ativo ? (watchdog.verificando ? 'andamento' : 'ok') : 'desconhecido'}
            rotulo={
              watchdog?.ativo
                ? watchdog.verificando
                  ? 'Verificando…'
                  : `Monitorando (${watchdog.intervaloSegundos} s)`
                : 'Monitoramento pausado'
            }
          />
          {watchdog?.ultimaVerificacaoUtc && (
            <span className="text-texto-suave">
              Última checagem: {formatarDataHoraPtBr(watchdog.ultimaVerificacaoUtc)}
            </span>
          )}
          <Botao
            variante="fantasma"
            disabled={alternandoWatchdog}
            onClick={() => void alternarWatchdog()}
          >
            {watchdog?.ativo ? <Pause aria-hidden="true" className="size-3.5" /> : <Activity aria-hidden="true" className="size-3.5" />}
            {watchdog?.ativo ? 'Pausar' : 'Ativar monitoramento'}
          </Botao>
          <Botao
            variante="fantasma"
            disabled={!podeAtualizarStatus(estado) && sondandoPorta}
            onClick={() => {
              void checarPorta();
              if (podeAtualizarStatus(estado)) void executar({ tipo: 'status' });
            }}
          >
            <RefreshCw aria-hidden="true" className="size-3.5" />
            Verificar agora
          </Botao>
        </div>
      </header>

      {alertaWatchdog && (
        <Aviso
          nivel={nivelDaFaixa(alertaWatchdog.nivel)}
          papel={alertaWatchdog.nivel === 'erro' ? 'alert' : 'status'}
          acao={
            mostrarReabrirNoAlerta
              ? { rotulo: 'Reabrir túnel SSH', aoAcionar: () => void executar({ tipo: 'reabrirTunel' }) }
              : undefined
          }
        >
          {alertaWatchdog.mensagem}
        </Aviso>
      )}

      {espera && (
        <div className="flex flex-wrap items-center gap-x-6 gap-y-3 rounded-lg border border-andamento/60 bg-superficie p-4 text-sm">
          <div role="status" aria-live="polite" className="flex items-center gap-3">
            <LoaderCircle aria-hidden="true" className="size-5 shrink-0 motion-safe:animate-spin text-andamento" />
            <span>
              Reservando a VM no Colab: <strong className="font-semibold">{espera.perfil}</strong>
            </span>
          </div>
          <p className="text-texto-suave">
            Tempo decorrido <span className="font-mono tabular-nums text-texto">{espera.tempo ?? '--:--'}</span>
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

      {/* Grade de 4 cartões de saúde em tempo real */}
      <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-4">
        {/* Cartão 1: VM no Colab */}
        <article className="flex flex-col justify-between gap-3 rounded-lg border border-borda bg-superficie p-4">
          <div className="space-y-2">
            <h2 className="flex items-center gap-2 text-base font-semibold">
              <Terminal aria-hidden="true" className="size-4 text-texto-suave" />
              VM no Colab
            </h2>
            <EstadoIndicador
              estado={statusExibido?.nivel ?? resumoVm?.nivel ?? 'desconhecido'}
              rotulo={statusExibido?.estadoTexto ?? resumoVm?.rotulo ?? 'Ainda não verificada'}
            />
            {statusAnterior && (
              <p className="text-xs text-texto-suave">Leitura anterior à operação em andamento.</p>
            )}
            <dl className="space-y-1 text-xs">
              <div className="flex justify-between gap-2">
                <dt className="text-texto-suave">GPU</dt>
                <dd className="text-right font-medium">{statusExibido?.gpuTexto ?? 'Desconhecido'}</dd>
              </div>
              <div className="flex justify-between gap-2">
                <dt className="text-texto-suave">VRAM</dt>
                <dd className="text-right font-medium">{statusExibido?.vramTexto ?? 'Desconhecido'}</dd>
              </div>
              <div className="flex justify-between gap-2">
                <dt className="text-texto-suave">Ollama</dt>
                <dd className="text-right font-medium">{statusExibido?.ollamaTexto ?? 'Desconhecido'}</dd>
              </div>
              <div className="flex justify-between gap-2">
                <dt className="text-texto-suave">Modelo</dt>
                <dd className="truncate text-right font-mono">{statusExibido?.modelo ?? '—'}</dd>
              </div>
            </dl>
          </div>
          <p className="text-xs text-texto-suave" aria-live="polite">
            Fase: {estado.fase}
          </p>
        </article>

        {/* Cartão 2: Porta SSH e Túnel */}
        <article className="flex flex-col justify-between gap-3 rounded-lg border border-borda bg-superficie p-4">
          <div className="space-y-2">
            <h2 className="flex items-center gap-2 text-base font-semibold">
              <PlugZap aria-hidden="true" className="size-4 text-texto-suave" />
              Porta SSH ({sondaExibida?.porta ?? statusExibido?.portaLocal ?? 18100})
            </h2>
            <EstadoIndicador estado={resumoPorta.nivel} rotulo={resumoPorta.rotulo} />
            <dl className="space-y-1 text-xs">
              <div className="flex justify-between gap-2">
                <dt className="text-texto-suave">Túnel</dt>
                <dd className="text-right font-medium">{statusExibido?.statusTunelTexto ?? 'Desconhecido'}</dd>
              </div>
              <div className="flex justify-between gap-2">
                <dt className="text-texto-suave">Processo SSH</dt>
                <dd className="text-right font-medium">
                  {rotuloSimNao(statusExibido?.tunelAtivo, 'Ativo', 'Inativo')}
                </dd>
              </div>
              <div className="flex justify-between gap-2">
                <dt className="text-texto-suave">Porta 127.0.0.1</dt>
                <dd className="text-right font-medium">
                  {rotuloSimNao(sondaExibida?.portaAberta ?? statusExibido?.portaSshAberta, 'Aberta', 'Fechada')}
                </dd>
              </div>
              <div className="flex justify-between gap-2">
                <dt className="text-texto-suave">API /v1/models</dt>
                <dd className="text-right font-medium">
                  {sondaExibida
                    ? sondaExibida.apiRespondendo
                      ? sondaExibida.latenciaMs !== null
                        ? `OK (${sondaExibida.latenciaMs} ms)`
                        : 'OK'
                      : 'Sem resposta'
                    : '—'}
                </dd>
              </div>
            </dl>
          </div>
          <div className="flex flex-wrap gap-2">
            <Botao variante="fantasma" disabled={sondandoPorta} onClick={() => void checarPorta()}>
              {sondandoPorta ? (
                <LoaderCircle aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
              ) : (
                <PlugZap aria-hidden="true" className="size-3.5" />
              )}
              Testar porta
            </Botao>
            <Botao
              variante="fantasma"
              disabled={!podeReabrirTunel(estado)}
              onClick={() => void executar({ tipo: 'reabrirTunel' })}
            >
              Reabrir túnel
            </Botao>
          </div>
        </article>

        {/* Cartão 3: Consumo de UC */}
        <article className="flex flex-col justify-between gap-3 rounded-lg border border-borda bg-superficie p-4">
          <div className="space-y-2">
            <h2 className="flex items-center gap-2 text-base font-semibold">
              <Gauge aria-hidden="true" className="size-4 text-texto-suave" />
              Consumo de UC
            </h2>
            <EstadoIndicador
              estado={ultimaConsumo?.estadoLeitura === 'disponivel' ? 'ok' : erroUc ? 'erro' : 'desconhecido'}
              rotulo={resumoConsumo.conhecido ? resumoConsumo.saldo : 'Sem leitura recente'}
            />
            <dl className="space-y-1 text-xs">
              <div className="flex justify-between gap-2">
                <dt className="text-texto-suave">Taxa atual</dt>
                <dd className="text-right font-medium">{resumoConsumo.taxa}</dd>
              </div>
              <div className="flex justify-between gap-2">
                <dt className="text-texto-suave">Autonomia est.</dt>
                <dd className="text-right font-medium">{autonomiaTexto}</dd>
              </div>
              <div className="flex justify-between gap-2">
                <dt className="text-texto-suave">Leitura</dt>
                <dd className="text-right font-medium">
                  {consumo.tipo === 'falhou' ? 'Indisponível' : resumoConsumo.idade}
                </dd>
              </div>
            </dl>
            {erroUc && <p className="text-xs text-erro">{erroUc}</p>}
            {resumoConsumo.aviso && !erroUc && <p className="text-xs text-atencao">{resumoConsumo.aviso}</p>}
          </div>
          <div className="flex flex-wrap gap-2">
            <Botao variante="fantasma" disabled={consultandoUc} onClick={() => void atualizarUcAgora()}>
              {consultandoUc ? (
                <LoaderCircle aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
              ) : (
                <RefreshCw aria-hidden="true" className="size-3.5" />
              )}
              {consultandoUc ? 'Lendo…' : 'Atualizar UC'}
            </Botao>
            <Botao variante="fantasma" onClick={() => irPara('consumo')}>
              Ver histórico
            </Botao>
          </div>
        </article>

        {/* Cartão 4: OpenCode / T3 Code */}
        <article className="flex flex-col justify-between gap-3 rounded-lg border border-borda bg-superficie p-4">
          <div className="space-y-2">
            <h2 className="flex items-center gap-2 text-base font-semibold">
              <Bot aria-hidden="true" className="size-4 text-texto-suave" />
              OpenCode / T3 Code
            </h2>
            <div className="flex items-center gap-1 rounded border border-borda bg-fundo px-2 py-1 font-mono text-xs">
              <span className="min-w-0 flex-1 truncate">{endpointAtual}</span>
              <button
                type="button"
                aria-label="Copiar endpoint local"
                onClick={() => copiarEndpoint(endpointAtual)}
                className="shrink-0 rounded p-1 text-texto-suave hover:bg-superficie-elevada hover:text-texto"
              >
                {copiado ? <Check aria-hidden="true" className="size-3.5 text-ok" /> : <Copy aria-hidden="true" className="size-3.5" />}
              </button>
            </div>
            <p className="truncate font-mono text-xs text-texto-suave" title={modeloAlvo}>
              {modeloAlvo}
            </p>
            {testeModelo && (
              <p className={`text-xs ${testeModelo.sucesso ? 'text-ok' : 'text-erro'}`}>
                {testeModelo.sucesso
                  ? `OK (${testeModelo.latenciaMs ?? '?'} ms): ${testeModelo.resposta ?? ''}`
                  : testeModelo.detalhe}
              </p>
            )}
          </div>
          <div className="flex flex-wrap gap-2">
            <Botao variante="fantasma" disabled={testandoModelo} onClick={() => void rodarTesteModelo()}>
              {testandoModelo ? (
                <LoaderCircle aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
              ) : (
                <Send aria-hidden="true" className="size-3.5" />
              )}
              {testandoModelo ? 'Testando…' : 'Testar modelo'}
            </Botao>
            <Botao variante="fantasma" onClick={() => irPara('opencode-t3')}>
              Configurar
            </Botao>
          </div>
        </article>
      </div>

      {/* Seleção de perfil: Gemma 4 26B Q4 / L4 (32K) em destaque + secundários recolhíveis */}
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
        className="space-y-3"
        hidden={situacaoDosPerfis === 'falhou'}
        disabled={ocupada || estado.perfis.length === 0}
      >
        <legend className="text-base font-semibold">Perfil da VM</legend>
        {estado.perfis.length === 0 ? (
          <p className="text-sm text-texto-suave">
            {situacaoDosPerfis === 'vazio' ? 'Nenhum perfil de VM foi encontrado.' : 'Lendo os perfis…'}
          </p>
        ) : (
          <>
            {principal && (
              <label
                className={`flex items-start gap-3 rounded-lg border p-4 text-sm ${
                  principal.indice === estado.perfilIndice
                    ? 'opcao-escolhida border-destaque bg-superficie-elevada'
                    : 'border-borda bg-superficie'
                } ${ocupada ? 'cursor-not-allowed' : 'cursor-pointer'}`}
              >
                <input
                  type="radio"
                  name="perfil-vm"
                  className="radio-central mt-0.5"
                  checked={principal.indice === estado.perfilIndice}
                  onChange={() => despachar({ tipo: 'selecionar', indice: principal.indice })}
                />
                <span className="min-w-0 flex-1 space-y-1">
                  <span className="flex flex-wrap items-center gap-2 font-medium">
                    <span>
                      {principal.indice}. {principal.nome}
                    </span>
                    <span className="rounded border border-ok/50 bg-ok/10 px-2 py-0.5 text-xs font-medium text-ok">
                      Padrão recomendado
                    </span>
                  </span>
                  <span className="block break-words text-texto-suave">{detalhePerfil(principal)}</span>
                  <span className="block text-xs text-texto-suave">
                    Flash Attention ativo • KV cache q8_0 • keep_alive=-1
                  </span>
                </span>
              </label>
            )}

            {secundarios.length > 0 && (
              <details
                className="rounded-lg border border-borda bg-superficie px-4 py-3"
                open={secundarioEscolhido !== null || undefined}
              >
                <summary className="cursor-pointer text-sm font-medium text-texto">
                  Outros perfis de GPU / modelo ({secundarios.length} opções)
                  {secundarioEscolhido && (
                    <span className="ml-2 text-xs font-normal text-destaque">
                      • Selecionado: {secundarioEscolhido.indice}. {secundarioEscolhido.nome}
                    </span>
                  )}
                </summary>
                <div className="mt-3 grid gap-2 md:grid-cols-2">
                  {secundarios.map((item) => (
                    <label
                      key={item.indice}
                      className={`flex items-start gap-3 rounded-lg border p-3 text-sm ${
                        item.indice === estado.perfilIndice
                          ? 'opcao-escolhida border-destaque bg-superficie-elevada'
                          : 'border-borda bg-fundo'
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
                        <span className="block break-words text-xs text-texto-suave">{detalhePerfil(item)}</span>
                      </span>
                    </label>
                  ))}
                </div>
              </details>
            )}
          </>
        )}
      </fieldset>

      {/* Registro de execução */}
      <section aria-labelledby="titulo-registro" className="space-y-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 id="titulo-registro" className="flex items-center gap-2 text-base font-semibold">
            <SquareTerminal aria-hidden="true" className="size-4" />
            Registro de execução
          </h2>
          <Botao
            variante="fantasma"
            disabled={!podeUsarOpenCode(estado)}
            onClick={() => executar({ tipo: 'centralAntiga' })}
          >
            <Terminal aria-hidden="true" className="size-4" />
            Abrir menu de terminal (Colab-T3.bat)
          </Botao>
        </div>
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

      {/* Barra fixa de ações */}
      <section
        aria-labelledby="titulo-decisao"
        className="barra-fixa barra-decisao sticky -bottom-6 z-10 -mx-6 space-y-2 border-t border-borda bg-fundo px-6 py-3"
      >
        <h2 id="titulo-decisao" className="sr-only">
          Ações da VM
        </h2>
        <div className="flex flex-wrap items-center gap-3">
          <Botao onClick={() => executar({ tipo: 'iniciar' })} disabled={!podeIniciar(estado)}>
            <Play aria-hidden="true" className="size-4" />
            Iniciar VM no Colab
          </Botao>
          <Botao variante="fantasma" onClick={() => executar({ tipo: 'parar' })} disabled={!podeParar(estado)}>
            <Square aria-hidden="true" className="size-4" />
            Parar VM
          </Botao>
          <Botao variante="fantasma" onClick={() => executar({ tipo: 'reabrirTunel' })} disabled={!podeReabrirTunel(estado)}>
            <PlugZap aria-hidden="true" className="size-4" />
            Reabrir túnel SSH
          </Botao>
          <Botao variante="fantasma" onClick={() => executar({ tipo: 'status' })} disabled={!podeAtualizarStatus(estado)}>
            <RefreshCw aria-hidden="true" className="size-4" />
            Atualizar estado
          </Botao>
          <p role="status" aria-live="polite" className="flex min-h-5 items-center gap-2 text-sm">
            {operacaoRotulo ? (
              <>
                <LoaderCircle aria-hidden="true" className="size-4 shrink-0 motion-safe:animate-spin text-andamento" />
                <span>{operacaoRotulo}</span>
              </>
            ) : (
              <span className="text-texto-suave">{estado.fase}</span>
            )}
          </p>
        </div>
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
