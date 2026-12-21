import * as RadixDialog from '@radix-ui/react-dialog';
import { useRef, type ReactNode } from 'react';
import { Botao } from './ui/button';

export interface AcaoDialogo {
  rotulo: string;
  onAcionar: () => void;
  variante?: 'primario' | 'fantasma';
  /** A ação de "Voltar": recebe o foco ao abrir, para que Enter não confirme uma ação irreversível. */
  cancelar?: boolean;
}

interface PropsDialogo {
  aberto: boolean;
  titulo: string;
  /** Texto explicativo (lido por leitor de tela como descrição do diálogo). */
  descricao: ReactNode;
  acoes: AcaoDialogo[];
  /** Esc e clique fora chamam aqui: a página decide o que "Voltar" significa. */
  aoFechar: () => void;
  /** Enquanto houver operação em curso, os botões ficam travados e Esc é ignorado. */
  ocupado?: boolean;
}

/**
 * Diálogo modal (Radix): foco preso dentro dele, Esc fecha, rótulos ligados ao título e à descrição.
 * Sem animação própria, então a preferência de movimento reduzido já é respeitada.
 */
export function Dialogo({ aberto, titulo, descricao, acoes, aoFechar, ocupado = false }: PropsDialogo) {
  const botaoCancelar = useRef<HTMLButtonElement>(null);

  return (
    <RadixDialog.Root
      open={aberto}
      onOpenChange={(proximo) => {
        if (!proximo && !ocupado) {
          aoFechar();
        }
      }}
    >
      <RadixDialog.Portal>
        <RadixDialog.Overlay className="fixed inset-0 z-40 bg-black/60" />
        <RadixDialog.Content
          className="fixed top-1/2 left-1/2 z-50 w-[min(92vw,32rem)] -translate-x-1/2 -translate-y-1/2 space-y-4 rounded-lg border border-borda bg-superficie p-6 text-texto shadow-xl outline-none"
          onOpenAutoFocus={(evento) => {
            if (botaoCancelar.current) {
              evento.preventDefault();
              botaoCancelar.current.focus();
            }
          }}
        >
          <RadixDialog.Title className="text-lg font-semibold">{titulo}</RadixDialog.Title>
          <RadixDialog.Description asChild>
            <div className="text-sm whitespace-pre-line text-texto-suave">{descricao}</div>
          </RadixDialog.Description>
          <div className="flex flex-wrap justify-end gap-3">
            {acoes.map((acao) => (
              <Botao
                key={acao.rotulo}
                variante={acao.variante ?? 'primario'}
                disabled={ocupado}
                ref={acao.cancelar ? botaoCancelar : undefined}
                onClick={acao.onAcionar}
                aria-busy={ocupado || undefined}
              >
                {acao.rotulo}
              </Botao>
            ))}
          </div>
        </RadixDialog.Content>
      </RadixDialog.Portal>
    </RadixDialog.Root>
  );
}
