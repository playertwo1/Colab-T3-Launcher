// Estado da Visão geral: cada leitura (VM, consumo, Drive, sessões, OpenCode, Mídia, diagnóstico)
// chega sozinha e é guardada em `Leitura`. A montagem dos itens é função pura: a página só
// despacha as leituras e renderiza o que sai daqui.

import type { ConsultaDiagnostico, EstadoItem } from '../lib/contratos';
import type { SituacaoControleVm } from '../lib/contratos-controle-vm';
import type { SituacaoConsumo } from '../lib/contratos-consumo';
import type { SituacaoDrive, NivelItem } from '../lib/contratos-drive';
import type { SessaoEstado } from '../lib/contratos-sessao';
import type { RespostaVm } from '../lib/contratos-vm';
import { formatarNumeroPtBr } from '../lib/formatacao';
import type { SlugPagina } from './catalogo';
import { detalheRaizDrive, sondaApresentada, TEXTO_SEM_REGISTRO_SYNC, textoUltimoSync } from './estado-google-drive';
import { situacaoApresentada, TEXTO_AINDA_NAO_VERIFICADO, TEXTO_DESCONHECIDO } from './estado-vm';

export const TEXTO_LENDO = 'Lendo…';
export const TEXTO_NOTA_VISAO_GERAL =
  'Os resumos são lidos ao abrir esta página e ao clicar em Atualizar. Nenhuma VM é iniciada nem sessão é conferida aqui.';

/** Uma leitura: ainda em andamento, feita, ou falhou com a mensagem do Rust. */
export type Leitura<T> = { tipo: 'pendente' } | { tipo: 'lida'; valor: T } | { tipo: 'falhou'; mensagem: string };

export interface LeiturasVisaoGeral {
  vm: Leitura<SituacaoControleVm>;
  consumo: Leitura<SituacaoConsumo>;
  diagnostico: Leitura<ConsultaDiagnostico>;
  sessao: Leitura<SessaoEstado>;
  drive: Leitura<SituacaoDrive>;
  openCode: Leitura<RespostaVm>;
  midia: Leitura<RespostaVm>;
}

export type FonteVisaoGeral = keyof LeiturasVisaoGeral;

/** Valor que a leitura de uma fonte entrega quando dá certo. */
export type ValorFonte<F extends FonteVisaoGeral> = Extract<LeiturasVisaoGeral[F], { tipo: 'lida' }>['valor'];

export const LEITURAS_PENDENTES: LeiturasVisaoGeral = {
  vm: { tipo: 'pendente' },
  consumo: { tipo: 'pendente' },
  diagnostico: { tipo: 'pendente' },
  sessao: { tipo: 'pendente' },
  drive: { tipo: 'pendente' },
  openCode: { tipo: 'pendente' },
  midia: { tipo: 'pendente' },
};

export interface ItemVisaoGeral {
  id: FonteVisaoGeral | 't3Code';
  titulo: string;
  detalhe: string;
  estado: EstadoItem;
  pagina: SlugPagina;
}

export interface ResumoBruto {
  texto: string;
  estado: EstadoItem;
}

const NIVEL_PARA_ESTADO: Record<NivelItem, EstadoItem> = {
  ok: 'ok',
  atencao: 'atencao',
  erro: 'erro',
  desconhecido: 'desconhecido',
};

const ORDEM_PRIORIDADE: Record<EstadoItem, number> = {
  erro: 0,
  atencao: 1,
  andamento: 2,
  ok: 3,
  desconhecido: 4,
};

function naoVerificado(): ResumoBruto {
  return { texto: TEXTO_AINDA_NAO_VERIFICADO, estado: 'desconhecido' };
}

/** Pior estado entre dois: erro vence atenção, atenção vence ok (como `CombinarEstados` do WPF). */
export function combinarEstados(a: EstadoItem, b: EstadoItem): EstadoItem {
  if (a === 'erro' || b === 'erro') {
    return 'erro';
  }
  if (a === 'atencao' || b === 'atencao') {
    return 'atencao';
  }
  if (a === 'ok' || b === 'ok') {
    return 'ok';
  }
  return 'desconhecido';
}

/** Resumo da VM: o texto e o nível que o próprio Rust já calcula em `vm_situacao`. */
export function resumoVm(situacao: SituacaoControleVm): ResumoBruto {
  return { texto: situacao.resumo, estado: situacao.nivelResumo };
}

/** Consumo: último saldo lido. Sem leitura, nada é inventado. */
export function resumoConsumo(situacao: SituacaoConsumo): ResumoBruto {
  const ultima = situacao.ultima;
  if (ultima === null) {
    return { texto: 'Ainda não consultado', estado: 'desconhecido' };
  }
  const { leitura, estadoLeitura } = ultima;
  const estado: EstadoItem =
    estadoLeitura === 'disponivel'
      ? 'ok'
      : estadoLeitura === 'disponivelCompartilhado' || estadoLeitura === 'leituraAntiga'
        ? 'atencao'
        : 'erro';
  if (leitura.saldo === null) {
    return { texto: leitura.mensagem ?? 'Sem saldo na última leitura', estado };
  }
  return { texto: `Saldo: ${formatarNumeroPtBr(leitura.saldo)} UC`, estado };
}

/** Diagnóstico com a mesma regra da página: pendências obrigatórias contam; opcionais só informam. */
export function resumoDiagnostico(consulta: ConsultaDiagnostico): ResumoBruto {
  const total = consulta.itens.length;
  const obrigatoriosComProblema = consulta.itens.filter((item) => item.estado !== 'ok' && !item.opcional).length;
  const ok = consulta.itens.filter((item) => item.estado === 'ok').length;
  const opcionaisComProblema = consulta.itens.filter((item) => item.opcional && item.estado !== 'ok').length;
  if (total === 0) {
    return { texto: 'Nenhum item verificado', estado: 'atencao' };
  }
  if (obrigatoriosComProblema === 0) {
    if (opcionaisComProblema > 0) {
      // Nada obrigatório falta, mas "Concluído" esconderia um item opcional em atenção ou indisponível.
      const palavraOpcional = opcionaisComProblema === 1 ? 'item opcional em atenção ou indisponível' : 'itens opcionais em atenção ou indisponíveis';
      return { texto: `${ok} de ${total} itens disponíveis; ${opcionaisComProblema} ${palavraOpcional}`, estado: 'atencao' };
    }
    return { texto: `${ok} de ${total} itens disponíveis`, estado: 'ok' };
  }
  const palavra = obrigatoriosComProblema === 1 ? 'pendência obrigatória' : 'pendências obrigatórias';
  return { texto: `${obrigatoriosComProblema} ${palavra}`, estado: 'atencao' };
}

/**
 * Sessão: troca pendente tem prioridade (atenção); depois os dois cartões. Só o que já foi lido
 * aparece. O resumo não confere sessões no Colab (isso leva até 75 s e fica na página Sessão).
 */
export function resumoSessao(sessao: SessaoEstado): ResumoBruto {
  if (sessao.troca !== null && sessao.troca.pendente) {
    return { texto: sessao.resumoTroca, estado: 'atencao' };
  }
  const openCode = sessao.cartoes.find((cartao) => cartao.modalidade === 'openCode') ?? null;
  const midia = sessao.cartoes.find((cartao) => cartao.modalidade === 'midia') ?? null;
  const lidoOpenCode = openCode !== null && openCode.situacao !== null;
  const lidoMidia = midia !== null && midia.situacao !== null;

  if (!lidoOpenCode && !lidoMidia) {
    return naoVerificado();
  }
  if (lidoOpenCode && openCode.nivel === 'ok') {
    return { texto: `OpenCode: ${openCode.situacaoTexto}`, estado: 'ok' };
  }
  if (lidoMidia && midia.nivel === 'ok') {
    return { texto: `Mídia AV1: ${midia.situacaoTexto}`, estado: 'ok' };
  }
  const textoOpenCode = openCode?.situacaoTexto ?? TEXTO_DESCONHECIDO;
  const textoMidia = midia?.situacaoTexto ?? TEXTO_DESCONHECIDO;
  const estadoOpenCode: EstadoItem = lidoOpenCode ? openCode.nivel : 'desconhecido';
  const estadoMidia: EstadoItem = lidoMidia ? midia.nivel : 'desconhecido';
  return {
    texto: `OpenCode: ${textoOpenCode} | Mídia AV1: ${textoMidia}`,
    estado: combinarEstados(estadoOpenCode, estadoMidia),
  };
}

/**
 * Google Drive: um problema em qualquer item aparece antes de um item bom (como o WPF). Se os
 * quatro itens ainda são desconhecidos, mostra "Ainda não verificado".
 */
export function resumoDrive(situacao: SituacaoDrive): ResumoBruto {
  const sonda = sondaApresentada(situacao.sonda, null);
  const itens: ResumoBruto[] = [
    { texto: situacao.cliente.detalhe, estado: NIVEL_PARA_ESTADO[situacao.cliente.nivel] },
    { texto: detalheRaizDrive(situacao), estado: NIVEL_PARA_ESTADO[situacao.raiz.nivel] },
    situacao.ultimoSync
      ? { texto: textoUltimoSync(situacao.ultimoSync.detalhe), estado: NIVEL_PARA_ESTADO[situacao.ultimoSync.nivel] }
      : { texto: TEXTO_SEM_REGISTRO_SYNC, estado: 'desconhecido' },
    { texto: sonda.detalhe, estado: NIVEL_PARA_ESTADO[sonda.nivel] },
  ];
  if (itens.every((item) => item.estado === 'desconhecido')) {
    return naoVerificado();
  }
  const principal = [...itens].sort((a, b) => ORDEM_PRIORIDADE[a.estado] - ORDEM_PRIORIDADE[b.estado])[0];
  return principal ?? naoVerificado();
}

/** OpenCode e Mídia: a situação do sinal que o Rust já formatou; sem leitura do vm.json, "Ainda não verificado". */
export function resumoVmDrive(resposta: RespostaVm): ResumoBruto {
  const situacao = situacaoApresentada(resposta);
  if (situacao.texto === TEXTO_DESCONHECIDO && situacao.nivel === 'desconhecido') {
    return naoVerificado();
  }
  return { texto: situacao.texto, estado: NIVEL_PARA_ESTADO[situacao.nivel] };
}

const TITULOS: Record<FonteVisaoGeral | 't3Code', string> = {
  vm: 'VM e Compatibilidade',
  consumo: 'Consumo de unidades',
  diagnostico: 'Ambiente e diagnóstico',
  sessao: 'Sessão',
  drive: 'Google Drive',
  openCode: 'OpenCode',
  midia: 'Mídia AV1',
  t3Code: 'T3 Code',
};

const PAGINAS: Record<FonteVisaoGeral | 't3Code', SlugPagina> = {
  vm: 'compatibilidade',
  consumo: 'consumo',
  diagnostico: 'diagnostico',
  sessao: 'sessao',
  drive: 'google-drive',
  openCode: 'opencode',
  midia: 'midia-av1',
  t3Code: 't3-code',
};

/** Resumo de uma fonte: "Lendo…" enquanto espera, mensagem da falha quando falhou. */
function resumoDaLeitura<T>(leitura: Leitura<T>, resumir: (valor: T) => ResumoBruto): ResumoBruto {
  switch (leitura.tipo) {
    case 'pendente':
      return { texto: TEXTO_LENDO, estado: 'andamento' };
    case 'falhou':
      return { texto: leitura.mensagem, estado: 'erro' };
    case 'lida':
      return resumir(leitura.valor);
  }
}

/** Os oito itens na ordem do WPF (Visão geral). "T3 Code" ainda não é portado: só mostra o atalho. */
export function montarItensVisaoGeral(leituras: LeiturasVisaoGeral): ItemVisaoGeral[] {
  const resumos: Record<FonteVisaoGeral | 't3Code', ResumoBruto> = {
    vm: resumoDaLeitura(leituras.vm, resumoVm),
    consumo: resumoDaLeitura(leituras.consumo, resumoConsumo),
    diagnostico: resumoDaLeitura(leituras.diagnostico, resumoDiagnostico),
    sessao: resumoDaLeitura(leituras.sessao, resumoSessao),
    drive: resumoDaLeitura(leituras.drive, resumoDrive),
    openCode: resumoDaLeitura(leituras.openCode, resumoVmDrive),
    midia: resumoDaLeitura(leituras.midia, resumoVmDrive),
    t3Code: naoVerificado(),
  };
  const ordem: Array<FonteVisaoGeral | 't3Code'> = [
    'vm',
    'consumo',
    'diagnostico',
    'sessao',
    'drive',
    'openCode',
    'midia',
    't3Code',
  ];
  return ordem.map((id) => ({
    id,
    titulo: TITULOS[id],
    detalhe: resumos[id].texto,
    estado: resumos[id].estado,
    pagina: PAGINAS[id],
  }));
}

/** Mensagens das leituras que falharam, para o alerta com "Tentar de novo". */
export function falhasDeLeitura(leituras: LeiturasVisaoGeral): string[] {
  return (Object.keys(leituras) as FonteVisaoGeral[])
    .map((fonte) => leituras[fonte])
    .flatMap((leitura) => (leitura.tipo === 'falhou' ? [leitura.mensagem] : []));
}

export type AcaoVisaoGeral = {
  [F in FonteVisaoGeral]: { tipo: 'leitura'; fonte: F; leitura: LeiturasVisaoGeral[F] };
}[FonteVisaoGeral] | { tipo: 'atualizar' };

export function reduzirVisaoGeral(estado: LeiturasVisaoGeral, acao: AcaoVisaoGeral): LeiturasVisaoGeral {
  switch (acao.tipo) {
    case 'atualizar':
      return LEITURAS_PENDENTES;
    case 'leitura':
      return { ...estado, [acao.fonte]: acao.leitura };
  }
}

/** Ação de uma leitura que deu certo. O cast fica só aqui: a fonte e o valor já vêm tipados. */
export function leituraLida<F extends FonteVisaoGeral>(fonte: F, valor: ValorFonte<F>): AcaoVisaoGeral {
  return { tipo: 'leitura', fonte, leitura: { tipo: 'lida', valor } } as AcaoVisaoGeral;
}

export function leituraFalhou(fonte: FonteVisaoGeral, mensagem: string): AcaoVisaoGeral {
  return { tipo: 'leitura', fonte, leitura: { tipo: 'falhou', mensagem } } as AcaoVisaoGeral;
}

/** Uma falha por cartão, com o nome do cartão na frente: `Consumo de unidades: Login necessário…`. */
export function falhasPorCartao(leituras: LeiturasVisaoGeral): string[] {
  return (Object.keys(leituras) as FonteVisaoGeral[]).flatMap((fonte) => {
    const leitura = leituras[fonte];
    return leitura.tipo === 'falhou' ? [`${TITULOS[fonte]}: ${leitura.mensagem}`] : [];
  });
}

export function introFalhasCartoes(total: number): string {
  return total === 1 ? 'Um cartão não foi lido:' : `${total} cartões não foram lidos:`;
}
