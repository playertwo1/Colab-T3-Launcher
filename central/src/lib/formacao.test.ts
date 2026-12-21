import { describe, expect, it } from 'vitest';
import {
  formatarDataHoraPtBr,
  formatarDecimalEntrada,
  formatarDuracaoRelogio,
  formatarIdadePtBr,
  formatarInteiroPtBr,
  formatarNumeroPtBr,
} from './formatacao';

describe('formatação pt-BR', () => {
  it('número usa vírgula decimal e ponto de milhar, com duas casas', () => {
    expect(formatarNumeroPtBr(1234.5)).toBe('1.234,50');
    expect(formatarNumeroPtBr(0)).toBe('0,00');
  });

  it('inteiro usa ponto de milhar e nenhuma casa decimal', () => {
    expect(formatarInteiroPtBr(1234)).toBe('1.234');
  });

  it('valor de campo de texto segue o 0.## do WPF: sem zeros sobrando, sem milhar', () => {
    expect(formatarDecimalEntrada(4.2)).toBe('4,2');
    expect(formatarDecimalEntrada(4)).toBe('4');
    expect(formatarDecimalEntrada(1234.567)).toBe('1234,57');
    expect(formatarDecimalEntrada(null)).toBe('');
  });

  it('data e hora locais saem como dd/MM/yyyy HH:mm:ss', () => {
    const iso = new Date(2026, 11, 20, 9, 5, 7).toISOString();

    expect(formatarDataHoraPtBr(iso)).toBe('20/12/2026 09:05:07');
  });
});

describe('idade e tempo decorrido', () => {
  it('idade da leitura: minutos, horas e dias, sem inventar precisão', () => {
    expect(formatarIdadePtBr(20_000)).toBe('há menos de 1 min');
    expect(formatarIdadePtBr(5 * 60_000 + 10_000)).toBe('há 5 min');
    expect(formatarIdadePtBr(2 * 3_600_000)).toBe('há 2 h');
    expect(formatarIdadePtBr(2 * 3_600_000 + 5 * 60_000)).toBe('há 2 h 5 min');
    expect(formatarIdadePtBr(3 * 86_400_000)).toBe('há 3 d');
  });

  it('instante no futuro (relógio adiantado) conta como agora', () => {
    expect(formatarIdadePtBr(-90_000)).toBe('há menos de 1 min');
  });

  it('tempo decorrido em mm:ss, e h:mm:ss a partir de uma hora', () => {
    expect(formatarDuracaoRelogio(0)).toBe('00:00');
    expect(formatarDuracaoRelogio(7_900)).toBe('00:07');
    expect(formatarDuracaoRelogio(12 * 60_000 + 30_000)).toBe('12:30');
    expect(formatarDuracaoRelogio(3_723_000)).toBe('1:02:03');
    expect(formatarDuracaoRelogio(-5000)).toBe('00:00');
  });
});
