import { invoke } from '@tauri-apps/api/core';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { abrirNotebook, iniciarTroca, retomarTroca } from '../lib/sessao';
import type { CartaoModalidade, SessaoEstado, Troca } from '../lib/contratos-sessao';
import {
  ESTADO_INICIAL_SESSAO,
  instrucaoDaResposta,
  instrucaoIniciarTroca,
  instrucaoRetomarTroca,
  motivoCartao,
  pedeConfirmacaoNavegador,
  podeAbrirCartao,
  podeIniciarTroca,
  precisaConfigurarDrive,
  reduzirSessao,
  resumoTrocaVisivel,
  TEXTO_NOTEBOOK_INDISPONIVEL,
  TEXTO_TROCA_SOLICITADA,
  type EstadoPaginaSessao,
} from './estado-sessao';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const invokeFalso = vi.mocked(invoke);

beforeEach(() => {
  invokeFalso.mockReset();
});

const cartaoOpenCode: CartaoModalidade = {
  modalidade: 'openCode',
  titulo: 'OpenCode',
  descricao: 'Ambiente de programação com Ollama e OpenCode',
  situacao: 'recente',
  situacaoTexto: 'Sinal recente',
  nivel: 'ok',
  bloqueado: false,
  motivoBloqueio: null,
  exigeConfirmacao: false,
  notebookDisponivel: true,
};

const trocaInterrompidaNaAusencia: Troca = {
  idTroca: 't1',
  origem: 'openCode',
  destino: 'midia',
  estado: 'interrompida',
  resumo: 'Troca interrompida (OpenCode → Mídia AV1)',
  motivo: null,
  proximaAcao: 'Retome a troca.',
  passos: [
    { numero: 6, passo: 'encerrarSessao', titulo: 'Encerrar sessão vinculada', situacao: 'concluido', situacaoTexto: 'Concluído', nivel: 'ok' },
    { numero: 7, passo: 'confirmandoAusencia', titulo: 'Confirmar ausência da sessão', situacao: 'interrompido', situacaoTexto: 'Interrompido', nivel: 'atencao' },
  ],
  pendente: true,
  podeCancelar: false,
  podeRetomar: true,
  emAndamento: false,
  novaReservaLiberada: false,
  atualizadoEm: '2026-12-21T10:00:00Z',
};

const sessaoBase: SessaoEstado = {
  versaoContrato: 1,
  raizConfigurada: true,
  cartoes: [cartaoOpenCode],
  direcoes: [
    { origem: 'openCode', destino: 'midia', rotulo: 'OpenCode → Mídia AV1' },
    { origem: 'midia', destino: 'openCode', rotulo: 'Mídia AV1 → OpenCode' },
  ],
  resumoTroca: 'Nenhuma troca em andamento.',
  troca: null,
  passos: [],
  operacaoEmAndamento: false,
  podeIniciarTroca: true,
  podeRetomarTroca: false,
  podeCancelarTroca: false,
  aviso: null,
};

function comSessao(sessao: SessaoEstado, extra: Partial<EstadoPaginaSessao> = {}): EstadoPaginaSessao {
  return { ...reduzirSessao(ESTADO_INICIAL_SESSAO, { tipo: 'estado', sessao }), ...extra };
}

describe('confirmação de troca e abertura (decisões puras)', () => {
  it('iniciar troca nunca vira comando: só abre a confirmação com a direção escolhida', () => {
    const instrucao = instrucaoIniciarTroca(comSessao(sessaoBase));
    expect(instrucao).toEqual({
      tipo: 'dialogo',
      dialogo: { tipo: 'confirmarIniciarTroca', direcao: sessaoBase.direcoes[0] },
    });
  });

  it('confirmar a troca gera o comando com o destino da direção', () => {
    const dialogo = { tipo: 'confirmarIniciarTroca' as const, direcao: sessaoBase.direcoes[1]! };
    expect(instrucaoDaResposta(dialogo)).toEqual({ tipo: 'iniciarTroca', destino: 'openCode' });
  });

  it('sem direções não há troca para confirmar', () => {
    expect(instrucaoIniciarTroca(comSessao({ ...sessaoBase, direcoes: [] }))).toBeNull();
  });

  it('retomar sem a pergunta do navegador vai direto, sem resposta', () => {
    const estado = comSessao({ ...sessaoBase, troca: { ...trocaInterrompidaNaAusencia, estado: 'emAndamento', passos: [] } });
    expect(instrucaoRetomarTroca(estado)).toEqual({ tipo: 'retomarTroca' });
  });

  it('retomar com troca parada na ausência pergunta antes e repete com a resposta', () => {
    const estado = comSessao({ ...sessaoBase, troca: trocaInterrompidaNaAusencia });
    const pergunta = instrucaoRetomarTroca(estado);
    expect(pergunta).toEqual({ tipo: 'dialogo', dialogo: { tipo: 'confirmarNavegador' } });
    expect(pedeConfirmacaoNavegador(trocaInterrompidaNaAusencia)).toBe(true);

    expect(instrucaoDaResposta({ tipo: 'confirmarNavegador' }, true)).toEqual({
      tipo: 'retomarTroca',
      confirmacaoNavegador: true,
    });
    expect(instrucaoDaResposta({ tipo: 'confirmarNavegador' }, false)).toEqual({
      tipo: 'retomarTroca',
      confirmacaoNavegador: false,
    });
  });

  it('confirmação de abrir notebook repete com confirmado: true', () => {
    const dialogo = {
      tipo: 'confirmarAbrir' as const,
      modalidade: 'midia' as const,
      confirmacao: {
        titulo: 'Abrir notebook de Mídia AV1',
        mensagem: 'OpenCode deu sinal recentemente.',
        rotuloConfirmar: 'Abrir mesmo assim',
        rotuloCancelar: 'Cancelar',
        avisoSeCancelar: 'Abertura cancelada.',
      },
    };
    expect(instrucaoDaResposta(dialogo)).toEqual({ tipo: 'abrir', modalidade: 'midia', confirmado: true });
  });
});

describe('redutor da Sessão', () => {
  it('estado lido copia a troca do Rust e prende a direção dentro da lista', () => {
    const estado = reduzirSessao({ ...ESTADO_INICIAL_SESSAO, direcao: 5 }, {
      tipo: 'estado',
      sessao: { ...sessaoBase, troca: trocaInterrompidaNaAusencia },
    });
    expect(estado.troca).toEqual(trocaInterrompidaNaAusencia);
    expect(estado.direcao).toBe(1);
  });

  it('evento de término da troca encerra só a operação de troca', () => {
    const emAndamento = reduzirSessao(ESTADO_INICIAL_SESSAO, { tipo: 'iniciou', intencao: { tipo: 'iniciarTroca' } });
    expect(reduzirSessao(emAndamento, { tipo: 'terminouTroca' }).operacao).toBeNull();

    const conferindo = reduzirSessao(ESTADO_INICIAL_SESSAO, { tipo: 'iniciou', intencao: { tipo: 'conferir' } });
    expect(reduzirSessao(conferindo, { tipo: 'terminouTroca' }).operacao).toEqual({ tipo: 'conferir' });
  });

  it('erro encerra a operação e guarda a intenção para "Tentar de novo"', () => {
    const erro = { mensagem: 'Falhou.', intencao: { tipo: 'retomarTroca' as const } };
    const estado = reduzirSessao(ESTADO_INICIAL_SESSAO, { tipo: 'erro', erro });
    expect(estado.operacao).toBeNull();
    expect(estado.erro).toEqual(erro);
  });
});

describe('cartões e botão Iniciar', () => {
  it('cartão bloqueado não abre e mostra o motivo', () => {
    const bloqueado = { ...cartaoOpenCode, bloqueado: true, motivoBloqueio: 'Mídia AV1 deu sinal recentemente.' };
    expect(podeAbrirCartao(comSessao(sessaoBase), bloqueado)).toBe(false);
    expect(motivoCartao(bloqueado)).toBe('Mídia AV1 deu sinal recentemente.');
  });

  it('sem endereço do notebook o cartão explica onde configurar', () => {
    const semUrl = { ...cartaoOpenCode, notebookDisponivel: false };
    expect(podeAbrirCartao(comSessao(sessaoBase), semUrl)).toBe(false);
    expect(motivoCartao(semUrl)).toBe(TEXTO_NOTEBOOK_INDISPONIVEL);
  });

  it('com operação em curso nada é liberado', () => {
    const ocupado = comSessao(sessaoBase, { operacao: { tipo: 'atualizar' } });
    expect(podeAbrirCartao(ocupado, cartaoOpenCode)).toBe(false);
    expect(podeIniciarTroca(ocupado)).toBe(false);
  });

  it('troca rodando em segundo plano (Rust) também trava a página', () => {
    const emSegundoPlano = comSessao({ ...sessaoBase, operacaoEmAndamento: true });
    expect(podeIniciarTroca(emSegundoPlano)).toBe(false);
  });
});

describe('comandos da Sessão com invoke simulado', () => {
  it('abrir notebook sem confirmação manda confirmado: false e lê o bloqueio', async () => {
    invokeFalso.mockResolvedValueOnce({
      versaoContrato: 1,
      resultado: 'bloqueado',
      aviso: { nivel: 'atencao', texto: 'Abertura de OpenCode bloqueada: há uma troca pendente.' },
      confirmacao: null,
    });

    const resposta = await abrirNotebook('openCode', false);

    expect(invokeFalso).toHaveBeenCalledWith('sessao_abrir_notebook', { modalidade: 'openCode', confirmado: false });
    expect(resposta.resultado).toBe('bloqueado');
    expect(resposta.aviso.texto).toContain('bloqueada');
  });

  it('confirmação necessária traz o diálogo com os textos do Rust', async () => {
    invokeFalso.mockResolvedValueOnce({
      versaoContrato: 1,
      resultado: 'confirmacaoNecessaria',
      aviso: { nivel: 'atencao', texto: 'Confirme antes de abrir.' },
      confirmacao: {
        titulo: 'Abrir notebook de OpenCode',
        mensagem: 'Não foi possível verificar Mídia AV1.',
        rotuloConfirmar: 'Abrir mesmo assim',
        rotuloCancelar: 'Cancelar',
        avisoSeCancelar: 'Abertura de OpenCode cancelada.',
      },
    });

    const resposta = await abrirNotebook('openCode');

    expect(resposta.resultado).toBe('confirmacaoNecessaria');
    expect(resposta.confirmacao?.rotuloConfirmar).toBe('Abrir mesmo assim');
  });

  it('iniciar troca envia o destino e espera o evento para o resto', async () => {
    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, idOperacao: 'op-1' });

    const operacao = await iniciarTroca('midia');

    expect(invokeFalso).toHaveBeenCalledWith('troca_iniciar', { destino: 'midia' });
    expect(operacao.idOperacao).toBe('op-1');
  });

  it('retomar sem resposta não envia confirmação; com resposta envia o valor', async () => {
    invokeFalso.mockResolvedValue({ versaoContrato: 1, idOperacao: 'op-2' });

    await retomarTroca();
    expect(invokeFalso).toHaveBeenLastCalledWith('troca_retomar', {});

    await retomarTroca(false);
    expect(invokeFalso).toHaveBeenLastCalledWith('troca_retomar', { confirmacaoNavegador: false });

    await retomarTroca(true);
    expect(invokeFalso).toHaveBeenLastCalledWith('troca_retomar', { confirmacaoNavegador: true });
  });
});

describe('resumo da troca durante o início', () => {
  it('sem troca lida, iniciar a troca troca o texto velho pelo de troca solicitada', () => {
    const iniciando = comSessao(sessaoBase, { operacao: { tipo: 'iniciarTroca' } });
    expect(resumoTrocaVisivel(iniciando)).toBe(TEXTO_TROCA_SOLICITADA);
  });

  it('fora do início da troca, vale o resumo guardado', () => {
    expect(resumoTrocaVisivel(comSessao(sessaoBase))).toBe('Nenhuma troca em andamento.');
    expect(resumoTrocaVisivel(comSessao(sessaoBase, { operacao: { tipo: 'atualizar' } }))).toBe('Nenhuma troca em andamento.');
  });

  it('com troca lida, vale o resumo dela mesmo durante a operação', () => {
    const comTroca = comSessao(sessaoBase, { operacao: { tipo: 'iniciarTroca' }, troca: trocaInterrompidaNaAusencia });
    expect(resumoTrocaVisivel(comTroca)).toBe(comTroca.troca?.resumo);
  });
});

describe('pasta do Drive não configurada', () => {
  it('só pede a configuração quando o estado foi lido e a raiz não está configurada', () => {
    expect(precisaConfigurarDrive(null)).toBe(false);
    expect(precisaConfigurarDrive(sessaoBase)).toBe(false);
    expect(precisaConfigurarDrive({ ...sessaoBase, raizConfigurada: false })).toBe(true);
  });
});
