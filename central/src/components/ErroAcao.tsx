import type { ReactNode } from 'react';
import { Botao } from './ui/button';

interface PropsErroAcao {
  titulo: string;
  mensagem: string;
  /** Várias falhas de uma vez (ex.: uma por cartão): cada uma vira um item da lista, em vez de um parágrafo único. */
  itens?: string[];
  /** Orientação além da mensagem (ex.: o que fazer fora da Central). */
  orientacao?: string | null;
  ocupado: boolean;
  onTentar: () => void;
  /** Ação que resolve a causa, ao lado de "Tentar de novo" (ex.: "Escolher pasta manualmente"). */
  acaoExtra?: ReactNode;
}

/** Erro de uma ação, anunciado de imediato (`role="alert"`) com "Tentar de novo" e, se houver, a ação que resolve. */
export function ErroAcao({ titulo, mensagem, itens, orientacao, ocupado, onTentar, acaoExtra }: PropsErroAcao) {
  return (
    <div role="alert" className="space-y-3 rounded-lg border border-erro/60 bg-superficie p-4">
      <p className="font-medium text-erro">{titulo}</p>
      {mensagem !== '' && <p className="text-sm text-texto-suave">{mensagem}</p>}
      {itens && itens.length > 0 && (
        <ul className="list-disc space-y-1 pl-5 text-sm text-texto-suave">
          {itens.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
      )}
      {orientacao && <p className="text-sm">{orientacao}</p>}
      <div className="flex flex-wrap items-center gap-3">
        <Botao variante="fantasma" disabled={ocupado} onClick={onTentar}>
          Tentar de novo
        </Botao>
        {acaoExtra}
      </div>
    </div>
  );
}
