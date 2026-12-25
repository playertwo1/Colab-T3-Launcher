import {
  Bot,
  Gauge,
  LayoutDashboard,
  Settings,
  Stethoscope,
  type LucideIcon,
} from 'lucide-react';

/**
 * Catálogo enxuto do MVP: foco na VM do Colab via WSL, túnel SSH local, consumo de UC e OpenCode/T3 Code.
 */
export interface PaginaCatalogo {
  slug: string;
  nome: string;
  icone: LucideIcon;
  migrada: boolean;
  grupo: 'principal' | 'rodape';
}

export const PAGINAS = [
  { slug: 'painel-vm', nome: 'Painel da VM', icone: LayoutDashboard, migrada: true, grupo: 'principal' },
  { slug: 'consumo', nome: 'Consumo (UC)', icone: Gauge, migrada: true, grupo: 'principal' },
  { slug: 'opencode-t3', nome: 'OpenCode e T3', icone: Bot, migrada: true, grupo: 'principal' },
  { slug: 'diagnostico', nome: 'Diagnóstico', icone: Stethoscope, migrada: true, grupo: 'rodape' },
  { slug: 'configuracoes', nome: 'Configurações', icone: Settings, migrada: true, grupo: 'rodape' },
] as const satisfies readonly PaginaCatalogo[];

export type SlugPagina = (typeof PAGINAS)[number]['slug'];

export const PAGINA_INICIAL: SlugPagina = 'painel-vm';

export function buscarPagina(slug: SlugPagina): PaginaCatalogo {
  const pagina = PAGINAS.find((item) => item.slug === slug);
  if (!pagina) {
    throw new Error(`Página desconhecida: ${slug}`);
  }
  return pagina;
}
