import { invoke } from '@tauri-apps/api/core';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ResultadoSondaDrive, SituacaoDrive } from '../lib/contratos-drive';
import {
  candidataEmUso,
  chaveAcaoDrive,
  detalheRaizDrive,
  ESTADO_INICIAL_DRIVE,
  escolherPastaERelerDrive,
  motivoSemRaiz,
  oferecerEscolherPasta,
  origemRaiz,
  pastaApresentada,
  podeAbrirPasta,
  podeEmitirSonda,
  podeVerificarSonda,
  reduzirDrive,
  sondaApresentada,
  textoDetalheCandidata,
  textoUltimoSync,
  usarCandidataERelerDrive,
  type EstadoPaginaDrive,
} from './estado-google-drive';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const invokeFalso = vi.mocked(invoke);

const situacaoSemRaiz: SituacaoDrive = {
  versaoContrato: 1,
  raizSalva: null,
  cliente: { instalacao: 'instalado', execucao: 'emExecucao', nivel: 'ok', detalhe: 'Instalado e aberto neste PC.' },
  raiz: {
    raizEfetiva: null,
    escolhaUsuarioPrevaleceu: false,
    raizEscolhidaAusente: false,
    nivel: 'atencao',
    detalhe: 'Nenhuma pasta Meu Drive acessível encontrada.',
    raizSugerida: null,
  },
  candidatas: [
    { caminho: 'D:\\Meu Drive', origem: 'Unidade D', acessivel: true, tempoEsgotado: false, detalhe: null },
    { caminho: 'E:\\Drive', origem: 'Unidade E', acessivel: false, tempoEsgotado: true, detalhe: null },
  ],
  ultimoSync: null,
  sonda: null,
  resultadoSonda: null,
  pastas: [],
  aviso: { nivel: 'atencao', texto: 'Nenhuma pasta Meu Drive encontrada.' },
};

const situacaoComRaiz: SituacaoDrive = {
  ...situacaoSemRaiz,
  raizSalva: 'D:\\Meu Drive',
  raiz: {
    raizEfetiva: 'D:\\Meu Drive',
    escolhaUsuarioPrevaleceu: true,
    raizEscolhidaAusente: false,
    nivel: 'ok',
    detalhe: 'Pasta escolhida legível: D:\\Meu Drive',
    raizSugerida: null,
  },
  sonda: { id: 'sonda-1', prazoLimiteUtc: '2026-12-20T12:10:00Z' },
};

const resultadoConfirmada: ResultadoSondaDrive = {
  estado: 'confirmada',
  id: 'sonda-1',
  mensagem: 'ID e hash conferem.',
  motivoRejeicao: null,
  aviso: { nivel: 'ok', texto: 'Sonda confirmada.' },
};

function comEstado(parcial: Partial<EstadoPaginaDrive>): EstadoPaginaDrive {
  return { ...ESTADO_INICIAL_DRIVE, operacao: null, ...parcial };
}

beforeEach(() => {
  invokeFalso.mockReset();
});

describe('redutor da página Google Drive', () => {
  it('abre já em procura e sem situação', () => {
    expect(ESTADO_INICIAL_DRIVE.operacao).toBe('procurar');
    expect(ESTADO_INICIAL_DRIVE.situacao).toBeNull();
  });

  it('chave de operação distingue pasta e link', () => {
    expect(chaveAcaoDrive({ tipo: 'pasta', destino: 'midiaEstado' })).toBe('pasta:midiaEstado');
    expect(chaveAcaoDrive({ tipo: 'link', destino: 'meuDriveWeb' })).toBe('link:meuDriveWeb');
    expect(chaveAcaoDrive({ tipo: 'escolher' })).toBe('escolher');
  });

  it('falha ao procurar de novo mantém a situação anterior e expõe o erro', () => {
    const antes = comEstado({ situacao: situacaoComRaiz, sonda: situacaoComRaiz.sonda });
    const depois = reduzirDrive(antes, {
      tipo: 'erro',
      erro: { mensagem: 'Não foi possível verificar o Google Drive. Tente de novo.', acao: { tipo: 'procurar' } },
    });

    expect(depois.situacao).toBe(situacaoComRaiz);
    expect(depois.sonda?.id).toBe('sonda-1');
    expect(depois.erro?.acao).toEqual({ tipo: 'procurar' });
  });

  it('a situação nova limpa o erro e puxa o aviso e a sonda dela', () => {
    const proximo = reduzirDrive(
      comEstado({ erro: { mensagem: 'x', acao: { tipo: 'procurar' } } }),
      { tipo: 'situacao', situacao: situacaoComRaiz },
    );

    expect(proximo.erro).toBeNull();
    expect(proximo.aviso).toEqual(situacaoComRaiz.aviso);
    expect(proximo.sonda?.id).toBe('sonda-1');
  });

  it('o resultado da sonda é o da releitura: confirmação antiga não sobrevive', () => {
    const comResultado = comEstado({
      situacao: situacaoComRaiz,
      sonda: situacaoComRaiz.sonda,
      resultadoSonda: resultadoConfirmada,
    });
    const anterior: ResultadoSondaDrive = { ...resultadoConfirmada, estado: 'sessaoAnterior' };
    const semLeitura = reduzirDrive(comResultado, { tipo: 'situacao', situacao: situacaoComRaiz });
    const relida = reduzirDrive(comResultado, {
      tipo: 'situacao',
      situacao: { ...situacaoComRaiz, resultadoSonda: anterior },
    });

    expect(semLeitura.resultadoSonda).toBeNull();
    expect(relida.resultadoSonda).toBe(anterior);
  });

  it('falha ao emitir tira da tela a sonda anterior, já apagada', () => {
    const proximo = reduzirDrive(
      comEstado({ sonda: situacaoComRaiz.sonda, resultadoSonda: resultadoConfirmada }),
      { tipo: 'erro', erro: { mensagem: 'x', acao: { tipo: 'emitir' } } },
    );

    expect(proximo.sonda).toBeNull();
    expect(proximo.resultadoSonda).toBeNull();
  });

  it('emitir a sonda grava a nova e limpa a resposta anterior', () => {
    const proximo = reduzirDrive(
      comEstado({ situacao: situacaoComRaiz, resultadoSonda: resultadoConfirmada }),
      { tipo: 'sonda', sonda: { id: 'sonda-9', prazoLimiteUtc: '2026-12-20T12:30:00Z' } },
    );

    expect(proximo.sonda?.id).toBe('sonda-9');
    expect(proximo.resultadoSonda).toBeNull();
  });

  it('verificar a sonda põe o aviso da resposta na faixa', () => {
    const proximo = reduzirDrive(comEstado({ situacao: situacaoComRaiz, sonda: situacaoComRaiz.sonda }), {
      tipo: 'resultadoSonda',
      resultado: resultadoConfirmada,
    });

    expect(proximo.resultadoSonda).toBe(resultadoConfirmada);
    expect(proximo.aviso?.texto).toBe('Sonda confirmada.');
  });
});

describe('habilitação e motivos', () => {
  it('sem pasta efetiva, emitir a sonda fica desabilitado com o motivo do Rust', () => {
    const estado = comEstado({ situacao: situacaoSemRaiz });

    expect(podeEmitirSonda(estado)).toBe(false);
    expect(motivoSemRaiz(estado)).toBe(
      'Sem pasta Meu Drive legível: Nenhuma pasta Meu Drive acessível encontrada.',
    );
  });

  it('antes da primeira leitura o motivo pede para procurar a pasta', () => {
    expect(motivoSemRaiz(comEstado({}))).toContain('Procure a pasta Meu Drive');
  });

  it('com pasta efetiva a sonda pode ser emitida, mas só verificada depois de emitida', () => {
    const semSonda = comEstado({ situacao: { ...situacaoComRaiz, sonda: null }, sonda: null });
    const comSonda = comEstado({ situacao: situacaoComRaiz, sonda: situacaoComRaiz.sonda });

    expect(podeEmitirSonda(semSonda)).toBe(true);
    expect(podeVerificarSonda(semSonda)).toBe(false);
    expect(podeVerificarSonda(comSonda)).toBe(true);
  });

  it('pasta achada sozinha e não salva não libera botões que o Rust recusaria', () => {
    const naoSalva = comEstado({ situacao: { ...situacaoComRaiz, raizSalva: null } });

    expect(podeEmitirSonda(naoSalva)).toBe(false);
    expect(podeAbrirPasta(naoSalva)).toBe(false);
    expect(motivoSemRaiz(naoSalva)).toContain('ainda não salva');
  });

  it('operação em curso desabilita tudo que depende de operação', () => {
    const ocupado = comEstado({ situacao: situacaoComRaiz, sonda: situacaoComRaiz.sonda, operacao: 'emitir' });

    expect(podeEmitirSonda(ocupado)).toBe(false);
    expect(podeVerificarSonda(ocupado)).toBe(false);
  });
});

describe('pasta salva acima do Meu Drive', () => {
  const comSugestao: SituacaoDrive = {
    ...situacaoComRaiz,
    raizSalva: 'G:\\',
    raiz: { ...situacaoComRaiz.raiz, raizEfetiva: 'G:\\', nivel: 'atencao', raizSugerida: 'G:\\Meu Drive' },
  };

  it('a linha da raiz não repete a frase do aviso', () => {
    expect(detalheRaizDrive(comSugestao)).toBe('Escolhida manualmente (salva nos ajustes). Não é o Meu Drive.');
  });

  it('bloqueia abrir pasta e emitir sonda e diz qual pasta usar', () => {
    const estado = comEstado({ situacao: comSugestao });

    expect(podeAbrirPasta(estado)).toBe(false);
    expect(podeEmitirSonda(estado)).toBe(false);
    expect(motivoSemRaiz(estado)).toBe(
      'A pasta salva não é o Meu Drive. Use G:\\Meu Drive para liberar estes botões.',
    );
  });

  it('reconhece a pasta em uso sem diferenciar maiúsculas', () => {
    const estado = comEstado({ situacao: situacaoComRaiz });
    const [primeira, segunda] = situacaoComRaiz.candidatas;

    expect(candidataEmUso(estado, { ...primeira!, caminho: 'd:\\meu drive' })).toBe(true);
    expect(candidataEmUso(estado, segunda!)).toBe(false);
    expect(candidataEmUso(comEstado({}), primeira!)).toBe(false);
  });
});

describe('apresentação', () => {
  it('origem da raiz diz de onde ela veio', () => {
    expect(origemRaiz(situacaoComRaiz)).toBe('Escolhida manualmente (salva nos ajustes)');
    expect(origemRaiz({ ...situacaoComRaiz, raiz: { ...situacaoComRaiz.raiz, escolhaUsuarioPrevaleceu: false } })).toBe(
      'Encontrada automaticamente (não salva)',
    );
    expect(origemRaiz(situacaoSemRaiz)).toBe('Nenhuma pasta encontrada');
  });

  it('detalhe da raiz mostra a origem uma vez só, mesmo quando o Rust já a traz no detalhe', () => {
    const automatica = {
      ...situacaoComRaiz,
      raiz: {
        ...situacaoComRaiz.raiz,
        escolhaUsuarioPrevaleceu: false,
        detalhe: 'Encontrada automaticamente (não salva): D:\\Meu Drive',
      },
    };
    expect(detalheRaizDrive(automatica)).toBe('Encontrada automaticamente (não salva): D:\\Meu Drive');
    expect(detalheRaizDrive(situacaoComRaiz)).toBe(
      'Escolhida manualmente (salva nos ajustes). Pasta escolhida legível: D:\\Meu Drive',
    );
    // Sem pasta, o detalhe do Rust já diz "Nenhuma pasta…": a origem não repete a mesma frase.
    expect(detalheRaizDrive(situacaoSemRaiz)).toBe('Nenhuma pasta Meu Drive acessível encontrada.');
  });

  it('detalhe curto que só repete a origem não aparece duas vezes', () => {
    const automatica = {
      ...situacaoComRaiz,
      raiz: { ...situacaoComRaiz.raiz, escolhaUsuarioPrevaleceu: false, detalhe: 'Pasta encontrada automaticamente.' },
    };
    const manual = {
      ...situacaoComRaiz,
      raiz: { ...situacaoComRaiz.raiz, escolhaUsuarioPrevaleceu: true, detalhe: 'Pasta escolhida manualmente.' },
    };
    expect(detalheRaizDrive(automatica)).toBe('Encontrada automaticamente (não salva)');
    expect(detalheRaizDrive(manual)).toBe('Escolhida manualmente (salva nos ajustes)');
  });

  it('último sincronismo troca o nome do arquivo por texto de pessoa', () => {
    expect(textoUltimoSync('Sem registro ultimo-sync.json ainda.')).toBe('Ainda não há registro de sincronismo.');
    expect(textoUltimoSync('Arquivo ultimo-sync.json parcial ou inválido: x')).toBe('Registro de sincronismo parcial ou inválido: x');
    expect(textoUltimoSync('Último sincronismo há 12 min.')).toBe('Último sincronismo há 12 min.');
    expect(textoUltimoSync(null)).toBe('Ainda não há registro de sincronismo.');
    expect(textoUltimoSync('Falha em ultimo-sync.json agora')).not.toContain('.json');
  });

  it('candidata que esgotou o tempo mostra a mensagem própria', () => {
    expect(textoDetalheCandidata(situacaoSemRaiz.candidatas[1]!)).toBe('Tempo esgotado ao verificar.');
    expect(textoDetalheCandidata(situacaoSemRaiz.candidatas[0]!)).toBe('Unidade D • Acessível');
  });

  it('sonda sem pedido mostra Desconhecido e nunca confirmação', () => {
    expect(sondaApresentada(null, null)).toMatchObject({ rotulo: 'Desconhecido', nivel: 'desconhecido' });
  });

  it('sonda pendente mostra o prazo em pt-BR no fuso local', () => {
    const apresentada = sondaApresentada({ id: 'sonda-1', prazoLimiteUtc: '2026-12-20T12:10:00Z' }, null);

    expect(apresentada.rotulo).toBe('Aguardando resposta');
    expect(apresentada.detalhe).toMatch(/^Pedido sonda-1 gravado\. Prazo para a VM responder: \d{2}\/12\/2026 \d{2}:10:00\.$/);
  });

  it('sonda rejeitada mostra erro e o motivo', () => {
    const apresentada = sondaApresentada(
      { id: 'sonda-1', prazoLimiteUtc: '2026-12-20T12:10:00Z' },
      { ...resultadoConfirmada, estado: 'rejeitada', motivoRejeicao: 'hash diferente' },
    );

    expect(apresentada.nivel).toBe('erro');
    expect(apresentada.detalhe).toContain('Motivo: hash diferente.');
  });
});

describe('sessão anterior e estado das pastas', () => {
  it('sessão anterior não é confirmada e não mostra o prazo vencido', () => {
    const vista = sondaApresentada(situacaoComRaiz.sonda, {
      ...resultadoConfirmada,
      estado: 'sessaoAnterior',
      mensagem: 'Emita um novo pedido de sonda.',
    });

    expect(vista).toEqual({
      rotulo: 'Sessão anterior da VM',
      nivel: 'desconhecido',
      detalhe: 'Emita um novo pedido de sonda.',
    });
  });

  it('cada pasta mostra o rótulo; o motivo só fica visível quando é desconhecida ou erro', () => {
    const pastas: SituacaoDrive['pastas'] = [
      { destino: 'openCodeLogs', disponibilidade: 'disponivelLocalmente', detalhe: 'a' },
      { destino: 'midiaEstado', disponibilidade: 'desconhecida', detalhe: 'b' },
    ];

    expect(pastaApresentada(pastas, 'openCodeLogs')).toMatchObject({ rotulo: 'Encontrada', mostrarDetalhe: false });
    expect(pastaApresentada(pastas, 'midiaEstado')).toMatchObject({ rotulo: 'Desconhecida', mostrarDetalhe: true });
    expect(pastaApresentada(pastas, 'raiz')).toBeNull();
    expect(pastaApresentada(undefined, 'openCodeLogs')).toBeNull();
  });
});

describe('ações que chamam os comandos', () => {
  it('escolher pasta cancelada não grava nada e não relê', async () => {
    invokeFalso.mockResolvedValueOnce(null);

    const resultado = await escolherPastaERelerDrive();

    expect(resultado).toEqual({ tipo: 'cancelada' });
    expect(invokeFalso).toHaveBeenCalledTimes(1);
    expect(invokeFalso).toHaveBeenCalledWith('drive_escolher_pasta', {});
  });

  it('usar uma candidata salva pelo índice e relê a situação', async () => {
    const escolha = {
      versaoContrato: 1,
      raizSalva: 'D:\\Meu Drive',
      ultimoSync: null,
      sonda: null,
      aviso: { nivel: 'ok', texto: 'Salva.' },
    };
    invokeFalso.mockResolvedValueOnce(escolha).mockResolvedValueOnce(situacaoComRaiz);

    const resultado = await usarCandidataERelerDrive(1);

    expect(resultado.tipo).toBe('concluida');
    expect(invokeFalso).toHaveBeenNthCalledWith(1, 'drive_usar_candidata', { indice: 1 });
    expect(invokeFalso).toHaveBeenNthCalledWith(2, 'drive_procurar', {});
  });

  it('usar candidata com releitura falha devolve a escolha e o erro', async () => {
    invokeFalso
      .mockResolvedValueOnce({
        versaoContrato: 1,
        raizSalva: 'D:\\Meu Drive',
        ultimoSync: null,
        sonda: null,
        aviso: { nivel: 'ok', texto: 'Salva.' },
      })
      .mockRejectedValueOnce({ codigo: 'falha', mensagem: 'Drive ocupado.' });

    await expect(usarCandidataERelerDrive(0)).resolves.toMatchObject({ tipo: 'releituraFalhou' });
  });

  it('escolher pasta confirmada grava e relê a situação', async () => {
    const escolha = {
      versaoContrato: 1,
      raizSalva: 'D:\\Meu Drive',
      ultimoSync: null,
      sonda: null,
      aviso: { nivel: 'ok', texto: 'Pasta do Google Drive salva nos ajustes.' },
    };
    invokeFalso.mockResolvedValueOnce(escolha).mockResolvedValueOnce(situacaoComRaiz);

    const resultado = await escolherPastaERelerDrive();

    expect(resultado.tipo).toBe('concluida');
    expect(invokeFalso).toHaveBeenNthCalledWith(2, 'drive_procurar', {});
  });

  it('se a releitura falhar, a pasta salva continua registrada e o erro volta junto', async () => {
    const escolha = {
      versaoContrato: 1,
      raizSalva: 'D:\\Meu Drive',
      ultimoSync: null,
      sonda: null,
      aviso: { nivel: 'ok', texto: 'Salva.' },
    };
    invokeFalso
      .mockResolvedValueOnce(escolha)
      .mockRejectedValueOnce({ codigo: 'falha', mensagem: 'Drive ocupado.' });

    const resultado = await escolherPastaERelerDrive();

    expect(resultado.tipo).toBe('releituraFalhou');
    if (resultado.tipo === 'releituraFalhou') {
      expect(resultado.escolha.raizSalva).toBe('D:\\Meu Drive');
    }
  });
});

describe('oferecerEscolherPasta', () => {
  const erro = (tipo: 'procurar' | 'escolher') => ({ mensagem: 'Pasta do Google Drive não encontrada.', acao: { tipo } as const });

  it('erro sem pasta Meu Drive legível oferece "Escolher pasta manualmente"', () => {
    expect(oferecerEscolherPasta(comEstado({ situacao: null, erro: erro('procurar') }))).toBe(true);
    expect(oferecerEscolherPasta(comEstado({ situacao: situacaoSemRaiz, erro: erro('procurar') }))).toBe(true);
  });

  it('não oferece sem erro, com pasta legível ou quando a própria escolha falhou', () => {
    expect(oferecerEscolherPasta(comEstado({ situacao: null, erro: null }))).toBe(false);
    expect(oferecerEscolherPasta(comEstado({ situacao: situacaoComRaiz, erro: erro('procurar') }))).toBe(false);
    expect(oferecerEscolherPasta(comEstado({ situacao: situacaoSemRaiz, erro: erro('escolher') }))).toBe(false);
  });
});
