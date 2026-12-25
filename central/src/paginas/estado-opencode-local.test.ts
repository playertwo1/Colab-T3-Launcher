import { describe, expect, it } from 'vitest';
import {
  ENDPOINT_LOCAL_PADRAO,
  MODELO_PADRAO_MVP,
  SNIPPET_OPENCODE_JSON,
  modeloPreferidoDaSonda,
  resumoDaPorta,
} from './estado-opencode-local';

describe('estado-opencode-local', () => {
  it('expoe snippet JSON valido apontando para o endpoint local e Gemma 4 26B 32K', () => {
    const parsed = JSON.parse(SNIPPET_OPENCODE_JSON) as {
      provider: {
        ollama: {
          options: { baseURL: string };
          models: Record<string, { limit: { context: number; output: number } }>;
        };
      };
    };
    expect(parsed.provider.ollama.options.baseURL).toBe(ENDPOINT_LOCAL_PADRAO);
    expect(parsed.provider.ollama.models[MODELO_PADRAO_MVP]?.limit).toEqual({
      context: 32768,
      output: 8192,
    });
  });

  it('escolhe Gemma 4 26B quando disponivel na sonda e fallback seguro', () => {
    expect(modeloPreferidoDaSonda(null)).toBe(MODELO_PADRAO_MVP);
    expect(
      modeloPreferidoDaSonda({
        versaoContrato: 1,
        porta: 18100,
        endpointUrl: ENDPOINT_LOCAL_PADRAO,
        portaAberta: true,
        apiRespondendo: true,
        modelos: ['outro:modelo', MODELO_PADRAO_MVP],
        latenciaMs: 30,
        detalhe: 'ok',
      }),
    ).toBe(MODELO_PADRAO_MVP);
    expect(
      modeloPreferidoDaSonda({
        versaoContrato: 1,
        porta: 18100,
        endpointUrl: ENDPOINT_LOCAL_PADRAO,
        portaAberta: true,
        apiRespondendo: true,
        modelos: ['qwen3-coder:30b-a3b-q4_K_M'],
        latenciaMs: 30,
        detalhe: 'ok',
      }),
    ).toBe('qwen3-coder:30b-a3b-q4_K_M');
  });

  it('resume o estado da porta corretamente', () => {
    expect(resumoDaPorta(null)).toEqual({ nivel: 'desconhecido', rotulo: 'Ainda não testada' });
    expect(
      resumoDaPorta({
        versaoContrato: 1,
        porta: 18100,
        endpointUrl: ENDPOINT_LOCAL_PADRAO,
        portaAberta: true,
        apiRespondendo: true,
        modelos: [],
        latenciaMs: 18,
        detalhe: 'ok',
      }),
    ).toEqual({ nivel: 'ok', rotulo: 'Aberta · 18 ms' });
    expect(
      resumoDaPorta({
        versaoContrato: 1,
        porta: 18100,
        endpointUrl: ENDPOINT_LOCAL_PADRAO,
        portaAberta: true,
        apiRespondendo: false,
        modelos: [],
        latenciaMs: null,
        detalhe: 'http 500',
      }),
    ).toEqual({ nivel: 'atencao', rotulo: 'Porta aberta (API sem resposta)' });
    expect(
      resumoDaPorta({
        versaoContrato: 1,
        porta: 18100,
        endpointUrl: ENDPOINT_LOCAL_PADRAO,
        portaAberta: false,
        apiRespondendo: false,
        modelos: [],
        latenciaMs: null,
        detalhe: 'fechada',
      }),
    ).toEqual({ nivel: 'erro', rotulo: 'Porta 18100 fechada' });
  });
});
