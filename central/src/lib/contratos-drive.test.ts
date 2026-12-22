import { describe, expect, it } from 'vitest';
import {
  lerAvisoPagina,
  lerErroComando,
  lerEscolhaPastaDrive,
  lerResultadoSondaDrive,
  lerSituacaoDrive,
  lerSondaAtivaDrive,
} from './contratos-drive';
import { ContratoInvalidoError } from './validacao';

const cliente = {
  instalacao: 'instalado',
  execucao: 'emExecucao',
  nivel: 'ok',
  detalhe: 'Instalado e aberto neste PC. (Isso não confirma que arquivos foram enviados à nuvem.)',
};

const raiz = {
  raizEfetiva: 'G:\\Meu Drive',
  escolhaUsuarioPrevaleceu: true,
  raizEscolhidaAusente: false,
  nivel: 'ok',
  detalhe: 'Pasta escolhida legível: G:\\Meu Drive',
  raizSugerida: null,
};

const ultimoSync = { estado: 'ok', nivel: 'ok', detalhe: 'há 2 min • ok (sem motivo)' };

const situacaoValida = {
  versaoContrato: 1,
  raizSalva: 'G:\\Meu Drive',
  cliente,
  raiz,
  candidatas: [
    { caminho: 'G:\\Meu Drive', origem: 'Escolha do usuário', acessivel: true, tempoEsgotado: false, detalhe: null },
  ],
  ultimoSync,
  sonda: { id: 'sonda-1', prazoLimiteUtc: '2026-12-20T12:10:00Z' },
  resultadoSonda: null,
  pastas: [],
  aviso: { nivel: 'ok', texto: 'Verificação local concluída.' },
};

const sondaValida = {
  estado: 'confirmada',
  id: 'sonda-1',
  mensagem: 'ID e hash conferem.',
  motivoRejeicao: null,
  aviso: { nivel: 'ok', texto: 'Sonda ponta a ponta confirmada com a resposta correta.' },
};

function semCampo(objeto: Record<string, unknown>, campo: string): Record<string, unknown> {
  const copia = { ...objeto };
  delete copia[campo];
  return copia;
}

describe('lerSituacaoDrive', () => {
  it('aceita uma situação válida e devolve os tipos garantidos', () => {
    const situacao = lerSituacaoDrive(situacaoValida);

    expect(situacao.raizSalva).toBe('G:\\Meu Drive');
    expect(situacao.cliente.instalacao).toBe('instalado');
    expect(situacao.raiz.raizEfetiva).toBe('G:\\Meu Drive');
    expect(situacao.candidatas).toHaveLength(1);
    expect(situacao.ultimoSync?.estado).toBe('ok');
    expect(situacao.sonda?.id).toBe('sonda-1');
  });

  it('aceita nulos onde o Rust manda nulo (sem raiz, sem sonda, sem último sync)', () => {
    const situacao = lerSituacaoDrive({
      ...situacaoValida,
      raizSalva: null,
      candidatas: [],
      ultimoSync: null,
      sonda: null,
      aviso: null,
      raiz: { ...raiz, raizEfetiva: null, nivel: 'atencao' },
    });

    expect(situacao.raizSalva).toBeNull();
    expect(situacao.ultimoSync).toBeNull();
    expect(situacao.sonda).toBeNull();
    expect(situacao.raiz.raizEfetiva).toBeNull();
  });

  it('recusa campo ausente com o caminho exato', () => {
    expect(() => lerSituacaoDrive(semCampo(situacaoValida, 'cliente'))).toThrow(ContratoInvalidoError);
    try {
      lerSituacaoDrive(semCampo(situacaoValida, 'cliente'));
    } catch (erro) {
      expect((erro as ContratoInvalidoError).caminho).toBe('situacao.cliente');
    }
  });

  it('recusa tipo errado e nível que não existe', () => {
    expect(() => lerSituacaoDrive({ ...situacaoValida, candidatas: 'nenhuma' })).toThrow(ContratoInvalidoError);
    expect(() => lerSituacaoDrive({ ...situacaoValida, cliente: { ...cliente, nivel: 'verde' } })).toThrow(
      ContratoInvalidoError,
    );
    expect(() => lerSituacaoDrive({ ...situacaoValida, cliente: { ...cliente, execucao: 'rodando' } })).toThrow(
      ContratoInvalidoError,
    );
  });

  it('lê as pastas e a sonda relida, e recusa disponibilidade desconhecida pelo contrato', () => {
    const pasta = { destino: 'openCodeLogs', disponibilidade: 'somenteNaNuvem', detalhe: 'x' };
    const situacao = lerSituacaoDrive({
      ...situacaoValida,
      pastas: [pasta],
      resultadoSonda: { ...sondaValida, estado: 'sessaoAnterior' },
    });

    expect(situacao.pastas).toEqual([pasta]);
    expect(() => lerSituacaoDrive(semCampo(situacaoValida, 'pastas'))).toThrow(ContratoInvalidoError);
    expect(situacao.resultadoSonda?.estado).toBe('sessaoAnterior');
    expect(() => lerSituacaoDrive({ ...situacaoValida, pastas: [{ ...pasta, disponibilidade: 'talvez' }] })).toThrow(
      ContratoInvalidoError,
    );
  });

  it('recusa outra versão do contrato e data de sonda inválida', () => {
    expect(() => lerSituacaoDrive({ ...situacaoValida, versaoContrato: 2 })).toThrow(ContratoInvalidoError);
    expect(() =>
      lerSituacaoDrive({ ...situacaoValida, sonda: { id: 'x', prazoLimiteUtc: 'não é data' } }),
    ).toThrow(ContratoInvalidoError);
  });

  it('recusa valor que não é objeto', () => {
    expect(() => lerSituacaoDrive(null)).toThrow(ContratoInvalidoError);
    expect(() => lerSituacaoDrive([])).toThrow(ContratoInvalidoError);
  });
});

describe('raizSugerida', () => {
  it('aceita texto ou nulo e recusa ausente ou de outro tipo', () => {
    const comSugestao = { ...situacaoValida, raiz: { ...raiz, raizSugerida: 'G:\\Meu Drive' } };

    expect(lerSituacaoDrive(comSugestao).raiz.raizSugerida).toBe('G:\\Meu Drive');
    expect(lerSituacaoDrive(situacaoValida).raiz.raizSugerida).toBeNull();
    expect(() => lerSituacaoDrive({ ...situacaoValida, raiz: semCampo(raiz, 'raizSugerida') })).toThrow(ContratoInvalidoError);
    expect(() => lerSituacaoDrive({ ...situacaoValida, raiz: { ...raiz, raizSugerida: 1 } })).toThrow(ContratoInvalidoError);
  });
});

describe('lerEscolhaPastaDrive', () => {
  const escolha = {
    versaoContrato: 1,
    raizSalva: 'G:\\Meu Drive',
    ultimoSync,
    sonda: null,
    aviso: { nivel: 'ok', texto: 'Pasta do Google Drive salva nos ajustes.' },
  };

  it('aceita a escolha salva e mantém a sonda nula quando a raiz mudou', () => {
    const resultado = lerEscolhaPastaDrive(escolha);

    expect(resultado.raizSalva).toBe('G:\\Meu Drive');
    expect(resultado.sonda).toBeNull();
    expect(resultado.aviso.nivel).toBe('ok');
  });

  it('recusa raiz salva que não é texto', () => {
    expect(() => lerEscolhaPastaDrive({ ...escolha, raizSalva: 42 })).toThrow(ContratoInvalidoError);
  });
});

describe('lerResultadoSondaDrive', () => {
  it('aceita cada estado da sonda', () => {
    for (const estado of ['aguardando', 'confirmada', 'semRetorno', 'rejeitada']) {
      expect(lerResultadoSondaDrive({ ...sondaValida, estado }).estado).toBe(estado);
    }
  });

  it('recusa estado desconhecido e aviso sem nível', () => {
    expect(() => lerResultadoSondaDrive({ ...sondaValida, estado: 'talvez' })).toThrow(ContratoInvalidoError);
    expect(() => lerResultadoSondaDrive({ ...sondaValida, aviso: { texto: 'x' } })).toThrow(ContratoInvalidoError);
  });

  it('aceita motivo de rejeição preenchido', () => {
    const resultado = lerResultadoSondaDrive({
      ...sondaValida,
      estado: 'rejeitada',
      motivoRejeicao: 'hash diferente',
    });
    expect(resultado.motivoRejeicao).toBe('hash diferente');
  });
});

describe('lerSondaAtivaDrive', () => {
  it('aceita id e instante ISO e recusa instante inválido', () => {
    expect(lerSondaAtivaDrive({ id: 'sonda-1', prazoLimiteUtc: '2026-12-20T12:10:00Z' }, 'sonda').id).toBe('sonda-1');
    expect(() => lerSondaAtivaDrive({ id: 'sonda-1', prazoLimiteUtc: 'ontem' }, 'sonda')).toThrow(ContratoInvalidoError);
    expect(() => lerSondaAtivaDrive({ prazoLimiteUtc: '2026-12-20T12:10:00Z' }, 'sonda')).toThrow(ContratoInvalidoError);
  });
});

describe('lerErroComando', () => {
  it('lê código e mensagem do Rust', () => {
    expect(lerErroComando({ codigo: 'raizNaoConfigurada', mensagem: 'Configure a pasta.' })).toEqual({
      codigo: 'raizNaoConfigurada',
      mensagem: 'Configure a pasta.',
    });
  });

  it('recusa código desconhecido e mensagem ausente', () => {
    expect(() => lerErroComando({ codigo: 'estourou', mensagem: 'x' })).toThrow(ContratoInvalidoError);
    expect(() => lerErroComando({ codigo: 'falha' })).toThrow(ContratoInvalidoError);
  });
});

describe('lerAvisoPagina', () => {
  it('aceita nível conhecido e recusa nível fora da lista', () => {
    expect(lerAvisoPagina({ nivel: 'atencao', texto: 'Sem sinal.' }, 'aviso')).toEqual({
      nivel: 'atencao',
      texto: 'Sem sinal.',
    });
    expect(() => lerAvisoPagina({ nivel: 'roxo', texto: 'x' }, 'aviso')).toThrow(ContratoInvalidoError);
  });
});
