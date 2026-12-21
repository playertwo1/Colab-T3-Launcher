// Auxiliares de validação em tempo de execução para os contratos entre o Rust e a interface.
// Sem biblioteca: qualquer desvio vira ContratoInvalidoError com o caminho exato do campo.

export class ContratoInvalidoError extends Error {
  readonly caminho: string;

  constructor(caminho: string, motivo: string) {
    super(`Resposta fora do formato esperado em ${caminho}: ${motivo}.`);
    this.name = 'ContratoInvalidoError';
    this.caminho = caminho;
  }
}

export type Registro = Record<string, unknown>;

export function lerRegistro(valor: unknown, caminho: string): Registro {
  if (typeof valor !== 'object' || valor === null || Array.isArray(valor)) {
    throw new ContratoInvalidoError(caminho, 'esperado um objeto');
  }
  return valor as Registro;
}

export function lerCampo(registro: Registro, nome: string, caminho: string): unknown {
  if (!Object.prototype.hasOwnProperty.call(registro, nome)) {
    throw new ContratoInvalidoError(`${caminho}.${nome}`, 'campo ausente');
  }
  return registro[nome];
}

export function lerTexto(registro: Registro, nome: string, caminho: string): string {
  const valor = lerCampo(registro, nome, caminho);
  if (typeof valor !== 'string') {
    throw new ContratoInvalidoError(`${caminho}.${nome}`, 'esperado texto');
  }
  return valor;
}

export function lerTextoOuNulo(registro: Registro, nome: string, caminho: string): string | null {
  const valor = lerCampo(registro, nome, caminho);
  if (valor !== null && typeof valor !== 'string') {
    throw new ContratoInvalidoError(`${caminho}.${nome}`, 'esperado texto ou nulo');
  }
  return valor;
}

export function lerBooleano(registro: Registro, nome: string, caminho: string): boolean {
  const valor = lerCampo(registro, nome, caminho);
  if (typeof valor !== 'boolean') {
    throw new ContratoInvalidoError(`${caminho}.${nome}`, 'esperado verdadeiro ou falso');
  }
  return valor;
}

/** Número finito. `NaN`, infinito e texto são recusados. */
export function lerNumero(registro: Registro, nome: string, caminho: string): number {
  const valor = lerCampo(registro, nome, caminho);
  if (typeof valor !== 'number' || !Number.isFinite(valor)) {
    throw new ContratoInvalidoError(`${caminho}.${nome}`, 'esperado número');
  }
  return valor;
}

export function lerNumeroOuNulo(registro: Registro, nome: string, caminho: string): number | null {
  const valor = lerCampo(registro, nome, caminho);
  if (valor === null) {
    return null;
  }
  if (typeof valor !== 'number' || !Number.isFinite(valor)) {
    throw new ContratoInvalidoError(`${caminho}.${nome}`, 'esperado número ou nulo');
  }
  return valor;
}

/** Inteiro sem sinal ou com sinal, sem casas decimais. */
export function lerInteiro(registro: Registro, nome: string, caminho: string): number {
  const valor = lerNumero(registro, nome, caminho);
  if (!Number.isInteger(valor)) {
    throw new ContratoInvalidoError(`${caminho}.${nome}`, 'esperado número inteiro');
  }
  return valor;
}

export function lerInteiroOuNulo(registro: Registro, nome: string, caminho: string): number | null {
  const valor = lerNumeroOuNulo(registro, nome, caminho);
  if (valor !== null && !Number.isInteger(valor)) {
    throw new ContratoInvalidoError(`${caminho}.${nome}`, 'esperado número inteiro ou nulo');
  }
  return valor;
}

/** Data em formato ISO 8601 que o JavaScript consegue ler (ex.: `2026-12-20T12:00:00Z`). */
export function lerInstante(registro: Registro, nome: string, caminho: string): string {
  const texto = lerTexto(registro, nome, caminho);
  if (Number.isNaN(Date.parse(texto))) {
    throw new ContratoInvalidoError(`${caminho}.${nome}`, 'esperado data ISO 8601');
  }
  return texto;
}

export function lerLista(registro: Registro, nome: string, caminho: string): unknown[] {
  const valor = lerCampo(registro, nome, caminho);
  if (!Array.isArray(valor)) {
    throw new ContratoInvalidoError(`${caminho}.${nome}`, 'esperada uma lista');
  }
  return valor;
}

/** Valor que precisa estar entre os permitidos (enum vindo do Rust em camelCase). */
export function lerOpcao<T extends string>(
  valor: unknown,
  permitidos: readonly T[],
  caminho: string,
  rotulo = 'valor',
): T {
  if (typeof valor === 'string' && (permitidos as readonly string[]).includes(valor)) {
    return valor as T;
  }
  throw new ContratoInvalidoError(caminho, `${rotulo} desconhecido ${String(valor)}`);
}

/** A versão do contrato precisa ser exatamente 1. Outra versão é recusada, não adivinhada. */
export function lerVersaoContrato(registro: Registro, caminho: string): 1 {
  const versao = lerCampo(registro, 'versaoContrato', caminho);
  if (versao !== 1) {
    throw new ContratoInvalidoError(`${caminho}.versaoContrato`, `versão ${String(versao)} não suportada`);
  }
  return 1;
}
