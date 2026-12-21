// Liga a simulação no navegador (`npm run dev` + `?demo=<cenario>`). Só este módulo importa o
// Tauri de simulação; `main.tsx` o carrega por import dinâmico, só em desenvolvimento.

import { emit } from '@tauri-apps/api/event';
import { mockIPC } from '@tauri-apps/api/mocks';
import { CENARIO_PADRAO, lerCenario, type Cenario } from './cenarios';
import { criarSimulacao } from './simulacao';

/** Liga a simulação de `invoke` e de eventos. Devolve o cenário usado. */
export function ativarModoDemonstracao(valor: string | null): Cenario {
  const pedido = lerCenario(valor);
  if (pedido === null) {
    console.warn(`[demo] Cenário desconhecido "${valor ?? ''}". Usando "${CENARIO_PADRAO}".`);
  }
  const cenario = pedido ?? CENARIO_PADRAO;

  const simulacao = criarSimulacao(cenario, {
    emitir: (evento, payload) => {
      void emit(evento, payload);
    },
    agendar: (acao, atrasoMs) => {
      window.setTimeout(acao, atrasoMs);
    },
    atrasar: (atrasoMs) => new Promise((resolver) => window.setTimeout(resolver, atrasoMs)),
  });

  mockIPC((comando, argumentos) => simulacao.responder(comando, argumentos as Record<string, unknown> | undefined), {
    shouldMockEvents: true,
  });
  simulacao.iniciar();
  document.title = `Central Colab (demonstração: ${cenario})`;
  return cenario;
}
