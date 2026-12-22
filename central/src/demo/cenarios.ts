// Cenários do modo de demonstração (`http://localhost:1420/?demo=<cenario>`). Só existe em
// desenvolvimento: o `main.tsx` importa este módulo apenas quando `import.meta.env.DEV` é verdadeiro.

export const CENARIOS = ['normal', 'vazio', 'erros', 'lento', 'fechamento', 'pastaErrada'] as const;
export type Cenario = (typeof CENARIOS)[number];

export const CENARIO_PADRAO: Cenario = 'normal';

/** Devolve o cenário pedido na URL, ou `null` se o valor não existir na lista. */
export function lerCenario(valor: string | null): Cenario | null {
  if (valor === null) {
    return null;
  }
  return (CENARIOS as readonly string[]).includes(valor) ? (valor as Cenario) : null;
}
