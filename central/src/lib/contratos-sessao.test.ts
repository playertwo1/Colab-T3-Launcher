import { describe, expect, it } from 'vitest';
import {
  lerCancelamentoTroca,
  lerConferenciaSessoes,
  lerEventoTroca,
  lerModalidade,
  lerResultadoAbrirNotebook,
  lerSessaoEstado,
  lerTroca,
} from './contratos-sessao';
import { ContratoInvalidoError } from './validacao';

const passo = {
  numero: 1,
  passo: 'aguardandoFimLoteOuCheckpoint',
  titulo: 'Aguardar fim do lote ou checkpoint',
  situacao: 'concluido',
  situacaoTexto: 'Concluído',
  nivel: 'ok',
};

const troca = {
  idTroca: 'abc',
  origem: 'openCode',
  destino: 'midia',
  estado: 'interrompida',
  resumo: 'Troca interrompida (OpenCode → Mídia AV1)',
  motivo: 'O Colab ainda lista uma sessão ativa.',
  proximaAcao: 'Encerre-a em Gerenciar sessões, no Colab, e retome a troca.',
  passos: [passo],
  pendente: true,
  podeCancelar: true,
  podeRetomar: true,
  emAndamento: false,
  novaReservaLiberada: false,
  atualizadoEm: '2026-12-21T12:00:00Z',
};

const cartao = {
  modalidade: 'openCode',
  titulo: 'OpenCode',
  descricao: 'Ambiente de programação com Ollama e OpenCode',
  situacao: 'recente',
  situacaoTexto: 'Sinal recente (há 1 min)',
  nivel: 'ok',
  bloqueado: false,
  motivoBloqueio: null,
  exigeConfirmacao: false,
  notebookDisponivel: true,
};

const estado = {
  versaoContrato: 1,
  raizConfigurada: true,
  cartoes: [cartao, { ...cartao, modalidade: 'midia', titulo: 'Mídia AV1', situacao: null }],
  direcoes: [{ origem: 'openCode', destino: 'midia', rotulo: 'OpenCode → Mídia AV1' }],
  resumoTroca: 'Nenhuma troca registrada.',
  troca: null,
  passos: [{ ...passo, situacao: 'pendente', situacaoTexto: 'Pendente', nivel: 'desconhecido' }],
  operacaoEmAndamento: false,
  podeIniciarTroca: true,
  podeRetomarTroca: false,
  podeCancelarTroca: false,
  aviso: null,
};

describe('lerModalidade', () => {
  it('só aceita openCode e midia', () => {
    expect(lerModalidade('openCode', 'm')).toBe('openCode');
    expect(lerModalidade('midia', 'm')).toBe('midia');
    for (const invalida of ['OpenCode', 'outra', '', 1, null]) {
      expect(() => lerModalidade(invalida, 'm')).toThrow(ContratoInvalidoError);
    }
  });
});

describe('lerSessaoEstado', () => {
  it('aceita o estado sem troca e o estado com troca pendente', () => {
    expect(lerSessaoEstado(estado).cartoes).toHaveLength(2);

    const com = lerSessaoEstado({ ...estado, troca, podeRetomarTroca: true, podeIniciarTroca: false });

    expect(com.troca?.podeRetomar).toBe(true);
    expect(com.troca?.passos[0]?.situacao).toBe('concluido');
  });

  it('recusa campo ausente, tipo errado e enum desconhecido', () => {
    const { resumoTroca: _r, ...semResumo } = estado;
    expect(() => lerSessaoEstado(semResumo)).toThrow(/sessao\.resumoTroca/);
    expect(() => lerSessaoEstado({ ...estado, podeIniciarTroca: 1 })).toThrow(ContratoInvalidoError);
    expect(() => lerSessaoEstado({ ...estado, versaoContrato: 3 })).toThrow(ContratoInvalidoError);
    expect(() => lerSessaoEstado({ ...estado, cartoes: [{ ...cartao, modalidade: 'tres' }] })).toThrow(
      /cartoes\[0\]\.modalidade/,
    );
    expect(() => lerSessaoEstado({ ...estado, cartoes: [{ ...cartao, situacao: 'ligada' }] })).toThrow(
      /cartoes\[0\]\.situacao/,
    );
    expect(() => lerSessaoEstado({ ...estado, passos: [{ ...passo, situacao: 'quase' }] })).toThrow(
      ContratoInvalidoError,
    );
  });
});

describe('lerTroca', () => {
  it('recusa data inválida e passo sem número', () => {
    expect(() => lerTroca({ ...troca, atualizadoEm: 'ontem' }, 'troca')).toThrow(/troca\.atualizadoEm/);
    expect(() => lerTroca({ ...troca, passos: [{ ...passo, numero: '1' }] }, 'troca')).toThrow(ContratoInvalidoError);
  });
});

describe('lerConferenciaSessoes', () => {
  const base = {
    versaoContrato: 1,
    estado: 'listaVazia',
    titulo: 'O Colab não listou nenhuma sessão',
    detalhe: 'Uma VM aberta pelo navegador pode não aparecer aqui.',
    nivel: 'desconhecido',
    sessoes: [],
  };

  it('aceita lista vazia e sessões listadas', () => {
    expect(lerConferenciaSessoes(base).estado).toBe('listaVazia');
    const com = lerConferenciaSessoes({
      ...base,
      estado: 'ok',
      sessoes: [{ nome: 'colab-1', endpoint: 'gpu-l4-s-abc', hardware: 'L4', shape: 'standard', variant: 'GPU', status: null }],
    });
    expect(com.sessoes[0]?.endpoint).toBe('gpu-l4-s-abc');
  });

  it('recusa estado desconhecido e sessão incompleta', () => {
    expect(() => lerConferenciaSessoes({ ...base, estado: 'vazio' })).toThrow(/conferencia\.estado/);
    expect(() => lerConferenciaSessoes({ ...base, sessoes: [{ nome: 'x' }] })).toThrow(ContratoInvalidoError);
  });
});

describe('lerResultadoAbrirNotebook', () => {
  const aviso = { nivel: 'ok', texto: 'Notebook de OpenCode aberto no navegador.' };
  const confirmacao = {
    titulo: 'Conferir antes de abrir OpenCode',
    mensagem: 'Atenção: ...',
    rotuloConfirmar: 'Já conferi, abrir',
    rotuloCancelar: 'Cancelar',
    avisoSeCancelar: 'Abertura de OpenCode cancelada.',
  };

  it('aceita aberto, bloqueado e confirmação necessária', () => {
    expect(lerResultadoAbrirNotebook({ versaoContrato: 1, resultado: 'aberto', aviso, confirmacao: null }).resultado).toBe('aberto');
    expect(lerResultadoAbrirNotebook({ versaoContrato: 1, resultado: 'bloqueado', aviso, confirmacao: null }).resultado).toBe('bloqueado');
    const pedido = lerResultadoAbrirNotebook({ versaoContrato: 1, resultado: 'confirmacaoNecessaria', aviso, confirmacao });
    expect(pedido.confirmacao?.rotuloConfirmar).toBe('Já conferi, abrir');
  });

  it('recusa confirmação necessária sem o diálogo e resultado desconhecido', () => {
    expect(() =>
      lerResultadoAbrirNotebook({ versaoContrato: 1, resultado: 'confirmacaoNecessaria', aviso, confirmacao: null }),
    ).toThrow(ContratoInvalidoError);
    expect(() => lerResultadoAbrirNotebook({ versaoContrato: 1, resultado: 'talvez', aviso, confirmacao: null })).toThrow(
      /abertura\.resultado/,
    );
    expect(() =>
      lerResultadoAbrirNotebook({ versaoContrato: 1, resultado: 'aberto', aviso, confirmacao: { titulo: 't' } }),
    ).toThrow(ContratoInvalidoError);
  });
});

describe('lerCancelamentoTroca', () => {
  it('aceita a troca cancelada e recusa resposta sem troca', () => {
    const lido = lerCancelamentoTroca({
      versaoContrato: 1,
      troca: { ...troca, estado: 'cancelada', pendente: false },
      aviso: { nivel: 'atencao', texto: 'Troca cancelada antes do encerramento.' },
    });

    expect(lido.troca.estado).toBe('cancelada');
    expect(() => lerCancelamentoTroca({ versaoContrato: 1, aviso: { nivel: 'ok', texto: 'x' } })).toThrow(
      /cancelamento\.troca/,
    );
  });
});

describe('lerEventoTroca', () => {
  it('aceita iniciada, progresso e término com e sem troca', () => {
    expect(lerEventoTroca({ tipo: 'iniciada', versaoContrato: 1, idOperacao: 'troca-1', operacao: 'retomar' }).tipo).toBe('iniciada');
    expect(lerEventoTroca({ tipo: 'progresso', versaoContrato: 1, idOperacao: 'troca-1', troca }).tipo).toBe('progresso');
    const fim = lerEventoTroca({
      tipo: 'terminou',
      versaoContrato: 1,
      idOperacao: 'troca-1',
      resultado: 'falha',
      troca: null,
      aviso: { nivel: 'erro', texto: 'Não consegui gravar o andamento da troca neste PC, então parei.' },
    });
    expect(fim.tipo === 'terminou' && fim.troca).toBeNull();
  });

  it('recusa evento fora do contrato', () => {
    expect(() => lerEventoTroca({ tipo: 'pausou', versaoContrato: 1, idOperacao: 'x' })).toThrow(/evento\.tipo/);
    expect(() => lerEventoTroca({ tipo: 'iniciada', versaoContrato: 1, idOperacao: 'x', operacao: 'pausar' })).toThrow(
      /evento\.operacao/,
    );
    expect(() => lerEventoTroca({ tipo: 'progresso', versaoContrato: 1, idOperacao: 'x' })).toThrow(/evento\.troca/);
    expect(() =>
      lerEventoTroca({ tipo: 'terminou', versaoContrato: 1, idOperacao: 'x', resultado: 'concluida', troca: null }),
    ).toThrow(/evento\.aviso/);
    expect(() => lerEventoTroca({ tipo: 'iniciada', versaoContrato: 9, idOperacao: 'x', operacao: 'iniciar' })).toThrow(
      ContratoInvalidoError,
    );
  });
});
