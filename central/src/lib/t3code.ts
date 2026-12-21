// Chamadas da página T3 Code. A interface não passa caminho nem comando: o Rust resolve o launcher,
// o `uv` e os argumentos. A cópia usa a área de transferência do navegador, em clique do usuário.

import { chamarControle } from './controle-vm';
import { lerDesfechoTesteT3, lerInfoT3Code, type DesfechoTesteT3, type InfoT3Code } from './contratos-t3code';

const MENSAGEM_INFO = 'Não foi possível ler a configuração do T3 Code. Tente de novo.';
const MENSAGEM_TESTAR = 'Não foi possível testar a ponte. Tente de novo.';
const MENSAGEM_CANCELAR = 'Não foi possível cancelar o teste.';

/** Launcher achado ou não, e os textos de cópia. Instantâneo: não roda processo. */
export async function consultarInfoT3Code(): Promise<InfoT3Code> {
  return lerInfoT3Code(await chamarControle('t3code_info', {}, MENSAGEM_INFO));
}

/** Roda `uv run --script ... --conferir` no launcher (até 120 s). Não toca na VM. */
export async function testarPonteT3Code(): Promise<DesfechoTesteT3> {
  return lerDesfechoTesteT3(await chamarControle('t3code_testar', {}, MENSAGEM_TESTAR));
}

/** Pede o cancelamento do teste em curso. Sem teste, não faz nada. */
export async function cancelarTestePonteT3Code(): Promise<void> {
  await chamarControle('t3code_cancelar_teste', {}, MENSAGEM_CANCELAR);
}

/** Copia texto para a área de transferência. Lança erro se o navegador não permitir. */
export async function copiarTextoT3Code(texto: string): Promise<void> {
  await navigator.clipboard.writeText(texto);
}
