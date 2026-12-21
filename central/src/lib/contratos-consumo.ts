// Contrato dos comandos de consumo e do evento `consumo://evento` (ver `central/src-tauri/src/consumo.rs`).
// Validação em tempo de execução: campo ausente, tipo errado ou versão diferente viram ContratoInvalidoError.

import {
  lerBooleano,
  lerCampo,
  lerInstante,
  lerInteiro,
  lerInteiroOuNulo,
  lerLista,
  lerNumero,
  lerNumeroOuNulo,
  lerOpcao,
  lerRegistro,
  lerTexto,
  lerTextoOuNulo,
  lerVersaoContrato,
  type Registro,
} from './validacao';

/** Estado bruto da leitura de `colab usage` (enum `EstadoConsumo` do core). */
export const ESTADOS_CONSUMO = [
  'disponivel',
  'autenticacaoNecessaria',
  'indisponivel',
  'formatoDesconhecido',
] as const;
export type EstadoConsumo = (typeof ESTADOS_CONSUMO)[number];

/** Estado de apresentação da leitura. Os textos são montados na interface, como no WPF. */
export const ESTADOS_LEITURA_CONSUMO = [
  'disponivel',
  'disponivelCompartilhado',
  'leituraAntiga',
  'loginNecessario',
  'indisponivel',
  'formatoDesconhecido',
] as const;
export type EstadoLeituraConsumo = (typeof ESTADOS_LEITURA_CONSUMO)[number];

export interface LeituraConsumo {
  estado: EstadoConsumo;
  saldo: number | null;
  taxaHoraria: number | null;
  atribuicoesAtivas: number | null;
  /** Estimativa: saldo dividido pela taxa. `null` quando não dá para calcular. */
  autonomiaHoras: number | null;
  lidaEmUtc: string;
  mensagem: string | null;
  valida: boolean;
  totalCompartilhado: boolean;
}

export interface UltimaValidaConsumo {
  saldo: number;
  taxaHoraria: number;
  atribuicoesAtivas: number;
  autonomiaHoras: number | null;
  lidaEmUtc: string;
}

export interface ResumoConsumo {
  /** Gasto estimado da sessão. Não é medido pelo Colab. */
  estimativaSessao: number;
  deltaSaldo: number;
  totalRecargas: number;
  lacunas: number;
  totalCompartilhado: boolean;
}

export interface AvisoConsumo {
  nivel: 'atencao';
  texto: string;
}

/** Resultado de uma coleta, avulsa ou do monitoramento. */
export interface AtualizacaoConsumo {
  versaoContrato: 1;
  operacao: string;
  leitura: LeituraConsumo;
  ultimaValida: UltimaValidaConsumo | null;
  leituraAntiga: boolean;
  leiturasValidas: number;
  resumo: ResumoConsumo;
  estadoLeitura: EstadoLeituraConsumo;
  aviso: AvisoConsumo | null;
  proximaEsperaMs: number | null;
}

export interface SituacaoConsumo {
  versaoContrato: 1;
  monitorando: boolean;
  operacao: string | null;
  /** Há uma consulta avulsa em andamento (vem de `consumo_situacao`, mesmo após trocar de página). */
  consultando: boolean;
  ultima: AtualizacaoConsumo | null;
}

export interface RegistroHistoricoConsumo {
  instanteUtc: string;
  estado: EstadoConsumo;
  saldo: number | null;
  taxaHoraria: number | null;
  atribuicoesAtivas: number | null;
  mensagem: string | null;
}

export interface HistoricoConsumo {
  versaoContrato: 1;
  registros: RegistroHistoricoConsumo[];
  linhasCorrompidas: number;
}

/** Evento de `consumo://evento`. `tipo` diz qual dos formatos chegou. */
export type EventoConsumo =
  | (AtualizacaoConsumo & { tipo: 'atualizado' })
  | (AtualizacaoConsumo & { tipo: 'consultaAvulsa' })
  | { tipo: 'consultaAvulsaFalhou'; operacao: string; mensagem: string }
  | { tipo: 'falhaRegistro'; operacao: string; mensagem: string }
  | { tipo: 'encerrado'; operacao: string };

function lerLeitura(valor: unknown, caminho: string): LeituraConsumo {
  const registro = lerRegistro(valor, caminho);
  return {
    estado: lerOpcao(lerCampo(registro, 'estado', caminho), ESTADOS_CONSUMO, `${caminho}.estado`, 'estado'),
    saldo: lerNumeroOuNulo(registro, 'saldo', caminho),
    taxaHoraria: lerNumeroOuNulo(registro, 'taxaHoraria', caminho),
    atribuicoesAtivas: lerInteiroOuNulo(registro, 'atribuicoesAtivas', caminho),
    autonomiaHoras: lerNumeroOuNulo(registro, 'autonomiaHoras', caminho),
    lidaEmUtc: lerInstante(registro, 'lidaEmUtc', caminho),
    mensagem: lerTextoOuNulo(registro, 'mensagem', caminho),
    valida: lerBooleano(registro, 'valida', caminho),
    totalCompartilhado: lerBooleano(registro, 'totalCompartilhado', caminho),
  };
}

function lerUltimaValida(valor: unknown, caminho: string): UltimaValidaConsumo | null {
  if (valor === null) {
    return null;
  }
  const registro = lerRegistro(valor, caminho);
  return {
    saldo: lerNumero(registro, 'saldo', caminho),
    taxaHoraria: lerNumero(registro, 'taxaHoraria', caminho),
    atribuicoesAtivas: lerInteiro(registro, 'atribuicoesAtivas', caminho),
    autonomiaHoras: lerNumeroOuNulo(registro, 'autonomiaHoras', caminho),
    lidaEmUtc: lerInstante(registro, 'lidaEmUtc', caminho),
  };
}

function lerResumo(valor: unknown, caminho: string): ResumoConsumo {
  const registro = lerRegistro(valor, caminho);
  return {
    estimativaSessao: lerNumero(registro, 'estimativaSessao', caminho),
    deltaSaldo: lerNumero(registro, 'deltaSaldo', caminho),
    totalRecargas: lerNumero(registro, 'totalRecargas', caminho),
    lacunas: lerInteiro(registro, 'lacunas', caminho),
    totalCompartilhado: lerBooleano(registro, 'totalCompartilhado', caminho),
  };
}

function lerAviso(valor: unknown, caminho: string): AvisoConsumo | null {
  if (valor === null) {
    return null;
  }
  const registro = lerRegistro(valor, caminho);
  return {
    nivel: lerOpcao(lerCampo(registro, 'nivel', caminho), ['atencao'] as const, `${caminho}.nivel`, 'nível'),
    texto: lerTexto(registro, 'texto', caminho),
  };
}

/** Valida uma coleta. Usado pela resposta de `consumo_consultar` e pelo evento `atualizado`. */
export function lerAtualizacaoConsumo(valor: unknown, caminho = 'resposta'): AtualizacaoConsumo {
  const registro: Registro = lerRegistro(valor, caminho);
  lerVersaoContrato(registro, caminho);
  return {
    versaoContrato: 1,
    operacao: lerTexto(registro, 'operacao', caminho),
    leitura: lerLeitura(lerCampo(registro, 'leitura', caminho), `${caminho}.leitura`),
    ultimaValida: lerUltimaValida(lerCampo(registro, 'ultimaValida', caminho), `${caminho}.ultimaValida`),
    leituraAntiga: lerBooleano(registro, 'leituraAntiga', caminho),
    leiturasValidas: lerInteiro(registro, 'leiturasValidas', caminho),
    resumo: lerResumo(lerCampo(registro, 'resumo', caminho), `${caminho}.resumo`),
    estadoLeitura: lerOpcao(
      lerCampo(registro, 'estadoLeitura', caminho),
      ESTADOS_LEITURA_CONSUMO,
      `${caminho}.estadoLeitura`,
      'estado de leitura',
    ),
    aviso: lerAviso(lerCampo(registro, 'aviso', caminho), `${caminho}.aviso`),
    proximaEsperaMs: lerInteiroOuNulo(registro, 'proximaEsperaMs', caminho),
  };
}

/** Valida a situação do monitoramento (`consumo_situacao`, `consumo_iniciar_monitoramento`...). */
export function lerSituacaoConsumo(valor: unknown): SituacaoConsumo {
  const registro = lerRegistro(valor, 'resposta');
  lerVersaoContrato(registro, 'resposta');
  const ultima = lerCampo(registro, 'ultima', 'resposta');
  return {
    versaoContrato: 1,
    monitorando: lerBooleano(registro, 'monitorando', 'resposta'),
    operacao: lerTextoOuNulo(registro, 'operacao', 'resposta'),
    consultando: lerBooleano(registro, 'consultando', 'resposta'),
    ultima: ultima === null ? null : lerAtualizacaoConsumo(ultima, 'resposta.ultima'),
  };
}

function lerRegistroHistorico(valor: unknown, caminho: string): RegistroHistoricoConsumo {
  const registro = lerRegistro(valor, caminho);
  return {
    instanteUtc: lerInstante(registro, 'instanteUtc', caminho),
    estado: lerOpcao(lerCampo(registro, 'estado', caminho), ESTADOS_CONSUMO, `${caminho}.estado`, 'estado'),
    saldo: lerNumeroOuNulo(registro, 'saldo', caminho),
    taxaHoraria: lerNumeroOuNulo(registro, 'taxaHoraria', caminho),
    atribuicoesAtivas: lerInteiroOuNulo(registro, 'atribuicoesAtivas', caminho),
    mensagem: lerTextoOuNulo(registro, 'mensagem', caminho),
  };
}

/** Valida o histórico (`consumo_historico`). */
export function lerHistoricoConsumo(valor: unknown): HistoricoConsumo {
  const raiz = lerRegistro(valor, 'resposta');
  lerVersaoContrato(raiz, 'resposta');
  const registros = lerLista(raiz, 'registros', 'resposta');
  return {
    versaoContrato: 1,
    registros: registros.map((item, indice) => lerRegistroHistorico(item, `resposta.registros[${indice}]`)),
    linhasCorrompidas: lerInteiro(raiz, 'linhasCorrompidas', 'resposta'),
  };
}

/** Valida o evento `consumo://evento` pelo campo `tipo`. */
export function lerEventoConsumo(valor: unknown): EventoConsumo {
  const registro = lerRegistro(valor, 'evento');
  const tipo = lerOpcao(
    lerCampo(registro, 'tipo', 'evento'),
    ['atualizado', 'consultaAvulsa', 'consultaAvulsaFalhou', 'falhaRegistro', 'encerrado'] as const,
    'evento.tipo',
    'tipo de evento',
  );
  if (tipo === 'atualizado') {
    return { ...lerAtualizacaoConsumo(registro, 'evento'), tipo };
  }
  if (tipo === 'consultaAvulsa') {
    return { ...lerAtualizacaoConsumo(registro, 'evento'), tipo };
  }
  if (tipo === 'consultaAvulsaFalhou') {
    return {
      tipo,
      operacao: lerTexto(registro, 'operacao', 'evento'),
      mensagem: lerTexto(registro, 'mensagem', 'evento'),
    };
  }
  if (tipo === 'falhaRegistro') {
    return {
      tipo,
      operacao: lerTexto(registro, 'operacao', 'evento'),
      mensagem: lerTexto(registro, 'mensagem', 'evento'),
    };
  }
  return { tipo, operacao: lerTexto(registro, 'operacao', 'evento') };
}
