// Estado das páginas OpenCode e Mídia AV1: redutor puro e apresentação. Os textos de situação e de
// aviso vêm prontos do Rust (`lib/contratos-vm.ts`); aqui só se monta a tabela. Ausente = "Desconhecido".

import type { DestinoLinkDrive, NivelItem } from '../lib/contratos-drive';
import type { EstadoItem } from '../lib/contratos';
import type { ProblemaMidia, RelatorioMidia, RespostaVm } from '../lib/contratos-vm';
import { formatarBytesPtBr, formatarInteiroPtBr } from '../lib/formatacao';

export const TEXTO_DESCONHECIDO = 'Desconhecido';
export const TEXTO_AINDA_NAO_VERIFICADO = 'Ainda não verificado';
export const TEXTO_RELATORIO_NAO_LIDO = 'Relatório ainda não lido.';
export const TEXTO_NOTA_NOTEBOOK = 'Abrir o notebook não inicia a VM: você executa as células no navegador.';
export const TEXTO_RELEITURA = 'Atualiza sozinho a cada 30 s enquanto esta janela estiver visível.';

const SERVICOS = ['ollama', 'opencode', 'painel', 'telegram'] as const;

/** Ação que pode falhar nesta página. `tentar de novo` repete exatamente esta ação. */
export type AcaoVm = { tipo: 'atualizar' } | { tipo: 'link'; destino: DestinoLinkDrive };

export function chaveAcaoVm(acao: AcaoVm): string {
  return acao.tipo === 'link' ? `link:${acao.destino}` : 'atualizar';
}

export interface ErroPaginaVm {
  mensagem: string;
  acao: AcaoVm;
}

export interface EstadoPaginaVm {
  /** Operação em curso (desabilita os botões) ou `null`. */
  operacao: string | null;
  /** Última resposta lida com sucesso. Falha posterior não a apaga. */
  resposta: RespostaVm | null;
  erro: ErroPaginaVm | null;
}

export const ESTADO_INICIAL_VM: EstadoPaginaVm = {
  operacao: chaveAcaoVm({ tipo: 'atualizar' }),
  resposta: null,
  erro: null,
};

export type AcaoPaginaVm =
  | { tipo: 'iniciou'; chave: string }
  | { tipo: 'terminou' }
  | { tipo: 'resposta'; resposta: RespostaVm }
  | { tipo: 'erro'; erro: ErroPaginaVm };

export function reduzirVm(estado: EstadoPaginaVm, acao: AcaoPaginaVm): EstadoPaginaVm {
  switch (acao.tipo) {
    case 'iniciou':
      return { ...estado, operacao: acao.chave, erro: null };
    case 'terminou':
      return { ...estado, operacao: null };
    case 'resposta':
      return { ...estado, resposta: acao.resposta, erro: null };
    case 'erro':
      return { ...estado, erro: acao.erro };
  }
}

/** Atualizar só roda com nada em curso. O mesmo vale para abrir notebook ou painel. */
export function podeExecutarVm(estado: EstadoPaginaVm): boolean {
  return estado.operacao === null;
}

/** O notebook abre só quando o Rust informa que o endereço existe e é válido. */
export function motivoNotebookIndisponivel(resposta: RespostaVm | null): string | null {
  if (resposta === null) {
    return 'Aguarde a primeira leitura do estado.';
  }
  if (!resposta.raizConfigurada) {
    return 'Configure a pasta do Google Drive para abrir o notebook.';
  }
  if (!resposta.notebookDisponivel) {
    return 'Endereço do notebook indisponível. Confira em Configurações.';
  }
  return null;
}

export interface LinhaVm {
  rotulo: string;
  valor: string;
  estado: EstadoItem;
}

interface SituacaoApresentada {
  texto: string;
  nivel: NivelItem;
}

/** Situação do vm.json como vem do Rust. Sem estado, mostra "Desconhecido" (ou o aviso do Rust). */
export function situacaoApresentada(resposta: RespostaVm | null): SituacaoApresentada {
  if (resposta === null) {
    return { texto: TEXTO_AINDA_NAO_VERIFICADO, nivel: 'desconhecido' };
  }
  if (resposta.estado !== null) {
    return { texto: resposta.estado.situacaoTexto, nivel: resposta.estado.situacaoNivel };
  }
  return { texto: TEXTO_DESCONHECIDO, nivel: resposta.aviso?.nivel ?? 'desconhecido' };
}

function textoOuDesconhecido(valor: string | null | undefined): { valor: string; estado: EstadoItem } {
  return valor === null || valor === undefined || valor.trim() === ''
    ? { valor: TEXTO_DESCONHECIDO, estado: 'desconhecido' }
    : { valor, estado: 'ok' };
}

function linhaFase(resposta: RespostaVm | null): LinhaVm {
  const estado = resposta?.estado ?? null;
  const fase = textoOuDesconhecido(estado?.fase);
  if (fase.estado === 'desconhecido') {
    return { rotulo: 'Fase', valor: TEXTO_DESCONHECIDO, estado: 'desconhecido' };
  }
  const recente = estado?.situacao === 'recente';
  return recente
    ? { rotulo: 'Fase', valor: fase.valor, estado: 'ok' }
    : { rotulo: 'Fase', valor: `${fase.valor} (último sinal)`, estado: 'atencao' };
}

/** Linhas da página OpenCode. Campo ausente no vm.json aparece como "Desconhecido". */
export function linhasOpenCode(resposta: RespostaVm | null): LinhaVm[] {
  const estado = resposta?.estado ?? null;
  const recente = estado?.situacao === 'recente';
  const situacao = situacaoApresentada(resposta);
  const modelo = textoOuDesconhecido(estado?.modelo);
  const contexto = estado?.contexto ?? null;

  const linhas: LinhaVm[] = [
    { rotulo: 'Situação do sinal', valor: situacao.texto, estado: situacao.nivel },
    linhaFase(resposta),
    { rotulo: 'Modelo', valor: modelo.valor, estado: modelo.estado },
    contexto === null
      ? { rotulo: 'Contexto', valor: TEXTO_DESCONHECIDO, estado: 'desconhecido' }
      : { rotulo: 'Contexto', valor: `${formatarInteiroPtBr(contexto)} tokens`, estado: 'ok' },
  ];

  for (const servico of SERVICOS) {
    const ativo = estado?.servicos?.[servico];
    const rotulo = `Serviço: ${servico}`;
    if (ativo === undefined) {
      linhas.push({ rotulo, valor: TEXTO_DESCONHECIDO, estado: 'desconhecido' });
    } else if (!recente) {
      linhas.push({
        rotulo,
        valor: ativo ? 'Ativo no último sinal (sinal antigo)' : 'Inativo no último sinal (sinal antigo)',
        estado: 'atencao',
      });
    } else {
      linhas.push({ rotulo, valor: ativo ? 'Ativo' : 'Inativo', estado: ativo ? 'ok' : 'atencao' });
    }
  }
  return linhas;
}

/** Rótulos pt-BR das chaves de totais que a VM grava. Chave nova cai em `rotuloDaChave`. */
const ROTULOS_TOTAIS: Record<string, string> = {
  convertidos: 'Convertidos',
  convertidos_hoje: 'Convertidos hoje',
  falhas: 'Falhas',
  sem_legenda_pt_br: 'Sem legenda pt-BR',
  semlegendaptbr: 'Sem legenda pt-BR',
  conflitos: 'Conflitos',
  em_fila: 'Em fila',
  saida_danificada: 'Saída danificada',
  saidadanificada: 'Saída danificada',
};

/**
 * Rótulo legível de uma chave de totais: usa o mapa e, se a chave for nova, separa camelCase e
 * snake_case em palavras ("semLegendaPtBr" → "Sem legenda pt br"), nunca mostra a chave crua.
 */
export function rotuloDaChave(chave: string): string {
  const conhecido = ROTULOS_TOTAIS[chave] ?? ROTULOS_TOTAIS[chave.toLowerCase()] ?? ROTULOS_TOTAIS[chave.replace(/([a-z0-9])([A-Z])/g, '$1_$2').toLowerCase()];
  if (conhecido) {
    return conhecido;
  }
  const palavras = chave
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replace(/[_-]+/g, ' ')
    .trim()
    .toLowerCase();
  return palavras === '' ? chave : palavras.charAt(0).toUpperCase() + palavras.slice(1);
}

function textoTotais(totais: Record<string, number> | null | undefined): string | null {
  if (!totais || Object.keys(totais).length === 0) {
    return null;
  }
  return Object.entries(totais)
    .map(([chave, valor]) => `${rotuloDaChave(chave)}: ${formatarInteiroPtBr(valor)}`)
    .join(' • ');
}

/** Linhas da página Mídia AV1 (estado da VM, sem o relatório). */
export function linhasMidia(resposta: RespostaVm | null): LinhaVm[] {
  const estado = resposta?.estado ?? null;
  const recente = estado?.situacao === 'recente';
  const situacao = situacaoApresentada(resposta);
  const itemAtual = textoOuDesconhecido(estado?.itemAtual);
  const encoder = textoOuDesconhecido(estado?.encoder);
  const totais = textoTotais(estado?.totais);

  let estadoItem: EstadoItem = 'desconhecido';
  let valorItem = TEXTO_DESCONHECIDO;
  if (itemAtual.estado === 'ok') {
    valorItem = itemAtual.valor;
    estadoItem = recente ? 'andamento' : 'atencao';
  } else if (recente && estado !== null) {
    valorItem = 'Nenhum item em conversão';
    estadoItem = 'ok';
  }

  return [
    { rotulo: 'Situação do sinal', valor: situacao.texto, estado: situacao.nivel },
    linhaFase(resposta),
    { rotulo: 'Item atual', valor: valorItem, estado: estadoItem },
    { rotulo: 'Encoder', valor: encoder.valor, estado: encoder.estado },
    totais === null
      ? { rotulo: 'Totais da VM', valor: TEXTO_DESCONHECIDO, estado: 'desconhecido' }
      : { rotulo: 'Totais da VM', valor: totais, estado: 'ok' },
  ];
}

function contagem(valor: number | null): string {
  return valor === null ? TEXTO_DESCONHECIDO : formatarInteiroPtBr(valor);
}

/** Resumo do relatório. Total `null` significa que a fonte não foi lida: mostra "Desconhecido". */
export function resumoRelatorio(relatorio: RelatorioMidia | null): Array<{ rotulo: string; valor: string }> {
  return [
    { rotulo: 'Convertidos', valor: contagem(relatorio?.totalConvertidos ?? null) },
    { rotulo: 'Falhas', valor: contagem(relatorio?.totalFalhas ?? null) },
    { rotulo: 'Sem legenda pt-BR', valor: contagem(relatorio?.totalSemLegendaPtBr ?? null) },
    { rotulo: 'Conflitos', valor: contagem(relatorio?.totalConflitos ?? null) },
    {
      rotulo: 'Economia estimada (apenas com ambos os tamanhos)',
      valor:
        relatorio?.economiaBytes === null || relatorio?.economiaBytes === undefined
          ? TEXTO_DESCONHECIDO
          : `${formatarBytesPtBr(relatorio.economiaBytes)} (${formatarInteiroPtBr(relatorio.quantidadeComEconomia)} com ambos os tamanhos)`,
    },
  ];
}

export function textoSemProblemas(relatorio: RelatorioMidia | null): string {
  return relatorio?.textoSemProblemas ?? TEXTO_RELATORIO_NAO_LIDO;
}

export function problemasDoRelatorio(relatorio: RelatorioMidia | null): ProblemaMidia[] {
  return relatorio?.problemas ?? [];
}
