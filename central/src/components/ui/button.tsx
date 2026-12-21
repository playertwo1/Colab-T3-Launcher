import { Slot } from '@radix-ui/react-slot';
import type { ButtonHTMLAttributes, HTMLAttributes, Ref } from 'react';
import { cn } from '../../lib/utils';

type Variante = 'primario' | 'fantasma';

interface PropsBotao extends ButtonHTMLAttributes<HTMLButtonElement> {
  variante?: Variante;
  asChild?: boolean;
  /** React 19 entrega `ref` como prop: o diálogo precisa dele para pôr o foco no botão "Voltar". */
  ref?: Ref<HTMLButtonElement>;
}

const ESTILOS: Record<Variante, string> = {
  primario: 'border border-transparent bg-destaque text-fundo hover:brightness-110',
  fantasma: 'border border-borda bg-transparent text-texto hover:bg-superficie-elevada',
};

/** Botão no estilo shadcn/ui, escrito localmente. `asChild` usa o Slot do Radix. */
export function Botao({ variante = 'primario', asChild = false, className, type, ref, ...resto }: PropsBotao) {
  const classes = cn(
    'inline-flex items-center justify-center gap-2 rounded-md px-4 py-2 text-sm font-medium transition-colors',
    'disabled:cursor-not-allowed disabled:opacity-60',
    ESTILOS[variante],
    className,
  );

  if (asChild) {
    return <Slot ref={ref} className={classes} {...(resto as HTMLAttributes<HTMLElement>)} />;
  }
  return <button ref={ref} type={type ?? 'button'} className={classes} {...resto} />;
}
