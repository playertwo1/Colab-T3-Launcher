// Contrato do fechamento da janela: evento `janela://fechamento` e comando
// `janela_decidir_fechamento` (ver `central/src-tauri/src/janela.rs`).

import {
  lerBooleano,
  lerCampo,
  lerOpcao,
  lerRegistro,
  lerTexto,
  lerTextoOuNulo,
  lerVersaoContrato,
} from './validacao';
import { lerAvisoOuNulo, type AvisoVm } from './contratos-controle-vm';

export const MOTIVOS_FECHAMENTO = [
  'inicioEmAndamento',
  'operacaoVmEmAndamento',
  'trocaEmAndamento',
  'sessaoAtiva',
] as const;
export type MotivoFechamento = (typeof MOTIVOS_FECHAMENTO)[number];

/** As três opções do diálogo de fechamento do WPF. */
export const DECISOES_FECHAMENTO = ['voltar', 'manterLigada', 'encerrarEVerificar'] as const;
export type DecisaoFechamento = (typeof DECISOES_FECHAMENTO)[number];

export interface PedidoFechamento {
  motivo: MotivoFechamento;
  mensagem: string;
}

export function lerPedidoFechamento(valor: unknown): PedidoFechamento {
  const registro = lerRegistro(valor, 'pedido');
  lerVersaoContrato(registro, 'pedido');
  return {
    motivo: lerOpcao(lerCampo(registro, 'motivo', 'pedido'), MOTIVOS_FECHAMENTO, 'pedido.motivo', 'motivo'),
    mensagem: lerTexto(registro, 'mensagem', 'pedido'),
  };
}

export interface ResultadoFechamento {
  versaoContrato: 1;
  /** A janela vai fechar agora. */
  fechando: boolean;
  /** "Encerramento não confirmado", quando for o caso. */
  titulo: string | null;
  aviso: AvisoVm | null;
  /** Página a mostrar para acompanhar o estado (`compatibilidade`). */
  irParaPagina: string | null;
}

export function lerResultadoFechamento(valor: unknown): ResultadoFechamento {
  const registro = lerRegistro(valor, 'fechamento');
  return {
    versaoContrato: lerVersaoContrato(registro, 'fechamento'),
    fechando: lerBooleano(registro, 'fechando', 'fechamento'),
    titulo: lerTextoOuNulo(registro, 'titulo', 'fechamento'),
    aviso: lerAvisoOuNulo(registro, 'aviso', 'fechamento'),
    irParaPagina: lerTextoOuNulo(registro, 'irParaPagina', 'fechamento'),
  };
}
