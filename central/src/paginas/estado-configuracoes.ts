// Regras puras do formulário de Configurações, separadas da página para serem testadas sem o WebView.

import type { AjustesUsuario, EntradaAjustes } from '../lib/contratos-ajustes';
import { formatarDecimalEntrada } from '../lib/formatacao';

/** Valores salvos, no formato dos campos de texto (vírgula decimal pt-BR). */
export function formularioDe(ajustes: AjustesUsuario): EntradaAjustes {
  return {
    notebookOpencode: ajustes.notebookOpencode ?? '',
    notebookMidia: ajustes.notebookMidia ?? '',
    alertasAtivos: ajustes.alertasAtivos,
    saldoMinimo: formatarDecimalEntrada(ajustes.saldoMinimo),
    taxaHorariaMaxima: formatarDecimalEntrada(ajustes.taxaHorariaMaxima),
    intervaloConsultaSegundos: String(ajustes.intervaloConsultaSegundos),
  };
}

/** `true` quando algum campo difere do que está salvo. Compara texto digitado com texto salvo. */
export function temAlteracaoPendente(formulario: EntradaAjustes, salvo: AjustesUsuario): boolean {
  const base = formularioDe(salvo);
  return (Object.keys(base) as Array<keyof EntradaAjustes>).some((campo) => formulario[campo] !== base[campo]);
}
