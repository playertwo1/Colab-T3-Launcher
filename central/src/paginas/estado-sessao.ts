// Estado da página Sessão: redutor e regras puras. A página só despacha ações e renderiza o que
// sai daqui. Confirmações (abrir com aviso, iniciar troca, "nenhuma VM ligada no navegador?")
// são decididas aqui, para que o teste prove que nada é chamado sem a pessoa responder.

import type { AvisoVm } from '../lib/contratos-controle-vm';
import type {
  CartaoModalidade,
  ConferenciaSessoes,
  Confirmacao,
  DirecaoTroca,
  Modalidade,
  ResultadoAbrirNotebook,
  SessaoEstado,
  Troca,
} from '../lib/contratos-sessao';

export const TEXTO_CONFERENCIA_DEMORA = 'Pode levar até 75 segundos.';
export const TEXTO_NOTEBOOK_INDISPONIVEL = 'Endereço do notebook indisponível. Confira em Configurações.';
export const TEXTO_NAVEGADOR_TITULO = 'Confirmar no navegador';
export const TEXTO_NAVEGADOR_MENSAGEM =
  'Não foi possível confirmar automaticamente no Colab que não há sessão ativa. ' +
  'Você conferiu em "Gerenciar sessões", no Colab, que nenhuma VM está ligada?';
export const TEXTO_NAVEGADOR_SIM = 'Sim, nenhuma VM ligada';
export const TEXTO_NAVEGADOR_NAO = 'Não';

/** Ação que a página pode tentar de novo. Repetir uma troca pede a confirmação de novo. */
export type IntencaoSessao =
  | { tipo: 'atualizar' }
  | { tipo: 'conferir' }
  | { tipo: 'abrir'; modalidade: Modalidade }
  | { tipo: 'iniciarTroca' }
  | { tipo: 'retomarTroca' }
  | { tipo: 'cancelarTroca' };

export type DialogoSessao =
  | { tipo: 'confirmarAbrir'; modalidade: Modalidade; confirmacao: Confirmacao }
  | { tipo: 'confirmarIniciarTroca'; direcao: DirecaoTroca }
  | { tipo: 'confirmarNavegador' };

export interface ErroSessao {
  mensagem: string;
  intencao: IntencaoSessao;
}

export interface EstadoPaginaSessao {
  sessao: SessaoEstado | null;
  /** Operação em curso (trava todos os botões). `null` quando não há nada rodando aqui. */
  operacao: IntencaoSessao | null;
  conferencia: ConferenciaSessoes | null;
  /** Aviso da última ação. Sem ele, vale o aviso que o Rust devolve em `sessao_estado`. */
  aviso: AvisoVm | null;
  erro: ErroSessao | null;
  /** Troca mais recente (estado lido, progresso do evento ou resposta de cancelar). */
  troca: Troca | null;
  dialogo: DialogoSessao | null;
  /** Índice em `sessao.direcoes` escolhido para a troca. */
  direcao: number;
}

export const ESTADO_INICIAL_SESSAO: EstadoPaginaSessao = {
  sessao: null,
  operacao: null,
  conferencia: null,
  aviso: null,
  erro: null,
  troca: null,
  dialogo: null,
  direcao: 0,
};

export type AcaoSessao =
  | { tipo: 'estado'; sessao: SessaoEstado }
  | { tipo: 'iniciou'; intencao: IntencaoSessao }
  | { tipo: 'terminou' }
  | { tipo: 'terminouTroca' }
  | { tipo: 'erro'; erro: ErroSessao }
  | { tipo: 'conferencia'; conferencia: ConferenciaSessoes }
  | { tipo: 'aviso'; aviso: AvisoVm | null }
  | { tipo: 'troca'; troca: Troca }
  | { tipo: 'abriu'; resultado: ResultadoAbrirNotebook }
  | { tipo: 'dialogo'; dialogo: DialogoSessao | null }
  | { tipo: 'direcao'; indice: number };

export function reduzirSessao(estado: EstadoPaginaSessao, acao: AcaoSessao): EstadoPaginaSessao {
  switch (acao.tipo) {
    case 'estado':
      return {
        ...estado,
        sessao: acao.sessao,
        troca: acao.sessao.troca,
        erro: null,
        direcao: Math.min(estado.direcao, Math.max(acao.sessao.direcoes.length - 1, 0)),
      };
    case 'iniciou':
      return { ...estado, operacao: acao.intencao, erro: null };
    case 'terminou':
      return { ...estado, operacao: null };
    case 'terminouTroca':
      // O fim da troca chega por evento e só encerra a operação de troca; nunca a de outra ação.
      return estado.operacao?.tipo === 'iniciarTroca' || estado.operacao?.tipo === 'retomarTroca'
        ? { ...estado, operacao: null }
        : estado;
    case 'erro':
      return { ...estado, operacao: null, erro: acao.erro };
    case 'conferencia':
      return { ...estado, conferencia: acao.conferencia, erro: null };
    case 'aviso':
      return { ...estado, aviso: acao.aviso };
    case 'troca':
      return { ...estado, troca: acao.troca };
    case 'abriu':
      return { ...estado, aviso: acao.resultado.aviso, erro: null };
    case 'dialogo':
      return { ...estado, dialogo: acao.dialogo };
    case 'direcao':
      return { ...estado, direcao: acao.indice };
  }
}

/** Ocupado quando há operação aqui ou quando o Rust informa uma operação de sessão em andamento. */
export function ocupadaSessao(estado: EstadoPaginaSessao): boolean {
  return estado.operacao !== null || estado.sessao?.operacaoEmAndamento === true;
}

/**
 * A troca parou pedindo "nenhuma VM ligada no navegador?": estado interrompido com a
 * confirmação de ausência como próximo passo (ver `sessao.rs`, `montar_troca`).
 */
export function pedeConfirmacaoNavegador(troca: Troca | null): boolean {
  return (
    troca !== null &&
    troca.estado === 'interrompida' &&
    troca.passos.some((passo) => passo.passo === 'confirmandoAusencia' && passo.situacao === 'interrompido')
  );
}

/** Nível de aviso da faixa: `andamento` e `desconhecido` viram "Informação", sem dizer que falhou. */
export function nivelDaFaixa(nivel: AvisoVm['nivel']): 'ok' | 'atencao' | 'erro' | 'info' {
  return nivel === 'ok' || nivel === 'atencao' || nivel === 'erro' ? nivel : 'info';
}

export function podeAbrirCartao(estado: EstadoPaginaSessao, cartao: CartaoModalidade): boolean {
  return !ocupadaSessao(estado) && !cartao.bloqueado && cartao.notebookDisponivel;
}

/** Motivo mostrado sob o cartão quando não dá para abrir. */
export function motivoCartao(cartao: CartaoModalidade): string | null {
  if (cartao.bloqueado) {
    return cartao.motivoBloqueio;
  }
  return cartao.notebookDisponivel ? null : TEXTO_NOTEBOOK_INDISPONIVEL;
}

export function podeIniciarTroca(estado: EstadoPaginaSessao): boolean {
  return estado.sessao !== null && estado.sessao.podeIniciarTroca && !ocupadaSessao(estado) && direcaoAtual(estado) !== null;
}

export function podeRetomarTroca(estado: EstadoPaginaSessao): boolean {
  return estado.sessao !== null && estado.sessao.podeRetomarTroca && !ocupadaSessao(estado);
}

export function podeCancelarTroca(estado: EstadoPaginaSessao): boolean {
  return estado.sessao !== null && estado.sessao.podeCancelarTroca && !ocupadaSessao(estado);
}

export function direcaoAtual(estado: EstadoPaginaSessao): DirecaoTroca | null {
  return estado.sessao?.direcoes[estado.direcao] ?? null;
}

/** Texto do diálogo "Iniciar troca". A troca consome e encerra VMs, por isso a confirmação é obrigatória. */
export function textoIniciarTroca(direcao: DirecaoTroca): { titulo: string; mensagem: string } {
  return {
    titulo: 'Iniciar troca de VM',
    mensagem:
      `Iniciar a troca ${direcao.rotulo}?\n\n` +
      'A troca confirma o salvamento no Drive, encerra a sessão da VM atual e libera a outra VM. ' +
      'Uma VM ligada consome unidades de computação do Google Colab até ser encerrada.',
  };
}

/** Resumo da troca para a faixa de status: o resumo do Rust e, se houver, o motivo. */
export function resumoTroca(troca: Troca | null, resumoSessao: string): string {
  return troca === null ? resumoSessao : troca.resumo;
}

export const TEXTO_TROCA_SOLICITADA = 'Troca solicitada. Aguardando o primeiro andamento.';

/**
 * Resumo mostrado na página. Enquanto a troca está sendo iniciada e ainda não há troca lida, o texto
 * guardado ("Nenhuma troca em andamento.") já é velho e contradiria a faixa "Iniciando troca…".
 */
export function resumoTrocaVisivel(estado: EstadoPaginaSessao): string {
  if (estado.operacao?.tipo === 'iniciarTroca' && estado.troca === null) {
    return TEXTO_TROCA_SOLICITADA;
  }
  return resumoTroca(estado.troca, estado.sessao?.resumoTroca ?? '');
}

/** A pasta do Google Drive não foi configurada: as VMs e a troca dependem dela. */
export function precisaConfigurarDrive(sessao: SessaoEstado | null): boolean {
  return sessao !== null && !sessao.raizConfigurada;
}

/** O que a página deve chamar. Confirmação pendente vira `dialogo`, nunca um comando de troca. */
export type InstrucaoSessao =
  | { tipo: 'dialogo'; dialogo: DialogoSessao }
  | { tipo: 'abrir'; modalidade: Modalidade; confirmado: boolean }
  | { tipo: 'iniciarTroca'; destino: Modalidade }
  | { tipo: 'retomarTroca'; confirmacaoNavegador?: boolean };

/** Clicar em "Iniciar troca" só abre a confirmação. A troca só começa com `confirmarIniciarTroca`. */
export function instrucaoIniciarTroca(estado: EstadoPaginaSessao): InstrucaoSessao | null {
  const direcao = direcaoAtual(estado);
  return direcao === null ? null : { tipo: 'dialogo', dialogo: { tipo: 'confirmarIniciarTroca', direcao } };
}

/** Retomar pergunta "nenhuma VM ligada no navegador?" só quando a troca parou pedindo isso. */
export function instrucaoRetomarTroca(estado: EstadoPaginaSessao): InstrucaoSessao {
  return pedeConfirmacaoNavegador(estado.troca)
    ? { tipo: 'dialogo', dialogo: { tipo: 'confirmarNavegador' } }
    : { tipo: 'retomarTroca' };
}

/** Resposta da pessoa ao diálogo. "Não" também segue para `retomarTroca` com `false`, como pede o contrato. */
export function instrucaoDaResposta(dialogo: DialogoSessao, resposta?: boolean): InstrucaoSessao {
  switch (dialogo.tipo) {
    case 'confirmarAbrir':
      return { tipo: 'abrir', modalidade: dialogo.modalidade, confirmado: true };
    case 'confirmarIniciarTroca':
      return { tipo: 'iniciarTroca', destino: dialogo.direcao.destino };
    case 'confirmarNavegador':
      return { tipo: 'retomarTroca', confirmacaoNavegador: resposta === true };
  }
}
