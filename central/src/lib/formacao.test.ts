import { describe, expect, it } from 'vitest';
import { formatarDataHoraPtBr, formatarDecimalEntrada, formatarInteiroPtBr, formatarNumeroPtBr } from './formatacao';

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
