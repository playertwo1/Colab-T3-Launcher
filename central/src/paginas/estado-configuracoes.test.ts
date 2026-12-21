import { describe, expect, it } from 'vitest';
import type { AjustesUsuario } from '../lib/contratos-ajustes';
import { formularioDe, temAlteracaoPendente } from './estado-configuracoes';

const salvo: AjustesUsuario = {
  notebookOpencode: null,
  notebookMidia: 'abc123',
  alertasAtivos: true,
  saldoMinimo: 10.5,
  taxaHorariaMaxima: null,
  intervaloConsultaSegundos: 60,
};

describe('alteração pendente em Configurações', () => {
  it('formulário recém-carregado não tem alteração pendente', () => {
    expect(temAlteracaoPendente(formularioDe(salvo), salvo)).toBe(false);
  });

  it('mostra os decimais com vírgula pt-BR', () => {
    expect(formularioDe(salvo).saldoMinimo).toBe('10,5');
  });

  it('texto, caixa de seleção e números alterados contam como pendência', () => {
    const base = formularioDe(salvo);
    expect(temAlteracaoPendente({ ...base, notebookOpencode: 'x' }, salvo)).toBe(true);
    expect(temAlteracaoPendente({ ...base, alertasAtivos: false }, salvo)).toBe(true);
    expect(temAlteracaoPendente({ ...base, intervaloConsultaSegundos: '30' }, salvo)).toBe(true);
  });

  it('voltar ao valor salvo apaga a pendência', () => {
    const base = formularioDe(salvo);
    expect(temAlteracaoPendente({ ...base, saldoMinimo: '11' }, salvo)).toBe(true);
    expect(temAlteracaoPendente({ ...base, saldoMinimo: '10,5' }, salvo)).toBe(false);
  });
});
