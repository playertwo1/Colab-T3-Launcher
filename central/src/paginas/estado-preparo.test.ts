import { describe, expect, it } from 'vitest';
import type { VerificacaoDiagnostico } from '../lib/contratos';
import type { RespostaAjustes } from '../lib/contratos-ajustes';
import type { SituacaoDrive } from '../lib/contratos-drive';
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

function drive(extra: Partial<SituacaoDrive> = {}): SituacaoDrive {
  return {
    versaoContrato: 1,
    raizSalva: 'X:\\Meu Drive',
    cliente: { instalacao: 'instalado', execucao: 'emExecucao', nivel: 'ok', detalhe: 'aberto' },
    raiz: {
      raizEfetiva: 'X:\\Meu Drive',
      escolhaUsuarioPrevaleceu: true,
      raizEscolhidaAusente: false,
      nivel: 'ok',
      detalhe: 'legível',
      raizSugerida: null,
    },
    candidatas: [],
    ultimoSync: null,
    sonda: null,
    resultadoSonda: null,
    pastas: [],
    aviso: null,
    ...extra,
  };
}

function ajustes(notebookOpencode: string | null): RespostaAjustes {
  return {
    versaoContrato: 1,
    ajustes: {
      notebookOpencode,
      notebookMidia: null,
      alertasAtivos: false,
      saldoMinimo: null,
      taxaHorariaMaxima: null,
      intervaloConsultaSegundos: 60,
    },
    avisoLeitura: null,
    caminhoAjustes: 'ajustes.json',
    caminhoHistoricoConsumo: 'historico.json',
  };
}

function leituras(extra: Partial<Leituras> = {}): Leituras {
  return {
    diagnostico: { dados: { versaoContrato: 1, itens: [item('google-drive'), item('tailscale')] }, erro: null },
    drive: { dados: drive(), erro: null },
    ajustes: { dados: ajustes('id-de-teste'), erro: null },
    ...extra,
  };
}

const verificado = (extra: Partial<Leituras> = {}): EstadoPreparo => ({ tipo: 'verificado', leituras: leituras(extra) });
const medida = (estado: EstadoPreparo, id: IdPasso) => passosDoPreparo(estado).find((p) => p.id === id)!.medida;
const falha = { dados: null, erro: 'sem resposta' };

describe('estado do preparo', () => {
  it('antes de medir nada aparece verificado', () => {
    for (const passo of passosDoPreparo(ESTADO_INICIAL_PREPARO)) {
      if (passo.medida) {
        expect(passo.medida).toMatchObject({ estado: 'desconhecido', rotulo: 'Ainda não verificado' });
      }
    }
  });

  it('marca os obrigatórios e opcionais, em ordem', () => {
    expect(passosDoPreparo(ESTADO_INICIAL_PREPARO).map((p) => [p.id, p.opcional])).toEqual([
      ['driveApp', false],
      ['pastaMeuDrive', false],
      ['streaming', false],
      ['notebooks', false],
      ['tailscale', true],
      ['telegram', true],
    ]);
  });

  it('o que não é medível nunca ganha estado, e a conta e a L4 continuam para a pessoa', () => {
    const passos = passosDoPreparo(verificado());
    expect(passos.filter((p) => p.medida === null).map((p) => p.id)).toEqual(['streaming', 'telegram']);
    expect(passos.filter((p) => p.confira !== null).map((p) => p.id)).toEqual([
      'driveApp',
      'streaming',
      'notebooks',
      'tailscale',
      'telegram',
    ]);
  });

  it('com tudo lido, os itens medidos ficam ok', () => {
    for (const id of ['driveApp', 'pastaMeuDrive', 'notebooks', 'tailscale'] as const) {
      expect(medida(verificado(), id)?.estado).toBe('ok');
    }
  });

  it('uma leitura que falha não derruba as outras', () => {
    const estado = verificado({ drive: falha });
    expect(medida(estado, 'driveApp')).toMatchObject({ estado: 'ok', rotulo: 'App aberto' });
    expect(medida(estado, 'pastaMeuDrive')?.estado).toBe('desconhecido');
    expect(medida(estado, 'notebooks')?.estado).toBe('ok');
    expect(falhasDoPreparo(estado)).toEqual(['Google Drive: sem resposta']);
  });

  it('sem diagnóstico, o Tailscale fica desconhecido', () => {
    expect(medida(verificado({ diagnostico: falha }), 'tailscale')?.estado).toBe('desconhecido');
  });

  it('item não medido não vira resultado', () => {
    const diagnostico = {
      dados: { versaoContrato: 1 as const, itens: [item('tailscale', { medido: false, estado: 'desconhecido' })] },
      erro: null,
    };
    expect(medida(verificado({ diagnostico }), 'tailscale')?.rotulo).toBe('Desconhecido');
  });

  it('pasta achada sozinha, sem escolha salva, pede atenção', () => {
    const achada = drive({ raizSalva: null, raiz: { ...drive().raiz, escolhaUsuarioPrevaleceu: false } });
    expect(medida(verificado({ drive: { dados: achada, erro: null } }), 'pastaMeuDrive')?.estado).toBe('atencao');
  });

  it('pasta salva um nível acima do Meu Drive pede atenção e diz qual é', () => {
    const errada = drive({ raiz: { ...drive().raiz, detalhe: 'O Meu Drive fica em X.', raizSugerida: 'X' } });
    expect(medida(verificado({ drive: { dados: errada, erro: null } }), 'pastaMeuDrive')).toEqual({
      estado: 'atencao',
      rotulo: 'Pasta salva não é o Meu Drive',
      detalhe: 'O Meu Drive fica em X.',
    });
  });

  it('pasta salva ausente é erro', () => {
    const ausente = drive({
      raiz: { ...drive().raiz, raizEfetiva: null, raizEscolhidaAusente: true, nivel: 'erro' },
    });
    expect(medida(verificado({ drive: { dados: ausente, erro: null } }), 'pastaMeuDrive')?.estado).toBe('erro');
  });

  it('sem endereço de notebook pede atenção', () => {
    expect(medida(verificado({ ajustes: { dados: ajustes(null), erro: null } }), 'notebooks')?.estado).toBe('atencao');
  });

  it('o redutor limpa o resultado anterior ao verificar de novo', () => {
    const estado = reduzirPreparo(verificado(), { tipo: 'iniciou' });
    expect(medida(estado, 'driveApp')?.estado).toBe('andamento');
    expect(reduzirPreparo(estado, { tipo: 'terminou', leituras: leituras() }).tipo).toBe('verificado');
  });

  it('converte o resultado de allSettled', () => {
    expect(paraLeitura({ status: 'fulfilled', value: 1 })).toEqual({ dados: 1, erro: null });
    expect(paraLeitura({ status: 'rejected', reason: new Error('falhou') })).toEqual({ dados: null, erro: 'falhou' });
    expect(paraLeitura({ status: 'rejected', reason: 3 }).erro).toBe('A leitura não respondeu.');
  });
});
