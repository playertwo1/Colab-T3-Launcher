import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { ErroComando } from './comando';
import {
  DECISOES_FECHAMENTO,
  lerPedidoFechamento,
  lerResultadoFechamento,
  type DecisaoFechamento,
  type PedidoFechamento,
  type ResultadoFechamento,
} from './contratos-janela';
import { chamarControle } from './controle-vm';

/** Nome do evento emitido pelo Rust quando o fechamento precisa de uma decisão. */
export const EVENTO_FECHAMENTO = 'janela://fechamento';

const MENSAGEM_DECIDIR = 'Não foi possível concluir o fechamento da janela.';

/**
 * Responde ao diálogo de fechamento. Fechar a janela nunca para a VM por conta própria: só
 * `encerrarEVerificar` pede a parada, e a janela só fecha se ela for confirmada.
 */
export async function decidirFechamento(decisao: DecisaoFechamento): Promise<ResultadoFechamento> {
  if (!(DECISOES_FECHAMENTO as readonly string[]).includes(decisao)) {
    throw new ErroComando(MENSAGEM_DECIDIR);
  }
  return lerResultadoFechamento(await chamarControle('janela_decidir_fechamento', { decisao }, MENSAGEM_DECIDIR));
}

/** Assina `janela://fechamento`. Pedido fora do contrato vai para `aoContratoInvalido`. */
export async function ouvirPedidosDeFechamento(
  aoReceber: (pedido: PedidoFechamento) => void,
  aoContratoInvalido?: (erro: unknown) => void,
): Promise<UnlistenFn> {
  return listen<unknown>(EVENTO_FECHAMENTO, (evento) => {
    let valido: PedidoFechamento;
    try {
      valido = lerPedidoFechamento(evento.payload);
    } catch (erro: unknown) {
      aoContratoInvalido?.(erro);
      return;
    }
    aoReceber(valido);
  });
}
