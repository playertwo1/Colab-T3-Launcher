// Contrato entre o Rust (`diagnostico_consultar`) e a interface.
// Validação em tempo de execução: qualquer desvio vira ContratoInvalidoError.

import {
  lerBooleano,
  lerCampo,
  lerRegistro,
  lerTexto,
  lerTextoOuNulo,
  lerVersaoContrato,
  lerOpcao,
  lerLista,
} from './validacao';

export { ContratoInvalidoError } from './validacao';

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

function lerVerificacao(valor: unknown, caminho: string): VerificacaoDiagnostico {
  const registro = lerRegistro(valor, caminho);
  return {
    id: lerTexto(registro, 'id', caminho),
    titulo: lerTexto(registro, 'titulo', caminho),
    estado: lerOpcao(lerCampo(registro, 'estado', caminho), ESTADOS_ITEM, `${caminho}.estado`, 'estado'),
    detalhe: lerTexto(registro, 'detalhe', caminho),
    medido: lerBooleano(registro, 'medido', caminho),
    opcional: lerBooleano(registro, 'opcional', caminho),
    comoResolver: lerTextoOuNulo(registro, 'comoResolver', caminho),
  };
}

/** Valida a resposta crua de `diagnostico_consultar` e devolve o tipo garantido. */
export function lerConsultaDiagnostico(valor: unknown): ConsultaDiagnostico {
  const raiz = lerRegistro(valor, 'resposta');
  lerVersaoContrato(raiz, 'resposta');
  const itens = lerLista(raiz, 'itens', 'resposta');
  return {
    versaoContrato: 1,
    itens: itens.map((item: unknown, indice: number) => lerVerificacao(item, `itens[${indice}]`)),
  };
}

/** Resposta de `diagnostico_exportar` quando o arquivo foi gravado. Cancelar não chega aqui (é `null`). */
export interface ExportacaoDiagnostico {
  versaoContrato: 1;
  /** Só o nome do arquivo; o caminho completo fica no diálogo do Rust. */
  nomeArquivo: string;
}

/** Valida a resposta de `diagnostico_exportar` (o `null` de cancelamento é tratado por quem chama). */
export function lerExportacaoDiagnostico(valor: unknown): ExportacaoDiagnostico {
  const raiz = lerRegistro(valor, 'resposta');
  lerVersaoContrato(raiz, 'resposta');
  return {
    versaoContrato: 1,
    nomeArquivo: lerTexto(raiz, 'nomeArquivo', 'resposta'),
  };
}
