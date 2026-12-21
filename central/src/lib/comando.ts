/** Falha reportada pelo Rust (validação de argumento ou erro da consulta). */
export class ErroComando extends Error {
  constructor(mensagem: string) {
    super(mensagem);
    this.name = 'ErroComando';
  }
}

/** Erro textual do Rust vira a mensagem; qualquer outra coisa cai na mensagem padrão. */
export function mensagemDeErroComando(erro: unknown, mensagemPadrao: string): string {
  return typeof erro === 'string' && erro.trim() !== '' ? erro : mensagemPadrao;
}
