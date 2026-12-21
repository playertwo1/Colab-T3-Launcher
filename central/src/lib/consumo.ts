import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { ErroComando, mensagemDeErroComando } from './comando';
import {
  lerAtualizacaoConsumo,
  lerEventoConsumo,
  lerHistoricoConsumo,
  lerSituacaoConsumo,
  type AtualizacaoConsumo,
  type EventoConsumo,
  type HistoricoConsumo,
  type SituacaoConsumo,
} from './contratos-consumo';

/** Nome do evento emitido pelo Rust a cada coleta do monitoramento. */
export const EVENTO_CONSUMO = 'consumo://evento';

const MENSAGEM_CONSULTA = 'Não foi possível consultar o consumo. Tente de novo.';
const MENSAGEM_MONITORAMENTO = 'Não foi possível alterar o monitoramento de consumo.';
const MENSAGEM_HISTORICO = 'Não foi possível ler o histórico de consumo.';

async function chamar(comando: string, argumentos: Record<string, unknown>, padrao: string): Promise<unknown> {
  try {
    return await invoke<unknown>(comando, argumentos);
  } catch (erro: unknown) {
    throw new ErroComando(mensagemDeErroComando(erro, padrao));
  }
}

/** Uma leitura agora. Recusada enquanto o monitoramento estiver ativo. */
export async function consultarConsumo(): Promise<AtualizacaoConsumo> {
  const bruto = await chamar('consumo_consultar', {}, MENSAGEM_CONSULTA);
  return lerAtualizacaoConsumo(bruto);
}

export async function iniciarMonitoramento(): Promise<SituacaoConsumo> {
  const bruto = await chamar('consumo_iniciar_monitoramento', {}, MENSAGEM_MONITORAMENTO);
  return lerSituacaoConsumo(bruto);
}

export async function pararMonitoramento(): Promise<SituacaoConsumo> {
  const bruto = await chamar('consumo_parar_monitoramento', {}, MENSAGEM_MONITORAMENTO);
  return lerSituacaoConsumo(bruto);
}

export async function situacaoConsumo(): Promise<SituacaoConsumo> {
  const bruto = await chamar('consumo_situacao', {}, MENSAGEM_CONSULTA);
  return lerSituacaoConsumo(bruto);
}

/** Últimos registros do histórico. O Rust valida o limite (1 a 5000). */
export async function historicoConsumo(limite?: number): Promise<HistoricoConsumo> {
  const argumentos = limite === undefined ? {} : { limite };
  const bruto = await chamar('consumo_historico', argumentos, MENSAGEM_HISTORICO);
  return lerHistoricoConsumo(bruto);
}

/**
 * Assina `consumo://evento`. Eventos fora do contrato não chegam à tela: vão para
 * `aoContratoInvalido`, se for informado.
 */
export async function ouvirEventosConsumo(
  aoReceber: (evento: EventoConsumo) => void,
  aoContratoInvalido?: (erro: unknown) => void,
): Promise<UnlistenFn> {
  return listen<unknown>(EVENTO_CONSUMO, (evento) => {
    let valido: EventoConsumo;
    try {
      valido = lerEventoConsumo(evento.payload);
    } catch (erro: unknown) {
      aoContratoInvalido?.(erro);
      return;
    }
    aoReceber(valido);
  });
}
