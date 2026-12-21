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

/** Tamanho em GB, MB, KB ou bytes, como `FormatarBytes` do WPF: `1,50 GB`, `512 bytes`. */
export function formatarBytesPtBr(bytes: number): string {
  const absoluto = Math.abs(bytes);
  const sinal = bytes < 0 ? '-' : '';
  const GB = 1024 * 1024 * 1024;
  const MB = 1024 * 1024;
  const KB = 1024;
  if (absoluto >= GB) {
    return `${sinal}${formatarNumeroPtBr(absoluto / GB, 2)} GB`;
  }
  if (absoluto >= MB) {
    return `${sinal}${formatarNumeroPtBr(absoluto / MB, 2)} MB`;
  }
  if (absoluto >= KB) {
    return `${sinal}${formatarNumeroPtBr(absoluto / KB, 1)} KB`;
  }
  return `${sinal}${formatarInteiroPtBr(absoluto)} bytes`;
}

/** Idade de uma leitura: `há menos de 1 min`, `há 5 min`, `há 2 h 5 min`, `há 3 d`. Instante no futuro conta como agora. */
export function formatarIdadePtBr(decorridoMs: number): string {
  const minutos = Math.floor(Math.max(0, decorridoMs) / 60_000);
  if (minutos < 1) {
    return 'há menos de 1 min';
  }
  if (minutos < 60) {
    return `há ${minutos} min`;
  }
  const horas = Math.floor(minutos / 60);
  if (horas < 24) {
    const resto = minutos % 60;
    return resto === 0 ? `há ${horas} h` : `há ${horas} h ${resto} min`;
  }
  return `há ${Math.floor(horas / 24)} d`;
}

/** Tempo decorrido como relógio: `00:07`, `12:30`, `1:02:03` (a partir de uma hora). */
export function formatarDuracaoRelogio(decorridoMs: number): string {
  const total = Math.floor(Math.max(0, decorridoMs) / 1000);
  const segundos = total % 60;
  const minutos = Math.floor(total / 60) % 60;
  const horas = Math.floor(total / 3600);
  const doisDigitos = (valor: number): string => String(valor).padStart(2, '0');
  return horas > 0
    ? `${horas}:${doisDigitos(minutos)}:${doisDigitos(segundos)}`
    : `${doisDigitos(minutos)}:${doisDigitos(segundos)}`;
}
