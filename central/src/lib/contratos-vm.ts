// Contrato dos comandos `opencode_consultar` e `midia_consultar` (ver `central/src-tauri/src/paginas_vm.rs`).
// Somente leitura. Estados ausente, recente, semSinalRecente, encerrada e ilegível chegam como estão:
// campo ausente no vm.json vem `null`, nunca zero nem texto inventado.

import {
  lerBooleano,
  lerCampo,
  lerInteiroOuNulo,
  lerLista,
  lerOpcao,
  lerRegistro,
  lerTexto,
  lerTextoOuNulo,
  lerVersaoContrato,
  ContratoInvalidoError,
  type Registro,
} from './validacao';
import { lerAvisoPagina, NIVEIS_ITEM, type AvisoPagina, type NivelItem } from './contratos-drive';

export const SITUACOES_VM = ['ausente', 'ilegivel', 'semSinalRecente', 'recente', 'encerrada'] as const;
export type SituacaoVm = (typeof SITUACOES_VM)[number];

export const TIPOS_PROBLEMA_MIDIA = ['falha', 'conflito', 'saidaDanificada', 'semLegendaPtBr'] as const;
export type TipoProblemaMidia = (typeof TIPOS_PROBLEMA_MIDIA)[number];

/** Estado do `vm.json`. Campos de cada modalidade vêm `null` quando não se aplicam ou faltam. */
export interface EstadoVm {
  situacao: SituacaoVm;
  situacaoTexto: string;
  situacaoNivel: NivelItem;
  idadeSegundos: number | null;
  fase: string | null;
  modelo: string | null;
  contexto: number | null;
  servicos: Record<string, boolean> | null;
  itemAtual: string | null;
  encoder: string | null;
  totais: Record<string, number> | null;
}

export interface ProblemaMidia {
  tipo: TipoProblemaMidia;
  rotulo: string;
  titulo: string;
  detalhe: string;
  origem: string | null;
  destino: string | null;
}

/** Totais e problemas do relatório. Total `null` significa que a fonte não foi lida. */
export interface RelatorioMidia {
  relatorioExiste: boolean;
  relatorioIlegivel: boolean;
  conversaoExiste: boolean;
  conversaoIlegivel: boolean;
  totalConvertidos: number | null;
  totalFalhas: number | null;
  totalSemLegendaPtBr: number | null;
  totalConflitos: number | null;
  economiaBytes: number | null;
  quantidadeComEconomia: number;
  linhasIlegiveis: number;
  linhasIlegiveisTexto: string | null;
  textoSemProblemas: string;
  problemas: ProblemaMidia[];
  avisos: string[];
}

/** Resposta comum de `opencode_consultar` e `midia_consultar`. */
export interface RespostaVm {
  versaoContrato: 1;
  raizConfigurada: boolean;
  notebookDisponivel: boolean;
  painelDisponivel: boolean;
  aviso: AvisoPagina | null;
  estado: EstadoVm | null;
  relatorio: RelatorioMidia | null;
}

function lerContagemOuNula(registro: Registro, nome: string, caminho: string): number | null {
  const valor = lerInteiroOuNulo(registro, nome, caminho);
  if (valor !== null && valor < 0) {
    throw new ContratoInvalidoError(`${caminho}.${nome}`, 'contagem negativa');
  }
  return valor;
}

function lerContagem(registro: Registro, nome: string, caminho: string): number {
  const valor = lerContagemOuNula(registro, nome, caminho);
  if (valor === null) {
    throw new ContratoInvalidoError(`${caminho}.${nome}`, 'esperado número inteiro');
  }
  return valor;
}

function lerMapa<T>(
  valor: unknown,
  caminho: string,
  verificar: (item: unknown) => item is T,
  tipoEsperado: string,
): Record<string, T> {
  const registro = lerRegistro(valor, caminho);
  const saida: Record<string, T> = {};
  for (const [chave, item] of Object.entries(registro)) {
    if (!verificar(item)) {
      throw new ContratoInvalidoError(`${caminho}.${chave}`, `esperado ${tipoEsperado}`);
    }
    saida[chave] = item;
  }
  return saida;
}

const ehNumeroInteiro = (item: unknown): item is number => typeof item === 'number' && Number.isInteger(item);
const ehBooleano = (item: unknown): item is boolean => typeof item === 'boolean';

function lerMapaOuNulo<T>(
  registro: Registro,
  nome: string,
  caminho: string,
  verificar: (item: unknown) => item is T,
  tipoEsperado: string,
): Record<string, T> | null {
  const valor = lerCampo(registro, nome, caminho);
  return valor === null ? null : lerMapa(valor, `${caminho}.${nome}`, verificar, tipoEsperado);
}

export function lerEstadoVm(valor: unknown): EstadoVm {
  const caminho = 'estado';
  const registro = lerRegistro(valor, caminho);
  return {
    situacao: lerOpcao(lerCampo(registro, 'situacao', caminho), SITUACOES_VM, `${caminho}.situacao`, 'situação'),
    situacaoTexto: lerTexto(registro, 'situacaoTexto', caminho),
    situacaoNivel: lerOpcao(lerCampo(registro, 'situacaoNivel', caminho), NIVEIS_ITEM, `${caminho}.situacaoNivel`, 'nível'),
    idadeSegundos: lerInteiroOuNulo(registro, 'idadeSegundos', caminho),
    fase: lerTextoOuNulo(registro, 'fase', caminho),
    modelo: lerTextoOuNulo(registro, 'modelo', caminho),
    contexto: lerInteiroOuNulo(registro, 'contexto', caminho),
    servicos: lerMapaOuNulo(registro, 'servicos', caminho, ehBooleano, 'verdadeiro ou falso'),
    itemAtual: lerTextoOuNulo(registro, 'itemAtual', caminho),
    encoder: lerTextoOuNulo(registro, 'encoder', caminho),
    totais: lerMapaOuNulo(registro, 'totais', caminho, ehNumeroInteiro, 'número inteiro'),
  };
}

function lerProblema(valor: unknown, caminho: string): ProblemaMidia {
  const registro = lerRegistro(valor, caminho);
  return {
    tipo: lerOpcao(lerCampo(registro, 'tipo', caminho), TIPOS_PROBLEMA_MIDIA, `${caminho}.tipo`, 'tipo de problema'),
    rotulo: lerTexto(registro, 'rotulo', caminho),
    titulo: lerTexto(registro, 'titulo', caminho),
    detalhe: lerTexto(registro, 'detalhe', caminho),
    origem: lerTextoOuNulo(registro, 'origem', caminho),
    destino: lerTextoOuNulo(registro, 'destino', caminho),
  };
}

export function lerRelatorioMidia(valor: unknown): RelatorioMidia {
  const caminho = 'relatorio';
  const registro = lerRegistro(valor, caminho);
  const problemas = lerLista(registro, 'problemas', caminho).map((item, indice) =>
    lerProblema(item, `${caminho}.problemas[${indice}]`),
  );
  const avisos = lerLista(registro, 'avisos', caminho).map((item, indice) => {
    if (typeof item !== 'string') {
      throw new ContratoInvalidoError(`${caminho}.avisos[${indice}]`, 'esperado texto');
    }
    return item;
  });
  return {
    relatorioExiste: lerBooleano(registro, 'relatorioExiste', caminho),
    relatorioIlegivel: lerBooleano(registro, 'relatorioIlegivel', caminho),
    conversaoExiste: lerBooleano(registro, 'conversaoExiste', caminho),
    conversaoIlegivel: lerBooleano(registro, 'conversaoIlegivel', caminho),
    totalConvertidos: lerContagemOuNula(registro, 'totalConvertidos', caminho),
    totalFalhas: lerContagemOuNula(registro, 'totalFalhas', caminho),
    totalSemLegendaPtBr: lerContagemOuNula(registro, 'totalSemLegendaPtBr', caminho),
    totalConflitos: lerContagemOuNula(registro, 'totalConflitos', caminho),
    economiaBytes: lerInteiroOuNulo(registro, 'economiaBytes', caminho),
    quantidadeComEconomia: lerContagem(registro, 'quantidadeComEconomia', caminho),
    linhasIlegiveis: lerContagem(registro, 'linhasIlegiveis', caminho),
    linhasIlegiveisTexto: lerTextoOuNulo(registro, 'linhasIlegiveisTexto', caminho),
    textoSemProblemas: lerTexto(registro, 'textoSemProblemas', caminho),
    problemas,
    avisos,
  };
}

/** Valida a resposta de `opencode_consultar` ou `midia_consultar`. */
export function lerRespostaVm(valor: unknown): RespostaVm {
  const raiz = lerRegistro(valor, 'resposta');
  lerVersaoContrato(raiz, 'resposta');
  const estado = lerCampo(raiz, 'estado', 'resposta');
  const relatorio = lerCampo(raiz, 'relatorio', 'resposta');
  const aviso = lerCampo(raiz, 'aviso', 'resposta');
  return {
    versaoContrato: 1,
    raizConfigurada: lerBooleano(raiz, 'raizConfigurada', 'resposta'),
    notebookDisponivel: lerBooleano(raiz, 'notebookDisponivel', 'resposta'),
    painelDisponivel: lerBooleano(raiz, 'painelDisponivel', 'resposta'),
    aviso: aviso === null ? null : lerAvisoPagina(aviso, 'resposta.aviso'),
    estado: estado === null ? null : lerEstadoVm(estado),
    relatorio: relatorio === null ? null : lerRelatorioMidia(relatorio),
  };
}
