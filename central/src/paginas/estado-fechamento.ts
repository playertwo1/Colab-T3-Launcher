// Fechamento da janela: o Rust pede uma decisão (`janela://fechamento`) e a Central responde com
// `janela_decidir_fechamento`. Esta parte decide o que mostrar; o diálogo só renderiza.

import type { AvisoVm } from '../lib/contratos-controle-vm';
import type { DecisaoFechamento, PedidoFechamento, ResultadoFechamento } from '../lib/contratos-janela';
import { PAGINAS, type SlugPagina } from './catalogo';

export const TITULO_DIALOGO_FECHAMENTO = 'Sessão em andamento';
/** Aviso fixo do diálogo: "Manter sessão ligada" deixa a VM gastando unidades até alguém encerrá-la. */
export const TEXTO_MANTER_CONSOME =
  'Manter a sessão ligada não para a VM: ela continua consumindo unidades de computação (UC) até ser encerrada.';
export const TITULO_ENCERRAMENTO_NAO_CONFIRMADO = 'Encerramento não confirmado';
/** Texto de reserva quando o pedido chega fora do contrato: cobre os dois motivos do WPF. */
export const MENSAGEM_PEDIDO_GENERICO =
  'Há uma operação de VM em andamento ou uma sessão ativa confirmada no Colab consumindo unidades. O que deseja fazer?';

export interface EstadoFechamento {
  pedido: PedidoFechamento | null;
  /** Decisão em envio (trava os botões). */
  decidindo: DecisaoFechamento | null;
  erro: { mensagem: string; decisao: DecisaoFechamento } | null;
  /** Falha ao confirmar o encerramento: a janela continua aberta e mostra o motivo. */
  resultado: { titulo: string; aviso: AvisoVm | null } | null;
}

export const ESTADO_INICIAL_FECHAMENTO: EstadoFechamento = {
  pedido: null,
  decidindo: null,
  erro: null,
  resultado: null,
};

export type AcaoFechamento =
  | { tipo: 'pedido'; pedido: PedidoFechamento }
  | { tipo: 'decidindo'; decisao: DecisaoFechamento }
  | { tipo: 'decidiu'; resultado: ResultadoFechamento }
  | { tipo: 'erro'; mensagem: string; decisao: DecisaoFechamento }
  | { tipo: 'terminou' }
  | { tipo: 'fechar' };

export function reduzirFechamento(estado: EstadoFechamento, acao: AcaoFechamento): EstadoFechamento {
  switch (acao.tipo) {
    case 'pedido':
      return { ...ESTADO_INICIAL_FECHAMENTO, pedido: acao.pedido };
    case 'decidindo':
      return { ...estado, decidindo: acao.decisao, erro: null };
    case 'decidiu': {
      const instrucao = instrucaoAposResultado(acao.resultado);
      if (instrucao.tipo === 'mostrarFalha') {
        return { ...ESTADO_INICIAL_FECHAMENTO, resultado: { titulo: instrucao.titulo, aviso: instrucao.aviso } };
      }
      return ESTADO_INICIAL_FECHAMENTO;
    }
    case 'erro':
      return { ...estado, decidindo: null, erro: { mensagem: acao.mensagem, decisao: acao.decisao } };
    case 'terminou':
      return { ...estado, decidindo: null };
    case 'fechar':
      return ESTADO_INICIAL_FECHAMENTO;
  }
}

export type InstrucaoFechamento =
  | { tipo: 'fechar' }
  | { tipo: 'mostrarFalha'; titulo: string; aviso: AvisoVm | null; irPara: SlugPagina | null };

/**
 * Resultado de `janela_decidir_fechamento`: se a janela vai fechar, não há o que mostrar. Sem
 * confirmação, mostra "Encerramento não confirmado" e leva à página de compatibilidade, se o Rust
 * indicar.
 */
export function instrucaoAposResultado(resultado: ResultadoFechamento): InstrucaoFechamento {
  if (resultado.fechando || resultado.titulo === null) {
    return { tipo: 'fechar' };
  }
  return {
    tipo: 'mostrarFalha',
    titulo: resultado.titulo,
    aviso: resultado.aviso,
    irPara: resultado.irParaPagina === null ? null : ehSlugConhecido(resultado.irParaPagina),
  };
}

/** Só aceita um slug do catálogo; mantém compatibilidade caso um evento antigo indique `compatibilidade`. */
export function ehSlugConhecido(valor: string): SlugPagina | null {
  if (valor === 'compatibilidade') {
    return 'painel-vm';
  }
  return PAGINAS.some((pagina) => pagina.slug === valor) ? (valor as SlugPagina) : null;
}

/** Esc e "Voltar" são a mesma decisão: `voltar`. Não chamam o Rust se já houver uma decisão em envio. */
export function decisaoDeEsc(estado: EstadoFechamento): DecisaoFechamento | null {
  return estado.pedido !== null && estado.decidindo === null ? 'voltar' : null;
}
