// Contrato dos comandos `ajustes_carregar` e `ajustes_salvar` (ver `central/src-tauri/src/ajustes.rs`).
// Os números chegam já convertidos; os campos digitados em pt-BR vão como texto na entrada.

import {
  lerBooleano,
  lerCampo,
  lerInteiro,
  lerNumeroOuNulo,
  lerRegistro,
  lerTexto,
  lerTextoOuNulo,
  lerVersaoContrato,
  type Registro,
} from './validacao';

export const CAMPOS_AJUSTES = [
  'notebookOpencode',
  'notebookMidia',
  'saldoMinimo',
  'taxaHorariaMaxima',
  'intervaloConsultaSegundos',
] as const;
export type CampoAjuste = (typeof CAMPOS_AJUSTES)[number];

export const CODIGOS_ERRO_AJUSTES = ['validacao', 'campoSensivel', 'gravacao'] as const;
export type CodigoErroAjustes = (typeof CODIGOS_ERRO_AJUSTES)[number] | 'desconhecido';

/** Ajustes em uso, no formato numérico que o Rust grava. */
export interface AjustesUsuario {
  notebookOpencode: string | null;
  notebookMidia: string | null;
  alertasAtivos: boolean;
  saldoMinimo: number | null;
  taxaHorariaMaxima: number | null;
  intervaloConsultaSegundos: number;
}

export interface RespostaAjustes {
  versaoContrato: 1;
  ajustes: AjustesUsuario;
  /** Aviso da leitura inicial, ex.: arquivo corrompido restaurado com os padrões. */
  avisoLeitura: string | null;
  caminhoAjustes: string;
  caminhoHistoricoConsumo: string;
}

/** Campos como a pessoa digitou. Números em pt-BR, com vírgula decimal. */
export interface EntradaAjustes {
  notebookOpencode: string;
  notebookMidia: string;
  alertasAtivos: boolean;
  saldoMinimo: string;
  taxaHorariaMaxima: string;
  intervaloConsultaSegundos: string;
}

export interface ErroAjustes {
  codigo: CodigoErroAjustes;
  mensagem: string;
  /** Mensagem por campo, só para os campos que falharam na validação. */
  campos: Partial<Record<CampoAjuste, string>>;
}

function lerAjustes(valor: unknown, caminho: string): AjustesUsuario {
  const registro = lerRegistro(valor, caminho);
  return {
    notebookOpencode: lerTextoOuNulo(registro, 'notebookOpencode', caminho),
    notebookMidia: lerTextoOuNulo(registro, 'notebookMidia', caminho),
    alertasAtivos: lerBooleano(registro, 'alertasAtivos', caminho),
    saldoMinimo: lerNumeroOuNulo(registro, 'saldoMinimo', caminho),
    taxaHorariaMaxima: lerNumeroOuNulo(registro, 'taxaHorariaMaxima', caminho),
    intervaloConsultaSegundos: lerInteiro(registro, 'intervaloConsultaSegundos', caminho),
  };
}

/** Valida a resposta crua de `ajustes_carregar` e `ajustes_salvar`. */
export function lerRespostaAjustes(valor: unknown): RespostaAjustes {
  const raiz = lerRegistro(valor, 'resposta');
  lerVersaoContrato(raiz, 'resposta');
  return {
    versaoContrato: 1,
    ajustes: lerAjustes(lerCampo(raiz, 'ajustes', 'resposta'), 'resposta.ajustes'),
    avisoLeitura: lerTextoOuNulo(raiz, 'avisoLeitura', 'resposta'),
    caminhoAjustes: lerTexto(raiz, 'caminhoAjustes', 'resposta'),
    caminhoHistoricoConsumo: lerTexto(raiz, 'caminhoHistoricoConsumo', 'resposta'),
  };
}

function lerMensagensPorCampo(registro: Registro, caminho: string): Partial<Record<CampoAjuste, string>> {
  // `campos` é opcional: só vem quando a validação falhou.
  if (!Object.prototype.hasOwnProperty.call(registro, 'campos')) {
    return {};
  }
  const campos = lerRegistro(registro.campos, `${caminho}.campos`);
  const saida: Partial<Record<CampoAjuste, string>> = {};
  for (const nome of CAMPOS_AJUSTES) {
    if (Object.prototype.hasOwnProperty.call(campos, nome)) {
      saida[nome] = lerTexto(campos, nome, `${caminho}.campos`);
    }
  }
  return saida;
}

/**
 * Valida o erro que o Rust devolve em `ajustes_salvar`. Um texto solto também é aceito,
 * porque a casca pode falhar antes de chegar ao formato estruturado.
 */
export function lerErroAjustes(valor: unknown): ErroAjustes {
  if (typeof valor === 'string') {
    return { codigo: 'desconhecido', mensagem: valor, campos: {} };
  }
  const registro = lerRegistro(valor, 'erro');
  const codigoBruto = lerCampo(registro, 'codigo', 'erro');
  const codigo: CodigoErroAjustes =
    codigoBruto === 'validacao' || codigoBruto === 'campoSensivel' || codigoBruto === 'gravacao'
      ? codigoBruto
      : 'desconhecido';
  return {
    codigo,
    mensagem: lerTexto(registro, 'mensagem', 'erro'),
    campos: lerMensagensPorCampo(registro, 'erro'),
  };
}
