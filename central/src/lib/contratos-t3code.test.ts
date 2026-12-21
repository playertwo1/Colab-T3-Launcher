import { describe, expect, it } from 'vitest';
import { lerDesfechoTesteT3, lerInfoT3Code } from './contratos-t3code';
import { ContratoInvalidoError } from './validacao';

const infoComLauncher = {
  versaoContrato: 1,
  launcherEncontrado: true,
  comando: 'uv',
  argumentos: 'run --script "C:\\launcher\\central_mcp.py"',
  aviso: null,
};

describe('lerInfoT3Code', () => {
  it('aceita a resposta com launcher achado', () => {
    expect(lerInfoT3Code(infoComLauncher)).toEqual(infoComLauncher);
  });

  it('aceita o launcher ausente, com argumentos nulos e aviso', () => {
    const info = lerInfoT3Code({
      versaoContrato: 1,
      launcherEncontrado: false,
      comando: 'uv',
      argumentos: null,
      aviso: { nivel: 'atencao', texto: 'Pasta do launcher não encontrada.' },
    });

    expect(info.launcherEncontrado).toBe(false);
    expect(info.argumentos).toBeNull();
    expect(info.aviso).toEqual({ nivel: 'atencao', texto: 'Pasta do launcher não encontrada.' });
  });

  it('recusa versão de contrato diferente de 1', () => {
    expect(() => lerInfoT3Code({ ...infoComLauncher, versaoContrato: 2 })).toThrow(ContratoInvalidoError);
  });

  it('recusa campo ausente e aponta o caminho', () => {
    const { comando: _comando, ...sem } = infoComLauncher;
    void _comando;

    expect(() => lerInfoT3Code(sem)).toThrow(/resposta\.comando/);
  });

  it('recusa aviso com nível desconhecido', () => {
    expect(() => lerInfoT3Code({ ...infoComLauncher, aviso: { nivel: 'alerta', texto: 'x' } })).toThrow(
      ContratoInvalidoError,
    );
  });
});

describe('lerDesfechoTesteT3', () => {
  it('lê o cancelamento, que não é erro', () => {
    expect(lerDesfechoTesteT3({ situacao: 'cancelado' })).toEqual({ situacao: 'cancelado' });
  });

  it('lê um teste concluído com painel e aviso', () => {
    expect(
      lerDesfechoTesteT3({
        situacao: 'concluido',
        ferramentas: 6,
        avisoPonte: 'Escolha a pasta do Google Drive.',
        estado: { opencode: { situacao: 'recente', painelDisponivel: true } },
      }),
    ).toEqual({
      situacao: 'concluido',
      ferramentas: 6,
      avisoPonte: 'Escolha a pasta do Google Drive.',
      estado: { opencode: { situacao: 'recente', painelDisponivel: true } },
    });
  });

  it('aceita estado nulo e opencode nulo como ausência, não como zero', () => {
    expect(
      lerDesfechoTesteT3({ situacao: 'concluido', ferramentas: 1, avisoPonte: null, estado: null }),
    ).toMatchObject({ estado: null });
    expect(
      lerDesfechoTesteT3({
        situacao: 'concluido',
        ferramentas: 1,
        avisoPonte: null,
        estado: { opencode: null },
      }),
    ).toMatchObject({ estado: { opencode: null } });
  });

  it('recusa situação desconhecida', () => {
    expect(() => lerDesfechoTesteT3({ situacao: 'parcial' })).toThrow(ContratoInvalidoError);
  });

  it('recusa quantidade de ferramentas que não é inteiro', () => {
    expect(() =>
      lerDesfechoTesteT3({ situacao: 'concluido', ferramentas: 2.5, avisoPonte: null, estado: null }),
    ).toThrow(/ferramentas/);
  });

  it('recusa campo ausente no desfecho concluído', () => {
    expect(() => lerDesfechoTesteT3({ situacao: 'concluido', ferramentas: 1, estado: null })).toThrow(
      /avisoPonte/,
    );
  });
});
