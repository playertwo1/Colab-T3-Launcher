import { Botao } from './ui/button';

interface PropsErroAcao {
  titulo: string;
  mensagem: string;
  ocupado: boolean;
  onTentar: () => void;
}

/** Erro de uma ação, anunciado de imediato (`role="alert"`) com "Tentar de novo". */
export function ErroAcao({ titulo, mensagem, ocupado, onTentar }: PropsErroAcao) {
  return (
    <div role="alert" className="space-y-3 rounded-lg border border-erro/60 bg-superficie p-4">
      <p className="font-medium text-erro">{titulo}</p>
      <p className="text-sm text-texto-suave">{mensagem}</p>
      <Botao variante="fantasma" disabled={ocupado} onClick={onTentar}>
        Tentar de novo
      </Botao>
    </div>
  );
}
