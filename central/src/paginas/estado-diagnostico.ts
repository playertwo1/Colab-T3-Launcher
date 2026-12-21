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

/** Mesmo rótulo na falha da consulta e no resultado: a ação é a mesma nos dois estados. */
export const ROTULO_VERIFICAR_DE_NOVO = 'Verificar de novo';

export const TEXTO_DEPOIS_DE_CORRIGIR = 'Depois de corrigir um item, use Verificar de novo.';
