import { CircleCheck, CircleX, Info, TriangleAlert, type LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { cn } from '../lib/utils';

export type NivelAviso = 'ok' | 'atencao' | 'erro' | 'info';

const APRESENTACAO: Record<NivelAviso, { icone: LucideIcon; cor: string; rotulo: string }> = {
  ok: { icone: CircleCheck, cor: 'border-ok/60 text-ok', rotulo: 'Concluído' },
  atencao: { icone: TriangleAlert, cor: 'border-atencao/60 text-atencao', rotulo: 'Atenção' },
  erro: { icone: CircleX, cor: 'border-erro/60 text-erro', rotulo: 'Erro' },
  info: { icone: Info, cor: 'border-borda text-texto-suave', rotulo: 'Informação' },
};

interface PropsAviso {
  nivel: NivelAviso;
  children: ReactNode;
  /** `alert` interrompe a leitura de tela (erros); `status` anuncia sem interromper. */
  papel?: 'alert' | 'status';
  className?: string;
}

/** Faixa de aviso. O ícone e o rótulo do nível garantem que a informação não depende da cor. */
export function Aviso({ nivel, children, papel = 'status', className }: PropsAviso) {
  const { icone: Icone, cor, rotulo } = APRESENTACAO[nivel];
  return (
    <div
      role={papel}
      className={cn('flex items-start gap-3 rounded-lg border bg-superficie p-4 text-sm', cor, className)}
    >
      <Icone aria-hidden="true" className="mt-0.5 size-4 shrink-0" />
      <div className="min-w-0 text-texto">
        <span className="sr-only">{rotulo}: </span>
        {children}
      </div>
    </div>
  );
}
