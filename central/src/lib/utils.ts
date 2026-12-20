/** Junta classes ignorando valores falsos. Substitui a dependência de utilitários de classe. */
export function cn(...valores: Array<string | false | null | undefined>): string {
  return valores.filter((valor): valor is string => Boolean(valor)).join(' ');
}
