// Estado da página Compatibilidade (controle direto da VM Colab): redutor e regras puras.
// Iniciar e parar SEMPRE passam pelo diálogo de confirmação; o comando só sai com `confirmado: true`.
// O perfil escolhido nunca muda sozinho: só a pessoa troca a seleção.

import type { EstadoItem } from '../lib/contratos';
import type {
  AvisoVm,
  CancelamentoVm,
  EventoVm,
  OperacaoIniciada,
  OperacaoVm,
  PerfilVm,
  ResultadoPararVm,
  ResultadoReabrirTunel,
  ResultadoStatusVm,
  SituacaoControleVm,
  StatusVm,
} from '../lib/contratos-controle-vm';
import { formatarDuracaoRelogio, formatarInteiroPtBr } from '../lib/formatacao';

export const TEXTO_NOTA_COMPATIBILIDADE =
  'O perfil 1 (Gemma 4 26B Q4 / L4 32K) é o padrão recomendado para OpenCode e T3 Code. O aplicativo nunca troca o perfil selecionado por conta própria.';
export const TEXTO_INICIAR_CONSUMO =
  'Atenção: uma VM ativa consome unidades de computação do Google Colab enquanto estiver ligada.';
export const TEXTO_MENSAGEM_PARAR =
  'Deseja encerrar a sessão registrada no Colab e confirmar a parada?\n\nSomente a sessão deste lançador será encerrada.';
export const TEXTO_VM_JA_LIGADA =
  'Já há uma VM desta instalação ligada. Iniciar reaproveita essa VM em vez de criar outra; a GPU alocada não muda.';
export const TEXTO_LEITURA_ANTERIOR = 'Leitura anterior à operação';
export const MENSAGEM_EVENTO_VM = 'Um evento da VM chegou fora do formato esperado e foi ignorado.';

/** Intenção que a página pode tentar de novo. Iniciar e parar voltam a abrir a confirmação. */
export type IntencaoCompat =
  | { tipo: 'situacao' }
  | { tipo: 'perfis' }
  | { tipo: 'iniciar' }
  | { tipo: 'parar' }
  | { tipo: 'reabrirTunel' }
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
  /** Operação que já estava em andamento quando a página abriu (o início dela não é conhecido). */
  operacaoRestaurada: string | null;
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
  operacaoRestaurada: null,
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
  | { tipo: 'reabrirTunelLido'; resultado: ResultadoReabrirTunel }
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
        operacaoRestaurada: acao.situacao.operacao?.idOperacao ?? null,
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
      // Iniciar, parar e reabrir túnel começam do zero: o aviso anterior não vale para esta.
      return {
        ...estado,
        operacao: acao.intencao,
        erro: null,
        aviso:
          acao.intencao.tipo === 'iniciar' ||
          acao.intencao.tipo === 'parar' ||
          acao.intencao.tipo === 'reabrirTunel'
            ? null
            : estado.aviso,
      };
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
      return {
        ...estado,
        operacao: null,
        situacao: semResumoAntigo(estado.situacao),
        status: acao.resultado.status,
        fase: acao.resultado.fase,
        aviso: acao.resultado.aviso,
      };
    case 'pararLido':
      return {
        ...estado,
        operacao: null,
        operacaoVm: null,
        situacao: semResumoAntigo(estado.situacao),
        status: acao.resultado.status ?? estado.status,
        fase: acao.resultado.fase,
        aviso: acao.resultado.aviso,
      };
    case 'reabrirTunelLido':
      return {
        ...estado,
        operacao: null,
        operacaoVm: null,
        situacao: semResumoAntigo(estado.situacao),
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

/**
 * O resumo da abertura ("VM pronta", "Início em andamento") descreve a VM antes da operação. Depois que ela termina
 * ou o status é relido, ele fica velho: sai da tela em vez de contradizer o status novo.
 */
function semResumoAntigo(situacao: SituacaoControleVm | null): SituacaoControleVm | null {
  return situacao === null ? null : { ...situacao, resumo: '', nivelResumo: 'desconhecido' };
}

function reduzirEvento(estado: EstadoCompatibilidade, evento: EventoVm): EstadoCompatibilidade {
  switch (evento.tipo) {
    case 'iniciada':
      return {
        ...estado,
        operacaoVm: { idOperacao: evento.idOperacao, tipo: evento.operacao, perfil: evento.perfil, cancelamentoSolicitado: false },
        aviso: null,
      };
    case 'fase':
      return { ...estado, fase: evento.fase };
    case 'linha':
      return { ...estado, linhas: [...estado.linhas, evento.linha] };
    case 'terminou':
      return {
        ...estado,
        operacaoVm: null,
        situacao: semResumoAntigo(estado.situacao),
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

export function podeReabrirTunel(estado: EstadoCompatibilidade): boolean {
  return launcherDisponivel(estado) && !ocupadaCompat(estado);
}

export function perfilPrincipal(perfis: PerfilVm[]): PerfilVm | null {
  return perfis.find((perfil) => perfil.indice === 1) ?? perfis[0] ?? null;
}

export function perfisSecundarios(perfis: PerfilVm[]): PerfilVm[] {
  const principal = perfilPrincipal(perfis);
  return principal === null ? [] : perfis.filter((perfil) => perfil.indice !== principal.indice);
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

/** Última leitura de `status` é de uma VM que já está ligada (pronta) ou subindo (iniciando). */
export function vmJaLigada(estado: EstadoCompatibilidade): boolean {
  return estado.status?.estado === 'pronta' || estado.status?.estado === 'iniciando';
}

/** Dados extras do diálogo de iniciar. Cada parte só entra quando existe. */
export interface ContextoDialogoIniciar {
  /** Linha de saldo já pronta (ver `linhaSaldoDialogo`); `null` sem leitura. */
  linhaSaldo?: string | null;
  vmJaLigada?: boolean;
}

export function textoDialogoIniciar(
  perfil: PerfilVm,
  contexto: ContextoDialogoIniciar = {},
): { titulo: string; mensagem: string } {
  const partes = [`Deseja iniciar o perfil "${perfil.nome}"?`];
  if (contexto.vmJaLigada) {
    partes.push(TEXTO_VM_JA_LIGADA);
  }
  partes.push(TEXTO_INICIAR_CONSUMO);
  if (contexto.linhaSaldo) {
    partes.push(contexto.linhaSaldo);
  }
  return { titulo: 'Iniciar VM no Colab', mensagem: partes.join('\n\n') };
}

export function textoDialogoParar(): { titulo: string; mensagem: string } {
  return { titulo: 'Parar VM no Colab', mensagem: TEXTO_MENSAGEM_PARAR };
}

/**
 * Única linha de apoio do perfil: GPU, VRAM mínima, contexto e modelo, com os números vindos do
 * comando (o `resumo` do comando repetia GPU e contexto em outro formato).
 */
export function detalhePerfil(perfil: PerfilVm): string {
  const modelo = perfil.modelo.trim();
  const base = `GPU ${perfil.gpu} • VRAM mínima ${formatarInteiroPtBr(perfil.vramMinimaMib)} MiB • Contexto ${formatarInteiroPtBr(perfil.contexto)} tokens`;
  return modelo === '' ? base : `${base} • Modelo ${modelo}`;
}

// --- Leitura anterior durante a operação ----------------------------------------------------------

const INTENCOES_QUE_MUDAM_A_VM: ReadonlyArray<IntencaoCompat['tipo']> = [
  'iniciar',
  'parar',
  'reabrirTunel',
  'status',
  'cancelarEspera',
];

/** O status e o resumo na tela são de antes da operação em curso, até ela terminar e o status ser relido. */
export function statusEhAnterior(estado: EstadoCompatibilidade): boolean {
  return estado.operacaoVm !== null || (estado.operacao !== null && INTENCOES_QUE_MUDAM_A_VM.includes(estado.operacao.tipo));
}

export interface ResumoApresentado {
  rotulo: string;
  nivel: EstadoItem;
  anterior: boolean;
}

/** Resumo da VM: verde/amarelo/vermelho só quando atual; durante a operação, neutro e com o texto "Leitura anterior à operação". */
export function resumoApresentado(estado: EstadoCompatibilidade): ResumoApresentado | null {
  const resumo = estado.situacao?.resumo;
  if (!resumo) {
    return null;
  }
  return statusEhAnterior(estado)
    ? { rotulo: `${TEXTO_LEITURA_ANTERIOR}: ${resumo}`, nivel: 'desconhecido', anterior: true }
    : { rotulo: resumo, nivel: estado.situacao?.nivelResumo ?? 'desconhecido', anterior: false };
}

// --- Perfis ----------------------------------------------------------------------------------------

export type SituacaoPerfis = 'prontos' | 'lendo' | 'falhou' | 'vazio';

/** Quando não há perfis na tela: ainda lendo, a leitura falhou ou o Rust devolveu uma lista vazia. */
export function situacaoPerfis(estado: EstadoCompatibilidade): SituacaoPerfis {
  if (estado.perfis.length > 0) {
    return 'prontos';
  }
  if (estado.operacao !== null) {
    return 'lendo';
  }
  if (estado.erro !== null) {
    return 'falhou';
  }
  return estado.situacao === null ? 'lendo' : 'vazio';
}

export const TEXTO_PERFIS_FALHOU =
  'Não foi possível ler os perfis de VM. Sem eles e sem a situação do lançador, Iniciar, Parar e Atualizar estado ficam desligados.';

/** Por que os botões de controle estão desligados, quando a causa é a leitura que falhou. `null` quando não é o caso. */
export function motivoControlesDesligados(estado: EstadoCompatibilidade): string | null {
  return situacaoPerfis(estado) === 'falhou' ? TEXTO_PERFIS_FALHOU : null;
}

// --- Operação de iniciar: perfil e tempo ---------------------------------------------------------

/** Nome do perfil como o catálogo informa. `null` quando o perfil é desconhecido. */
export function rotuloPerfilOperacao(perfis: PerfilVm[], indice: number | null): string | null {
  const perfil = perfis.find((item) => item.indice === indice);
  return perfil ? `${perfil.indice}. ${perfil.nome}` : null;
}

export interface BlocoEspera {
  perfil: string;
  /** `mm:ss`; `null` enquanto o início não foi anotado. */
  tempo: string | null;
  /** O início é o da abertura da página, não o da reserva (a operação já corria). */
  desdeAbertura: boolean;
  podeCancelar: boolean;
  cancelamentoSolicitado: boolean;
}

/** Bloco único da espera longa. Só existe enquanto uma reserva (iniciar) está em andamento. Sem percentual. */
export function blocoEspera(estado: EstadoCompatibilidade, inicioMs: number | null, agoraMs: number): BlocoEspera | null {
  const operacao = estado.operacaoVm;
  if (operacao === null || operacao.tipo !== 'iniciar') {
    return null;
  }
  return {
    perfil: rotuloPerfilOperacao(estado.perfis, operacao.perfil) ?? 'Perfil desconhecido',
    tempo: inicioMs === null ? null : formatarDuracaoRelogio(agoraMs - inicioMs),
    desdeAbertura: estado.operacaoRestaurada === operacao.idOperacao,
    podeCancelar: podeCancelarEspera(estado),
    cancelamentoSolicitado: operacao.cancelamentoSolicitado,
  };
}
