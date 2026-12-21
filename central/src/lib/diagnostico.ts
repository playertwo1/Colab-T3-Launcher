import { invoke } from '@tauri-apps/api/core';
import { lerConsultaDiagnostico, type ConsultaDiagnostico } from './contratos';
import { ErroComando, mensagemDeErroComando } from './comando';

export { ErroComando };

const MENSAGEM_PADRAO = 'A Central não conseguiu concluir a consulta. Tente de novo.';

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
