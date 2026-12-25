// Escolha pura do conteúdo de uma página pelo slug. O `App.tsx` mapeia o identificador para o
// componente; assim a regra fica testável sem renderizar React.

import type { SlugPagina } from './catalogo';

export type ConteudoPaginaId =
  | 'painel-vm'
  | 'consumo'
  | 'opencode-t3'
  | 'diagnostico'
  | 'configuracoes';

const CONTEUDO_POR_SLUG: Record<SlugPagina, ConteudoPaginaId> = {
  'painel-vm': 'painel-vm',
  consumo: 'consumo',
  'opencode-t3': 'opencode-t3',
  diagnostico: 'diagnostico',
  configuracoes: 'configuracoes',
};

export function conteudoDaPagina(slug: SlugPagina): ConteudoPaginaId {
  return CONTEUDO_POR_SLUG[slug];
}
