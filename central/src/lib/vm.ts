import { invoke } from '@tauri-apps/api/core';
import { erroDeComandoDrive } from './drive';
import { lerRespostaVm, type RespostaVm } from './contratos-vm';

const MENSAGEM_OPENCODE = 'Não foi possível ler o estado do OpenCode. Tente de novo.';
const MENSAGEM_MIDIA = 'Não foi possível ler o estado da Mídia AV1. Tente de novo.';

async function consultar(comando: string, mensagemPadrao: string): Promise<RespostaVm> {
  let bruto: unknown;
  try {
    bruto = await invoke<unknown>(comando);
  } catch (erro: unknown) {
    throw erroDeComandoDrive(erro, mensagemPadrao);
  }
  return lerRespostaVm(bruto);
}

/** Estado do OpenCode gravado pelo notebook no Drive. Somente leitura. */
export function consultarOpenCode(): Promise<RespostaVm> {
  return consultar('opencode_consultar', MENSAGEM_OPENCODE);
}

/** Estado da VM de mídia e relatório de conversão. Somente leitura. */
export function consultarMidia(): Promise<RespostaVm> {
  return consultar('midia_consultar', MENSAGEM_MIDIA);
}
