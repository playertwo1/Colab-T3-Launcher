import { describe, expect, it } from 'vitest';
import {
  lerAtualizacaoConsumo,
  lerEventoConsumo,
  lerHistoricoConsumo,
  lerSituacaoConsumo,
} from './contratos-consumo';
import { ContratoInvalidoError } from './validacao';

const leituraValida = {
  estado: 'disponivel',
  saldo: 98.6,
  taxaHoraria: 4.2,
  atribuicoesAtivas: 1,
  autonomiaHoras: 23.47,
  lidaEmUtc: '2026-12-20T12:00:00Z',
  mensagem: null,
  valida: true,
  totalCompartilhado: false,
};

const atualizacaoValida = {
  versaoContrato: 1,
  operacao: 'consulta-1-1',
  leitura: leituraValida,
  ultimaValida: {
    saldo: 98.6,
    taxaHoraria: 4.2,
    atribuicoesAtivas: 1,
    autonomiaHoras: 23.47,
    lidaEmUtc: '2026-12-20T12:00:00Z',
  },
  leituraAntiga: false,
  leiturasValidas: 1,
  resumo: {
    estimativaSessao: 0,
    deltaSaldo: 0,
    totalRecargas: 0,
    lacunas: 0,
    totalCompartilhado: false,
  },
  estadoLeitura: 'disponivel',
  aviso: null,
  proximaEsperaMs: null,
};

/** Copia um objeto e remove uma chave, para testar campo ausente. */
function semCampo(objeto: Record<string, unknown>, chave: string): Record<string, unknown> {
  const copia = { ...objeto };
  delete copia[chave];
  return copia;
}

describe('lerAtualizacaoConsumo', () => {
  it('aceita uma coleta válida e mantém os valores', () => {
    const atualizacao = lerAtualizacaoConsumo(atualizacaoValida);

    expect(atualizacao.estadoLeitura).toBe('disponivel');
    expect(atualizacao.leitura.saldo).toBe(98.6);
    expect(atualizacao.ultimaValida?.atribuicoesAtivas).toBe(1);
    expect(atualizacao.aviso).toBeNull();
  });

  it('aceita aviso e espera de recuo quando a coleta falhou', () => {
    const atualizacao = lerAtualizacaoConsumo({
      ...atualizacaoValida,
      leitura: { ...leituraValida, estado: 'indisponivel', valida: false, saldo: null, taxaHoraria: null, atribuicoesAtivas: null, autonomiaHoras: null },
      estadoLeitura: 'indisponivel',
      aviso: { nivel: 'atencao', texto: 'Consumo indisponível no momento.' },
      proximaEsperaMs: 15000,
    });

    expect(atualizacao.aviso?.texto).toBe('Consumo indisponível no momento.');
    expect(atualizacao.proximaEsperaMs).toBe(15000);
  });

  it('recusa quando um campo da leitura está ausente, com o caminho exato', () => {
    const semSaldo = semCampo(leituraValida, 'saldo');

    expect(() => lerAtualizacaoConsumo({ ...atualizacaoValida, leitura: semSaldo })).toThrow(ContratoInvalidoError);

    try {
      lerAtualizacaoConsumo({ ...atualizacaoValida, leitura: semSaldo });
    } catch (erro) {
      expect((erro as ContratoInvalidoError).caminho).toBe('resposta.leitura.saldo');
      expect((erro as Error).message).toContain('campo ausente');
    }
  });

  it('recusa estado de leitura fora do contrato em vez de tratá-lo como válido', () => {
    expect(() => lerAtualizacaoConsumo({ ...atualizacaoValida, estadoLeitura: 'tudoOk' })).toThrow(
      /estado de leitura desconhecido tudoOk/,
    );
  });

  it('recusa versão de contrato diferente de 1', () => {
    expect(() => lerAtualizacaoConsumo({ ...atualizacaoValida, versaoContrato: 3 })).toThrow(/versão 3 não suportada/);
  });

  it('recusa data que o JavaScript não consegue ler', () => {
    expect(() =>
      lerAtualizacaoConsumo({ ...atualizacaoValida, leitura: { ...leituraValida, lidaEmUtc: 'ontem' } }),
    ).toThrow(/esperado data ISO 8601/);
  });

  it('recusa número que não é finito (NaN ou texto)', () => {
    expect(() =>
      lerAtualizacaoConsumo({ ...atualizacaoValida, leitura: { ...leituraValida, saldo: 'NaN' } }),
    ).toThrow(/esperado número ou nulo/);
  });
});

describe('lerSituacaoConsumo', () => {
  it('aceita a situação sem monitoramento e sem última coleta', () => {
    const situacao = lerSituacaoConsumo({ versaoContrato: 1, monitorando: false, operacao: null, consultando: false, ultima: null });

    expect(situacao).toEqual({ versaoContrato: 1, monitorando: false, operacao: null, consultando: false, ultima: null });
  });

  it('aceita a situação com monitoramento e a última coleta', () => {
    const situacao = lerSituacaoConsumo({
      versaoContrato: 1,
      monitorando: true,
      operacao: 'monitor-1-1',
      consultando: false,
      ultima: atualizacaoValida,
    });

    expect(situacao.monitorando).toBe(true);
    expect(situacao.ultima?.operacao).toBe('consulta-1-1');
  });

  it('aceita a situação com consulta avulsa em andamento', () => {
    const situacao = lerSituacaoConsumo({ versaoContrato: 1, monitorando: false, operacao: null, consultando: true, ultima: null });

    expect(situacao.consultando).toBe(true);
  });

  it('recusa quando o campo consultando está ausente', () => {
    expect(() => lerSituacaoConsumo({ versaoContrato: 1, monitorando: false, operacao: null, ultima: null })).toThrow(
      /resposta.consultando|campo ausente/,
    );
  });

  it('recusa quando o campo monitorando está ausente', () => {
    expect(() => lerSituacaoConsumo({ versaoContrato: 1, operacao: null, consultando: false, ultima: null })).toThrow(
      /resposta.monitorando|campo ausente/,
    );
  });

  it('recusa texto solto do Rust, que não é objeto', () => {
    expect(() => lerSituacaoConsumo('Falha ao consultar a situação')).toThrow(ContratoInvalidoError);
  });
});

describe('lerEventoConsumo', () => {
  it('lê o evento atualizado e mantém a operação', () => {
    const evento = lerEventoConsumo({ tipo: 'atualizado', ...atualizacaoValida });

    expect(evento.tipo).toBe('atualizado');
    if (evento.tipo === 'atualizado') {
      expect(evento.operacao).toBe('consulta-1-1');
      expect(evento.leitura.valida).toBe(true);
    }
  });

  it('lê o fim de consulta avulsa com a mesma forma da coleta', () => {
    const evento = lerEventoConsumo({ tipo: 'consultaAvulsa', ...atualizacaoValida });

    expect(evento.tipo).toBe('consultaAvulsa');
    if (evento.tipo === 'consultaAvulsa') {
      expect(evento.operacao).toBe('consulta-1-1');
      expect(evento.estadoLeitura).toBe('disponivel');
    }
  });

  it('lê o fim de consulta avulsa com falha e a mensagem', () => {
    expect(
      lerEventoConsumo({ tipo: 'consultaAvulsaFalhou', operacao: 'consulta-1-1', mensagem: 'disco cheio.' }),
    ).toEqual({ tipo: 'consultaAvulsaFalhou', operacao: 'consulta-1-1', mensagem: 'disco cheio.' });
  });

  it('lê falha de gravação do histórico com a mensagem', () => {
    const evento = lerEventoConsumo({
      tipo: 'falhaRegistro',
      operacao: 'monitor-1-1',
      mensagem: 'Não foi possível gravar o histórico de consumo: disco cheio.',
    });

    expect(evento).toEqual({
      tipo: 'falhaRegistro',
      operacao: 'monitor-1-1',
      mensagem: 'Não foi possível gravar o histórico de consumo: disco cheio.',
    });
  });

  it('lê o fim do monitoramento', () => {
    expect(lerEventoConsumo({ tipo: 'encerrado', operacao: 'monitor-1-1' })).toEqual({
      tipo: 'encerrado',
      operacao: 'monitor-1-1',
    });
  });

  it('recusa tipo de evento desconhecido', () => {
    expect(() => lerEventoConsumo({ tipo: 'pausado', operacao: 'x' })).toThrow(/tipo de evento desconhecido pausado/);
  });

  it('recusa evento encerrado sem operação', () => {
    expect(() => lerEventoConsumo({ tipo: 'encerrado' })).toThrow(/campo ausente/);
  });
});

describe('lerHistoricoConsumo', () => {
  it('aceita registros válidos e linhas corrompidas', () => {
    const historico = lerHistoricoConsumo({
      versaoContrato: 1,
      registros: [
        {
          instanteUtc: '2026-12-20T12:00:00Z',
          estado: 'disponivel',
          saldo: 98.6,
          taxaHoraria: 4.2,
          atribuicoesAtivas: 1,
          mensagem: '',
        },
      ],
      linhasCorrompidas: 2,
    });

    expect(historico.registros).toHaveLength(1);
    expect(historico.registros[0]?.saldo).toBe(98.6);
    expect(historico.linhasCorrompidas).toBe(2);
  });

  it('recusa registro com estado desconhecido, apontando o índice', () => {
    expect(() =>
      lerHistoricoConsumo({
        versaoContrato: 1,
        linhasCorrompidas: 0,
        registros: [
          { instanteUtc: '2026-12-20T12:00:00Z', estado: 0, saldo: 1, taxaHoraria: 1, atribuicoesAtivas: 1, mensagem: null },
        ],
      }),
    ).toThrow(/resposta.registros\[0\].estado/);
  });

  it('recusa quando falta a lista de registros', () => {
    expect(() => lerHistoricoConsumo({ versaoContrato: 1, linhasCorrompidas: 0 })).toThrow(/campo ausente/);
  });
});
