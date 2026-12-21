import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { ErroComando, mensagemDeErroComando } from './comando';
import {
  lerCancelamentoVm,
  lerErroControle,
  lerEventoVm,
  lerOperacaoIniciada,
  lerPerfisVm,
  lerResultadoPararVm,
  lerResultadoStatusVm,
  lerSituacaoControleVm,
  type CancelamentoVm,
  type CodigoErroControle,
  type EventoVm,
  type OperacaoIniciada,
  type PerfisVm,
  type ResultadoPararVm,
  type ResultadoStatusVm,
  type SituacaoControleVm,
} from './contratos-controle-vm';

/** Nome do evento emitido pelo Rust a cada fase, linha de registro e término. */
export const EVENTO_VM = 'vm://progresso';

const MENSAGEM_PERFIS = 'Não foi possível ler os perfis de VM.';
const MENSAGEM_STATUS = 'Não foi possível consultar o estado da VM. Tente de novo.';
const MENSAGEM_INICIAR = 'Não foi possível iniciar a VM.';
const MENSAGEM_CANCELAR = 'Não foi possível cancelar a espera.';
const MENSAGEM_PARAR = 'Não foi possível parar a VM.';
const MENSAGEM_SITUACAO = 'Não foi possível ler a situação da VM.';
const MENSAGEM_OPENCODE = 'Não foi possível abrir a configuração do OpenCode.';
const MENSAGEM_CENTRAL_ANTIGA = 'Não foi possível abrir a central antiga.';
const MENSAGEM_PERFIL_INVALIDO = 'Perfil inválido: o índice deve estar entre 1 e 7.';

/** Erro do Rust com código. A tela decide o aviso pelo `codigo`; `mensagem` é o texto exibido. */
export class ErroControle extends ErroComando {
  readonly codigo: CodigoErroControle;

  constructor(codigo: CodigoErroControle, mensagem: string) {
    super(mensagem);
    this.name = 'ErroControle';
    this.codigo = codigo;
  }
}

/**
 * Converte o erro de um comando. Objeto com `codigo` conhecido vira `ErroControle`; texto vira
 * `ErroComando`; qualquer outra forma cai na mensagem padrão da operação.
 */
export function erroDeComandoControle(bruto: unknown, mensagemPadrao: string): ErroComando {
  if (typeof bruto === 'string') {
    return new ErroComando(mensagemDeErroComando(bruto, mensagemPadrao));
  }
  try {
    const erro = lerErroControle(bruto);
    return new ErroControle(erro.codigo, erro.mensagem.trim() === '' ? mensagemPadrao : erro.mensagem);
  } catch {
    return new ErroComando(mensagemPadrao);
  }
}

export async function chamarControle(
  comando: string,
  argumentos: Record<string, unknown>,
  mensagemPadrao: string,
): Promise<unknown> {
  try {
    return await invoke<unknown>(comando, argumentos);
  } catch (erro: unknown) {
    throw erroDeComandoControle(erro, mensagemPadrao);
  }
}

/** Os sete perfis do catálogo, com os rótulos do `colab-t3.sh`. */
export async function listarPerfisVm(): Promise<PerfisVm> {
  return lerPerfisVm(await chamarControle('vm_perfis', {}, MENSAGEM_PERFIS));
}

/** `--status-json` (até 45 s). Recusado se outra operação de VM estiver em andamento. */
export async function consultarStatusVm(): Promise<ResultadoStatusVm> {
  return lerResultadoStatusVm(await chamarControle('vm_status', {}, MENSAGEM_STATUS));
}

/**
 * Inicia o perfil. Consome unidades do Colab: só chame depois do diálogo "Iniciar VM no Colab"
 * (`confirmado: true`). O resultado final chega pelo evento `terminou`.
 */
export async function iniciarVm(perfil: number, confirmado: boolean): Promise<OperacaoIniciada> {
  if (!Number.isInteger(perfil) || perfil < 1 || perfil > 7) {
    throw new ErroControle('perfilInvalido', MENSAGEM_PERFIL_INVALIDO);
  }
  return lerOperacaoIniciada(await chamarControle('vm_iniciar', { perfil, confirmado }, MENSAGEM_INICIAR));
}

/** Cancela a espera da reserva em andamento. */
export async function cancelarEsperaVm(): Promise<CancelamentoVm> {
  return lerCancelamentoVm(await chamarControle('vm_cancelar_espera', {}, MENSAGEM_CANCELAR));
}

/** Para a VM (até 150 s). Só depois do diálogo "Parar VM no Colab" (`confirmado: true`). */
export async function pararVm(confirmado: boolean): Promise<ResultadoPararVm> {
  return lerResultadoPararVm(await chamarControle('vm_parar', { confirmado }, MENSAGEM_PARAR));
}

/** Operação em curso, fase, registro e último status, para reabrir a página. */
export async function situacaoVm(): Promise<SituacaoControleVm> {
  return lerSituacaoControleVm(await chamarControle('vm_situacao', {}, MENSAGEM_SITUACAO));
}

/** Abre `configurar-opencode.ps1` do launcher no PowerShell 7. */
export async function configurarOpenCode(): Promise<void> {
  await chamarControle('vm_configurar_opencode', {}, MENSAGEM_OPENCODE);
}

/** Abre o `Colab-T3.bat`: a central antiga é o caminho de recuperação. */
export async function abrirCentralAntiga(): Promise<void> {
  await chamarControle('vm_abrir_central_antiga', {}, MENSAGEM_CENTRAL_ANTIGA);
}

/**
 * Assina `vm://progresso`. Evento fora do contrato não chega à tela: vai para
 * `aoContratoInvalido`, se for informado.
 */
export async function ouvirEventosVm(
  aoReceber: (evento: EventoVm) => void,
  aoContratoInvalido?: (erro: unknown) => void,
): Promise<UnlistenFn> {
  return listen<unknown>(EVENTO_VM, (evento) => {
    let valido: EventoVm;
    try {
      valido = lerEventoVm(evento.payload);
    } catch (erro: unknown) {
      aoContratoInvalido?.(erro);
      return;
    }
    aoReceber(valido);
  });
}
