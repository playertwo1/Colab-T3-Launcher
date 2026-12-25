// Regras e snippets puros da página OpenCode e T3 Code (sem React nem WebView).

import type { SondaPorta } from '../lib/contratos-controle-vm';

export const ENDPOINT_LOCAL_PADRAO = 'http://127.0.0.1:18100/v1';
export const MODELO_PADRAO_MVP = 'gemma4:26b-a4b-it-q4_K_M';

export const SNIPPET_OPENCODE_JSON = JSON.stringify(
  {
    provider: {
      ollama: {
        npm: '@ai-sdk/openai-compatible',
        name: 'Ollama (Colab)',
        options: {
          baseURL: ENDPOINT_LOCAL_PADRAO,
          apiKey: 'ollama',
        },
        models: {
          [MODELO_PADRAO_MVP]: {
            name: 'Gemma 4 26B Q4 / L4 (32K)',
            limit: {
              context: 32768,
              output: 8192,
            },
          },
        },
      },
    },
  },
  null,
  2,
);

export const COMANDO_LISTAR_MODELOS = 'opencode models';
export const COMANDO_TESTAR_OPENCODE = `opencode run -m ollama/${MODELO_PADRAO_MVP} "Responda apenas: Gemma conectado."`;

export function modeloPreferidoDaSonda(sonda: SondaPorta | null): string {
  if (sonda && sonda.modelos.includes(MODELO_PADRAO_MVP)) {
    return MODELO_PADRAO_MVP;
  }
  return sonda?.modelos[0] ?? MODELO_PADRAO_MVP;
}

export function resumoDaPorta(sonda: SondaPorta | null): { nivel: 'ok' | 'atencao' | 'erro' | 'desconhecido'; rotulo: string } {
  if (sonda === null) {
    return { nivel: 'desconhecido', rotulo: 'Ainda não testada' };
  }
  if (sonda.portaAberta && sonda.apiRespondendo) {
    return {
      nivel: 'ok',
      rotulo: sonda.latenciaMs !== null ? `Aberta · ${sonda.latenciaMs} ms` : 'Aberta e respondendo',
    };
  }
  if (sonda.portaAberta) {
    return { nivel: 'atencao', rotulo: 'Porta aberta (API sem resposta)' };
  }
  return { nivel: 'erro', rotulo: `Porta ${sonda.porta} fechada` };
}
