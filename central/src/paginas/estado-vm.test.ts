import { invoke } from '@tauri-apps/api/core';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { RelatorioMidia, RespostaVm } from '../lib/contratos-vm';
import {
  chaveAcaoVm,
  ESTADO_INICIAL_VM,
  linhasMidia,
  linhasOpenCode,
  motivoNotebookIndisponivel,
  podeExecutarVm,
  problemasDoRelatorio,
  reduzirVm,
  resumoRelatorio,
  rotuloDaChave,
  situacaoApresentada,
  textoSemProblemas,
  type EstadoPaginaVm,
} from './estado-vm';
import { consultarMidia, consultarOpenCode } from '../lib/vm';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const invokeFalso = vi.mocked(invoke);

const semRaiz: RespostaVm = {
  versaoContrato: 1,
  raizConfigurada: false,
  notebookDisponivel: false,
  painelDisponivel: false,
  aviso: { nivel: 'atencao', texto: 'Pasta do Google Drive não configurada.' },
  estado: null,
  relatorio: null,
};

const estadoRecente = {
  situacao: 'recente' as const,
  situacaoTexto: 'Sinal recente (há 12 s)',
  situacaoNivel: 'ok' as const,
  idadeSegundos: 12,
  fase: 'treino',
  modelo: 'qwen',
  contexto: 32768,
  servicos: { ollama: true, opencode: false, painel: true, telegram: true },
  itemAtual: null,
  encoder: 'svt-av1',
  totais: { convertidos_hoje: 3, em_fila: 0 },
};

const relatorio: RelatorioMidia = {
  relatorioExiste: true,
  relatorioIlegivel: false,
  conversaoExiste: true,
  conversaoIlegivel: false,
  totalConvertidos: 4,
  totalFalhas: 0,
  totalSemLegendaPtBr: null,
  totalConflitos: 1,
  economiaBytes: 1536 * 1024 * 1024,
  quantidadeComEconomia: 2,
  linhasIlegiveis: 1,
  linhasIlegiveisTexto: '1 linha truncada ou ilegível ignorada em _conversao.jsonl.',
  textoSemProblemas: 'Nenhum problema no último relatório.',
  problemas: [
    {
      tipo: 'conflito',
      rotulo: 'Conflito',
      titulo: 'Arquivo duplicado',
      detalhe: 'Dois caminhos com o mesmo nome.',
      origem: 'a.mkv',
      destino: null,
    },
  ],
  avisos: ['Relatório sem data.'],
};

const respostaComEstado: RespostaVm = {
  versaoContrato: 1,
  raizConfigurada: true,
  notebookDisponivel: true,
  painelDisponivel: true,
  aviso: null,
  estado: estadoRecente,
  relatorio,
};

function comEstado(parcial: Partial<EstadoPaginaVm>): EstadoPaginaVm {
  return { ...ESTADO_INICIAL_VM, operacao: null, ...parcial };
}

beforeEach(() => {
  invokeFalso.mockReset();
});

describe('redutor da página VM', () => {
  it('começa com a primeira leitura em curso e sem resposta', () => {
    expect(ESTADO_INICIAL_VM.operacao).toBe('atualizar');
    expect(ESTADO_INICIAL_VM.resposta).toBeNull();
  });

  it('resposta nova substitui a anterior e limpa o erro', () => {
    const erro = comEstado({ erro: { mensagem: 'falhou', acao: { tipo: 'atualizar' } } });
    const proximo = reduzirVm(erro, { tipo: 'resposta', resposta: respostaComEstado });

    expect(proximo.resposta).toBe(respostaComEstado);
    expect(proximo.erro).toBeNull();
  });

  it('falha ao atualizar mantém a última resposta e marca o erro para repetir a ação', () => {
    const antes = comEstado({ resposta: respostaComEstado });
    const depois = reduzirVm(antes, {
      tipo: 'erro',
      erro: { mensagem: 'Drive indisponível.', acao: { tipo: 'atualizar' } },
    });

    expect(depois.resposta).toBe(respostaComEstado);
    expect(depois.erro?.acao).toEqual({ tipo: 'atualizar' });
  });

  it('iniciar uma operação grava a chave e limpa o erro anterior', () => {
    const proximo = reduzirVm(
      comEstado({ erro: { mensagem: 'x', acao: { tipo: 'atualizar' } } }),
      { tipo: 'iniciou', chave: chaveAcaoVm({ tipo: 'link', destino: 'notebookOpencode' }) },
    );

    expect(proximo.operacao).toBe('link:notebookOpencode');
    expect(proximo.erro).toBeNull();
    expect(podeExecutarVm(proximo)).toBe(false);
  });

  it('terminar libera os botões', () => {
    const proximo = reduzirVm(comEstado({ operacao: 'atualizar' }), { tipo: 'terminou' });

    expect(podeExecutarVm(proximo)).toBe(true);
  });
});

describe('apresentação do OpenCode', () => {
  it('sem resposta mostra "Ainda não verificado" e nada inventado', () => {
    const linhas = linhasOpenCode(null);

    expect(linhas[0]).toEqual({ rotulo: 'Situação do sinal', valor: 'Ainda não verificado', estado: 'desconhecido' });
    expect(linhas.find((l) => l.rotulo === 'Modelo')?.valor).toBe('Desconhecido');
  });

  it('sem raiz usa a situação "Desconhecido" e o aviso fica para a faixa de aviso', () => {
    expect(situacaoApresentada(semRaiz)).toEqual({ texto: 'Desconhecido', nivel: 'atencao' });
  });

  it('com sinal recente mostra o texto do Rust, contexto em tokens e serviços', () => {
    const linhas = linhasOpenCode(respostaComEstado);

    expect(linhas[0]?.valor).toBe('Sinal recente (há 12 s)');
    expect(linhas.find((l) => l.rotulo === 'Contexto')?.valor).toBe('32.768 tokens');
    expect(linhas.find((l) => l.rotulo === 'Serviço: opencode')).toEqual({
      rotulo: 'Serviço: opencode',
      valor: 'Inativo',
      estado: 'atencao',
    });
    expect(linhas.find((l) => l.rotulo === 'Serviço: ollama')?.valor).toBe('Ativo');
  });

  it('serviço ausente no vm.json aparece como Desconhecido', () => {
    const resposta: RespostaVm = {
      ...respostaComEstado,
      estado: { ...estadoRecente, servicos: { ollama: true } },
    };

    expect(linhasOpenCode(resposta).find((l) => l.rotulo === 'Serviço: telegram')?.valor).toBe('Desconhecido');
  });

  it('sinal antigo marca fase e serviços como último sinal', () => {
    const resposta: RespostaVm = {
      ...respostaComEstado,
      estado: { ...estadoRecente, situacao: 'semSinalRecente', situacaoNivel: 'atencao', situacaoTexto: 'Sem sinal recente' },
    };
    const linhas = linhasOpenCode(resposta);

    expect(linhas.find((l) => l.rotulo === 'Fase')?.valor).toBe('treino (último sinal)');
    expect(linhas.find((l) => l.rotulo === 'Serviço: ollama')?.valor).toBe('Ativo no último sinal (sinal antigo)');
  });

  it('o notebook fica desabilitado com o motivo certo', () => {
    expect(motivoNotebookIndisponivel(null)).toBe('Aguarde a primeira leitura do estado.');
    expect(motivoNotebookIndisponivel(semRaiz)).toBe('Configure a pasta do Google Drive para abrir o notebook.');
    expect(motivoNotebookIndisponivel({ ...respostaComEstado, notebookDisponivel: false })).toBe(
      'Endereço do notebook indisponível. Confira em Configurações.',
    );
    expect(motivoNotebookIndisponivel(respostaComEstado)).toBeNull();
  });
});

describe('rótulos dos totais da VM', () => {
  it('traduz as chaves conhecidas, em camelCase ou snake_case', () => {
    expect(rotuloDaChave('semLegendaPtBr')).toBe('Sem legenda pt-BR');
    expect(rotuloDaChave('sem_legenda_pt_br')).toBe('Sem legenda pt-BR');
    expect(rotuloDaChave('saidaDanificada')).toBe('Saída danificada');
    expect(rotuloDaChave('convertidos')).toBe('Convertidos');
    expect(rotuloDaChave('em_fila')).toBe('Em fila');
  });

  it('chave nova vira palavras separadas, nunca a chave crua', () => {
    expect(rotuloDaChave('arquivosIgnorados')).toBe('Arquivos ignorados');
    expect(rotuloDaChave('total_de_itens')).toBe('Total de itens');
    expect(rotuloDaChave('arquivosIgnorados')).not.toMatch(/[a-z][A-Z]/);
  });

  it('a linha "Totais da VM" usa os rótulos e números pt-BR', () => {
    const resposta: RespostaVm = {
      ...respostaComEstado,
      estado: { ...estadoRecente, totais: { convertidos: 12, semLegendaPtBr: 2, falhas: 1000 } },
    };
    const linha = linhasMidia(resposta).find((l) => l.rotulo === 'Totais da VM');
    expect(linha?.valor).toBe('Convertidos: 12 • Sem legenda pt-BR: 2 • Falhas: 1.000');
    expect(linha?.valor).not.toContain('semLegendaPtBr');
  });
});

describe('apresentação da Mídia AV1', () => {
  it('mostra totais da VM e o resumo do relatório com economia em GB', () => {
    const linhas = linhasMidia(respostaComEstado);
    const resumo = resumoRelatorio(relatorio);

    expect(linhas.find((l) => l.rotulo === 'Totais da VM')?.valor).toBe('Convertidos hoje: 3 • Em fila: 0');
    expect(resumo.find((r) => r.rotulo === 'Convertidos')?.valor).toBe('4');
    expect(resumo.find((r) => r.rotulo === 'Sem legenda pt-BR')?.valor).toBe('Desconhecido');
    expect(resumo.find((r) => r.rotulo.startsWith('Economia'))?.valor).toBe('1,50 GB (2 com ambos os tamanhos)');
  });

  it('sem relatório todos os totais são "Desconhecido" e o texto de problemas é o padrão', () => {
    expect(resumoRelatorio(null).every((r) => r.valor === 'Desconhecido')).toBe(true);
    expect(textoSemProblemas(null)).toBe('Relatório ainda não lido.');
    expect(problemasDoRelatorio(null)).toEqual([]);
  });

  it('lista os problemas e as linhas ilegíveis do relatório', () => {
    expect(problemasDoRelatorio(relatorio)).toHaveLength(1);
    expect(relatorio.linhasIlegiveisTexto).toContain('_conversao.jsonl');
  });

  it('item atual vazio com sinal recente vira "Nenhum item em conversão"', () => {
    expect(linhasMidia(respostaComEstado).find((l) => l.rotulo === 'Item atual')?.valor).toBe(
      'Nenhum item em conversão',
    );
  });
});

describe('leitura dos comandos simulados', () => {
  it('consultarOpenCode e consultarMidia devolvem a resposta validada', async () => {
    invokeFalso.mockResolvedValueOnce(semRaiz).mockResolvedValueOnce(respostaComEstado);

    expect((await consultarOpenCode()).raizConfigurada).toBe(false);
    expect((await consultarMidia()).relatorio?.totalConvertidos).toBe(4);
    expect(invokeFalso).toHaveBeenNthCalledWith(1, 'opencode_consultar');
    expect(invokeFalso).toHaveBeenNthCalledWith(2, 'midia_consultar');
  });
});
