// Contrato entre o Rust (`diagnostico_consultar`) e a interface.
// Validação em tempo de execução, sem biblioteca: qualquer desvio vira ContratoInvalidoError.

export const ESTADOS_ITEM = ['ok', 'atencao', 'erro', 'andamento', 'desconhecido'] as const;
export type EstadoItem = (typeof ESTADOS_ITEM)[number];

export interface VerificacaoDiagnostico {
  id: string;
  titulo: string;
  estado: EstadoItem;
  detalhe: string;
  /** `false` quando a sonda não obteve resposta do sistema (indisponível nesta consulta). */
  medido: boolean;
  opcional: boolean;
  comoResolver: string | null;
}

export interface ConsultaDiagnostico {
  versaoContrato: 1;
  itens: VerificacaoDiagnostico[];
}

export class ContratoInvalidoError extends Error {
  readonly caminho: string;

  constructor(caminho: string, motivo: string) {
    super(`Resposta fora do formato esperado em ${caminho}: ${motivo}.`);
    this.name = 'ContratoInvalidoError';
    this.caminho = caminho;
  }
}

type Registro = Record<string, unknown>;

function lerRegistro(valor: unknown, caminho: string): Registro {
  if (typeof valor !== 'object' || valor === null || Array.isArray(valor)) {
    throw new ContratoInvalidoError(caminho, 'esperado um objeto');
  }
  return valor as Registro;
}

function lerCampo(registro: Registro, nome: string, caminho: string): unknown {
  if (!Object.prototype.hasOwnProperty.call(registro, nome)) {
    throw new ContratoInvalidoError(`${caminho}.${nome}`, 'campo ausente');
  }
  return registro[nome];
}

function lerTexto(registro: Registro, nome: string, caminho: string): string {
  const valor = lerCampo(registro, nome, caminho);
  if (typeof valor !== 'string') {
    throw new ContratoInvalidoError(`${caminho}.${nome}`, 'esperado texto');
  }
  return valor;
}

function lerBooleano(registro: Registro, nome: string, caminho: string): boolean {
  const valor = lerCampo(registro, nome, caminho);
  if (typeof valor !== 'boolean') {
    throw new ContratoInvalidoError(`${caminho}.${nome}`, 'esperado verdadeiro ou falso');
  }
  return valor;
}

function lerTextoOuNulo(registro: Registro, nome: string, caminho: string): string | null {
  const valor = lerCampo(registro, nome, caminho);
  if (valor !== null && typeof valor !== 'string') {
    throw new ContratoInvalidoError(`${caminho}.${nome}`, 'esperado texto ou nulo');
  }
  return valor;
}

function lerEstado(valor: unknown, caminho: string): EstadoItem {
  if (typeof valor === 'string' && (ESTADOS_ITEM as readonly string[]).includes(valor)) {
    return valor as EstadoItem;
  }
  throw new ContratoInvalidoError(caminho, `estado desconhecido ${String(valor)}`);
}

function lerVerificacao(valor: unknown, caminho: string): VerificacaoDiagnostico {
  const registro = lerRegistro(valor, caminho);
  return {
    id: lerTexto(registro, 'id', caminho),
    titulo: lerTexto(registro, 'titulo', caminho),
    estado: lerEstado(lerCampo(registro, 'estado', caminho), `${caminho}.estado`),
    detalhe: lerTexto(registro, 'detalhe', caminho),
    medido: lerBooleano(registro, 'medido', caminho),
    opcional: lerBooleano(registro, 'opcional', caminho),
    comoResolver: lerTextoOuNulo(registro, 'comoResolver', caminho),
  };
}

/** Valida a resposta crua de `diagnostico_consultar` e devolve o tipo garantido. */
export function lerConsultaDiagnostico(valor: unknown): ConsultaDiagnostico {
  const raiz = lerRegistro(valor, 'resposta');
  const versao = lerCampo(raiz, 'versaoContrato', 'resposta');
  if (versao !== 1) {
    throw new ContratoInvalidoError('resposta.versaoContrato', `versão ${String(versao)} não suportada`);
  }
  const itens = lerCampo(raiz, 'itens', 'resposta');
  if (!Array.isArray(itens)) {
    throw new ContratoInvalidoError('resposta.itens', 'esperada uma lista');
  }
  return {
    versaoContrato: 1,
    itens: itens.map((item: unknown, indice: number) => lerVerificacao(item, `itens[${indice}]`)),
  };
}
