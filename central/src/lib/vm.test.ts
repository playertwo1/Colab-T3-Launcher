import { invoke } from '@tauri-apps/api/core';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ErroDrive } from './drive';
import { consultarMidia, consultarOpenCode } from './vm';
import { ContratoInvalidoError } from './validacao';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

const invokeFalso = vi.mocked(invoke);

const respostaSemRaiz = {
  versaoContrato: 1,
  raizConfigurada: false,
  notebookDisponivel: false,
  painelDisponivel: false,
  aviso: { nivel: 'atencao', texto: 'Pasta do Google Drive não configurada.' },
  estado: null,
  relatorio: null,
};

beforeEach(() => {
  invokeFalso.mockReset();
});

describe('consultarOpenCode', () => {
  it('chama opencode_consultar sem argumentos e valida a resposta', async () => {
    invokeFalso.mockResolvedValueOnce(respostaSemRaiz);

    const resposta = await consultarOpenCode();

    expect(invokeFalso).toHaveBeenCalledWith('opencode_consultar');
    expect(resposta.raizConfigurada).toBe(false);
  });

  it('resposta fora do formato não chega à tela', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1 });

    await expect(consultarOpenCode()).rejects.toBeInstanceOf(ContratoInvalidoError);
  });

  it('erro do Rust vira ErroDrive com código', async () => {
    invokeFalso.mockRejectedValueOnce({ codigo: 'falha', mensagem: 'Falha interna.' });

    const erro = await consultarOpenCode().catch((e: unknown) => e);

    expect(erro).toBeInstanceOf(ErroDrive);
    expect((erro as ErroDrive).message).toBe('Falha interna.');
  });
});

describe('consultarMidia', () => {
  it('chama midia_consultar e devolve o relatório validado', async () => {
    invokeFalso.mockResolvedValueOnce({
      versaoContrato: 1,
      raizConfigurada: true,
      notebookDisponivel: true,
      painelDisponivel: false,
      aviso: null,
      estado: null,
      relatorio: {
        relatorioExiste: false,
        relatorioIlegivel: false,
        conversaoExiste: false,
        conversaoIlegivel: false,
        totalConvertidos: null,
        totalFalhas: null,
        totalSemLegendaPtBr: null,
        totalConflitos: null,
        economiaBytes: null,
        quantidadeComEconomia: 0,
        linhasIlegiveis: 0,
        linhasIlegiveisTexto: null,
        textoSemProblemas: 'Sem relatório legível. Rode o inventário no notebook.',
        problemas: [],
        avisos: [],
      },
    });

    const resposta = await consultarMidia();

    expect(invokeFalso).toHaveBeenCalledWith('midia_consultar');
    expect(resposta.relatorio?.totalConvertidos).toBeNull();
  });

  it('sem texto de erro do Rust, usa a mensagem padrão da mídia', async () => {
    invokeFalso.mockRejectedValueOnce(new Error('bruto'));

    const erro = await consultarMidia().catch((e: unknown) => e);

    expect((erro as Error).message).toBe('Não foi possível ler o estado da Mídia AV1. Tente de novo.');
  });
});
