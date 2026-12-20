import { invoke } from '@tauri-apps/api/core';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ContratoInvalidoError } from './contratos';
import { consultarDiagnostico, ErroComando } from './diagnostico';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

const invokeFalso = vi.mocked(invoke);

const respostaValida = {
  versaoContrato: 1,
  itens: [
    {
      id: 'wsl',
      titulo: 'WSL',
      estado: 'ok',
      detalhe: 'WSL disponível.',
      medido: true,
      opcional: false,
      comoResolver: null,
    },
  ],
};

describe('consultarDiagnostico', () => {
  beforeEach(() => {
    invokeFalso.mockReset();
  });

  it('chama o comando com nome exato e devolve a resposta validada', async () => {
    invokeFalso.mockResolvedValueOnce(respostaValida);

    const consulta = await consultarDiagnostico();

    expect(invokeFalso).toHaveBeenCalledWith('diagnostico_consultar', {});
    expect(consulta.itens[0]?.id).toBe('wsl');
  });

  it('repassa a distro somente quando informada', async () => {
    invokeFalso.mockResolvedValueOnce(respostaValida);

    await consultarDiagnostico('Debian');

    expect(invokeFalso).toHaveBeenCalledWith('diagnostico_consultar', { distro: 'Debian' });
  });

  it('transforma erro textual do Rust em ErroComando com a mensagem original', async () => {
    invokeFalso.mockRejectedValueOnce('O nome da distro não pode começar com hífen.');

    const erro = await consultarDiagnostico('-d').catch((e: unknown) => e);

    expect(erro).toBeInstanceOf(ErroComando);
    expect((erro as Error).message).toBe('O nome da distro não pode começar com hífen.');
  });

  it('usa mensagem padrão quando o erro não traz texto útil', async () => {
    invokeFalso.mockRejectedValueOnce({ codigo: 500 });

    const erro = await consultarDiagnostico().catch((e: unknown) => e);

    expect(erro).toBeInstanceOf(ErroComando);
    expect((erro as Error).message).toContain('Tente de novo');
  });

  it('recusa resposta fora do contrato mesmo sem erro do comando', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1 });

    await expect(consultarDiagnostico()).rejects.toBeInstanceOf(ContratoInvalidoError);
  });
});
