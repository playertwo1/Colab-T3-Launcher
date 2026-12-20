import { Slot } from '@radix-ui/react-slot';
import type { ButtonHTMLAttributes, HTMLAttributes } from 'react';
import { cn } from '../../lib/utils';

type Variante = 'primario' | 'fantasma';

interface PropsBotao extends ButtonHTMLAttributes<HTMLButtonElement> {
  variante?: Variante;
  asChild?: boolean;
}

const ESTILOS: Record<Variante, string> = {
  primario: 'bg-destaque text-fundo hover:brightness-110',
  fantasma: 'border border-borda bg-transparent text-texto hover:bg-superficie-elevada',
};

/** Botão no estilo shadcn/ui, escrito localmente. `asChild` usa o Slot do Radix. */
export function Botao({ variante = 'primario', asChild = false, className, type, ...resto }: PropsBotao) {
  const classes = cn(
    'inline-flex items-center justify-center gap-2 rounded-md px-4 py-2 text-sm font-medium transition-colors',
    'disabled:cursor-not-allowed disabled:opacity-60',
    ESTILOS[variante],
    className,
  );

  if (asChild) {
    return <Slot className={classes} {...(resto as HTMLAttributes<HTMLElement>)} />;
  }
  return <button type={type ?? 'button'} className={classes} {...resto} />;
}
