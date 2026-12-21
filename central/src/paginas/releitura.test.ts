import { describe, expect, it, vi } from 'vitest';
import { INTERVALO_RELEITURA_MS, iniciarReleituraPeriodica } from './releitura';

/** Relógio e visibilidade falsos: o teste controla quando o tique e a mudança acontecem. */
function montar(visivelInicial: boolean) {
  let visivel = visivelInicial;
  const tiques: Array<{ id: number; aoTique: () => void; intervaloMs: number }> = [];
  const cancelados: unknown[] = [];
  let proximoId = 1;
  let ouvinte: (() => void) | null = null;
  let desassinou = 0;

  const aoLer = vi.fn();
  const parar = iniciarReleituraPeriodica({
    intervaloMs: INTERVALO_RELEITURA_MS,
    visivel: () => visivel,
    aoLer,
    agendar: (aoTique, intervaloMs) => {
      const id = proximoId++;
      tiques.push({ id, aoTique, intervaloMs });
      return id;
    },
    cancelar: (id) => {
      cancelados.push(id);
    },
    observarVisibilidade: (aoMudar) => {
      ouvinte = aoMudar;
      return () => {
        desassinou += 1;
        ouvinte = null;
      };
    },
  });

  const mudarVisibilidade = (novo: boolean) => {
    visivel = novo;
    ouvinte?.();
  };
  const disparar = () => {
    const ativo = tiques.at(-1);
    ativo?.aoTique();
  };

  return { aoLer, parar, tiques, cancelados, mudarVisibilidade, disparar, desassinou: () => desassinou };
}

describe('iniciarReleituraPeriodica', () => {
  it('agenda o intervalo de 30 s quando a janela começa visível', () => {
    const r = montar(true);

    expect(r.tiques).toHaveLength(1);
    expect(r.tiques[0]?.intervaloMs).toBe(30_000);
    expect(r.aoLer).not.toHaveBeenCalled();
  });

  it('cada tique chama uma leitura', () => {
    const r = montar(true);

    r.disparar();
    r.disparar();

    expect(r.aoLer).toHaveBeenCalledTimes(2);
  });

  it('não agenda nada quando começa oculta', () => {
    const r = montar(false);

    expect(r.tiques).toHaveLength(0);
  });

  it('ao ficar oculta cancela o intervalo; ao voltar lê na hora e reagenda', () => {
    const r = montar(true);

    r.mudarVisibilidade(false);
    expect(r.cancelados).toEqual([1]);

    r.mudarVisibilidade(true);
    expect(r.aoLer).toHaveBeenCalledTimes(1);
    expect(r.tiques).toHaveLength(2);
  });

  it('visibilidade repetida não duplica o intervalo nem a leitura imediata', () => {
    const r = montar(true);

    r.mudarVisibilidade(true);
    r.mudarVisibilidade(true);

    expect(r.tiques).toHaveLength(1);
    expect(r.aoLer).not.toHaveBeenCalled();
  });

  it('parar() cancela o intervalo e solta a assinatura', () => {
    const r = montar(true);

    r.parar();

    expect(r.cancelados).toEqual([1]);
    expect(r.desassinou()).toBe(1);
  });

  it('parar() com a página oculta não cancela nada que não existe', () => {
    const r = montar(false);

    r.parar();

    expect(r.cancelados).toHaveLength(0);
  });
});
