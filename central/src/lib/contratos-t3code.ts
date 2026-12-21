// Contrato dos comandos `t3code_info` e `t3code_testar` (ver `central/src-tauri/src/t3code.rs`).
// Validação em tempo de execução: campo ausente, tipo errado ou situação desconhecida viram
// ContratoInvalidoError com o caminho do campo. A análise da saída da ponte já vem pronta do Rust.

import {
  lerBooleano,
  lerCampo,
  lerInteiro,
  lerOpcao,
  lerRegistro,
  lerTexto,
  lerTextoOuNulo,
  lerVersaoContrato,
  type Registro,
} from './validacao';
import { lerAvisoPagina, type AvisoPagina } from './contratos-drive';

/** Launcher achado ou não, e os textos que a página copia para o T3 Code. */
export interface InfoT3Code {
  versaoContrato: 1;
  launcherEncontrado: boolean;
  /** Programa para o campo "Comando" (`uv`). */
  comando: string;
  /** `run --script "<caminho>"` para o campo "Argumentos". `null` sem launcher. */
  argumentos: string | null;
  aviso: AvisoPagina | null;
}

export interface OpenCodePonteT3 {
  /** Texto cru da situação do vm.json (`recente`, `ausente`...). `null` quando não é texto. */
  situacao: string | null;
  /** Há endereço de painel privado. O endereço em si não sai do Rust. */
  painelDisponivel: boolean;
}

export interface EstadoPonteT3 {
  /** `null` quando a ponte não trouxe o objeto `opencode`. */
  opencode: OpenCodePonteT3 | null;
}

/** Desfecho do teste. Cancelar não é erro e chega como `cancelado`. */
export type DesfechoTesteT3 =
  | { situacao: 'cancelado' }
  | {
      situacao: 'concluido';
      ferramentas: number;
      avisoPonte: string | null;
      /** `null` quando a ponte não trouxe o objeto `estado` (ex.: sem pasta do Drive). */
      estado: EstadoPonteT3 | null;
    };

const SITUACOES_DESFECHO = ['cancelado', 'concluido'] as const;

function lerAvisoOuNuloT3(registro: Registro, nome: string, caminho: string): AvisoPagina | null {
  const valor = lerCampo(registro, nome, caminho);
  return valor === null ? null : lerAvisoPagina(valor, `${caminho}.${nome}`);
}

export function lerInfoT3Code(valor: unknown): InfoT3Code {
  const raiz = lerRegistro(valor, 'resposta');
  lerVersaoContrato(raiz, 'resposta');
  return {
    versaoContrato: 1,
    launcherEncontrado: lerBooleano(raiz, 'launcherEncontrado', 'resposta'),
    comando: lerTexto(raiz, 'comando', 'resposta'),
    argumentos: lerTextoOuNulo(raiz, 'argumentos', 'resposta'),
    aviso: lerAvisoOuNuloT3(raiz, 'aviso', 'resposta'),
  };
}

function lerOpenCodePonte(valor: unknown, caminho: string): OpenCodePonteT3 {
  const registro = lerRegistro(valor, caminho);
  return {
    situacao: lerTextoOuNulo(registro, 'situacao', caminho),
    painelDisponivel: lerBooleano(registro, 'painelDisponivel', caminho),
  };
}

function lerEstadoPonte(valor: unknown, caminho: string): EstadoPonteT3 {
  const registro = lerRegistro(valor, caminho);
  const opencode = lerCampo(registro, 'opencode', caminho);
  return {
    opencode: opencode === null ? null : lerOpenCodePonte(opencode, `${caminho}.opencode`),
  };
}

/** Valida a resposta de `t3code_testar`. Qualquer outra situação além das duas conhecidas é recusada. */
export function lerDesfechoTesteT3(valor: unknown): DesfechoTesteT3 {
  const raiz = lerRegistro(valor, 'resposta');
  const situacao = lerOpcao(lerCampo(raiz, 'situacao', 'resposta'), SITUACOES_DESFECHO, 'resposta.situacao', 'situação');
  if (situacao === 'cancelado') {
    return { situacao: 'cancelado' };
  }
  const estado = lerCampo(raiz, 'estado', 'resposta');
  return {
    situacao: 'concluido',
    ferramentas: lerInteiro(raiz, 'ferramentas', 'resposta'),
    avisoPonte: lerTextoOuNulo(raiz, 'avisoPonte', 'resposta'),
    estado: estado === null ? null : lerEstadoPonte(estado, 'resposta.estado'),
  };
}
