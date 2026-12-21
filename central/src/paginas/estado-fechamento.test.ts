import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { decidirFechamento } from '../lib/janela';
import type { ResultadoFechamento } from '../lib/contratos-janela';
import {
  decisaoDeEsc,
  ESTADO_INICIAL_FECHAMENTO,
  instrucaoAposResultado,
  reduzirFechamento,
  TEXTO_MANTER_CONSOME,
  TITULO_ENCERRAMENTO_NAO_CONFIRMADO,
  type EstadoFechamento,
} from './estado-fechamento';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const invokeFalso = vi.mocked(invoke);

beforeEach(() => {
  invokeFalso.mockReset();
});

const pedido = { motivo: 'sessaoAtiva' as const, mensagem: 'Há uma sessão ativa confirmada no Colab consumindo unidades.' };

const fechando: ResultadoFechamento = {
  versaoContrato: 1,
  fechando: true,
  titulo: null,
  aviso: null,
  irParaPagina: null,
};

const naoConfirmado: ResultadoFechamento = {
  versaoContrato: 1,
  fechando: false,
  titulo: TITULO_ENCERRAMENTO_NAO_CONFIRMADO,
  aviso: { nivel: 'erro', texto: 'O encerramento da VM não pôde ser confirmado.' },
  irParaPagina: 'compatibilidade',
};

describe('evento de fechamento', () => {
  it('pedido recebido abre o diálogo com a mensagem do Rust', () => {
    const estado = reduzirFechamento(ESTADO_INICIAL_FECHAMENTO, { tipo: 'pedido', pedido });
    expect(estado.pedido).toEqual(pedido);
    expect(estado.resultado).toBeNull();
  });

  it('Esc equivale a Voltar e não envia nada se já houver decisão em curso', () => {
    const aberto = reduzirFechamento(ESTADO_INICIAL_FECHAMENTO, { tipo: 'pedido', pedido });
    expect(decisaoDeEsc(aberto)).toBe('voltar');
    const enviando = reduzirFechamento(aberto, { tipo: 'decidindo', decisao: 'encerrarEVerificar' });
    expect(decisaoDeEsc(enviando)).toBeNull();
  });

  it('encerramento confirmado fecha o diálogo', () => {
    const enviando = reduzirFechamento(
      reduzirFechamento(ESTADO_INICIAL_FECHAMENTO, { tipo: 'pedido', pedido }),
      { tipo: 'decidindo', decisao: 'encerrarEVerificar' },
    );
    const depois = reduzirFechamento(enviando, { tipo: 'decidiu', resultado: fechando });
    expect(depois).toEqual(ESTADO_INICIAL_FECHAMENTO);
  });

  it('encerramento não confirmado mostra "Encerramento não confirmado" e não fecha', () => {
    expect(instrucaoAposResultado(naoConfirmado)).toEqual({
      tipo: 'mostrarFalha',
      titulo: 'Encerramento não confirmado',
      aviso: naoConfirmado.aviso,
      irPara: 'compatibilidade',
    });
    const depois = reduzirFechamento(ESTADO_INICIAL_FECHAMENTO, { tipo: 'decidiu', resultado: naoConfirmado });
    expect(depois.resultado?.titulo).toBe('Encerramento não confirmado');
    expect(depois.pedido).toBeNull();
  });

  it('página de destino fora do catálogo é ignorada', () => {
    const estranho = { ...naoConfirmado, irParaPagina: 'pagina-inventada' };
    expect(instrucaoAposResultado(estranho)).toMatchObject({ tipo: 'mostrarFalha', irPara: null });
  });

  it('falha ao decidir guarda a decisão para "Tentar de novo" e mantém o diálogo', () => {
    let estado: EstadoFechamento = reduzirFechamento(ESTADO_INICIAL_FECHAMENTO, { tipo: 'pedido', pedido });
    estado = reduzirFechamento(estado, { tipo: 'decidindo', decisao: 'manterLigada' });
    estado = reduzirFechamento(estado, { tipo: 'erro', mensagem: 'Falhou.', decisao: 'manterLigada' });
    expect(estado.pedido).toEqual(pedido);
    expect(estado.decidindo).toBeNull();
    expect(estado.erro).toEqual({ mensagem: 'Falhou.', decisao: 'manterLigada' });
  });

  it('decidir chama janela_decidir_fechamento com a decisão escolhida', async () => {
    invokeFalso.mockResolvedValueOnce({
      versaoContrato: 1,
      fechando: false,
      titulo: null,
      aviso: null,
      irParaPagina: null,
    });
    const resultado = await decidirFechamento('voltar');
    expect(invokeFalso).toHaveBeenCalledWith('janela_decidir_fechamento', { decisao: 'voltar' });
    expect(resultado.fechando).toBe(false);
  });

  it('manter VM ligada e encerrar e verificar são enviados como decisão própria', async () => {
    invokeFalso.mockResolvedValue({ versaoContrato: 1, fechando: true, titulo: null, aviso: null, irParaPagina: null });
    await decidirFechamento('manterLigada');
    expect(invokeFalso).toHaveBeenLastCalledWith('janela_decidir_fechamento', { decisao: 'manterLigada' });
    await decidirFechamento('encerrarEVerificar');
    expect(invokeFalso).toHaveBeenLastCalledWith('janela_decidir_fechamento', { decisao: 'encerrarEVerificar' });
  });
});

describe('aviso de consumo ao manter a sessão ligada', () => {
  it('diz que a VM continua consumindo unidades até ser encerrada', () => {
    expect(TEXTO_MANTER_CONSOME).toContain('continua consumindo unidades de computação (UC)');
    expect(TEXTO_MANTER_CONSOME).toContain('até ser encerrada');
  });
});
