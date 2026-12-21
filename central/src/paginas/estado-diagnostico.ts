import type { EstadoItem } from '../lib/contratos';

// Regras do botão "Exportar diagnóstico", separadas da página para serem testadas sem o WebView.

/** Resultado da última tentativa de exportar, mostrado abaixo do botão. */
export type SituacaoExportacao =
  | { tipo: 'nenhuma' }
  | { tipo: 'exportado'; nomeArquivo: string }
  | { tipo: 'erro'; mensagem: string };

/** O botão só fica livre com uma verificação concluída e sem exportação em andamento. */
export function podeExportarDiagnostico(verificacaoConcluida: boolean, exportando: boolean): boolean {
  return verificacaoConcluida && !exportando;
}

export function rotuloExportarDiagnostico(exportando: boolean): string {
  return exportando ? 'Exportando…' : 'Exportar diagnóstico';
}

export function textoExportado(nomeArquivo: string): string {
  return `Diagnóstico exportado com sucesso: ${nomeArquivo}.`;
}

const GRAVIDADE: Record<EstadoItem, number> = {
  erro: 0,
  atencao: 1,
  andamento: 2,
  desconhecido: 3,
  ok: 4,
};

/**
 * Itens com Erro ou Atenção primeiro, depois os não verificados e, por fim, os concluídos. Dentro
 * de cada grupo a ordem original da consulta é mantida (a ordenação é estável e não altera a lista).
 */
export function ordenarPorGravidade<T extends { estado: EstadoItem }>(itens: readonly T[]): T[] {
  return itens
    .map((item, posicao) => ({ item, posicao }))
    .sort((a, b) => GRAVIDADE[a.item.estado] - GRAVIDADE[b.item.estado] || a.posicao - b.posicao)
    .map(({ item }) => item);
}

export interface ResumoVerificacao {
  concluidos: number;
  total: number;
  obrigatoriosComProblema: number;
  /** Frase de destaque: quantos itens obrigatórios têm problema. */
  alerta: string;
  /** Frase de apoio: quantos itens foram concluídos. */
  apoio: string;
  nivel: EstadoItem;
}

/** Contagens da verificação. O destaque vai para o que exige ação (obrigatórios com problema). */
export function resumoVerificacao(itens: ReadonlyArray<{ estado: EstadoItem; opcional: boolean }>): ResumoVerificacao {
  const total = itens.length;
  const concluidos = itens.filter((item) => item.estado === 'ok').length;
  const obrigatoriosComProblema = itens.filter((item) => !item.opcional && item.estado !== 'ok').length;
  const alerta =
    obrigatoriosComProblema === 0
      ? 'Nenhum item obrigatório com problema.'
      : `${obrigatoriosComProblema} ${obrigatoriosComProblema === 1 ? 'item obrigatório com problema' : 'itens obrigatórios com problema'}.`;
  return {
    concluidos,
    total,
    obrigatoriosComProblema,
    alerta,
    apoio: `Verificação concluída: ${concluidos} de ${total} itens concluídos.`,
    nivel: obrigatoriosComProblema === 0 ? 'ok' : itens.some((item) => !item.opcional && item.estado === 'erro') ? 'erro' : 'atencao',
  };
}

/** Mesmo rótulo na falha da consulta e no resultado: a ação é a mesma nos dois estados. */
export const ROTULO_VERIFICAR_DE_NOVO = 'Verificar de novo';

export const TEXTO_DEPOIS_DE_CORRIGIR = 'Depois de corrigir um item, use Verificar de novo.';
