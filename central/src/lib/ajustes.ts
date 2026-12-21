import { invoke } from '@tauri-apps/api/core';
import { ErroComando, mensagemDeErroComando } from './comando';
import {
  lerErroAjustes,
  lerRespostaAjustes,
  type EntradaAjustes,
  type ErroAjustes,
  type RespostaAjustes,
} from './contratos-ajustes';

const MENSAGEM_CARREGAR = 'Não foi possível carregar as configurações. Tente de novo.';
const MENSAGEM_SALVAR = 'Não consegui salvar os ajustes neste computador. Os valores anteriores continuam valendo.';

/** Falha ao salvar. Carrega o erro estruturado para a tela marcar os campos. */
export class ErroSalvarAjustes extends Error {
  readonly erro: ErroAjustes;

  constructor(erro: ErroAjustes) {
    super(erro.mensagem);
    this.name = 'ErroSalvarAjustes';
    this.erro = erro;
  }
}

/** Chama `ajustes_carregar` e valida a resposta antes de entregá-la à tela. */
export async function carregarAjustes(): Promise<RespostaAjustes> {
  let bruto: unknown;
  try {
    bruto = await invoke<unknown>('ajustes_carregar');
  } catch (erro: unknown) {
    throw new ErroComando(mensagemDeErroComando(erro, MENSAGEM_CARREGAR));
  }
  return lerRespostaAjustes(bruto);
}

/**
 * Chama `ajustes_salvar`. Se falhar, a tela mantém o que foi digitado: a função só lança,
 * nunca limpa nada.
 */
export async function salvarAjustes(entrada: EntradaAjustes): Promise<RespostaAjustes> {
  let bruto: unknown;
  try {
    bruto = await invoke<unknown>('ajustes_salvar', { entrada });
  } catch (erro: unknown) {
    throw new ErroSalvarAjustes(erroDeSalvamento(erro));
  }
  return lerRespostaAjustes(bruto);
}

/** Converte o erro do Rust. Se a forma não for a esperada, usa a mensagem padrão. */
function erroDeSalvamento(bruto: unknown): ErroAjustes {
  if (typeof bruto === 'string' && bruto.trim() === '') {
    return { codigo: 'desconhecido', mensagem: MENSAGEM_SALVAR, campos: {} };
  }
  try {
    return lerErroAjustes(bruto);
  } catch {
    return { codigo: 'desconhecido', mensagem: MENSAGEM_SALVAR, campos: {} };
  }
}
