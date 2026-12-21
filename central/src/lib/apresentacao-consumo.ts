// Textos e níveis da página de Consumo. Regras espelham `ConsumoViewModel` do WPF:
// os textos são os mesmos, e o que é medido, estimado ou antigo aparece escrito, não só por cor.

import type { EstadoItem } from './contratos';
import type {
  AtualizacaoConsumo,
  EstadoLeituraConsumo,
  RegistroHistoricoConsumo,
  SituacaoConsumo,
} from './contratos-consumo';
import { formatarDataHoraPtBr, formatarIdadePtBr, formatarInteiroPtBr, formatarNumeroPtBr } from './formatacao';

export interface ItemConsumo {
  rotulo: string;
  valor: string;
  estado: EstadoItem;
}

export interface PontoSaldo {
  /** Instante em milissegundos desde a época (para o eixo do gráfico). */
  instante: number;
  saldo: number;
}

export const TEXTO_DESCONHECIDO = 'Desconhecido';
const TEXTO_SEM_LEITURA = 'Nenhuma leitura registrada';
const TEXTO_NAO_CONSULTADO = 'Ainda não consultado';
const TEXTO_ATE_PROXIMA = 'Desconhecido até a próxima leitura';

const ESTADO_LEITURA: Record<EstadoLeituraConsumo, { rotulo: string; estado: EstadoItem }> = {
  disponivel: { rotulo: 'Disponível', estado: 'ok' },
  disponivelCompartilhado: { rotulo: 'Disponível (mais de uma sessão ativa)', estado: 'atencao' },
  leituraAntiga: { rotulo: 'Leitura antiga', estado: 'atencao' },
  loginNecessario: { rotulo: 'Login necessário', estado: 'atencao' },
  indisponivel: { rotulo: 'Indisponível', estado: 'erro' },
  formatoDesconhecido: { rotulo: 'Formato desconhecido', estado: 'desconhecido' },
};

interface FonteValores {
  saldo: number;
  taxaHoraria: number;
  atribuicoesAtivas: number;
  autonomiaHoras: number | null;
}

/** Valores a mostrar: a leitura atual se válida; senão a última válida (como o WPF mantém). */
function fonteDeValores(atualizacao: AtualizacaoConsumo): FonteValores | null {
  const { leitura, ultimaValida } = atualizacao;
  if (leitura.valida && leitura.saldo !== null && leitura.taxaHoraria !== null && leitura.atribuicoesAtivas !== null) {
    return {
      saldo: leitura.saldo,
      taxaHoraria: leitura.taxaHoraria,
      atribuicoesAtivas: leitura.atribuicoesAtivas,
      autonomiaHoras: leitura.autonomiaHoras,
    };
  }
  if (ultimaValida) {
    return {
      saldo: ultimaValida.saldo,
      taxaHoraria: ultimaValida.taxaHoraria,
      atribuicoesAtivas: ultimaValida.atribuicoesAtivas,
      autonomiaHoras: ultimaValida.autonomiaHoras,
    };
  }
  return null;
}

/** Linhas da página na mesma ordem do WPF (`SincronizarItens`). */
export function itensConsumo(atualizacao: AtualizacaoConsumo | null): ItemConsumo[] {
  if (atualizacao === null) {
    return [
      { rotulo: 'Estado da leitura', valor: TEXTO_NAO_CONSULTADO, estado: 'desconhecido' },
      { rotulo: 'Saldo disponível', valor: TEXTO_DESCONHECIDO, estado: 'desconhecido' },
      { rotulo: 'Taxa de consumo', valor: TEXTO_DESCONHECIDO, estado: 'desconhecido' },
      { rotulo: 'Sessões ativas', valor: TEXTO_DESCONHECIDO, estado: 'desconhecido' },
      { rotulo: 'Autonomia', valor: TEXTO_DESCONHECIDO, estado: 'desconhecido' },
      { rotulo: 'Gasto da sessão', valor: TEXTO_DESCONHECIDO, estado: 'desconhecido' },
      { rotulo: 'Última leitura', valor: TEXTO_SEM_LEITURA, estado: 'desconhecido' },
    ];
  }

  const apresentacao = ESTADO_LEITURA[atualizacao.estadoLeitura];
  const fonte = fonteDeValores(atualizacao);
  // Como no WPF: linhas de valor ficam "ok" só quando a leitura está disponível.
  const estadoValores: EstadoItem = atualizacao.estadoLeitura === 'disponivel' ? 'ok' : 'desconhecido';
  const sufixoAntiga = atualizacao.estadoLeitura === 'leituraAntiga' ? ' (antiga)' : '';
  const estimativaAntiga = atualizacao.estadoLeitura === 'leituraAntiga' ? 'estimativa antiga' : 'estimativa';

  const linhaValor = (rotulo: string, texto: string | null): ItemConsumo => ({
    rotulo,
    valor: texto ?? TEXTO_DESCONHECIDO,
    estado: texto === null ? 'desconhecido' : estadoValores,
  });

  const gasto = (() => {
    if (fonte === null) {
      return null;
    }
    if (atualizacao.leiturasValidas < 2) {
      return TEXTO_ATE_PROXIMA;
    }
    return `${formatarNumeroPtBr(atualizacao.resumo.estimativaSessao)} UC (estimativa)`;
  })();

  return [
    { rotulo: 'Estado da leitura', valor: apresentacao.rotulo, estado: apresentacao.estado },
    linhaValor('Saldo disponível', fonte && `${formatarNumeroPtBr(fonte.saldo)} UC${sufixoAntiga}`),
    linhaValor('Taxa de consumo', fonte && `${formatarNumeroPtBr(fonte.taxaHoraria)} UC/h${sufixoAntiga}`),
    linhaValor('Sessões ativas', fonte && formatarInteiroPtBr(fonte.atribuicoesAtivas)),
    linhaValor(
      'Autonomia',
      fonte && fonte.autonomiaHoras !== null
        ? `${formatarNumeroPtBr(fonte.autonomiaHoras, 1)} h (${estimativaAntiga})`
        : null,
    ),
    linhaValor('Gasto da sessão', gasto),
    {
      rotulo: 'Última leitura',
      valor: formatarDataHoraPtBr(atualizacao.leitura.lidaEmUtc),
      estado: atualizacao.ultimaValida ? 'ok' : 'desconhecido',
    },
  ];
}

/** Pontos do gráfico: só leituras com saldo, em ordem de tempo. */
export function pontosSaldo(registros: RegistroHistoricoConsumo[]): PontoSaldo[] {
  return registros
    .flatMap((registro) => {
      const instante = Date.parse(registro.instanteUtc);
      if (registro.saldo === null || Number.isNaN(instante)) {
        return [];
      }
      return [{ instante, saldo: registro.saldo }];
    })
    .sort((a, b) => a.instante - b.instante);
}

/** Frase de resumo para leitor de tela, junto ao gráfico. */
export function resumoSaldo(pontos: PontoSaldo[]): string {
  const ultimo = pontos.at(-1);
  if (ultimo === undefined) {
    return 'Sem leituras de saldo gravadas ainda.';
  }
  const quando = formatarDataHoraPtBr(new Date(ultimo.instante).toISOString());
  return `${pontos.length} ${pontos.length === 1 ? 'leitura' : 'leituras'} de saldo. Último saldo: ${formatarNumeroPtBr(ultimo.saldo)} UC, em ${quando}.`;
}

/** Saldo e taxa da última leitura, para quem decide iniciar ou parar a VM. Nada é inventado: sem leitura, "Desconhecido". */
export interface ResumoParaDecisao {
  saldo: string;
  taxa: string;
  /** `Lida há 5 min` ou `Nenhuma leitura registrada`. */
  idade: string;
  /** Há saldo medido (de uma leitura válida, atual ou anterior). */
  conhecido: boolean;
  /** A leitura que sustenta os valores falhou ou está antiga (ex.: login necessário). */
  aviso: string | null;
}

/** Lê só o que `consumo_situacao` já guardou. Não dispara `colab usage`. `agora` em ms (relógio local). */
export function resumoParaDecisao(situacao: SituacaoConsumo | null, agora: number): ResumoParaDecisao {
  const atualizacao = situacao?.ultima ?? null;
  const fonte = atualizacao === null ? null : fonteDeValores(atualizacao);
  if (atualizacao === null || fonte === null) {
    return { saldo: TEXTO_DESCONHECIDO, taxa: TEXTO_DESCONHECIDO, idade: TEXTO_SEM_LEITURA, conhecido: false, aviso: null };
  }
  // O instante é o da leitura que originou os valores: a atual se válida, senão a última válida.
  const instante = atualizacao.leitura.valida ? atualizacao.leitura.lidaEmUtc : (atualizacao.ultimaValida?.lidaEmUtc ?? null);
  const lida = instante === null ? Number.NaN : Date.parse(instante);
  const idade = Number.isNaN(lida) ? TEXTO_SEM_LEITURA : `Lida ${formatarIdadePtBr(agora - lida)}`;
  const estado = atualizacao.estadoLeitura;
  const aviso =
    estado === 'loginNecessario'
      ? 'A última tentativa pediu login no Colab; estes valores são de uma leitura anterior.'
      : estado === 'leituraAntiga'
        ? 'Leitura antiga: o saldo pode ter mudado.'
        : null;
  return {
    saldo: `${formatarNumeroPtBr(fonte.saldo)} UC`,
    taxa: `${formatarNumeroPtBr(fonte.taxaHoraria)} UC/h`,
    idade,
    conhecido: true,
    aviso,
  };
}

/** Linha do diálogo "Iniciar VM": saldo da última leitura e a idade dela. `null` quando não há leitura. */
export function linhaSaldoDialogo(resumo: ResumoParaDecisao): string | null {
  if (!resumo.conhecido) {
    return null;
  }
  return `Saldo da última leitura: ${resumo.saldo} (${resumo.idade.replace(/^Lida /, '')}). Pode ter mudado desde então.`;
}

const TEXTO_ORIENTACAO_LOGIN =
  'Para voltar a ler o consumo, entre no Colab pelo terminal do Ubuntu e depois use Atualizar consumo. A Central não executa o login por você.';

/** Orientação quando o consumo pede login. `null` para qualquer outro estado ou mensagem. */
export function orientacaoLogin(estadoLeitura: EstadoLeituraConsumo | null, mensagem: string | null): string | null {
  const porMensagem = mensagem !== null && /login necess[áa]rio/i.test(mensagem);
  return estadoLeitura === 'loginNecessario' || porMensagem ? TEXTO_ORIENTACAO_LOGIN : null;
}
