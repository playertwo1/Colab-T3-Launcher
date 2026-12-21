// Operador da página Compatibilidade: uma chamada ao Rust por vez, com trava síncrona. Toda
// operação termina com `terminou` (mesmo quando o resultado não limpa a operação), para que
// nenhum estado de "Lendo…" fique preso. Uma intenção recusada pela trava devolve `false` e não
// deixa rastro no estado: quem está em curso é que responde por ele.

import type { PerfisVm, SituacaoControleVm } from '../lib/contratos-controle-vm';
import { ErroComando } from '../lib/comando';
import type { AcaoCompat, IntencaoCompat } from './estado-compatibilidade';

export type DespacharCompat = (acao: AcaoCompat) => void;

export interface OperadorCompat {
  /** `false` quando a trava recusou a intenção (outra operação em curso). */
  operar(intencao: IntencaoCompat, tarefa: () => Promise<AcaoCompat[]>): Promise<boolean>;
}

export function criarOperadorCompat(
  despachar: DespacharCompat,
  mensagemPadrao: (intencao: IntencaoCompat) => string,
): OperadorCompat {
  let ocupado = false;
  return {
    async operar(intencao, tarefa) {
      if (ocupado) {
        return false;
      }
      ocupado = true;
      despachar({ tipo: 'iniciou', intencao });
      try {
        for (const acao of await tarefa()) {
          despachar(acao);
        }
      } catch (erro: unknown) {
        const mensagem = erro instanceof ErroComando || erro instanceof Error ? erro.message : mensagemPadrao(intencao);
        despachar({ tipo: 'erro', erro: { mensagem, intencao } });
      } finally {
        ocupado = false;
        despachar({ tipo: 'terminou' });
      }
      return true;
    },
  };
}

/** Leituras da abertura, injetadas: o teste simula o Rust. */
export interface LeiturasAbertura {
  situacao(): Promise<SituacaoControleVm>;
  perfis(): Promise<PerfisVm>;
}

/**
 * Carga inicial: situação e perfis numa só operação, em sequência. Nunca duas operações
 * concorrentes, que a trava descartaria em silêncio.
 */
export function tarefaCarregarAbertura(leituras: LeiturasAbertura): () => Promise<AcaoCompat[]> {
  return async () => {
    const situacao = await leituras.situacao();
    const perfis = await leituras.perfis();
    return [
      { tipo: 'situacaoLida', situacao },
      { tipo: 'perfisLidos', perfis: perfis.perfis },
    ];
  };
}
