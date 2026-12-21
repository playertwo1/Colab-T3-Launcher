import { describe, expect, it } from 'vitest';
import { lerErroAjustes, lerRespostaAjustes } from './contratos-ajustes';
import { ContratoInvalidoError } from './validacao';

const ajustesValidos = {
  notebookOpencode: 'https://colab.research.google.com/drive/1AbCdEfGhIjKlMnOpQrStU',
  notebookMidia: null,
  alertasAtivos: true,
  saldoMinimo: 4.2,
  taxaHorariaMaxima: null,
  intervaloConsultaSegundos: 30,
};

const respostaValida = {
  versaoContrato: 1,
  ajustes: ajustesValidos,
  avisoLeitura: null,
  caminhoAjustes: 'C:\\Users\\x\\AppData\\Local\\CentralColab\\ajustes.json',
  caminhoHistoricoConsumo: 'C:\\Users\\x\\AppData\\Local\\CentralColab\\consumo.jsonl',
};

describe('lerRespostaAjustes', () => {
  it('aceita uma resposta válida e devolve os tipos garantidos', () => {
    const resposta = lerRespostaAjustes(respostaValida);

    expect(resposta.versaoContrato).toBe(1);
    expect(resposta.ajustes.saldoMinimo).toBe(4.2);
    expect(resposta.ajustes.taxaHorariaMaxima).toBeNull();
    expect(resposta.avisoLeitura).toBeNull();
  });

  it('aceita o aviso de arquivo corrompido restaurado', () => {
    const resposta = lerRespostaAjustes({
      ...respostaValida,
      avisoLeitura: 'Arquivo de ajustes corrompido. Valores padrão foram restaurados.',
    });

    expect(resposta.avisoLeitura).toContain('Valores padrão foram restaurados');
  });

  it('recusa quando um campo obrigatório dos ajustes está ausente, com o caminho exato', () => {
    const semIntervalo: Record<string, unknown> = { ...ajustesValidos };
    delete semIntervalo.intervaloConsultaSegundos;

    const erro = (() => {
      try {
        lerRespostaAjustes({ ...respostaValida, ajustes: semIntervalo });
      } catch (capturado) {
        return capturado;
      }
      return null;
    })();

    expect(erro).toBeInstanceOf(ContratoInvalidoError);
    expect((erro as ContratoInvalidoError).caminho).toBe('resposta.ajustes.intervaloConsultaSegundos');
    expect((erro as Error).message).toContain('campo ausente');
  });

  it('recusa intervalo com casas decimais', () => {
    expect(() =>
      lerRespostaAjustes({ ...respostaValida, ajustes: { ...ajustesValidos, intervaloConsultaSegundos: 30.5 } }),
    ).toThrow(/esperado número inteiro/);
  });

  it('recusa versão de contrato diferente de 1', () => {
    expect(() => lerRespostaAjustes({ ...respostaValida, versaoContrato: 2 })).toThrow(/versão 2 não suportada/);
  });

  it('recusa resposta que não é objeto, como um texto solto do Rust', () => {
    expect(() => lerRespostaAjustes('Falha ao ler ajustes')).toThrow(ContratoInvalidoError);
  });
});

describe('lerErroAjustes', () => {
  it('lê o erro estruturado de validação com a mensagem de cada campo', () => {
    const erro = lerErroAjustes({
      codigo: 'validacao',
      mensagem: 'Corrija os campos destacados antes de salvar.',
      campos: { saldoMinimo: 'Use um número com vírgula, como 4,2, em saldo mínimo.' },
    });

    expect(erro.codigo).toBe('validacao');
    expect(erro.campos.saldoMinimo).toContain('vírgula');
    expect(erro.campos.intervaloConsultaSegundos).toBeUndefined();
  });

  it('lê o erro de campo sensível recusado, sem campos', () => {
    const erro = lerErroAjustes({
      codigo: 'campoSensivel',
      mensagem: "O campo 'api_key' não é permitido em ajustes.json.",
    });

    expect(erro.codigo).toBe('campoSensivel');
    expect(erro.campos).toEqual({});
  });

  it('aceita texto solto do Rust e marca o código como desconhecido', () => {
    expect(lerErroAjustes('Não consegui salvar.')).toEqual({
      codigo: 'desconhecido',
      mensagem: 'Não consegui salvar.',
      campos: {},
    });
  });

  it('trata código fora do contrato como desconhecido', () => {
    const erro = lerErroAjustes({ codigo: 'outro', mensagem: 'Falhou.' });

    expect(erro.codigo).toBe('desconhecido');
  });

  it('recusa erro sem mensagem, em vez de mostrar uma tela vazia', () => {
    expect(() => lerErroAjustes({ codigo: 'gravacao' })).toThrow(/campo ausente/);
  });
});
