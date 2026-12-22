import { invoke } from '@tauri-apps/api/core';
import { ErroComando, mensagemDeErroComando } from './comando';
import {
  DESTINOS_LINK_DRIVE,
  DESTINOS_PASTA_DRIVE,
  lerEscolhaPastaDrive,
  lerErroComando,
  lerResultadoSondaDrive,
  lerSituacaoDrive,
  lerSondaAtivaDrive,
  type CodigoErroDrive,
  type DestinoLinkDrive,
  type DestinoPastaDrive,
  type EscolhaPastaDrive,
  type ResultadoSondaDrive,
  type SituacaoDrive,
  type SondaAtivaDrive,
} from './contratos-drive';

const MENSAGEM_PROCURAR = 'Não foi possível verificar o Google Drive. Tente de novo.';
const MENSAGEM_ESCOLHER = 'Não foi possível selecionar a pasta. Tente de novo.';
const MENSAGEM_USAR = 'Não foi possível usar esta pasta. Tente de novo.';
const MENSAGEM_SONDA_EMITIR = 'Não foi possível emitir a sonda. Tente de novo.';
const MENSAGEM_SONDA_VERIFICAR = 'Não foi possível verificar a resposta da sonda. Tente de novo.';
const MENSAGEM_ABRIR = 'Não foi possível abrir o item escolhido.';

/** Erro do Rust com código. A tela decide o aviso pelo `codigo`; `mensagem` é o texto exibido. */
export class ErroDrive extends ErroComando {
  readonly codigo: CodigoErroDrive;

  constructor(codigo: CodigoErroDrive, mensagem: string) {
    super(mensagem);
    this.name = 'ErroDrive';
    this.codigo = codigo;
  }
}

/**
 * Converte o erro de um comando. Objeto com `codigo` conhecido vira `ErroDrive`; texto vira
 * `ErroComando`; qualquer outra forma cai na mensagem padrão da operação.
 */
export function erroDeComandoDrive(bruto: unknown, mensagemPadrao: string): ErroComando {
  if (typeof bruto === 'string') {
    return new ErroComando(mensagemDeErroComando(bruto, mensagemPadrao));
  }
  try {
    const erro = lerErroComando(bruto);
    return new ErroDrive(erro.codigo, erro.mensagem.trim() === '' ? mensagemPadrao : erro.mensagem);
  } catch {
    return new ErroComando(mensagemPadrao);
  }
}

async function chamar(comando: string, argumentos: Record<string, unknown>, mensagemPadrao: string): Promise<unknown> {
  try {
    return await invoke<unknown>(comando, argumentos);
  } catch (erro: unknown) {
    throw erroDeComandoDrive(erro, mensagemPadrao);
  }
}

/** Confere o destino antes de chamar o Rust. Um valor fora do enum nunca chega ao comando. */
function exigirDestinoPasta(destino: string): DestinoPastaDrive {
  if (!(DESTINOS_PASTA_DRIVE as readonly string[]).includes(destino)) {
    throw new ErroComando('Destino de pasta desconhecido.');
  }
  return destino as DestinoPastaDrive;
}

function exigirDestinoLink(destino: string): DestinoLinkDrive {
  if (!(DESTINOS_LINK_DRIVE as readonly string[]).includes(destino)) {
    throw new ErroComando('Destino de link desconhecido.');
  }
  return destino as DestinoLinkDrive;
}

/** Procura o cliente, a pasta Meu Drive e o último sync. Não grava nada nos ajustes. */
export async function procurarDrive(): Promise<SituacaoDrive> {
  const bruto = await chamar('drive_procurar', {}, MENSAGEM_PROCURAR);
  return lerSituacaoDrive(bruto);
}

/**
 * Abre o seletor de pasta no sistema. Devolve `null` se a pessoa cancelar: nada muda nesse caso.
 */
export async function escolherPastaDrive(): Promise<EscolhaPastaDrive | null> {
  const bruto = await chamar('drive_escolher_pasta', {}, MENSAGEM_ESCOLHER);
  if (bruto === null) {
    return null;
  }
  return lerEscolhaPastaDrive(bruto);
}

/** Salva a candidata da última procura, pela posição na lista. A tela não envia caminho. */
export async function usarCandidataDrive(indice: number): Promise<EscolhaPastaDrive> {
  const bruto = await chamar('drive_usar_candidata', { indice }, MENSAGEM_USAR);
  return lerEscolhaPastaDrive(bruto);
}

/** Grava o pedido da sonda na pasta de diagnóstico. A VM ainda precisa responder. */
export async function emitirSondaDrive(): Promise<SondaAtivaDrive> {
  const bruto = await chamar('drive_emitir_sonda', {}, MENSAGEM_SONDA_EMITIR);
  return lerSondaAtivaDrive(bruto, 'sonda');
}

/** Lê a resposta da VM para a sonda ativa. Só lê. */
export async function verificarSondaDrive(): Promise<ResultadoSondaDrive> {
  const bruto = await chamar('drive_verificar_sonda', {}, MENSAGEM_SONDA_VERIFICAR);
  return lerResultadoSondaDrive(bruto);
}

/** Abre uma pasta de atalho no Explorador. Só se existir: o app não cria pastas. */
export async function abrirPastaDrive(destino: DestinoPastaDrive): Promise<void> {
  const valido = exigirDestinoPasta(destino);
  await chamar('drive_abrir_pasta', { destino: valido }, MENSAGEM_ABRIR);
}

/** Abre um link escolhido por nome. O Rust monta a URL; a tela não envia endereço. */
export async function abrirLinkDrive(destino: DestinoLinkDrive): Promise<void> {
  const valido = exigirDestinoLink(destino);
  await chamar('drive_abrir_link', { destino: valido }, MENSAGEM_ABRIR);
}
