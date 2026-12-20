import { invoke } from '@tauri-apps/api/core';
import { lerConsultaDiagnostico, type ConsultaDiagnostico } from './contratos';

/** Falha reportada pelo Rust (validação de argumento ou erro da consulta). */
export class ErroComando extends Error {
  constructor(mensagem: string) {
    super(mensagem);
    this.name = 'ErroComando';
  }
}

const MENSAGEM_PADRAO = 'A Central não conseguiu concluir a consulta. Tente de novo.';

/** Chama `diagnostico_consultar` e valida a resposta antes de devolvê-la à interface. */
export async function consultarDiagnostico(distro?: string): Promise<ConsultaDiagnostico> {
  let bruto: unknown;
  try {
    bruto = await invoke<unknown>('diagnostico_consultar', distro === undefined ? {} : { distro });
  } catch (erro: unknown) {
    throw new ErroComando(typeof erro === 'string' && erro.trim() !== '' ? erro : MENSAGEM_PADRAO);
  }
  return lerConsultaDiagnostico(bruto);
}
