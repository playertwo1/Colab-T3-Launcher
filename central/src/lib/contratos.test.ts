import { describe, expect, it } from 'vitest';
import { ContratoInvalidoError, lerConsultaDiagnostico } from './contratos';

const itemValido = {
  id: 'wsl',
  titulo: 'WSL',
  estado: 'ok',
  detalhe: 'WSL disponível.',
  medido: true,
  opcional: false,
  comoResolver: null,
};

const respostaValida = {
  versaoContrato: 1,
  itens: [itemValido, { ...itemValido, id: 'tailscale', titulo: 'Tailscale', estado: 'erro', comoResolver: 'Verifique.' }],
};

describe('lerConsultaDiagnostico', () => {
  it('aceita uma resposta válida e devolve os tipos garantidos', () => {
    const consulta = lerConsultaDiagnostico(respostaValida);

    expect(consulta.versaoContrato).toBe(1);
    expect(consulta.itens).toHaveLength(2);
    expect(consulta.itens[1]).toMatchObject({ id: 'tailscale', estado: 'erro', comoResolver: 'Verifique.' });
  });

  it('recusa quando um campo obrigatório está ausente, com o caminho exato', () => {
    const semMedido: Record<string, unknown> = { ...itemValido };
    delete semMedido.medido;

    expect(() => lerConsultaDiagnostico({ versaoContrato: 1, itens: [semMedido] })).toThrow(ContratoInvalidoError);

    try {
      lerConsultaDiagnostico({ versaoContrato: 1, itens: [semMedido] });
    } catch (erro) {
      expect(erro).toBeInstanceOf(ContratoInvalidoError);
      expect((erro as ContratoInvalidoError).caminho).toBe('itens[0].medido');
      expect((erro as Error).message).toContain('campo ausente');
    }
  });

  it('recusa estado desconhecido em vez de tratá-lo como verificado', () => {
    const estadoEstranho = { ...itemValido, estado: 'talvez' };

    expect(() => lerConsultaDiagnostico({ versaoContrato: 1, itens: [estadoEstranho] })).toThrow(
      /estado desconhecido talvez/,
    );
  });

  it('recusa versão de contrato não suportada', () => {
    expect(() => lerConsultaDiagnostico({ versaoContrato: 2, itens: [] })).toThrow(/versão 2 não suportada/);
  });

  it('recusa resposta que não é objeto, como um erro textual vindo do Rust', () => {
    expect(() => lerConsultaDiagnostico('Falha ao listar distros')).toThrow(ContratoInvalidoError);
    expect(() => lerConsultaDiagnostico(null)).toThrow(/esperado um objeto/);
  });

  it('recusa tipo errado em campo booleano', () => {
    const medidoTexto = { ...itemValido, medido: 'sim' };

    expect(() => lerConsultaDiagnostico({ versaoContrato: 1, itens: [medidoTexto] })).toThrow(
      /esperado verdadeiro ou falso/,
    );
  });
});
