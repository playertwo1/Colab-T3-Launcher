import type { EstadoItem } from '../lib/contratos';
import { cn } from '../lib/utils';

export interface LinhaEstado {
  rotulo: string;
  valor: string;
  estado: EstadoItem;
  /** Texto extra abaixo do valor (origem, motivo, prazo). */
  detalhe?: string;
}

const CLASSE_ESTADO: Record<EstadoItem, string> = {
  ok: 'text-texto',
  atencao: 'text-atencao',
  erro: 'text-erro',
  andamento: 'text-andamento',
  desconhecido: 'text-texto-suave',
};

/** Lista de rótulo e valor com o estado escrito no texto, não só na cor. */
export function ListaEstado({ linhas, className }: { linhas: LinhaEstado[]; className?: string }) {
  return (
    <dl className={cn('grid gap-3 md:grid-cols-2', className)}>
      {linhas.map((linha) => (
        <div key={linha.rotulo} className="rounded-lg border border-borda bg-superficie p-4">
          <dt className="text-sm text-texto-suave">{linha.rotulo}</dt>
          <dd className={cn('mt-1 break-words text-base font-medium', CLASSE_ESTADO[linha.estado])}>{linha.valor}</dd>
          {linha.detalhe && <dd className="mt-1 break-words text-sm text-texto-suave">{linha.detalhe}</dd>}
        </div>
      ))}
    </dl>
  );
}
