// Estado da página Consumo: função pura de redução e seletores, sem depender do WebView.
// A página (`PaginaConsumo.tsx`) só despacha ações e renderiza o que este módulo decide.

import { historicoConsumo, situacaoConsumo } from '../lib/consumo';
import type {
  AtualizacaoConsumo,
  EventoConsumo,
  HistoricoConsumo,
  RegistroHistoricoConsumo,
  SituacaoConsumo,
} from '../lib/contratos-consumo';

/** Quantos registros do histórico a tela pede (o Rust aceita de 1 a 5000). */
export const LIMITE_HISTORICO = 500;

/** Operação em andamento. Enquanto houver uma, os botões ficam desabilitados. */
export type OperacaoConsumo = 'consultar' | 'iniciar' | 'parar';

/** Qual ação o botão "Tentar de novo" repete. */
export type AcaoTentar = 'inicio' | 'consultar' | 'iniciar' | 'parar';

export interface ErroPaginaConsumo {
  mensagem: string;
  tentar: AcaoTentar;
}

export interface EstadoPaginaConsumo {
  carregandoInicio: boolean;
  operacao: OperacaoConsumo | null;
  monitorando: boolean;
  /** Última coleta conhecida (avulsa, do monitoramento ou da situação inicial). `null` = nunca consultado. */
  atualizacao: AtualizacaoConsumo | null;
  registros: RegistroHistoricoConsumo[];
  linhasCorrompidas: number;
  erro: ErroPaginaConsumo | null;
  /** Aviso não fatal (falha ao gravar histórico, evento fora do formato). */
  aviso: string | null;
}

export const ESTADO_INICIAL_CONSUMO: EstadoPaginaConsumo = {
  carregandoInicio: true,
  operacao: null,
  monitorando: false,
  atualizacao: null,
  registros: [],
  linhasCorrompidas: 0,
  erro: null,
  aviso: null,
};

export type AcaoPaginaConsumo =
  | { tipo: 'recarregando' }
  | { tipo: 'carregado'; situacao: SituacaoConsumo; historico: HistoricoConsumo }
  | { tipo: 'iniciou'; operacao: OperacaoConsumo }
  | { tipo: 'terminou' }
  | { tipo: 'situacao'; situacao: SituacaoConsumo }
  | { tipo: 'atualizacao'; atualizacao: AtualizacaoConsumo }
  | { tipo: 'historico'; historico: HistoricoConsumo }
  | { tipo: 'evento'; evento: EventoConsumo }
  | { tipo: 'erro'; erro: ErroPaginaConsumo }
  | { tipo: 'aviso'; mensagem: string };

export function reduzirConsumo(estado: EstadoPaginaConsumo, acao: AcaoPaginaConsumo): EstadoPaginaConsumo {
  switch (acao.tipo) {
    case 'recarregando':
      return { ...estado, carregandoInicio: true, erro: null };
    case 'carregado':
      return {
        ...estado,
        carregandoInicio: false,
        erro: null,
        monitorando: acao.situacao.monitorando,
        // Consulta avulsa ainda em curso (a página foi aberta no meio): botões travados até o evento.
        operacao: acao.situacao.consultando ? 'consultar' : estado.operacao,
        atualizacao: acao.situacao.ultima ?? estado.atualizacao,
        registros: acao.historico.registros,
        linhasCorrompidas: acao.historico.linhasCorrompidas,
      };
    case 'iniciou':
      return { ...estado, operacao: acao.operacao, erro: null };
    case 'terminou':
      return { ...estado, operacao: null };
    case 'situacao':
      return {
        ...estado,
        monitorando: acao.situacao.monitorando,
        atualizacao: acao.situacao.ultima ?? estado.atualizacao,
      };
    case 'atualizacao':
      return { ...estado, atualizacao: acao.atualizacao };
    case 'historico':
      return {
        ...estado,
        registros: acao.historico.registros,
        linhasCorrompidas: acao.historico.linhasCorrompidas,
      };
    case 'evento':
      return reduzirEvento(estado, acao.evento);
    case 'erro':
      return { ...estado, carregandoInicio: false, operacao: null, erro: acao.erro };
    case 'aviso':
      return { ...estado, aviso: acao.mensagem };
  }
}

function reduzirEvento(estado: EstadoPaginaConsumo, evento: EventoConsumo): EstadoPaginaConsumo {
  if (evento.tipo === 'atualizado') {
    // Só o monitoramento emite coletas, então receber uma significa que ele está ativo.
    return { ...estado, monitorando: true, atualizacao: evento };
  }
  if (evento.tipo === 'consultaAvulsaFalhou') {
    // A consulta terminou sem resultado: libera os botões e mostra o erro com "Tentar de novo".
    return {
      ...estado,
      operacao: estado.operacao === 'consultar' ? null : estado.operacao,
      erro: { mensagem: evento.mensagem, tentar: 'consultar' },
    };
  }
  if (evento.tipo === 'consultaAvulsa') {
    // Fim da consulta avulsa, pela página aberta ou por uma que estava em curso ao reabrir.
    return {
      ...estado,
      atualizacao: evento,
      operacao: estado.operacao === 'consultar' ? null : estado.operacao,
    };
  }
  if (evento.tipo === 'encerrado') {
    return { ...estado, monitorando: false };
  }
  return { ...estado, aviso: evento.mensagem };
}

/** O botão "Atualizar consumo" só roda com o monitoramento parado (o Rust recusa o contrário). */
export function podeAtualizar(estado: EstadoPaginaConsumo): boolean {
  return estado.operacao === null && !estado.monitorando && !estado.carregandoInicio;
}

export function podeAlternarMonitoramento(estado: EstadoPaginaConsumo): boolean {
  return estado.operacao === null && !estado.carregandoInicio;
}

export function rotuloMonitoramento(estado: EstadoPaginaConsumo): string {
  return estado.monitorando ? 'Parar monitoramento' : 'Iniciar monitoramento';
}

export function textoMonitoramento(estado: EstadoPaginaConsumo): string {
  return estado.monitorando
    ? 'Monitoramento ativo: as leituras chegam automaticamente, a cada coleta.'
    : 'Monitoramento parado: os valores só são atualizados quando você pede Atualizar consumo.';
}

/** Situação e histórico da abertura da página, em uma ida ao Rust. */
export async function carregarInicioConsumo(): Promise<{ situacao: SituacaoConsumo; historico: HistoricoConsumo }> {
  const [situacao, historico] = await Promise.all([situacaoConsumo(), historicoConsumo(LIMITE_HISTORICO)]);
  return { situacao, historico };
}

/** Mensagem do erro quando ele é um `Error` com texto; senão, a mensagem padrão da operação. */
export function mensagemDeFalha(erro: unknown, padrao: string): string {
  return erro instanceof Error && erro.message.trim() !== '' ? erro.message : padrao;
}
