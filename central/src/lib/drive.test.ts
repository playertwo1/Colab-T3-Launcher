import { invoke } from '@tauri-apps/api/core';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ErroComando } from './comando';
import {
  abrirLinkDrive,
  abrirPastaDrive,
  emitirSondaDrive,
  erroDeComandoDrive,
  ErroDrive,
  escolherPastaDrive,
  procurarDrive,
  usarCandidataDrive,
  verificarSondaDrive,
} from './drive';
import type { DestinoLinkDrive, DestinoPastaDrive } from './contratos-drive';
import { ContratoInvalidoError } from './validacao';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

const invokeFalso = vi.mocked(invoke);

const situacao = {
  versaoContrato: 1,
  raizSalva: null,
  cliente: { instalacao: 'naoInstalado', execucao: 'parado', nivel: 'erro', detalhe: 'Não encontrado.' },
  raiz: {
    raizEfetiva: null,
    escolhaUsuarioPrevaleceu: false,
    raizEscolhidaAusente: false,
    nivel: 'atencao',
    detalhe: 'Nenhuma pasta Meu Drive acessível encontrada.',
    raizSugerida: null,
  },
  candidatas: [],
  ultimoSync: null,
  sonda: null,
  resultadoSonda: null,
  pastas: [],
  aviso: { nivel: 'atencao', texto: 'Nenhuma pasta Meu Drive encontrada.' },
};

beforeEach(() => {
  invokeFalso.mockReset();
});

describe('procurarDrive', () => {
  it('chama drive_procurar sem argumentos e valida a resposta', async () => {
    invokeFalso.mockResolvedValueOnce(situacao);

    const resultado = await procurarDrive();

    expect(invokeFalso).toHaveBeenCalledWith('drive_procurar', {});
    expect(resultado.cliente.nivel).toBe('erro');
  });

  it('dados com formato errado viram ContratoInvalidoError, não chegam à tela', async () => {
    invokeFalso.mockResolvedValueOnce({ ...situacao, cliente: 'nada' });

    await expect(procurarDrive()).rejects.toBeInstanceOf(ContratoInvalidoError);
  });

  it('erro estruturado do Rust vira ErroDrive com o código', async () => {
    invokeFalso.mockRejectedValueOnce({ codigo: 'operacaoEmAndamento', mensagem: 'Aguarde.' });

    const erro = await procurarDrive().catch((e: unknown) => e);

    expect(erro).toBeInstanceOf(ErroDrive);
    expect((erro as ErroDrive).codigo).toBe('operacaoEmAndamento');
    expect((erro as ErroDrive).message).toBe('Aguarde.');
  });

  it('erro de texto vira ErroComando; erro sem forma conhecida usa a mensagem padrão', async () => {
    invokeFalso.mockRejectedValueOnce('Falha de texto');
    await expect(procurarDrive()).rejects.toMatchObject({ message: 'Falha de texto' });

    invokeFalso.mockRejectedValueOnce(new Error('bruto'));
    const erro = await procurarDrive().catch((e: unknown) => e);
    expect(erro).toBeInstanceOf(ErroComando);
    expect(erro).not.toBeInstanceOf(ErroDrive);
    expect((erro as ErroComando).message).toBe('Não foi possível verificar o Google Drive. Tente de novo.');
  });
});

describe('escolherPastaDrive', () => {
  it('cancelar o seletor (null) devolve null e não valida nada', async () => {
    invokeFalso.mockResolvedValueOnce(null);

    await expect(escolherPastaDrive()).resolves.toBeNull();
    expect(invokeFalso).toHaveBeenCalledWith('drive_escolher_pasta', {});
  });

  it('pasta escolhida devolve a escolha validada', async () => {
    invokeFalso.mockResolvedValueOnce({
      versaoContrato: 1,
      raizSalva: 'G:\\Meu Drive',
      ultimoSync: null,
      sonda: null,
      aviso: { nivel: 'ok', texto: 'Pasta do Google Drive salva nos ajustes.' },
    });

    const escolha = await escolherPastaDrive();

    expect(escolha?.raizSalva).toBe('G:\\Meu Drive');
  });
});

describe('usarCandidataDrive', () => {
  it('manda só o índice, nunca um caminho, e valida a resposta', async () => {
    invokeFalso.mockResolvedValueOnce({
      versaoContrato: 1,
      raizSalva: 'G:\\Meu Drive',
      ultimoSync: null,
      sonda: null,
      aviso: { nivel: 'ok', texto: 'Salva.' },
    });

    await expect(usarCandidataDrive(2)).resolves.toMatchObject({ raizSalva: 'G:\\Meu Drive' });
    expect(invokeFalso).toHaveBeenCalledWith('drive_usar_candidata', { indice: 2 });
  });
});

describe('sonda', () => {
  it('emitir devolve id e prazo validados', async () => {
    invokeFalso.mockResolvedValueOnce({ id: 'sonda-1', prazoLimiteUtc: '2026-12-20T12:10:00Z' });

    await expect(emitirSondaDrive()).resolves.toEqual({ id: 'sonda-1', prazoLimiteUtc: '2026-12-20T12:10:00Z' });
    expect(invokeFalso).toHaveBeenCalledWith('drive_emitir_sonda', {});
  });

  it('verificar sem sonda emitida mostra o código sondaAusente', async () => {
    invokeFalso.mockRejectedValueOnce({ codigo: 'sondaAusente', mensagem: 'Emita uma sonda antes.' });

    const erro = await verificarSondaDrive().catch((e: unknown) => e);

    expect((erro as ErroDrive).codigo).toBe('sondaAusente');
  });

  it('verificar valida o estado devolvido', async () => {
    invokeFalso.mockResolvedValueOnce({
      estado: 'semRetorno',
      id: 'sonda-1',
      mensagem: 'sem resposta',
      motivoRejeicao: null,
      aviso: { nivel: 'atencao', texto: 'Sonda sem resposta da VM.' },
    });

    const resultado = await verificarSondaDrive();

    expect(resultado.estado).toBe('semRetorno');
  });
});

describe('abrir pasta e link', () => {
  it('envia só o nome do destino de pasta', async () => {
    invokeFalso.mockResolvedValueOnce(undefined);

    await abrirPastaDrive('midiaEstado');

    expect(invokeFalso).toHaveBeenCalledWith('drive_abrir_pasta', { destino: 'midiaEstado' });
  });

  it('recusa destino de pasta que não está no enum, sem chamar o Rust', async () => {
    await expect(abrirPastaDrive('C:\\Windows' as DestinoPastaDrive)).rejects.toThrow('Destino de pasta desconhecido.');
    await expect(abrirPastaDrive('../fora' as DestinoPastaDrive)).rejects.toThrow('Destino de pasta desconhecido.');
    expect(invokeFalso).not.toHaveBeenCalled();
  });

  it('envia só o nome do link e recusa URL digitada', async () => {
    invokeFalso.mockResolvedValueOnce(undefined);
    await abrirLinkDrive('painelOpencode');
    expect(invokeFalso).toHaveBeenCalledWith('drive_abrir_link', { destino: 'painelOpencode' });

    await expect(abrirLinkDrive('https://exemplo.com' as DestinoLinkDrive)).rejects.toThrow(
      'Destino de link desconhecido.',
    );
    expect(invokeFalso).toHaveBeenCalledTimes(1);
  });

  it('erro de abrir do Rust chega com o código e a mensagem', async () => {
    invokeFalso.mockRejectedValueOnce({ codigo: 'urlInvalida', mensagem: 'Somente colab.' });

    const erro = await abrirLinkDrive('notebookMidia').catch((e: unknown) => e);

    expect((erro as ErroDrive).codigo).toBe('urlInvalida');
    expect((erro as ErroDrive).message).toBe('Somente colab.');
  });
});

describe('erroDeComandoDrive', () => {
  it('código fora da lista não vira ErroDrive', () => {
    const erro = erroDeComandoDrive({ codigo: 'inventado', mensagem: 'x' }, 'padrão');

    expect(erro).not.toBeInstanceOf(ErroDrive);
    expect(erro.message).toBe('padrão');
  });

  it('mensagem vazia no objeto usa a padrão', () => {
    const erro = erroDeComandoDrive({ codigo: 'falha', mensagem: '   ' }, 'padrão');

    expect(erro).toBeInstanceOf(ErroDrive);
    expect(erro.message).toBe('padrão');
  });
});
