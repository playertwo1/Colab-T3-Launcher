// Estado da página Compatibilidade (controle direto da VM Colab): redutor e regras puras.
// Iniciar e parar SEMPRE passam pelo diálogo de confirmação; o comando só sai com `confirmado: true`.
// O perfil escolhido nunca muda sozinho: só a pessoa troca a seleção.

import type { AvisoVm, CancelamentoVm, OperacaoVm, PerfilVm, ResultadoPararVm, ResultadoStatusVm, SituacaoControleVm, StatusVm, EventoVm, OperacaoIniciada } from '../lib/contratos-controle-vm';
import { formatarInteiroPtBr } from '../lib/formatacao';

export const TEXTO_NOTA_COMPATIBILIDADE =
  'Escolha o perfil manualmente antes de iniciar. O aplicativo nunca troca o perfil selecionado por conta própria.';
export const TEXTO_INICIAR_CONSUMO =
  'Atenção: uma VM ativa consome unidades de computação do Google Colab enquanto estiver ligada.';
export const TEXTO_MENSAGEM_PARAR =
  'Deseja encerrar a sessão registrada no Colab e confirmar a parada?\n\nSomente a sessão deste lançador será encerrada.';
export const MENSAGEM_EVENTO_VM = 'Um evento da VM chegou fora do formato esperado e foi ignorado.';

/** Intenção que a página pode tentar de novo. Iniciar e parar voltam a abrir a confirmação. */
export type IntencaoCompat =
  | { tipo: 'situacao' }
  | { tipo: 'perfis' }
  | { tipo: 'iniciar' }
  | { tipo: 'parar' }
  | { tipo: 'status' }
  | { tipo: 'cancelarEspera' }
  | { tipo: 'configurarOpencode' }
  | { tipo: 'centralAntiga' };

export type DialogoCompat = 'iniciar' | 'parar';

export interface ErroCompat {
  mensagem: string;
  intencao: IntencaoCompat;
}

export interface EstadoCompatibilidade {
  situacao: SituacaoControleVm | null;
  perfis: PerfilVm[];
  /** Índice escolhido pela pessoa (1 a 7). `null` enquanto os perfis não foram lidos. */
  perfilIndice: number | null;
  /** Operação local em curso (uma chamada ao Rust). */
  operacao: IntencaoCompat | null;
  /** Reserva ou parada que o Rust informa em andamento (vem de `vm_situacao` ou do início). */
  operacaoVm: OperacaoVm | null;
  fase: string;
  linhas: string[];
  status: StatusVm | null;
  aviso: AvisoVm | null;
  erro: ErroCompat | null;
  dialogo: DialogoCompat | null;
  /** Último término recebido por evento: impede que a resposta tardia de `vm_iniciar` reabra a operação. */
  ultimoTerminou: string | null;
}

export const ESTADO_INICIAL_COMPATIBILIDADE: EstadoCompatibilidade = {
  situacao: null,
  perfis: [],
  perfilIndice: null,
  operacao: null,
  operacaoVm: null,
  fase: 'Aguardando ação',
  linhas: [],
  status: null,
  aviso: null,
  erro: null,
  dialogo: null,
  ultimoTerminou: null,
};

export type AcaoCompat =
  | { tipo: 'situacaoLida'; situacao: SituacaoControleVm }
  | { tipo: 'perfisLidos'; perfis: PerfilVm[] }
  | { tipo: 'iniciou'; intencao: IntencaoCompat }
  | { tipo: 'terminou' }
  | { tipo: 'erro'; erro: ErroCompat }
  | { tipo: 'reservaIniciada'; operacao: OperacaoIniciada; perfil: number }
  | { tipo: 'statusLido'; resultado: ResultadoStatusVm }
  | { tipo: 'pararLido'; resultado: ResultadoPararVm }
  | { tipo: 'cancelamentoLido'; cancelamento: CancelamentoVm }
  | { tipo: 'evento'; evento: EventoVm }
  | { tipo: 'selecionar'; indice: number }
  | { tipo: 'dialogo'; dialogo: DialogoCompat | null }
  | { tipo: 'aviso'; aviso: AvisoVm | null };

export function reduzirCompatibilidade(estado: EstadoCompatibilidade, acao: AcaoCompat): EstadoCompatibilidade {
  switch (acao.tipo) {
    case 'situacaoLida':
      return {
        ...estado,
        situacao: acao.situacao,
        operacaoVm: acao.situacao.operacao,
        fase: acao.situacao.fase,
        linhas: acao.situacao.linhas,
        status: acao.situacao.status ?? estado.status,
        aviso: acao.situacao.aviso,
        erro: null,
        perfilIndice: estado.perfilIndice,
      };
    case 'perfisLidos':
      return { ...estado, perfis: acao.perfis, perfilIndice: estado.perfilIndice ?? acao.perfis[0]?.indice ?? null };
    case 'iniciou':
      return { ...estado, operacao: acao.intencao, erro: null };
    case 'terminou':
      return { ...estado, operacao: null };
    case 'erro':
      return { ...estado, operacao: null, erro: acao.erro };
    case 'reservaIniciada': {
      if (estado.ultimoTerminou === acao.operacao.idOperacao) {
        return { ...estado, operacao: null };
      }
      return {
        ...estado,
        operacao: null,
        operacaoVm: { idOperacao: acao.operacao.idOperacao, tipo: 'iniciar', perfil: acao.perfil, cancelamentoSolicitado: false },
      };
    }
    case 'statusLido':
      return { ...estado, operacao: null, status: acao.resultado.status, fase: acao.resultado.fase, aviso: acao.resultado.aviso };
    case 'pararLido':
      return {
        ...estado,
        operacao: null,
        operacaoVm: null,
        status: acao.resultado.status ?? estado.status,
        fase: acao.resultado.fase,
        aviso: acao.resultado.aviso,
      };
    case 'cancelamentoLido':
      return {
        ...estado,
        operacao: null,
        operacaoVm:
          estado.operacaoVm === null
            ? null
            : { ...estado.operacaoVm, cancelamentoSolicitado: acao.cancelamento.solicitado },
        aviso: { nivel: acao.cancelamento.solicitado ? 'andamento' : 'atencao', texto: acao.cancelamento.mensagem },
      };
    case 'evento':
      return reduzirEvento(estado, acao.evento);
    case 'selecionar':
      return ocupadaCompat(estado) ? estado : { ...estado, perfilIndice: acao.indice };
    case 'dialogo':
      return { ...estado, dialogo: acao.dialogo };
    case 'aviso':
      return { ...estado, aviso: acao.aviso };
  }
}

function reduzirEvento(estado: EstadoCompatibilidade, evento: EventoVm): EstadoCompatibilidade {
  switch (evento.tipo) {
    case 'iniciada':
      return {
        ...estado,
        operacaoVm: { idOperacao: evento.idOperacao, tipo: evento.operacao, perfil: evento.perfil, cancelamentoSolicitado: false },
      };
    case 'fase':
      return { ...estado, fase: evento.fase };
    case 'linha':
      return { ...estado, linhas: [...estado.linhas, evento.linha] };
    case 'terminou':
      return {
        ...estado,
        operacaoVm: null,
        ultimoTerminou: evento.idOperacao,
        fase: evento.fase,
        aviso: evento.aviso,
        status: evento.status ?? estado.status,
      };
  }
}

/** Ocupada quando há chamada local em curso ou reserva/parada informada pelo Rust. */
export function ocupadaCompat(estado: EstadoCompatibilidade): boolean {
  return estado.operacao !== null || estado.operacaoVm !== null;
}

export function launcherDisponivel(estado: EstadoCompatibilidade): boolean {
  return estado.situacao?.launcherDisponivel === true;
}

export function perfilSelecionado(estado: EstadoCompatibilidade): PerfilVm | null {
  return estado.perfis.find((perfil) => perfil.indice === estado.perfilIndice) ?? null;
}

export function podeIniciar(estado: EstadoCompatibilidade): boolean {
  return launcherDisponivel(estado) && !ocupadaCompat(estado) && perfilSelecionado(estado) !== null;
}

export function podeParar(estado: EstadoCompatibilidade): boolean {
  return launcherDisponivel(estado) && !ocupadaCompat(estado);
}

export function podeAtualizarStatus(estado: EstadoCompatibilidade): boolean {
  return launcherDisponivel(estado) && !ocupadaCompat(estado);
}

/** "Cancelar espera" só existe durante a reserva de uma VM, e só enquanto ainda não foi pedido. */
export function podeCancelarEspera(estado: EstadoCompatibilidade): boolean {
  return (
    estado.operacao === null &&
    estado.operacaoVm?.tipo === 'iniciar' &&
    !estado.operacaoVm.cancelamentoSolicitado
  );
}

export function podeUsarOpenCode(estado: EstadoCompatibilidade): boolean {
  return !ocupadaCompat(estado);
}

/** Clicar em Iniciar só abre a confirmação. Nunca manda `vm_iniciar` direto. */
export function instrucaoIniciar(estado: EstadoCompatibilidade): DialogoCompat | null {
  return podeIniciar(estado) ? 'iniciar' : null;
}

/** Clicar em Parar só abre a confirmação. */
export function instrucaoParar(estado: EstadoCompatibilidade): DialogoCompat | null {
  return podeParar(estado) ? 'parar' : null;
}

export interface ComandoConfirmado {
  tipo: 'iniciar' | 'parar';
  perfil?: number;
  confirmado: true;
}

/**
 * Resposta "Iniciar VM" ou "Parar VM" gera o comando com `confirmado: true`. Sem confirmação,
 * nenhum comando é montado.
 */
export function comandoAposConfirmar(dialogo: DialogoCompat, estado: EstadoCompatibilidade): ComandoConfirmado | null {
  if (dialogo === 'parar') {
    return { tipo: 'parar', confirmado: true };
  }
  const perfil = perfilSelecionado(estado);
  return perfil === null ? null : { tipo: 'iniciar', perfil: perfil.indice, confirmado: true };
}

export function textoDialogoIniciar(perfil: PerfilVm): { titulo: string; mensagem: string } {
  return {
    titulo: 'Iniciar VM no Colab',
    mensagem: `Deseja iniciar o perfil "${perfil.nome}"?\n\n${TEXTO_INICIAR_CONSUMO}`,
  };
}

export function textoDialogoParar(): { titulo: string; mensagem: string } {
  return { titulo: 'Parar VM no Colab', mensagem: TEXTO_MENSAGEM_PARAR };
}

/** Linha de apoio do perfil: GPU, VRAM mínima e contexto, com os números vindos do comando. */
export function detalhePerfil(perfil: PerfilVm): string {
  return `GPU ${perfil.gpu} • VRAM mínima ${formatarInteiroPtBr(perfil.vramMinimaMib)} MiB • contexto ${formatarInteiroPtBr(perfil.contexto)} tokens`;
}
