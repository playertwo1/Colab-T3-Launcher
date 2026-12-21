import { describe, expect, it } from 'vitest';
import type { AtualizacaoConsumo, RegistroHistoricoConsumo, SituacaoConsumo } from './contratos-consumo';
import {
  itensConsumo,
  linhaSaldoDialogo,
  orientacaoLogin,
  pontosSaldo,
  resumoParaDecisao,
  resumoSaldo,
  TEXTO_DESCONHECIDO,
} from './apresentacao-consumo';

const base: AtualizacaoConsumo = {
  versaoContrato: 1,
  operacao: 'consulta-1-1',
  leitura: {
    estado: 'disponivel',
    saldo: 98.6,
    taxaHoraria: 4.2,
    atribuicoesAtivas: 1,
    autonomiaHoras: 23.47,
    lidaEmUtc: new Date(2026, 11, 20, 9, 5, 7).toISOString(),
    mensagem: null,
    valida: true,
    totalCompartilhado: false,
  },
  ultimaValida: {
    saldo: 98.6,
    taxaHoraria: 4.2,
    atribuicoesAtivas: 1,
    autonomiaHoras: 23.47,
    lidaEmUtc: new Date(2026, 11, 20, 9, 5, 7).toISOString(),
  },
  leituraAntiga: false,
  leiturasValidas: 2,
  resumo: { estimativaSessao: 1.4, deltaSaldo: -1.4, totalRecargas: 0, lacunas: 0, totalCompartilhado: false },
  estadoLeitura: 'disponivel',
  aviso: null,
  proximaEsperaMs: null,
};

function valorDe(itens: ReturnType<typeof itensConsumo>, rotulo: string): string | undefined {
  return itens.find((item) => item.rotulo === rotulo)?.valor;
}

describe('itensConsumo', () => {
  it('antes de qualquer consulta mostra "Ainda não consultado" e valores desconhecidos', () => {
    const itens = itensConsumo(null);

    expect(valorDe(itens, 'Estado da leitura')).toBe('Ainda não consultado');
    expect(valorDe(itens, 'Saldo disponível')).toBe(TEXTO_DESCONHECIDO);
    expect(valorDe(itens, 'Última leitura')).toBe('Nenhuma leitura registrada');
    expect(itens.every((item) => item.estado === 'desconhecido')).toBe(true);
  });

  it('leitura disponível mostra valores medidos com pt-BR e marca o estado como ok', () => {
    const itens = itensConsumo(base);

    expect(valorDe(itens, 'Saldo disponível')).toBe('98,60 UC');
    expect(valorDe(itens, 'Taxa de consumo')).toBe('4,20 UC/h');
    expect(valorDe(itens, 'Sessões ativas')).toBe('1');
    expect(valorDe(itens, 'Autonomia')).toBe('23,5 h (estimativa)');
    expect(valorDe(itens, 'Gasto da sessão')).toBe('1,40 UC (estimativa)');
    expect(itens.find((item) => item.rotulo === 'Estado da leitura')?.estado).toBe('ok');
  });

  it('gasto da sessão só aparece depois de duas leituras válidas', () => {
    const itens = itensConsumo({ ...base, leiturasValidas: 1 });

    expect(valorDe(itens, 'Gasto da sessão')).toBe('Desconhecido até a próxima leitura');
  });

  it('quando a coleta falha, mantém a última válida sem "(antiga)" na primeira falha', () => {
    const itens = itensConsumo({
      ...base,
      leitura: { ...base.leitura, estado: 'indisponivel', valida: false, saldo: null, taxaHoraria: null, atribuicoesAtivas: null, autonomiaHoras: null },
      estadoLeitura: 'indisponivel',
    });

    expect(valorDe(itens, 'Saldo disponível')).toBe('98,60 UC');
    expect(valorDe(itens, 'Estado da leitura')).toBe('Indisponível');
    expect(itens.find((item) => item.rotulo === 'Estado da leitura')?.estado).toBe('erro');
  });

  it('após falhas seguidas, marca o saldo como "(antiga)" e o estado como leitura antiga', () => {
    const itens = itensConsumo({
      ...base,
      leitura: { ...base.leitura, estado: 'indisponivel', valida: false, saldo: null, taxaHoraria: null, atribuicoesAtivas: null, autonomiaHoras: null },
      estadoLeitura: 'leituraAntiga',
      leituraAntiga: true,
    });

    expect(valorDe(itens, 'Saldo disponível')).toBe('98,60 UC (antiga)');
    expect(valorDe(itens, 'Taxa de consumo')).toBe('4,20 UC/h (antiga)');
    expect(valorDe(itens, 'Autonomia')).toBe('23,5 h (estimativa antiga)');
    expect(valorDe(itens, 'Estado da leitura')).toBe('Leitura antiga');
  });

  it('sem nenhuma leitura válida, os valores ficam desconhecidos', () => {
    const itens = itensConsumo({
      ...base,
      leitura: { ...base.leitura, estado: 'autenticacaoNecessaria', valida: false, saldo: null, taxaHoraria: null, atribuicoesAtivas: null, autonomiaHoras: null },
      estadoLeitura: 'loginNecessario',
      ultimaValida: null,
      leiturasValidas: 0,
    });

    expect(valorDe(itens, 'Saldo disponível')).toBe(TEXTO_DESCONHECIDO);
    expect(valorDe(itens, 'Gasto da sessão')).toBe(TEXTO_DESCONHECIDO);
    expect(valorDe(itens, 'Estado da leitura')).toBe('Login necessário');
    expect(valorDe(itens, 'Última leitura')).toBe('20/12/2026 09:05:07');
  });

  it('conta compartilhada aparece como atenção com o texto do WPF', () => {
    const itens = itensConsumo({ ...base, estadoLeitura: 'disponivelCompartilhado' });

    expect(valorDe(itens, 'Estado da leitura')).toBe('Disponível (mais de uma sessão ativa)');
    expect(itens.find((item) => item.rotulo === 'Estado da leitura')?.estado).toBe('atencao');
  });
});

describe('pontosSaldo e resumoSaldo', () => {
  const registro = (instante: string, saldo: number | null): RegistroHistoricoConsumo => ({
    instanteUtc: instante,
    estado: saldo === null ? 'indisponivel' : 'disponivel',
    saldo,
    taxaHoraria: null,
    atribuicoesAtivas: null,
    mensagem: null,
  });

  it('usa só leituras com saldo, em ordem de tempo', () => {
    const pontos = pontosSaldo([
      registro('2026-12-20T12:30:00Z', 90),
      registro('2026-12-20T12:00:00Z', 98.6),
      registro('2026-12-20T12:15:00Z', null),
    ]);

    expect(pontos.map((ponto) => ponto.saldo)).toEqual([98.6, 90]);
  });

  it('resumo de histórico vazio diz que não há leituras', () => {
    expect(resumoSaldo([])).toBe('Sem leituras de saldo gravadas ainda.');
  });

  it('resumo informa a quantidade e o último saldo em pt-BR', () => {
    const texto = resumoSaldo(
      pontosSaldo([registro('2026-12-20T12:00:00Z', 98.6), registro('2026-12-20T12:30:00Z', 1234.5)]),
    );

    expect(texto).toMatch(/^2 leituras de saldo\. Último saldo: 1\.234,50 UC, em /);
  });
});

describe('resumoParaDecisao (saldo e taxa perto de Iniciar e Parar)', () => {
  const lida = Date.parse(base.leitura.lidaEmUtc);
  const situacao = (ultima: AtualizacaoConsumo | null): SituacaoConsumo => ({
    versaoContrato: 1,
    monitorando: false,
    operacao: null,
    consultando: false,
    ultima,
  });

  it('sem leitura guardada: tudo "Desconhecido" e nenhuma linha no diálogo', () => {
    for (const entrada of [null, situacao(null)]) {
      const resumo = resumoParaDecisao(entrada, lida);
      expect(resumo).toMatchObject({ saldo: 'Desconhecido', taxa: 'Desconhecido', conhecido: false });
      expect(resumo.idade).toBe('Nenhuma leitura registrada');
      expect(linhaSaldoDialogo(resumo)).toBeNull();
    }
  });

  it('com leitura válida mostra saldo, taxa e a idade dela', () => {
    const resumo = resumoParaDecisao(situacao(base), lida + 5 * 60_000 + 3000);
    expect(resumo).toMatchObject({ saldo: '98,60 UC', taxa: '4,20 UC/h', idade: 'Lida há 5 min', conhecido: true, aviso: null });
  });

  it('login necessário usa a última leitura válida, com a idade dela, e avisa', () => {
    const login: AtualizacaoConsumo = {
      ...base,
      estadoLeitura: 'loginNecessario',
      leitura: { ...base.leitura, estado: 'autenticacaoNecessaria', valida: false, saldo: null, taxaHoraria: null, atribuicoesAtivas: null, lidaEmUtc: new Date(lida + 3_600_000).toISOString() },
    };
    const resumo = resumoParaDecisao(situacao(login), lida + 2 * 3_600_000);
    expect(resumo.saldo).toBe('98,60 UC');
    expect(resumo.idade).toBe('Lida há 2 h');
    expect(resumo.aviso).toContain('pediu login');
  });

  it('a linha do diálogo cita saldo e idade', () => {
    const resumo = resumoParaDecisao(situacao(base), lida + 90_000);
    expect(linhaSaldoDialogo(resumo)).toBe('Saldo da última leitura: 98,60 UC (há 1 min). Pode ter mudado desde então.');
  });
});

describe('orientacaoLogin', () => {
  it('aparece para o estado "Login necessário" e para a mensagem do Rust', () => {
    expect(orientacaoLogin('loginNecessario', null)).toContain('terminal do Ubuntu');
    expect(orientacaoLogin(null, 'Login necessário no Colab para consultar o consumo. Autentique a CLI no Ubuntu.')).toContain('terminal do Ubuntu');
  });

  it('não aparece em outros erros nem em leitura disponível', () => {
    expect(orientacaoLogin('disponivel', null)).toBeNull();
    expect(orientacaoLogin(null, 'Consumo indisponível no momento.')).toBeNull();
  });
});
