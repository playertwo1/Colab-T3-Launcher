import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { lerPedidoFechamento, lerResultadoFechamento } from './contratos-janela';
import { decidirFechamento, EVENTO_FECHAMENTO, ouvirPedidosDeFechamento } from './janela';
import { ErroComando } from './comando';
import { ContratoInvalidoError } from './validacao';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

const invokeFalso = vi.mocked(invoke);
const listenFalso = vi.mocked(listen);

beforeEach(() => {
  invokeFalso.mockReset();
  listenFalso.mockReset();
});

const naoConfirmado = {
  versaoContrato: 1,
  fechando: false,
  titulo: 'Encerramento não confirmado',
  aviso: {
    nivel: 'erro',
    texto: 'O encerramento da VM não pôde ser confirmado. A janela permanecerá aberta para que você acompanhe o estado.',
  },
  irParaPagina: 'compatibilidade',
};

describe('contratos do fechamento', () => {
  it('aceita o pedido e o resultado', () => {
    const pedido = lerPedidoFechamento({
      versaoContrato: 1,
      motivo: 'sessaoAtiva',
      mensagem: 'Há uma sessão ativa confirmada no Colab consumindo unidades. O que deseja fazer?',
    });

    expect(pedido.motivo).toBe('sessaoAtiva');
    expect(lerResultadoFechamento(naoConfirmado).irParaPagina).toBe('compatibilidade');
    expect(lerResultadoFechamento({ versaoContrato: 1, fechando: true, titulo: null, aviso: null, irParaPagina: null }).fechando).toBe(true);
  });

  it('recusa motivo desconhecido, campo ausente e tipo errado', () => {
    expect(() => lerPedidoFechamento({ versaoContrato: 1, motivo: 'tedio', mensagem: 'x' })).toThrow(/pedido\.motivo/);
    expect(() => lerPedidoFechamento({ versaoContrato: 1, motivo: 'sessaoAtiva' })).toThrow(/pedido\.mensagem/);
    expect(() => lerPedidoFechamento({ versaoContrato: 2, motivo: 'sessaoAtiva', mensagem: 'x' })).toThrow(ContratoInvalidoError);
    expect(() => lerResultadoFechamento({ ...naoConfirmado, fechando: 'nao' })).toThrow(ContratoInvalidoError);
    expect(() => lerResultadoFechamento({ versaoContrato: 1, fechando: false })).toThrow(/fechamento\.titulo/);
  });
});

describe('decidirFechamento', () => {
  it('manda só a decisão e devolve o resultado validado', async () => {
    invokeFalso.mockResolvedValueOnce(naoConfirmado);

    const resultado = await decidirFechamento('encerrarEVerificar');

    expect(invokeFalso).toHaveBeenCalledWith('janela_decidir_fechamento', { decisao: 'encerrarEVerificar' });
    expect(resultado.fechando).toBe(false);
    expect(resultado.titulo).toBe('Encerramento não confirmado');
  });

  it('decisão inventada nem chega ao Rust', async () => {
    await expect(decidirFechamento('fechar' as never)).rejects.toBeInstanceOf(ErroComando);
    expect(invokeFalso).not.toHaveBeenCalled();
  });

  it('erro do comando vira ErroComando com a mensagem', async () => {
    invokeFalso.mockRejectedValueOnce({ codigo: 'falha', mensagem: 'Não foi possível fechar a janela.' });

    await expect(decidirFechamento('manterLigada')).rejects.toMatchObject({ message: 'Não foi possível fechar a janela.' });
  });

  it('resposta fora do contrato é recusada', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1 });

    await expect(decidirFechamento('voltar')).rejects.toBeInstanceOf(ContratoInvalidoError);
  });
});

describe('ouvirPedidosDeFechamento', () => {
  it('entrega o pedido válido e descarta o inválido', async () => {
    const recebidos: string[] = [];
    const invalidos: unknown[] = [];
    let manipulador: ((e: { payload: unknown }) => void) | undefined;
    listenFalso.mockImplementationOnce(async (_nome, fn) => {
      manipulador = fn as (e: { payload: unknown }) => void;
      return () => undefined;
    });

    await ouvirPedidosDeFechamento((p) => recebidos.push(p.motivo), (e) => invalidos.push(e));
    manipulador?.({ payload: { versaoContrato: 1, motivo: 'inicioEmAndamento', mensagem: 'Há uma inicialização de VM em andamento. O que deseja fazer?' } });
    manipulador?.({ payload: { versaoContrato: 1, motivo: 'outro', mensagem: 'x' } });

    expect(listenFalso).toHaveBeenCalledWith(EVENTO_FECHAMENTO, expect.any(Function));
    expect(recebidos).toEqual(['inicioEmAndamento']);
    expect(invalidos).toHaveLength(1);
  });
});
