import { describe, expect, it } from 'vitest';
import type { PerfisVm, SituacaoControleVm } from '../lib/contratos-controle-vm';
import { criarOperadorCompat, tarefaCarregarAbertura } from './controle-operacao-compat';
import {
  ESTADO_INICIAL_COMPATIBILIDADE,
  reduzirCompatibilidade,
  type AcaoCompat,
  type EstadoCompatibilidade,
} from './estado-compatibilidade';

const situacao: SituacaoControleVm = {
  versaoContrato: 1,
  launcherDisponivel: true,
  operacao: null,
  fase: 'Aguardando ação',
  linhas: ['[Status] pronta'],
  status: null,
  sessaoAtivaConhecida: false,
  resumo: 'Sem sessão',
  nivelResumo: 'desconhecido',
  aviso: null,
};

const perfisVm: PerfisVm = {
  versaoContrato: 1,
  perfis: [1, 2, 3, 4, 5, 6, 7].map((indice) => ({
    indice,
    nome: `Perfil ${indice}`,
    gpu: 'L4',
    modelo: 'm',
    vramMinimaMib: 21500,
    contexto: 4096,
    resumo: 'r',
  })),
};

/** Monta o operador ligado a um redutor real: o teste vê o estado que a página veria. */
function montar() {
  const acoes: AcaoCompat[] = [];
  let estado: EstadoCompatibilidade = ESTADO_INICIAL_COMPATIBILIDADE;
  const operador = criarOperadorCompat(
    (acao) => {
      acoes.push(acao);
      estado = reduzirCompatibilidade(estado, acao);
    },
    () => 'Não foi possível concluir.',
  );
  return { operador, acoes, estado: () => estado };
}

describe('abertura da Compatibilidade', () => {
  it('situação e perfis chegam numa só operação e a operação termina (sem "Lendo…" preso)', async () => {
    const { operador, estado } = montar();

    const aceita = await operador.operar(
      { tipo: 'situacao' },
      tarefaCarregarAbertura({ situacao: async () => situacao, perfis: async () => perfisVm }),
    );

    expect(aceita).toBe(true);
    expect(estado().situacao).toEqual(situacao);
    expect(estado().perfis).toHaveLength(7);
    expect(estado().perfilIndice).toBe(1);
    expect(estado().operacao).toBeNull();
    expect(estado().fase).toBe('Aguardando ação');
  });

  it('a trava recusa a segunda intenção seguida e não deixa estado pendurado', async () => {
    const { operador, estado } = montar();
    let liberar: () => void = () => undefined;
    const emCurso = new Promise<void>((resolver) => {
      liberar = resolver;
    });

    const primeira = operador.operar(
      { tipo: 'situacao' },
      async () => {
        await emCurso;
        return [{ tipo: 'situacaoLida', situacao }];
      },
    );
    // Como o efeito antigo fazia: a segunda intenção sai enquanto a primeira ainda roda.
    const segunda = await operador.operar(
      { tipo: 'perfis' },
      async () => [{ tipo: 'perfisLidos', perfis: perfisVm.perfis }],
    );
    liberar();
    await primeira;

    expect(segunda).toBe(false);
    expect(estado().operacao).toBeNull();
    expect(estado().perfis).toHaveLength(0); // a recusada não lê nada: por isso a abertura usa uma operação só
  });

  it('a carga de abertura não deixa duas intenções concorrentes: a página chama uma vez', async () => {
    const { operador, acoes } = montar();
    let chamadas = 0;
    const tarefa = tarefaCarregarAbertura({
      situacao: async () => {
        chamadas += 1;
        return situacao;
      },
      perfis: async () => {
        chamadas += 1;
        return perfisVm;
      },
    });

    const primeira = operador.operar({ tipo: 'situacao' }, tarefa);
    const segunda = await operador.operar({ tipo: 'perfis' }, tarefa);
    await primeira;

    expect(segunda).toBe(false);
    expect(chamadas).toBe(2); // situação e perfis, de uma única operação
    expect(acoes.filter((acao) => acao.tipo === 'iniciou')).toHaveLength(1);
  });
});

describe('operações que não limpam o estado por conta própria', () => {
  it('situacaoLida termina e libera a operação (antes ficava em "Lendo a situação")', async () => {
    const { operador, estado } = montar();
    await operador.operar({ tipo: 'situacao' }, async () => [{ tipo: 'situacaoLida', situacao }]);
    expect(estado().operacao).toBeNull();
  });

  it('configurar OpenCode (sem resultado) também termina', async () => {
    const { operador, estado } = montar();
    await operador.operar({ tipo: 'configurarOpencode' }, async () => []);
    expect(estado().operacao).toBeNull();
  });

  it('falha de uma leitura mostra o erro com a intenção e libera a página', async () => {
    const { operador, estado } = montar();
    await operador.operar({ tipo: 'perfis' }, async () => {
      throw new Error('Não foi possível ler os perfis de VM.');
    });
    expect(estado().operacao).toBeNull();
    expect(estado().erro).toEqual({
      mensagem: 'Não foi possível ler os perfis de VM.',
      intencao: { tipo: 'perfis' },
    });
  });

  it('uma intenção recusada pela trava não deixa rastro: nenhum "iniciou" extra', async () => {
    const { operador, acoes } = montar();
    let liberar: () => void = () => undefined;
    const primeira = operador.operar({ tipo: 'status' }, () => new Promise((resolver) => {
      liberar = () => resolver([]);
    }));
    const recusada = await operador.operar({ tipo: 'parar' }, async () => []);
    liberar();
    await primeira;

    expect(recusada).toBe(false);
    expect(acoes.filter((acao) => acao.tipo === 'iniciou')).toEqual([{ tipo: 'iniciou', intencao: { tipo: 'status' } }]);
  });
});

describe('reserva iniciada', () => {
  it('a resposta de vm_iniciar não trava a página depois do término', async () => {
    const { operador, estado } = montar();
    await operador.operar({ tipo: 'iniciar' }, async () => [
      { tipo: 'reservaIniciada', operacao: { versaoContrato: 1, idOperacao: 'op-1' }, perfil: 2 },
    ]);
    // A reserva segue em andamento: a página fica ocupada até o evento de término.
    expect(estado().operacaoVm?.idOperacao).toBe('op-1');
    expect(estado().operacao).toBeNull();
  });
});

