import { describe, expect, it } from 'vitest';
import { lerEstadoVm, lerRelatorioMidia, lerRespostaVm } from './contratos-vm';
import { ContratoInvalidoError } from './validacao';

const estadoMidia = {
  situacao: 'recente',
  situacaoTexto: 'Sinal recente (há 1 min)',
  situacaoNivel: 'ok',
  idadeSegundos: 60,
  fase: 'convertendo',
  modelo: null,
  contexto: null,
  servicos: null,
  itemAtual: 'filme.mkv',
  encoder: null,
  totais: { fila: 3, convertidos: 12 },
};

const relatorioValido = {
  relatorioExiste: true,
  relatorioIlegivel: false,
  conversaoExiste: true,
  conversaoIlegivel: false,
  totalConvertidos: 12,
  totalFalhas: 1,
  totalSemLegendaPtBr: null,
  totalConflitos: 0,
  economiaBytes: 1048576,
  quantidadeComEconomia: 4,
  linhasIlegiveis: 0,
  linhasIlegiveisTexto: null,
  textoSemProblemas: 'Nenhum problema no último relatório.',
  problemas: [
    {
      tipo: 'falha',
      rotulo: 'Falha',
      titulo: 'Filme.mkv',
      detalhe: 'codificador travou',
      origem: 'entrada/Filme.mkv',
      destino: null,
    },
  ],
  avisos: [],
};

const respostaMidia = {
  versaoContrato: 1,
  raizConfigurada: true,
  notebookDisponivel: true,
  painelDisponivel: false,
  aviso: null,
  estado: estadoMidia,
  relatorio: relatorioValido,
};

function semCampo(objeto: Record<string, unknown>, campo: string): Record<string, unknown> {
  const copia = { ...objeto };
  delete copia[campo];
  return copia;
}

describe('lerEstadoVm', () => {
  it('aceita o estado da mídia e mantém nulos onde o vm.json não trouxe valor', () => {
    const estado = lerEstadoVm(estadoMidia);

    expect(estado.situacao).toBe('recente');
    expect(estado.contexto).toBeNull();
    expect(estado.totais).toEqual({ fila: 3, convertidos: 12 });
  });

  it('aceita cada situação do core e recusa uma que não existe', () => {
    for (const situacao of ['ausente', 'ilegivel', 'semSinalRecente', 'recente', 'encerrada']) {
      expect(lerEstadoVm({ ...estadoMidia, situacao }).situacao).toBe(situacao);
    }
    expect(() => lerEstadoVm({ ...estadoMidia, situacao: 'antiga-demais' })).toThrow(ContratoInvalidoError);
  });

  it('recusa campo ausente e tipo errado', () => {
    expect(() => lerEstadoVm(semCampo(estadoMidia, 'situacaoTexto'))).toThrow(ContratoInvalidoError);
    expect(() => lerEstadoVm({ ...estadoMidia, idadeSegundos: 'um minuto' })).toThrow(ContratoInvalidoError);
    expect(() => lerEstadoVm({ ...estadoMidia, totais: { fila: 'três' } })).toThrow(ContratoInvalidoError);
    expect(() => lerEstadoVm({ ...estadoMidia, servicos: { ollama: 'sim' } })).toThrow(ContratoInvalidoError);
  });
});

describe('lerRelatorioMidia', () => {
  it('aceita o relatório completo', () => {
    const relatorio = lerRelatorioMidia(relatorioValido);

    expect(relatorio.totalConvertidos).toBe(12);
    expect(relatorio.totalSemLegendaPtBr).toBeNull();
    expect(relatorio.problemas[0]?.tipo).toBe('falha');
  });

  it('recusa tipo de problema e contagem negativa', () => {
    expect(() =>
      lerRelatorioMidia({ ...relatorioValido, problemas: [{ ...relatorioValido.problemas[0], tipo: 'gravíssimo' }] }),
    ).toThrow(ContratoInvalidoError);
    expect(() => lerRelatorioMidia({ ...relatorioValido, totalFalhas: -1 })).toThrow(ContratoInvalidoError);
  });

  it('recusa lista de avisos com item que não é texto', () => {
    expect(() => lerRelatorioMidia({ ...relatorioValido, avisos: [42] })).toThrow(ContratoInvalidoError);
  });
});

describe('lerRespostaVm', () => {
  it('aceita a resposta da mídia com relatório', () => {
    const resposta = lerRespostaVm(respostaMidia);

    expect(resposta.raizConfigurada).toBe(true);
    expect(resposta.relatorio?.quantidadeComEconomia).toBe(4);
    expect(resposta.aviso).toBeNull();
  });

  it('aceita a resposta sem raiz, com aviso e sem estado nem relatório', () => {
    const resposta = lerRespostaVm({
      versaoContrato: 1,
      raizConfigurada: false,
      notebookDisponivel: false,
      painelDisponivel: false,
      aviso: { nivel: 'atencao', texto: 'Pasta do Google Drive não configurada.' },
      estado: null,
      relatorio: null,
    });

    expect(resposta.estado).toBeNull();
    expect(resposta.relatorio).toBeNull();
    expect(resposta.aviso?.nivel).toBe('atencao');
  });

  it('recusa outra versão do contrato e campo de nível ausente no aviso', () => {
    expect(() => lerRespostaVm({ ...respostaMidia, versaoContrato: 9 })).toThrow(ContratoInvalidoError);
    expect(() =>
      lerRespostaVm({ ...respostaMidia, aviso: { texto: 'sem nível' } }),
    ).toThrow(ContratoInvalidoError);
  });

  it('recusa resposta sem o campo painelDisponivel', () => {
    expect(() => lerRespostaVm(semCampo(respostaMidia, 'painelDisponivel'))).toThrow(ContratoInvalidoError);
  });
});
