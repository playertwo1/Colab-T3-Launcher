import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { lerOperacaoIniciada, type OperacaoIniciada } from './contratos-controle-vm';
import { chamarControle, ErroControle } from './controle-vm';
import {
  lerCancelamentoTroca,
  lerConferenciaSessoes,
  lerEventoTroca,
  lerResultadoAbrirNotebook,
  lerSessaoEstado,
  MODALIDADES,
  type CancelamentoTroca,
  type ConferenciaSessoes,
  type EventoTroca,
  type Modalidade,
  type ResultadoAbrirNotebook,
  type SessaoEstado,
} from './contratos-sessao';

/** Nome do evento emitido pelo Rust a cada gravação de `troca.json` e no fim da troca. */
export const EVENTO_TROCA = 'sessao://troca';

const MENSAGEM_ESTADO = 'Não consegui atualizar o estado da sessão.';
const MENSAGEM_CONFERIR = 'Não consegui conferir as sessões no Colab.';
const MENSAGEM_ABRIR = 'Não consegui abrir o notebook.';
const MENSAGEM_INICIAR_TROCA = 'Não consegui iniciar a troca.';
const MENSAGEM_RETOMAR_TROCA = 'Não consegui retomar a troca.';
const MENSAGEM_CANCELAR_TROCA = 'Não consegui cancelar a troca.';

function exigirModalidade(modalidade: string): Modalidade {
  if (!(MODALIDADES as readonly string[]).includes(modalidade)) {
    throw new ErroControle('falha', 'Modalidade desconhecida.');
  }
  return modalidade as Modalidade;
}

/** `vm.json` das duas modalidades e a troca pendente em `troca.json`. */
export async function estadoSessao(): Promise<SessaoEstado> {
  return lerSessaoEstado(await chamarControle('sessao_estado', {}, MENSAGEM_ESTADO));
}

/** `colab sessions` (até 75 s). Lista vazia não prova que não há VM aberta pelo navegador. */
export async function conferirSessoes(): Promise<ConferenciaSessoes> {
  return lerConferenciaSessoes(await chamarControle('sessoes_conferir', {}, MENSAGEM_CONFERIR));
}

/**
 * Abre o notebook da modalidade, a partir da URL dos ajustes. Nunca inicia a VM. Se o resultado
 * for `confirmacaoNecessaria`, mostre o diálogo e chame de novo com `confirmado: true`.
 */
export async function abrirNotebook(modalidade: Modalidade, confirmado = false): Promise<ResultadoAbrirNotebook> {
  const valida = exigirModalidade(modalidade);
  return lerResultadoAbrirNotebook(
    await chamarControle('sessao_abrir_notebook', { modalidade: valida, confirmado }, MENSAGEM_ABRIR),
  );
}

/** Inicia a troca para `destino`. O andamento e o fim chegam por `sessao://troca`. */
export async function iniciarTroca(destino: Modalidade): Promise<OperacaoIniciada> {
  const valido = exigirModalidade(destino);
  return lerOperacaoIniciada(await chamarControle('troca_iniciar', { destino: valido }, MENSAGEM_INICIAR_TROCA));
}

/**
 * Retoma a troca pendente. `confirmacaoNavegador` é a resposta da pessoa a "nenhuma VM ligada
 * no navegador?"; sem ela a troca para antes de liberar a outra VM.
 */
export async function retomarTroca(confirmacaoNavegador?: boolean): Promise<OperacaoIniciada> {
  const argumentos = confirmacaoNavegador === undefined ? {} : { confirmacaoNavegador };
  return lerOperacaoIniciada(await chamarControle('troca_retomar', argumentos, MENSAGEM_RETOMAR_TROCA));
}

/** Cancela a troca enquanto o encerramento da sessão ainda não começou. */
export async function cancelarTroca(): Promise<CancelamentoTroca> {
  return lerCancelamentoTroca(await chamarControle('troca_cancelar', {}, MENSAGEM_CANCELAR_TROCA));
}

/** Assina `sessao://troca`. Evento fora do contrato vai para `aoContratoInvalido`. */
export async function ouvirEventosTroca(
  aoReceber: (evento: EventoTroca) => void,
  aoContratoInvalido?: (erro: unknown) => void,
): Promise<UnlistenFn> {
  return listen<unknown>(EVENTO_TROCA, (evento) => {
    let valido: EventoTroca;
    try {
      valido = lerEventoTroca(evento.payload);
    } catch (erro: unknown) {
      aoContratoInvalido?.(erro);
      return;
    }
    aoReceber(valido);
  });
}
