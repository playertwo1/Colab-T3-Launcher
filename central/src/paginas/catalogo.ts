import {
  Bot,
  Film,
  Gauge,
  HardDrive,
  LayoutDashboard,
  Layers,
  Settings,
  ShieldCheck,
  SquareTerminal,
  Stethoscope,
  type LucideIcon,
} from 'lucide-react';

/**
 * Mesmas páginas e a mesma ordem de `src/CentralColab.App/Paginas/CatalogoPaginas.cs`.
 * `migrada: false` mostra o aviso de "use a versão WPF" até a página ser portada.
 */
export interface PaginaCatalogo {
  slug: string;
  nome: string;
  icone: LucideIcon;
  migrada: boolean;
  grupo: 'principal' | 'rodape';
}

export const PAGINAS = [
  { slug: 'visao-geral', nome: 'Visão geral', icone: LayoutDashboard, migrada: false, grupo: 'principal' },
  { slug: 'sessao', nome: 'Sessão', icone: SquareTerminal, migrada: false, grupo: 'principal' },
  { slug: 'google-drive', nome: 'Google Drive', icone: HardDrive, migrada: false, grupo: 'principal' },
  { slug: 'consumo', nome: 'Consumo', icone: Gauge, migrada: false, grupo: 'principal' },
  { slug: 'opencode', nome: 'OpenCode', icone: Bot, migrada: false, grupo: 'principal' },
  { slug: 'midia-av1', nome: 'Mídia AV1', icone: Film, migrada: false, grupo: 'principal' },
  { slug: 't3-code', nome: 'T3 Code', icone: Layers, migrada: false, grupo: 'principal' },
  { slug: 'diagnostico', nome: 'Diagnóstico', icone: Stethoscope, migrada: true, grupo: 'principal' },
  { slug: 'compatibilidade', nome: 'Compatibilidade', icone: ShieldCheck, migrada: false, grupo: 'rodape' },
  { slug: 'configuracoes', nome: 'Configurações', icone: Settings, migrada: false, grupo: 'rodape' },
] as const satisfies readonly PaginaCatalogo[];

export type SlugPagina = (typeof PAGINAS)[number]['slug'];

export const PAGINA_INICIAL: SlugPagina = 'diagnostico';

export function buscarPagina(slug: SlugPagina): PaginaCatalogo {
  const pagina = PAGINAS.find((item) => item.slug === slug);
  if (!pagina) {
    throw new Error(`Página desconhecida: ${slug}`);
  }
  return pagina;
}
