import { CircleCheck, CircleHelp, CircleX, LoaderCircle, TriangleAlert, type LucideIcon } from 'lucide-react';
import type { EstadoItem } from '../lib/contratos';
import { cn } from '../lib/utils';

interface Apresentacao {
  rotulo: string;
  icone: LucideIcon;
  cor: string;
}

const APRESENTACAO: Record<EstadoItem, Apresentacao> = {
  ok: { rotulo: 'Concluído', icone: CircleCheck, cor: 'text-ok' },
  atencao: { rotulo: 'Atenção', icone: TriangleAlert, cor: 'text-atencao' },
  erro: { rotulo: 'Erro', icone: CircleX, cor: 'text-erro' },
  andamento: { rotulo: 'Em andamento', icone: LoaderCircle, cor: 'text-andamento' },
  desconhecido: { rotulo: 'Ainda não verificado', icone: CircleHelp, cor: 'text-desconhecido' },
};

interface PropsEstadoIndicador {
  estado: EstadoItem;
  /** Texto alternativo quando o padrão não descreve a situação (ex.: "Indisponível nesta consulta"). */
  rotulo?: string;
  className?: string;
}

/** Estado com cor, ícone e texto. A informação nunca depende só da cor. */
export function EstadoIndicador({ estado, rotulo, className }: PropsEstadoIndicador) {
  const { rotulo: rotuloPadrao, icone: Icone, cor } = APRESENTACAO[estado];
  return (
    <span className={cn('inline-flex items-center gap-1.5 text-sm font-medium', cor, className)}>
      <Icone aria-hidden="true" className={cn('size-4 shrink-0', estado === 'andamento' && 'motion-safe:animate-spin')} />
      <span>{rotulo ?? rotuloPadrao}</span>
    </span>
  );
}
