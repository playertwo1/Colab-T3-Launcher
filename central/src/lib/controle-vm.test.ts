import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ErroComando } from './comando';
import {
  abrirCentralAntiga,
  cancelarEsperaVm,
  configurarOpenCode,
  consultarStatusVm,
  erroDeComandoControle,
  ErroControle,
  EVENTO_VM,
  iniciarVm,
  listarPerfisVm,
  ouvirEventosVm,
  pararVm,
  situacaoVm,
} from './controle-vm';
import type { EventoVm } from './contratos-controle-vm';
import { ContratoInvalidoError } from './validacao';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

const invokeFalso = vi.mocked(invoke);
const listenFalso = vi.mocked(listen);

const aviso = { nivel: 'ok', texto: 'Status consultado: Pronta.' };

beforeEach(() => {
  invokeFalso.mockReset();
  listenFalso.mockReset();
});

describe('comandos de controle da VM', () => {
  it('listarPerfisVm chama vm_perfis sem argumentos', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, perfis: [] });

    const lido = await listarPerfisVm();

    expect(invokeFalso).toHaveBeenCalledWith('vm_perfis', {});
    expect(lido.perfis).toEqual([]);
  });

  it('consultarStatusVm valida a resposta', async () => {
    invokeFalso.mockResolvedValueOnce({
      versaoContrato: 1,
      idOperacao: 'vm-1',
      sucesso: false,
      fase: 'Falha ao consultar estado',
      aviso: { nivel: 'erro', texto: 'Saída de status sem JSON válido.' },
      status: null,
    });

    const resposta = await consultarStatusVm();

    expect(invokeFalso).toHaveBeenCalledWith('vm_status', {});
    expect(resposta.sucesso).toBe(false);
    expect(resposta.aviso.nivel).toBe('erro');
  });

  it('iniciarVm manda o perfil e a confirmação, e devolve só o id da operação', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, idOperacao: 'vm-7' });

    const resposta = await iniciarVm(3, true);

    expect(invokeFalso).toHaveBeenCalledWith('vm_iniciar', { perfil: 3, confirmado: true });
    expect(resposta.idOperacao).toBe('vm-7');
  });

  it('iniciarVm recusa perfil inválido sem chamar o Rust', async () => {
    for (const perfil of [0, 8, 1.5, Number.NaN, -1]) {
      await expect(iniciarVm(perfil, true)).rejects.toMatchObject({ codigo: 'perfilInvalido' });
    }
    expect(invokeFalso).not.toHaveBeenCalled();
  });

  it('pararVm exige a resposta no contrato', async () => {
    invokeFalso.mockResolvedValueOnce({
      versaoContrato: 1,
      idOperacao: 'vm-8',
      confirmada: true,
      fase: 'Parada confirmada',
      aviso,
      status: null,
    });

    const resposta = await pararVm(true);

    expect(invokeFalso).toHaveBeenCalledWith('vm_parar', { confirmado: true });
    expect(resposta.confirmada).toBe(true);
  });

  it('cancelarEsperaVm, situacaoVm, configurarOpenCode e abrirCentralAntiga chamam o comando certo', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, solicitado: true, mensagem: 'Cancelamento solicitado.' });
    invokeFalso.mockResolvedValueOnce({
      versaoContrato: 1,
      launcherDisponivel: false,
      operacao: null,
      fase: 'Launcher ausente',
      linhas: [],
      status: null,
      sessaoAtivaConhecida: false,
      resumo: 'Launcher não encontrado',
      nivelResumo: 'erro',
      aviso: { nivel: 'erro', texto: 'Arquivos do launcher não encontrados.' },
    });
    invokeFalso.mockResolvedValue(undefined);

    expect((await cancelarEsperaVm()).solicitado).toBe(true);
    expect((await situacaoVm()).launcherDisponivel).toBe(false);
    await configurarOpenCode();
    await abrirCentralAntiga();

    expect(invokeFalso.mock.calls.map((chamada) => chamada[0])).toEqual([
      'vm_cancelar_espera',
      'vm_situacao',
      'vm_configurar_opencode',
      'vm_abrir_central_antiga',
    ]);
  });

  it('resposta fora do contrato vira ContratoInvalidoError', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, idOperacao: 7 });

    await expect(iniciarVm(1, true)).rejects.toBeInstanceOf(ContratoInvalidoError);
  });
});

describe('erros dos comandos', () => {
  it('objeto com código conhecido vira ErroControle com o código', async () => {
    invokeFalso.mockRejectedValueOnce({ codigo: 'operacaoVmEmAndamento', mensagem: 'Já há uma operação de VM em andamento.' });

    const erro = await iniciarVm(1, true).catch((e: unknown) => e);

    expect(erro).toBeInstanceOf(ErroControle);
    expect(erro).toMatchObject({ codigo: 'operacaoVmEmAndamento', message: 'Já há uma operação de VM em andamento.' });
  });

  it('texto vira ErroComando e forma desconhecida cai na mensagem padrão', () => {
    expect(erroDeComandoControle('falhou', 'padrão')).toMatchObject({ name: 'ErroComando', message: 'falhou' });
    expect(erroDeComandoControle(42, 'padrão').message).toBe('padrão');
    expect(erroDeComandoControle({ codigo: 'inventado', mensagem: 'x' }, 'padrão')).toBeInstanceOf(ErroComando);
    expect(erroDeComandoControle({ codigo: 'falha', mensagem: '  ' }, 'padrão').message).toBe('padrão');
  });
});

describe('ouvirEventosVm', () => {
  it('entrega o evento válido e manda o inválido para o callback de contrato', async () => {
    const recebidos: EventoVm[] = [];
    const invalidos: unknown[] = [];
    let manipulador: ((e: { payload: unknown }) => void) | undefined;
    listenFalso.mockImplementationOnce(async (_nome, fn) => {
      manipulador = fn as (e: { payload: unknown }) => void;
      return () => undefined;
    });

    await ouvirEventosVm((e) => recebidos.push(e), (erro) => invalidos.push(erro));
    manipulador?.({ payload: { tipo: 'linha', versaoContrato: 1, idOperacao: 'vm-1', linha: 'ok' } });
    manipulador?.({ payload: { tipo: 'desconhecido', versaoContrato: 1, idOperacao: 'vm-1' } });
    manipulador?.({ payload: null });

    expect(listenFalso).toHaveBeenCalledWith(EVENTO_VM, expect.any(Function));
    expect(recebidos).toEqual([{ tipo: 'linha', idOperacao: 'vm-1', linha: 'ok' }]);
    expect(invalidos).toHaveLength(2);
    expect(invalidos[0]).toBeInstanceOf(ContratoInvalidoError);
  });

  it('descarta o evento inválido em silêncio quando não há callback', async () => {
    const recebidos: EventoVm[] = [];
    let manipulador: ((e: { payload: unknown }) => void) | undefined;
    listenFalso.mockImplementationOnce(async (_nome, fn) => {
      manipulador = fn as (e: { payload: unknown }) => void;
      return () => undefined;
    });

    await ouvirEventosVm((e) => recebidos.push(e));

    expect(() => manipulador?.({ payload: { tipo: 'fase' } })).not.toThrow();
    expect(recebidos).toEqual([]);
  });
});
