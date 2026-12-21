import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ErroComando } from './comando';
import { ErroControle } from './controle-vm';
import type { EventoTroca } from './contratos-sessao';
import {
  abrirNotebook,
  cancelarTroca,
  conferirSessoes,
  estadoSessao,
  EVENTO_TROCA,
  iniciarTroca,
  ouvirEventosTroca,
  retomarTroca,
} from './sessao';
import { ContratoInvalidoError } from './validacao';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

const invokeFalso = vi.mocked(invoke);
const listenFalso = vi.mocked(listen);

const aviso = { nivel: 'ok', texto: 'Notebook de OpenCode aberto no navegador.' };

beforeEach(() => {
  invokeFalso.mockReset();
  listenFalso.mockReset();
});

describe('comandos da página Sessão', () => {
  it('estadoSessao chama sessao_estado e valida a resposta', async () => {
    invokeFalso.mockResolvedValueOnce({
      versaoContrato: 1,
      raizConfigurada: false,
      cartoes: [],
      direcoes: [],
      resumoTroca: 'Nenhuma troca registrada.',
      troca: null,
      passos: [],
      operacaoEmAndamento: false,
      podeIniciarTroca: true,
      podeRetomarTroca: false,
      podeCancelarTroca: false,
      aviso: { nivel: 'atencao', texto: 'Pasta do Google Drive não configurada.' },
    });

    const estado = await estadoSessao();

    expect(invokeFalso).toHaveBeenCalledWith('sessao_estado', {});
    expect(estado.aviso?.nivel).toBe('atencao');
  });

  it('conferirSessoes recusa resposta fora do contrato', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, estado: 'ok' });

    await expect(conferirSessoes()).rejects.toBeInstanceOf(ContratoInvalidoError);
    expect(invokeFalso).toHaveBeenCalledWith('sessoes_conferir', {});
  });

  it('abrirNotebook manda a modalidade e a confirmação e nunca uma URL', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, resultado: 'aberto', aviso, confirmacao: null });

    const resposta = await abrirNotebook('openCode');

    expect(invokeFalso).toHaveBeenCalledWith('sessao_abrir_notebook', { modalidade: 'openCode', confirmado: false });
    expect(Object.keys(invokeFalso.mock.calls[0]?.[1] ?? {}).sort()).toEqual(['confirmado', 'modalidade']);
    expect(resposta.resultado).toBe('aberto');
  });

  it('abrirNotebook com confirmação explícita', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, resultado: 'aberto', aviso, confirmacao: null });

    await abrirNotebook('midia', true);

    expect(invokeFalso).toHaveBeenCalledWith('sessao_abrir_notebook', { modalidade: 'midia', confirmado: true });
  });

  it('modalidade inválida é recusada antes de chamar o Rust', async () => {
    await expect(abrirNotebook('https://exemplo.com' as never)).rejects.toBeInstanceOf(ErroControle);
    await expect(iniciarTroca('outra' as never)).rejects.toBeInstanceOf(ErroControle);
    expect(invokeFalso).not.toHaveBeenCalled();
  });

  it('iniciarTroca manda só o destino', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, idOperacao: 'troca-1' });

    const resposta = await iniciarTroca('midia');

    expect(invokeFalso).toHaveBeenCalledWith('troca_iniciar', { destino: 'midia' });
    expect(resposta.idOperacao).toBe('troca-1');
  });

  it('retomarTroca passa a confirmação do navegador só quando existe', async () => {
    invokeFalso.mockResolvedValue({ versaoContrato: 1, idOperacao: 'troca-2' });

    await retomarTroca();
    await retomarTroca(true);
    await retomarTroca(false);

    expect(invokeFalso.mock.calls.map((c) => c[1])).toEqual([
      {},
      { confirmacaoNavegador: true },
      { confirmacaoNavegador: false },
    ]);
  });

  it('cancelarTroca valida a troca devolvida', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, aviso });

    await expect(cancelarTroca()).rejects.toBeInstanceOf(ContratoInvalidoError);
  });

  it('erro do comando mantém o código do Rust', async () => {
    invokeFalso.mockRejectedValueOnce({ codigo: 'trocaInvalida', mensagem: 'Não há troca de VM pendente para retomar.' });

    const erro = await retomarTroca(true).catch((e: unknown) => e);

    expect(erro).toBeInstanceOf(ErroControle);
    expect(erro).toMatchObject({ codigo: 'trocaInvalida', message: 'Não há troca de VM pendente para retomar.' });
  });

  it('erro textual vira ErroComando e erro desconhecido usa a mensagem padrão', async () => {
    invokeFalso.mockRejectedValueOnce('falhou');
    invokeFalso.mockRejectedValueOnce({ qualquer: 'coisa' });

    await expect(conferirSessoes()).rejects.toMatchObject({ name: 'ErroComando', message: 'falhou' });
    const erro = await estadoSessao().catch((e: unknown) => e);
    expect(erro).toBeInstanceOf(ErroComando);
    expect((erro as Error).message).toBe('Não consegui atualizar o estado da sessão.');
  });
});

describe('ouvirEventosTroca', () => {
  it('entrega eventos válidos e separa os inválidos', async () => {
    const recebidos: EventoTroca[] = [];
    const invalidos: unknown[] = [];
    let manipulador: ((e: { payload: unknown }) => void) | undefined;
    listenFalso.mockImplementationOnce(async (_nome, fn) => {
      manipulador = fn as (e: { payload: unknown }) => void;
      return () => undefined;
    });

    await ouvirEventosTroca((e) => recebidos.push(e), (erro) => invalidos.push(erro));
    manipulador?.({ payload: { tipo: 'iniciada', versaoContrato: 1, idOperacao: 'troca-1', operacao: 'iniciar' } });
    manipulador?.({ payload: { tipo: 'terminou', versaoContrato: 1, idOperacao: 'troca-1' } });
    manipulador?.({ payload: 'lixo' });

    expect(listenFalso).toHaveBeenCalledWith(EVENTO_TROCA, expect.any(Function));
    expect(recebidos).toEqual([{ tipo: 'iniciada', idOperacao: 'troca-1', operacao: 'iniciar' }]);
    expect(invalidos).toHaveLength(2);
  });
});
