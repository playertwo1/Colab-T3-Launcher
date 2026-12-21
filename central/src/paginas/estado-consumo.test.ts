import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { AtualizacaoConsumo } from '../lib/contratos-consumo';
import {
  carregarInicioConsumo,
  ESTADO_INICIAL_CONSUMO,
  LIMITE_HISTORICO,
  mensagemDeFalha,
  podeAlternarMonitoramento,
  podeAtualizar,
  reduzirConsumo,
  rotuloMonitoramento,
  textoMonitoramento,
  type EstadoPaginaConsumo,
} from './estado-consumo';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

const invokeFalso = vi.mocked(invoke);
const listenFalso = vi.mocked(listen);

const atualizacao: AtualizacaoConsumo = {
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

const situacaoParada = { versaoContrato: 1, monitorando: false, operacao: null, consultando: false, ultima: null };
const historicoVazio = { versaoContrato: 1 as const, registros: [], linhasCorrompidas: 0 };

function comEstado(parcial: Partial<EstadoPaginaConsumo>): EstadoPaginaConsumo {
  return { ...ESTADO_INICIAL_CONSUMO, carregandoInicio: false, ...parcial };
}

describe('estado da página Consumo', () => {
  it('evento atualizado grava a coleta e marca o monitoramento como ativo', () => {
    const proximo = reduzirConsumo(comEstado({}), {
      tipo: 'evento',
      evento: { ...atualizacao, tipo: 'atualizado' },
    });

    expect(proximo.atualizacao?.leitura.saldo).toBe(98.6);
    expect(proximo.monitorando).toBe(true);
  });

  it('evento encerrado desmarca o monitoramento sem apagar a última coleta', () => {
    const ativo = comEstado({ monitorando: true, atualizacao });

    const proximo = reduzirConsumo(ativo, { tipo: 'evento', evento: { tipo: 'encerrado', operacao: 'monitor-1-1' } });

    expect(proximo.monitorando).toBe(false);
    expect(proximo.atualizacao).toBe(atualizacao);
  });

  it('falha ao gravar o histórico vira aviso e não mexe nos valores', () => {
    const proximo = reduzirConsumo(comEstado({ atualizacao }), {
      tipo: 'evento',
      evento: { tipo: 'falhaRegistro', operacao: 'monitor-1-1', mensagem: 'Disco cheio.' },
    });

    expect(proximo.aviso).toBe('Disco cheio.');
    expect(proximo.atualizacao).toBe(atualizacao);
  });

  it('erro guarda a mensagem e qual ação repetir, e encerra a operação', () => {
    const emAndamento = comEstado({ operacao: 'consultar' });

    const proximo = reduzirConsumo(emAndamento, {
      tipo: 'erro',
      erro: { mensagem: 'Não foi possível consultar o consumo. Tente de novo.', tentar: 'consultar' },
    });

    expect(proximo.erro).toEqual({
      mensagem: 'Não foi possível consultar o consumo. Tente de novo.',
      tentar: 'consultar',
    });
    expect(proximo.operacao).toBeNull();
    expect(proximo.carregandoInicio).toBe(false);
  });

  it('abrir com consulta avulsa em curso trava os botões como "Atualizando…"', () => {
    const aberta = reduzirConsumo(ESTADO_INICIAL_CONSUMO, {
      tipo: 'carregado',
      situacao: { versaoContrato: 1, monitorando: false, operacao: null, consultando: true, ultima: null },
      historico: historicoVazio,
    });

    expect(aberta.operacao).toBe('consultar');
    expect(aberta.atualizacao).toBeNull();
    expect(podeAtualizar(aberta)).toBe(false);
    expect(podeAlternarMonitoramento(aberta)).toBe(false);
  });

  it('abrir depois do término mostra o último resultado, inclusive "Login necessário"', () => {
    const login = { ...atualizacao, estadoLeitura: 'loginNecessario' as const, aviso: null };

    const aberta = reduzirConsumo(ESTADO_INICIAL_CONSUMO, {
      tipo: 'carregado',
      situacao: { versaoContrato: 1, monitorando: false, operacao: null, consultando: false, ultima: login },
      historico: historicoVazio,
    });

    expect(aberta.operacao).toBeNull();
    expect(aberta.atualizacao?.estadoLeitura).toBe('loginNecessario');
    expect(podeAtualizar(aberta)).toBe(true);
  });

  it('o fim de uma consulta avulsa por evento atualiza a tela e libera os botões', () => {
    const emCurso = reduzirConsumo(comEstado({}), {
      tipo: 'carregado',
      situacao: { versaoContrato: 1, monitorando: false, operacao: null, consultando: true, ultima: null },
      historico: historicoVazio,
    });

    const terminada = reduzirConsumo(emCurso, {
      tipo: 'evento',
      evento: { ...atualizacao, tipo: 'consultaAvulsa' },
    });

    expect(terminada.atualizacao?.leitura.saldo).toBe(98.6);
    expect(terminada.operacao).toBeNull();
    expect(podeAtualizar(terminada)).toBe(true);
    expect(terminada.monitorando).toBe(false);
  });

  it('abrir com consulta em curso e depois o evento de falha libera os botões e mostra o erro', () => {
    const aberta = reduzirConsumo(ESTADO_INICIAL_CONSUMO, {
      tipo: 'carregado',
      situacao: { versaoContrato: 1, monitorando: false, operacao: null, consultando: true, ultima: null },
      historico: historicoVazio,
    });
    expect(podeAtualizar(aberta)).toBe(false);

    const falhou = reduzirConsumo(aberta, {
      tipo: 'evento',
      evento: {
        tipo: 'consultaAvulsaFalhou',
        operacao: 'consulta-1-1',
        mensagem: 'Não foi possível gravar o histórico de consumo: disco cheio.',
      },
    });

    expect(falhou.operacao).toBeNull();
    expect(falhou.erro).toEqual({
      mensagem: 'Não foi possível gravar o histórico de consumo: disco cheio.',
      tentar: 'consultar',
    });
    expect(podeAtualizar(falhou)).toBe(true);
  });

  it('nova operação limpa o erro anterior; terminar libera os botões', () => {
    const comErro = comEstado({ erro: { mensagem: 'x', tentar: 'iniciar' } });

    const emAndamento = reduzirConsumo(comErro, { tipo: 'iniciou', operacao: 'iniciar' });
    expect(emAndamento.erro).toBeNull();
    expect(emAndamento.operacao).toBe('iniciar');

    const terminado = reduzirConsumo(emAndamento, { tipo: 'terminou' });
    expect(terminado.operacao).toBeNull();
  });

  it('carregado preenche histórico e monitoramento; sem última coleta mantém a anterior', () => {
    const proximo = reduzirConsumo(comEstado({ atualizacao }), {
      tipo: 'carregado',
      situacao: { versaoContrato: 1, monitorando: true, operacao: 'monitor-1-1', consultando: false, ultima: null },
      historico: { versaoContrato: 1, registros: [], linhasCorrompidas: 2 },
    });

    expect(proximo.monitorando).toBe(true);
    expect(proximo.atualizacao).toBe(atualizacao);
    expect(proximo.linhasCorrompidas).toBe(2);
    expect(proximo.carregandoInicio).toBe(false);
  });

  it('sem nenhuma leitura, a página começa com valores ainda não consultados', () => {
    expect(ESTADO_INICIAL_CONSUMO.atualizacao).toBeNull();
    expect(ESTADO_INICIAL_CONSUMO.carregandoInicio).toBe(true);
  });

  it('Atualizar só fica livre com o monitoramento parado e sem operação', () => {
    expect(podeAtualizar(comEstado({}))).toBe(true);
    expect(podeAtualizar(comEstado({ monitorando: true }))).toBe(false);
    expect(podeAtualizar(comEstado({ operacao: 'consultar' }))).toBe(false);
    expect(podeAtualizar(ESTADO_INICIAL_CONSUMO)).toBe(false);
  });

  it('o botão de monitoramento fica travado só durante uma operação', () => {
    expect(podeAlternarMonitoramento(comEstado({ monitorando: true }))).toBe(true);
    expect(podeAlternarMonitoramento(comEstado({ operacao: 'parar' }))).toBe(false);
  });

  it('rótulo e texto mudam com o estado do monitoramento', () => {
    expect(rotuloMonitoramento(comEstado({}))).toBe('Iniciar monitoramento');
    expect(rotuloMonitoramento(comEstado({ monitorando: true }))).toBe('Parar monitoramento');
    expect(textoMonitoramento(comEstado({ monitorando: true }))).not.toBe(textoMonitoramento(comEstado({})));
  });

  it('mensagemDeFalha usa o texto do erro, ou o padrão quando não há texto', () => {
    expect(mensagemDeFalha(new Error('Falhou no Rust.'), 'padrão')).toBe('Falhou no Rust.');
    expect(mensagemDeFalha('texto solto', 'padrão')).toBe('padrão');
    expect(mensagemDeFalha(new Error('   '), 'padrão')).toBe('padrão');
  });
});

describe('carga inicial de Consumo', () => {
  beforeEach(() => {
    invokeFalso.mockReset();
    listenFalso.mockReset();
  });

  it('pede situação e histórico (com o limite da tela) ao Rust', async () => {
    invokeFalso.mockResolvedValueOnce(situacaoParada);
    invokeFalso.mockResolvedValueOnce(historicoVazio);

    const { situacao, historico } = await carregarInicioConsumo();

    expect(invokeFalso).toHaveBeenCalledWith('consumo_situacao', {});
    expect(invokeFalso).toHaveBeenCalledWith('consumo_historico', { limite: LIMITE_HISTORICO });
    expect(situacao.monitorando).toBe(false);
    expect(historico.registros).toEqual([]);
  });

  it('falha do Rust na situação aparece como erro, sem tela em branco', async () => {
    invokeFalso.mockRejectedValueOnce('Falha ao ler o estado.');
    invokeFalso.mockResolvedValueOnce(historicoVazio);

    await expect(carregarInicioConsumo()).rejects.toThrow('Falha ao ler o estado.');
  });
});
