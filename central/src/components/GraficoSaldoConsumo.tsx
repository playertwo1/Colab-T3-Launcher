import { CartesianGrid, Line, LineChart, ResponsiveContainer, Tooltip, XAxis, YAxis } from 'recharts';
import type { PontoSaldo } from '../lib/apresentacao-consumo';
import { formatarDataHoraPtBr, formatarNumeroPtBr } from '../lib/formatacao';
import { usePreferenciaMovimentoReduzido } from '../lib/preferencias';

interface PropsGrafico {
  pontos: PontoSaldo[];
  /** Frase de resumo para leitor de tela (o gráfico em si é só visual). */
  resumo: string;
}

const formatoHora = new Intl.DateTimeFormat('pt-BR', { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' });

/** Saldo de UC ao longo do tempo, lido do histórico. Tem alternativa textual logo abaixo. */
export function GraficoSaldoConsumo({ pontos, resumo }: PropsGrafico) {
  const movimentoReduzido = usePreferenciaMovimentoReduzido();
  return (
    <figure className="m-0">
      <div role="img" aria-label={`Gráfico do saldo ao longo do tempo. ${resumo}`} className="h-64 w-full min-w-0">
        <ResponsiveContainer width="100%" height="100%">
          <LineChart data={pontos} margin={{ top: 8, right: 16, bottom: 8, left: 4 }}>
            <CartesianGrid stroke="var(--color-borda)" strokeDasharray="3 3" />
            <XAxis
              dataKey="instante"
              type="number"
              domain={['dataMin', 'dataMax']}
              tickFormatter={(valor: number) => formatoHora.format(valor)}
              stroke="var(--color-texto-suave)"
              tick={{ fill: 'var(--color-texto-suave)', fontSize: 12 }}
            />
            <YAxis
              tickFormatter={(valor: number) => formatarNumeroPtBr(valor, 0)}
              stroke="var(--color-texto-suave)"
              tick={{ fill: 'var(--color-texto-suave)', fontSize: 12 }}
              width={72}
            />
            <Tooltip
              formatter={(valor) => [`${formatarNumeroPtBr(Number(valor))} UC`, 'Saldo']}
              labelFormatter={(rotulo) => formatarDataHoraPtBr(new Date(Number(rotulo)).toISOString())}
              contentStyle={{
                background: 'var(--color-superficie-elevada)',
                border: '1px solid var(--color-borda)',
                color: 'var(--color-texto)',
              }}
            />
            <Line
              type="monotone"
              dataKey="saldo"
              name="Saldo"
              stroke="var(--color-destaque)"
              strokeWidth={2}
              dot={pontos.length <= 60}
              isAnimationActive={!movimentoReduzido}
            />
          </LineChart>
        </ResponsiveContainer>
      </div>
      <figcaption className="sr-only">{resumo}</figcaption>
    </figure>
  );
}
