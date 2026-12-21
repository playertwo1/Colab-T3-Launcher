// Escolha pura do conteúdo de uma página pelo slug. O `App.tsx` mapeia o identificador para o
// componente; assim a regra fica testável sem renderizar React.

import type { SlugPagina } from './catalogo';

export type ConteudoPaginaId =
  | 'visao-geral'
  | 'sessao'
  | 'compatibilidade'
  | 'diagnostico'
  | 'consumo'
  | 'configuracoes'
  | 'google-drive'
  | 'opencode'
  | 'midia-av1'
  | 't3-code'
  | 'nao-migrada';

const CONTEUDO_POR_SLUG: Partial<Record<SlugPagina, ConteudoPaginaId>> = {
  'visao-geral': 'visao-geral',
  sessao: 'sessao',
  compatibilidade: 'compatibilidade',
  diagnostico: 'diagnostico',
  consumo: 'consumo',
  configuracoes: 'configuracoes',
  'google-drive': 'google-drive',
  opencode: 'opencode',
  'midia-av1': 'midia-av1',
  't3-code': 't3-code',
};

/** Páginas sem portagem (ou ainda não listadas acima) mostram o aviso de "use a versão WPF". */
export function conteudoDaPagina(slug: SlugPagina): ConteudoPaginaId {
  return CONTEUDO_POR_SLUG[slug] ?? 'nao-migrada';
}
