import { describe, expect, it } from 'vitest';
import type { EstadoPonteT3, InfoT3Code } from '../lib/contratos-t3code';
import {
  ESTADO_INICIAL_T3CODE,
  formasDeUso,
  motivoArgumentosIndisponivelT3,
  motivoTesteIndisponivelT3,
  podeCancelarT3,
  podeCopiarArgumentosT3,
  podeTestarT3,
  reduzirT3Code,
  SUBTITULO_T3_CODE,
  TEXTO_SEM_LAUNCHER_ARGUMENTOS,
  TEXTO_SEM_LAUNCHER_TESTE,
  TEXTO_TESTANDO_T3,
  type AcaoPaginaT3,
  type EstadoPaginaT3,
  type FormaUsoT3,
} from './estado-t3code';

const infoOk: InfoT3Code = {
  versaoContrato: 1,
  launcherEncontrado: true,
  comando: 'uv',
  argumentos: 'run --script "C:\\launcher\\central_mcp.py"',
  aviso: null,
};

const infoSemLauncher: InfoT3Code = {
  versaoContrato: 1,
  launcherEncontrado: false,
  comando: 'uv',
  argumentos: null,
  aviso: { nivel: 'atencao', texto: 'Pasta do launcher não encontrada. Não é possível localizar o arquivo central_mcp.py.' },
};

const estadoPainelAtivo: EstadoPonteT3 = {
  opencode: { situacao: 'recente', painelDisponivel: true },
};

/** Estado com a configuração lida e um teste em curso, como a página fica durante o clique. */
function comInfo(info: InfoT3Code = infoOk): EstadoPaginaT3 {
  return reduzirT3Code(ESTADO_INICIAL_T3CODE, { tipo: 'infoLida', info });
}

function aplicar(estado: EstadoPaginaT3, ...acoes: AcaoPaginaT3[]): EstadoPaginaT3 {
  return acoes.reduce(reduzirT3Code, estado);
}

function concluido(
  ferramentas: number,
  avisoPonte: string | null,
  estado: EstadoPonteT3 | null,
): AcaoPaginaT3 {
  return { tipo: 'testeConcluido', desfecho: { situacao: 'concluido', ferramentas, avisoPonte, estado } };
}

/** Os três estados das formas de uso, para comparar de uma vez. */
function estadosDasFormas(formas: FormaUsoT3[]) {
  return formas.map((forma) => forma.estado);
}

function formaDe(formas: FormaUsoT3[], id: FormaUsoT3['id']): FormaUsoT3 {
  const forma = formas.find((item) => item.id === id);
  if (!forma) {
    throw new Error(`forma ausente: ${id}`);
  }
  return forma;
}

describe('estado inicial', () => {
  it('nada é inventado antes do teste: tudo fica em "Ainda não verificado"', () => {
    const estado = ESTADO_INICIAL_T3CODE;

    expect(estado.resumo).toEqual({ texto: 'Ainda não verificado', estado: 'desconhecido' });
    expect(estado.ferramentas).toBeNull();
    expect(estado.formas).toHaveLength(3);
    expect(estado.formas.map((forma) => forma.valor)).toEqual([
      'Ainda não verificado',
      'Ainda não verificado',
      'Ainda não verificado',
    ]);
    expect(estadosDasFormas(estado.formas)).toEqual(['desconhecido', 'desconhecido', 'desconhecido']);
  });

  it('o rótulo do subtítulo e as três formas seguem o WPF', () => {
    expect(SUBTITULO_T3_CODE).toBe('Ligue os agentes do T3 Code às suas VMs');
    expect(ESTADO_INICIAL_T3CODE.formas.map((forma) => forma.rotulo)).toEqual([
      'Ver o estado',
      'Conversar com o OpenCode',
      'Tarefa por arquivo',
    ]);
  });

  it('o teste não pode rodar antes de a configuração ser lida', () => {
    expect(podeTestarT3(ESTADO_INICIAL_T3CODE)).toBe(false);
    expect(podeCancelarT3(ESTADO_INICIAL_T3CODE)).toBe(false);
  });
});

describe('launcher ausente', () => {
  it('desabilita o teste e a cópia dos argumentos com motivo, e a cópia do comando segue disponível', () => {
    const estado = comInfo(infoSemLauncher);

    expect(podeTestarT3(estado)).toBe(false);
    expect(motivoTesteIndisponivelT3(estado)).toBe(TEXTO_SEM_LAUNCHER_TESTE);
    expect(podeCopiarArgumentosT3(estado)).toBe(false);
    expect(motivoArgumentosIndisponivelT3(estado)).toBe(TEXTO_SEM_LAUNCHER_ARGUMENTOS);
  });

  it('com o launcher achado, o teste pode rodar e não há motivo', () => {
    const estado = comInfo();

    expect(podeTestarT3(estado)).toBe(true);
    expect(motivoTesteIndisponivelT3(estado)).toBeNull();
    expect(podeCopiarArgumentosT3(estado)).toBe(true);
    expect(motivoArgumentosIndisponivelT3(estado)).toBeNull();
  });

  it('enquanto a configuração não chega, o motivo diz que é preciso aguardar', () => {
    expect(motivoTesteIndisponivelT3(ESTADO_INICIAL_T3CODE)).toBe('Aguarde a leitura da configuração.');
  });
});

describe('sucesso com painel ativo', () => {
  it('mostra "Ponte respondeu com 6 ferramentas." em Ok e as três formas em Ok', () => {
    const estado = aplicar(
      comInfo(),
      { tipo: 'iniciou', operacao: 'testar' },
      concluido(6, null, estadoPainelAtivo),
      { tipo: 'terminou' },
    );

    expect(estado.aviso).toEqual({ nivel: 'ok', texto: 'Ponte respondeu com 6 ferramentas.' });
    expect(estado.resumo).toEqual({ texto: 'Ponte respondeu com 6 ferramentas', estado: 'ok' });
    expect(estado.ferramentas).toBe(6);
    expect(estado.erroTeste).toBeNull();
    expect(estadosDasFormas(estado.formas)).toEqual(['ok', 'ok', 'ok']);
  });

  it('"Conversar com o OpenCode" fica Ok com sinal recente e painel publicado', () => {
    const estado = aplicar(comInfo(), concluido(6, null, estadoPainelAtivo));

    expect(formaDe(estado.formas, 'conversarOpenCode')).toMatchObject({
      estado: 'ok',
      valor: 'Disponível. VM com sinal recente e painel privado publicado.',
    });
    expect(formaDe(estado.formas, 'verEstado').valor).toBe('Disponível neste PC pela pasta do Google Drive.');
    expect(formaDe(estado.formas, 'tarefaArquivo').valor).toBe(
      'Disponível. Você roda a célula "Executar tarefa do PC" no notebook.',
    );
  });
});

describe('sucesso com aviso e estado nulo', () => {
  it('mostra o aviso da ponte em Atenção e as três formas indisponíveis', () => {
    const estado = aplicar(comInfo(), concluido(6, 'Escolha a pasta do Google Drive.', null));

    expect(estado.aviso).toEqual({
      nivel: 'atencao',
      texto: 'Ponte respondeu com 6 ferramentas. Atenção: Escolha a pasta do Google Drive.',
    });
    expect(estado.resumo).toEqual({ texto: 'Ponte respondeu com 6 ferramentas (com aviso)', estado: 'atencao' });
    expect(estadosDasFormas(estado.formas)).toEqual(['atencao', 'atencao', 'atencao']);
    for (const forma of estado.formas) {
      expect(forma.valor).toBe('Indisponível. Configure a pasta do Google Drive na Central Colab.');
    }
  });
});

describe('OpenCode sem sinal ou sem painel deixa a conversa em Atenção', () => {
  it.each([
    ['recente', false, 'Indisponível. VM recente, mas sem painel privado publicado.'],
    ['sem_sinal_recente', true, 'Indisponível (sem sinal recente da VM).'],
    ['ausente', false, 'Indisponível (nenhuma sessão encontrada no Drive).'],
    ['encerrada', true, 'Indisponível (sessão encerrada).'],
    ['ilegivel', false, 'Indisponível (estado ilegível no Drive).'],
    ['outra', false, 'Indisponível (estado desconhecido).'],
  ])('situação %s, painel %s', (situacao, painel, texto) => {
    const estado = aplicar(
      comInfo(),
      concluido(1, null, { opencode: { situacao, painelDisponivel: painel } }),
    );

    expect(formaDe(estado.formas, 'conversarOpenCode')).toMatchObject({ estado: 'atencao', valor: texto });
    expect(formaDe(estado.formas, 'verEstado').estado).toBe('ok');
    expect(formaDe(estado.formas, 'tarefaArquivo').estado).toBe('ok');
  });

  it('sem o objeto opencode na resposta, a conversa fica em Atenção com o motivo', () => {
    const formas = formasDeUso({ opencode: null });

    expect(formaDe(formas, 'conversarOpenCode')).toMatchObject({
      estado: 'atencao',
      valor: 'Indisponível. Não há dados da VM do OpenCode.',
    });
  });

  it('a situação é comparada sem diferença de maiúsculas, como no WPF', () => {
    const formas = formasDeUso({ opencode: { situacao: 'RECENTE', painelDisponivel: true } });

    expect(formaDe(formas, 'conversarOpenCode').estado).toBe('ok');
  });
});

describe('falha do teste', () => {
  it('guarda a mensagem para "Tentar de novo" e marca o resumo como falha', () => {
    const estado = aplicar(
      comInfo(),
      { tipo: 'iniciou', operacao: 'testar' },
      { tipo: 'testeFalhou', mensagem: 'O programa uv não foi encontrado neste PC. Instale com: winget install astral-sh.uv' },
      { tipo: 'terminou' },
    );

    expect(estado.erroTeste).toBe('O programa uv não foi encontrado neste PC. Instale com: winget install astral-sh.uv');
    expect(estado.resumo).toEqual({ texto: 'Falha ao testar ponte', estado: 'erro' });
    expect(estado.aviso).toBeNull();
    expect(estado.ferramentas).toBeNull();
    for (const forma of estado.formas) {
      expect(forma).toMatchObject({ estado: 'desconhecido', valor: 'Desconhecido. O último teste falhou.' });
    }
  });

  it('"Tentar de novo" limpa o erro ao iniciar outro teste', () => {
    const falhou = aplicar(comInfo(), { tipo: 'testeFalhou', mensagem: 'Falhou.' });

    const novo = reduzirT3Code(falhou, { tipo: 'iniciou', operacao: 'testar' });

    expect(novo.erroTeste).toBeNull();
    expect(novo.operacao).toBe('testar');
  });

  it('o resultado de uma falha deixa de mostrar ferramentas de um teste anterior', () => {
    const estado = aplicar(comInfo(), concluido(6, null, estadoPainelAtivo), { tipo: 'testeFalhou', mensagem: 'x' });

    expect(estado.ferramentas).toBeNull();
  });

  it('erros de tempo esgotado, código de saída e JSON inválido chegam como texto da ponte', () => {
    const mensagens = [
      'O teste passou de 120 segundos e foi interrompido. Confira a conexão do uv e tente novamente.',
      'A ponte saiu com código 2. Confira se o uv e o arquivo central_mcp.py estão íntegros e tente novamente.',
      'A resposta da ponte não é um JSON válido. Atualize o arquivo central_mcp.py e tente novamente.',
    ];
    for (const mensagem of mensagens) {
      const estado = reduzirT3Code(comInfo(), { tipo: 'testeFalhou', mensagem });
      expect(estado.erroTeste).toBe(mensagem);
    }
  });
});

describe('clique duplo e cancelamento', () => {
  it('durante o teste, nada mais pode ser disparado e o cancelamento fica disponível', () => {
    const emCurso = reduzirT3Code(comInfo(), { tipo: 'iniciou', operacao: 'testar' });

    expect(podeTestarT3(emCurso)).toBe(false);
    expect(podeCancelarT3(emCurso)).toBe(true);
    expect(emCurso.aviso).toBeNull();
    // A página mostra o aviso de andamento enquanto `operacao` é 'testar'.
    expect(TEXTO_TESTANDO_T3).toBe('Testando a ponte local (limite de 120 segundos)...');
  });

  it('depois do término o teste volta a poder rodar', () => {
    const fim = aplicar(comInfo(), { tipo: 'iniciou', operacao: 'testar' }, { tipo: 'terminou' });

    expect(podeTestarT3(fim)).toBe(true);
    expect(podeCancelarT3(fim)).toBe(false);
  });

  it('cancelado não é erro: "Teste cancelado." em Atenção e as formas anteriores ficam', () => {
    const antes = aplicar(comInfo(), concluido(6, null, estadoPainelAtivo));

    const cancelado = reduzirT3Code(antes, { tipo: 'testeConcluido', desfecho: { situacao: 'cancelado' } });

    expect(cancelado.erroTeste).toBeNull();
    expect(cancelado.aviso).toEqual({ nivel: 'atencao', texto: 'Teste cancelado.' });
    expect(cancelado.resumo).toEqual({ texto: 'Teste cancelado', estado: 'atencao' });
    expect(cancelado.formas).toEqual(antes.formas);
    expect(cancelado.ferramentas).toBe(6);
  });

  it('cancelar um teste que nunca começou não muda o estado', () => {
    const estado = comInfo();

    expect(podeCancelarT3(estado)).toBe(false);
  });

  it('falha ao cancelar aparece como aviso de erro', () => {
    const estado = reduzirT3Code(comInfo(), { tipo: 'avisoErro', texto: 'Não foi possível cancelar o teste.' });

    expect(estado.aviso).toEqual({ nivel: 'erro', texto: 'Não foi possível cancelar o teste.' });
  });
});

describe('cópia de comando e argumentos', () => {
  it('copiar com sucesso mostra o aviso de confirmação', () => {
    const comando = reduzirT3Code(comInfo(), { tipo: 'copiou', alvo: 'comando' });
    const argumentos = reduzirT3Code(comInfo(), { tipo: 'copiou', alvo: 'argumentos' });

    expect(comando.aviso).toEqual({ nivel: 'ok', texto: 'Comando copiado para a área de transferência.' });
    expect(argumentos.aviso).toEqual({ nivel: 'ok', texto: 'Argumentos copiados para a área de transferência.' });
  });

  it('copiar que falha mostra o erro e manda copiar manualmente', () => {
    const comando = reduzirT3Code(comInfo(), { tipo: 'copiaFalhou', alvo: 'comando' });
    const argumentos = reduzirT3Code(comInfo(), { tipo: 'copiaFalhou', alvo: 'argumentos' });

    expect(comando.aviso).toEqual({
      nivel: 'erro',
      texto: 'Não foi possível copiar o comando. Selecione o texto e copie manualmente.',
    });
    expect(argumentos.aviso?.texto).toContain('copie manualmente');
    expect(argumentos.aviso?.nivel).toBe('erro');
  });

  it('copiar não altera o teste nem as formas', () => {
    const antes = aplicar(comInfo(), concluido(6, null, estadoPainelAtivo));

    const depois = reduzirT3Code(antes, { tipo: 'copiaFalhou', alvo: 'comando' });

    expect(depois.formas).toEqual(antes.formas);
    expect(depois.resumo).toEqual(antes.resumo);
  });
});

describe('configuração lida', () => {
  it('guarda o launcher e o aviso; falha ao ler vira erro com a mensagem', () => {
    const lido = reduzirT3Code(ESTADO_INICIAL_T3CODE, { tipo: 'infoLida', info: infoSemLauncher });
    const falhou = reduzirT3Code(ESTADO_INICIAL_T3CODE, { tipo: 'infoFalhou', mensagem: 'Sem resposta.' });

    expect(lido.info).toEqual(infoSemLauncher);
    expect(lido.erroInfo).toBeNull();
    expect(falhou.info).toBeNull();
    expect(falhou.erroInfo).toBe('Sem resposta.');
  });
});
