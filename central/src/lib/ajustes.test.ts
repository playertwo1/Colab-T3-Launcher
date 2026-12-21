import { invoke } from '@tauri-apps/api/core';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { carregarAjustes, ErroSalvarAjustes, salvarAjustes } from './ajustes';
import { ErroComando } from './comando';
import type { EntradaAjustes } from './contratos-ajustes';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

const invokeFalso = vi.mocked(invoke);

const entrada: EntradaAjustes = {
  notebookOpencode: '',
  notebookMidia: '',
  alertasAtivos: true,
  saldoMinimo: '4,2',
  taxaHorariaMaxima: '',
  intervaloConsultaSegundos: '30',
};

const respostaValida = {
  versaoContrato: 1,
  ajustes: {
    notebookOpencode: null,
    notebookMidia: null,
    alertasAtivos: true,
    saldoMinimo: 4.2,
    taxaHorariaMaxima: null,
    intervaloConsultaSegundos: 30,
  },
  avisoLeitura: null,
  caminhoAjustes: 'C:\\ajustes.json',
  caminhoHistoricoConsumo: 'C:\\consumo.jsonl',
};

describe('carregarAjustes', () => {
  beforeEach(() => {
    invokeFalso.mockReset();
  });

  it('chama o comando com nome exato e devolve a resposta validada', async () => {
    invokeFalso.mockResolvedValueOnce(respostaValida);

    const resposta = await carregarAjustes();

    expect(invokeFalso).toHaveBeenCalledWith('ajustes_carregar');
    expect(resposta.ajustes.saldoMinimo).toBe(4.2);
  });

  it('transforma erro textual do Rust em ErroComando com a mensagem original', async () => {
    invokeFalso.mockRejectedValueOnce('Falha ao ler ajustes.');

    const erro = await carregarAjustes().catch((e: unknown) => e);

    expect(erro).toBeInstanceOf(ErroComando);
    expect((erro as Error).message).toBe('Falha ao ler ajustes.');
  });

  it('recusa resposta com campo ausente em vez de montar a tela com dados faltando', async () => {
    invokeFalso.mockResolvedValueOnce({ ...respostaValida, caminhoAjustes: undefined });

    await expect(carregarAjustes()).rejects.toThrow(/resposta.caminhoAjustes|esperado texto/);
  });
});

describe('salvarAjustes', () => {
  beforeEach(() => {
    invokeFalso.mockReset();
  });

  it('envia a entrada digitada no argumento "entrada" e devolve os valores gravados', async () => {
    invokeFalso.mockResolvedValueOnce(respostaValida);

    const resposta = await salvarAjustes(entrada);

    expect(invokeFalso).toHaveBeenCalledWith('ajustes_salvar', { entrada });
    expect(resposta.ajustes.intervaloConsultaSegundos).toBe(30);
  });

  it('erro de validação chega com a mensagem de cada campo, sem apagar a entrada', async () => {
    invokeFalso.mockRejectedValueOnce({
      codigo: 'validacao',
      mensagem: 'Corrija os campos destacados antes de salvar.',
      campos: { saldoMinimo: 'Use um número com vírgula, como 4,2, em saldo mínimo.' },
    });

    const erro = await salvarAjustes(entrada).catch((e: unknown) => e);

    expect(erro).toBeInstanceOf(ErroSalvarAjustes);
    expect((erro as ErroSalvarAjustes).erro.codigo).toBe('validacao');
    expect((erro as ErroSalvarAjustes).erro.campos.saldoMinimo).toContain('vírgula');
    expect(entrada.saldoMinimo).toBe('4,2');
  });

  it('erro de campo sensível vem com o código próprio', async () => {
    invokeFalso.mockRejectedValueOnce({
      codigo: 'campoSensivel',
      mensagem: "O campo 'api_key' não é permitido em ajustes.json.",
    });

    const erro = await salvarAjustes(entrada).catch((e: unknown) => e);

    expect((erro as ErroSalvarAjustes).erro.codigo).toBe('campoSensivel');
  });

  it('erro sem formato conhecido cai na mensagem padrão, sem quebrar a tela', async () => {
    invokeFalso.mockRejectedValueOnce({ inesperado: true });

    const erro = await salvarAjustes(entrada).catch((e: unknown) => e);

    expect(erro).toBeInstanceOf(ErroSalvarAjustes);
    expect((erro as ErroSalvarAjustes).erro.codigo).toBe('desconhecido');
    expect((erro as Error).message).toContain('Os valores anteriores continuam valendo');
  });

  it('texto vazio do Rust também cai na mensagem padrão', async () => {
    invokeFalso.mockRejectedValueOnce('   ');

    const erro = await salvarAjustes(entrada).catch((e: unknown) => e);

    expect((erro as ErroSalvarAjustes).erro.codigo).toBe('desconhecido');
  });

  it('resposta de sucesso com campo ausente é recusada', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, ajustes: respostaValida.ajustes });

    await expect(salvarAjustes(entrada)).rejects.toThrow(/campo ausente/);
  });
});
