// Releitura automática das páginas de VM (OpenCode e Mídia), como `PaginaVmBase.cs`:
// um intervalo só enquanto a janela estiver visível. Ao voltar a ficar visível, lê na hora.
// Sem dependência de DOM: quem chama injeta visibilidade e temporizador (fácil de testar).

export const INTERVALO_RELEITURA_MS = 30_000;

export interface OpcoesReleitura {
  intervaloMs: number;
  /** `true` quando a página está visível (`document.visibilityState === 'visible'`). */
  visivel: () => boolean;
  /** Uma leitura. Chamada a cada tique e ao voltar a ficar visível. */
  aoLer: () => void;
  agendar: (aoTique: () => void, intervaloMs: number) => unknown;
  cancelar: (id: unknown) => void;
  /** Assina a mudança de visibilidade e devolve a função que cancela a assinatura. */
  observarVisibilidade: (aoMudar: () => void) => () => void;
}

/**
 * Liga a releitura periódica enquanto a página estiver visível. Devolve a função que para tudo
 * (tira o intervalo e a assinatura), usada na desmontagem da página.
 */
export function iniciarReleituraPeriodica(opcoes: OpcoesReleitura): () => void {
  let agendado = false;
  let id: unknown = null;

  const ligar = () => {
    if (agendado) {
      return;
    }
    agendado = true;
    id = opcoes.agendar(opcoes.aoLer, opcoes.intervaloMs);
  };

  const desligar = () => {
    if (!agendado) {
      return;
    }
    agendado = false;
    opcoes.cancelar(id);
    id = null;
  };

  const aoMudarVisibilidade = () => {
    if (opcoes.visivel()) {
      if (!agendado) {
        opcoes.aoLer();
        ligar();
      }
    } else {
      desligar();
    }
  };

  if (opcoes.visivel()) {
    ligar();
  }
  const soltar = opcoes.observarVisibilidade(aoMudarVisibilidade);

  return () => {
    soltar();
    desligar();
  };
}
