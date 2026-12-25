import { describe, expect, it } from 'vitest';
import type { VerificacaoDiagnostico } from '../lib/contratos';
import {
  ESTADO_INICIAL_PREPARO,
  falhasDoPreparo,
  paraLeitura,
  passosDoPreparo,
  reduzirPreparo,
  type EstadoPreparo,
  type IdPasso,
  type Leituras,
} from './estado-preparo';

function item(id: string, extra: Partial<VerificacaoDiagnostico> = {}): VerificacaoDiagnostico {
  return { id, titulo: id, estado: 'ok', detalhe: 'ok', medido: true, opcional: false, comoResolver: null, ...extra };
}

function leituras(extra: Partial<Leituras> = {}): Leituras {
  return {
    diagnostico: {
      dados: {
        versaoContrato: 1,
        itens: [item('wsl'), item('ubuntu'), item('colab'), item('opencode'), item('powershell7', { opcional: true })],
      },
      erro: null,
    },
    ...extra,
  };
}

const verificado = (extra: Partial<Leituras> = {}): EstadoPreparo => ({ tipo: 'verificado', leituras: leituras(extra) });
const medida = (estado: EstadoPreparo, id: IdPasso) => passosDoPreparo(estado).find((p) => p.id === id)!.medida;
const falha = { dados: null, erro: 'sem resposta' };

describe('estado do preparo (MVP)', () => {
  it('antes de medir nada aparece verificado', () => {
    for (const passo of passosDoPreparo(ESTADO_INICIAL_PREPARO)) {
      expect(passo.medida).toMatchObject({ estado: 'desconhecido', rotulo: 'Ainda não verificado' });
    }
  });

  it('lista os 4 passos do MVP na ordem esperada', () => {
    expect(passosDoPreparo(ESTADO_INICIAL_PREPARO).map((p) => [p.id, p.opcional])).toEqual([
      ['wslUbuntu', false],
      ['colabCli', false],
      ['opencodeCli', false],
      ['powershell7', true],
    ]);
  });

  it('com tudo lido, todos os passos ficam ok', () => {
    for (const id of ['wslUbuntu', 'colabCli', 'opencodeCli', 'powershell7'] as const) {
      expect(medida(verificado(), id)?.estado).toBe('ok');
    }
  });

  it('falha no diagnóstico deixa medidas desconhecidas e lista a falha', () => {
    const estado = verificado({ diagnostico: falha });
    expect(medida(estado, 'wslUbuntu')?.estado).toBe('desconhecido');
    expect(medida(estado, 'opencodeCli')?.estado).toBe('desconhecido');
    expect(falhasDoPreparo(estado)).toEqual(['Diagnóstico: sem resposta']);
  });

  it('reduzirPreparo alterna verificando e verificado', () => {
    expect(reduzirPreparo(ESTADO_INICIAL_PREPARO, { tipo: 'iniciou' })).toEqual({ tipo: 'verificando' });
    const l = leituras();
    expect(reduzirPreparo({ tipo: 'verificando' }, { tipo: 'terminou', leituras: l })).toEqual({
      tipo: 'verificado',
      leituras: l,
    });
    expect(paraLeitura({ status: 'rejected', reason: new Error('falha X') })).toEqual({
      dados: null,
      erro: 'falha X',
    });
  });
});
