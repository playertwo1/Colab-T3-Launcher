import { invoke } from '@tauri-apps/api/core';
import {
  lerConsultaDiagnostico,
  lerExportacaoDiagnostico,
  type ConsultaDiagnostico,
  type ExportacaoDiagnostico,
} from './contratos';
import { ErroComando, mensagemDeErroComando } from './comando';

export { ErroComando };

const MENSAGEM_PADRAO = 'A Central não conseguiu concluir a consulta. Tente de novo.';
const MENSAGEM_EXPORTAR = 'Não foi possível exportar o diagnóstico. Tente de novo.';

/** Chama `diagnostico_consultar` e valida a resposta antes de devolvê-la à interface. */
export async function consultarDiagnostico(distro?: string): Promise<ConsultaDiagnostico> {
  let bruto: unknown;
  try {
    bruto = await invoke<unknown>('diagnostico_consultar', distro === undefined ? {} : { distro });
  } catch (erro: unknown) {
    throw new ErroComando(mensagemDeErroComando(erro, MENSAGEM_PADRAO));
  }
  return lerConsultaDiagnostico(bruto);
}

/**
 * Abre o diálogo de salvar no Rust e grava o relatório da última verificação. Devolve `null`
 * quando a pessoa cancela; não grava nada nesse caso.
 */
export async function exportarDiagnostico(): Promise<ExportacaoDiagnostico | null> {
  let bruto: unknown;
  try {
    bruto = await invoke<unknown>('diagnostico_exportar', {});
  } catch (erro: unknown) {
    throw new ErroComando(mensagemDeErroComando(erro, MENSAGEM_EXPORTAR));
  }
  return bruto === null ? null : lerExportacaoDiagnostico(bruto);
}
