import { useSyncExternalStore } from 'react';

/**
 * Lê uma consulta de mídia (ex.: `(prefers-reduced-motion: reduce)`) e acompanha mudanças.
 * Fora do navegador (testes), devolve `false`.
 */
export function usePreferenciaDeSistema(consulta: string): boolean {
  return useSyncExternalStore(
    (aoMudar) => {
      if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
        return () => undefined;
      }
      const lista = window.matchMedia(consulta);
      lista.addEventListener('change', aoMudar);
      return () => lista.removeEventListener('change', aoMudar);
    },
    () => (typeof window !== 'undefined' && typeof window.matchMedia === 'function'
      ? window.matchMedia(consulta).matches
      : false),
    () => false,
  );
}

/** `true` quando o Windows pede movimento reduzido (animações desligadas). */
export function usePreferenciaMovimentoReduzido(): boolean {
  return usePreferenciaDeSistema('(prefers-reduced-motion: reduce)');
}

/** `true` quando o alto contraste do Windows (cores forçadas) está ativo. */
export function usePreferenciaAltoContraste(): boolean {
  return usePreferenciaDeSistema('(forced-colors: active)');
}
