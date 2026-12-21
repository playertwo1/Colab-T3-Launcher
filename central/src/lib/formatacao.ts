// Números e datas em pt-BR, como o `ToString(CulturaPtBr)` do WPF.

const CULTURA = 'pt-BR';

/** Número com casas decimais fixas e separador de milhar: `1.234,50`. */
export function formatarNumeroPtBr(valor: number, casas = 2): string {
  return new Intl.NumberFormat(CULTURA, {
    minimumFractionDigits: casas,
    maximumFractionDigits: casas,
  }).format(valor);
}

/** Inteiro com separador de milhar: `1.234`. */
export function formatarInteiroPtBr(valor: number): string {
  return new Intl.NumberFormat(CULTURA, { maximumFractionDigits: 0 }).format(valor);
}

/** Valor para preencher campo de texto, como `0.##` do WPF: `4,2`, `4`, ou vazio sem valor. */
export function formatarDecimalEntrada(valor: number | null): string {
  if (valor === null) {
    return '';
  }
  return new Intl.NumberFormat(CULTURA, {
    minimumFractionDigits: 0,
    maximumFractionDigits: 2,
    useGrouping: false,
  }).format(valor);
}

/** Data e hora local no formato `dd/MM/yyyy HH:mm:ss`, como o WPF mostra a última leitura. */
export function formatarDataHoraPtBr(iso: string): string {
  const partes = new Intl.DateTimeFormat(CULTURA, {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hourCycle: 'h23',
  }).formatToParts(new Date(iso));
  const parte = (tipo: Intl.DateTimeFormatPartTypes): string =>
    partes.find((item) => item.type === tipo)?.value ?? '';
  return `${parte('day')}/${parte('month')}/${parte('year')} ${parte('hour')}:${parte('minute')}:${parte('second')}`;
}
