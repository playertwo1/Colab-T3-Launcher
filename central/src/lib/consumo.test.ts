import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ErroComando } from './comando';
import {
  consultarConsumo,
  EVENTO_CONSUMO,
  historicoConsumo,
  iniciarMonitoramento,
  ouvirEventosConsumo,
  pararMonitoramento,
  situacaoConsumo,
} from './consumo';
import type { EventoConsumo } from './contratos-consumo';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

const invokeFalso = vi.mocked(invoke);
const listenFalso = vi.mocked(listen);

const atualizacao = {
  versaoContrato: 1,
  operacao: 'consulta-1-1',
  leitura: {
    estado: 'disponivel',
    saldo: 98.6,
    taxaHoraria: 4.2,
    atribuicoesAtivas: 1,
    autonomiaHoras: 23.47,
    lidaEmUtc: '2026-12-20T12:00:00Z',
    mensagem: null,
    valida: true,
    totalCompartilhado: false,
  },
  ultimaValida: null,
  leituraAntiga: false,
  leiturasValidas: 1,
  resumo: { estimativaSessao: 0, deltaSaldo: 0, totalRecargas: 0, lacunas: 0, totalCompartilhado: false },
  estadoLeitura: 'disponivel',
  aviso: null,
  proximaEsperaMs: null,
};

describe('comandos de consumo', () => {
  beforeEach(() => {
    invokeFalso.mockReset();
    listenFalso.mockReset();
  });

  it('consultarConsumo chama consumo_consultar sem argumentos e valida a resposta', async () => {
    invokeFalso.mockResolvedValueOnce(atualizacao);

    const resposta = await consultarConsumo();

    expect(invokeFalso).toHaveBeenCalledWith('consumo_consultar', {});
    expect(resposta.leitura.saldo).toBe(98.6);
  });

  it('erro textual do Rust (monitoramento ativo) vira ErroComando com a mensagem original', async () => {
    invokeFalso.mockRejectedValueOnce('O monitoramento contínuo está ativo.');

    const erro = await consultarConsumo().catch((e: unknown) => e);

    expect(erro).toBeInstanceOf(ErroComando);
    expect((erro as Error).message).toBe('O monitoramento contínuo está ativo.');
  });

  it('consultarConsumo recusa resposta com campo ausente', async () => {
    const semEstado = { ...atualizacao, leitura: { ...atualizacao.leitura } as Record<string, unknown> };
    delete semEstado.leitura.estado;
    invokeFalso.mockResolvedValueOnce(semEstado);

    await expect(consultarConsumo()).rejects.toThrow(/resposta.leitura.estado/);
  });

  it('iniciarMonitoramento e pararMonitoramento usam os nomes de comando do Rust', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, monitorando: true, operacao: 'monitor-1-1', consultando: false, ultima: null });
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, monitorando: true, operacao: 'monitor-1-1', consultando: false, ultima: null });

    const iniciada = await iniciarMonitoramento();
    const parada = await pararMonitoramento();

    expect(invokeFalso).toHaveBeenNthCalledWith(1, 'consumo_iniciar_monitoramento', {});
    expect(invokeFalso).toHaveBeenNthCalledWith(2, 'consumo_parar_monitoramento', {});
    expect(iniciada.operacao).toBe('monitor-1-1');
    expect(parada.monitorando).toBe(true);
  });

  it('situacaoConsumo valida a situação ao reconectar a página', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, monitorando: false, operacao: null, consultando: false, ultima: null });

    const situacao = await situacaoConsumo();

    expect(invokeFalso).toHaveBeenCalledWith('consumo_situacao', {});
    expect(situacao.monitorando).toBe(false);
  });

  it('historicoConsumo repassa o limite somente quando informado', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, registros: [], linhasCorrompidas: 0 });
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, registros: [], linhasCorrompidas: 0 });

    await historicoConsumo();
    await historicoConsumo(200);

    expect(invokeFalso).toHaveBeenNthCalledWith(1, 'consumo_historico', {});
    expect(invokeFalso).toHaveBeenNthCalledWith(2, 'consumo_historico', { limite: 200 });
  });

  it('historicoConsumo recusa registro fora do contrato', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, registros: [{ instanteUtc: 'x' }], linhasCorrompidas: 0 });

    await expect(historicoConsumo()).rejects.toThrow(/resposta.registros\[0\]/);
  });
});

describe('ouvirEventosConsumo', () => {
  beforeEach(() => {
    listenFalso.mockReset();
  });

  it('assina o evento consumo://evento e entrega evento válido à tela', async () => {
    const recebidos: EventoConsumo[] = [];
    let aoDisparar: ((evento: { payload: unknown }) => void) | undefined;
    listenFalso.mockImplementationOnce(async (_nome, manipulador) => {
      aoDisparar = manipulador as (evento: { payload: unknown }) => void;
      return () => undefined;
    });

    await ouvirEventosConsumo((evento) => recebidos.push(evento));
    aoDisparar?.({ payload: { tipo: 'encerrado', operacao: 'monitor-1-1' } });

    expect(listenFalso).toHaveBeenCalledWith(EVENTO_CONSUMO, expect.any(Function));
    expect(EVENTO_CONSUMO).toBe('consumo://evento');
    expect(recebidos).toEqual([{ tipo: 'encerrado', operacao: 'monitor-1-1' }]);
  });

  it('evento fora do contrato não chega à tela e vai para o aviso de contrato', async () => {
    const recebidos: EventoConsumo[] = [];
    const contratos: unknown[] = [];
    let aoDisparar: ((evento: { payload: unknown }) => void) | undefined;
    listenFalso.mockImplementationOnce(async (_nome, manipulador) => {
      aoDisparar = manipulador as (evento: { payload: unknown }) => void;
      return () => undefined;
    });

    await ouvirEventosConsumo(
      (evento) => recebidos.push(evento),
      (erro) => contratos.push(erro),
    );
    aoDisparar?.({ payload: { tipo: 'desconhecido' } });

    expect(recebidos).toHaveLength(0);
    expect(contratos).toHaveLength(1);
  });
});
