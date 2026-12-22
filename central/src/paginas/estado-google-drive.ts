// Estado da página Google Drive: redutor puro, regras de habilitação e textos. A página
// (`PaginaGoogleDrive.tsx`) só despacha ações e renderiza. Textos e rótulos seguem o WPF.

import {
  abrirLinkDrive,
  abrirPastaDrive,
  emitirSondaDrive,
  escolherPastaDrive,
  procurarDrive,
  usarCandidataDrive,
  verificarSondaDrive,
} from '../lib/drive';
import type {
  AvisoPagina,
  DestinoLinkDrive,
  DestinoPastaDrive,
  DisponibilidadePastaDrive,
  EscolhaPastaDrive,
  EstadoSondaDrive,
  NivelItem,
  PastaDrive,
  ResultadoSondaDrive,
  SituacaoDrive,
  SondaAtivaDrive,
  CandidataDrive,
} from '../lib/contratos-drive';
import { formatarDataHoraPtBr } from '../lib/formatacao';

export const TITULOS_DESTINO_PASTA: Record<DestinoPastaDrive, string> = {
  raiz: 'Meu Drive',
  openCodeWorkspace: 'OpenCode — workspace',
  openCodeOutputs: 'OpenCode — outputs',
  openCodeLogs: 'OpenCode — logs',
  openCodeDiagnostico: 'OpenCode — diagnóstico',
  midiaEntrada: 'Mídia AV1 — entrada',
  midiaBiblioteca: 'Mídia AV1 — biblioteca',
  midiaEstado: 'Mídia AV1 — estado',
};

export const TEXTO_ORIENTACAO_STREAMING =
  'O modo streaming serve: marque como offline só o que precisar. Não espelhe os 5 TB inteiros neste PC.';

export const TEXTO_PASTAS_SO_EXISTENTES =
  'As pastas só são abertas se já existirem. O aplicativo não cria nem apaga pastas do usuário.';

export const TEXTO_ESTADO_PASTAS =
  '"Encontrada" quer dizer que a pasta aparece neste PC. Não prova que o conteúdo já subiu ou já baixou.';

const APRESENTACAO_PASTA: Record<DisponibilidadePastaDrive, { rotulo: string; nivel: NivelItem }> = {
  disponivelLocalmente: { rotulo: 'Encontrada', nivel: 'ok' },
  somenteNaNuvem: { rotulo: 'Encontrada, só na nuvem', nivel: 'ok' },
  ausente: { rotulo: 'Ausente', nivel: 'atencao' },
  desconhecida: { rotulo: 'Desconhecida', nivel: 'desconhecido' },
  erro: { rotulo: 'Erro na leitura', nivel: 'erro' },
};

export interface PastaApresentada {
  rotulo: string;
  nivel: NivelItem;
  detalhe: string;
  /** O motivo fica visível quando o rótulo sozinho não explica (desconhecida ou erro). */
  mostrarDetalhe: boolean;
}

/** Estado de uma pasta de atalho. `null` para a raiz ou antes da primeira leitura. */
export function pastaApresentada(pastas: PastaDrive[] | undefined, destino: DestinoPastaDrive): PastaApresentada | null {
  const pasta = pastas?.find((item) => item.destino === destino);
  if (!pasta) {
    return null;
  }
  return {
    ...APRESENTACAO_PASTA[pasta.disponibilidade],
    detalhe: pasta.detalhe,
    mostrarDetalhe: pasta.disponibilidade === 'desconhecida' || pasta.disponibilidade === 'erro',
  };
}

/** Ação que pode falhar nesta página. "Tentar de novo" repete exatamente esta ação. */
export type AcaoDrive =
  | { tipo: 'procurar' }
  | { tipo: 'escolher' }
  | { tipo: 'usarCandidata'; indice: number }
  | { tipo: 'emitir' }
  | { tipo: 'verificar' }
  | { tipo: 'pasta'; destino: DestinoPastaDrive }
  | { tipo: 'link'; destino: DestinoLinkDrive };

export function chaveAcaoDrive(acao: AcaoDrive): string {
  if (acao.tipo === 'usarCandidata') {
    return `${acao.tipo}:${acao.indice}`;
  }
  return acao.tipo === 'pasta' || acao.tipo === 'link' ? `${acao.tipo}:${acao.destino}` : acao.tipo;
}

export interface ErroPaginaDrive {
  mensagem: string;
  acao: AcaoDrive;
}

export interface EstadoPaginaDrive {
  /** Chave da operação em curso (`procurar`, `pasta:raiz`...) ou `null`. */
  operacao: string | null;
  situacao: SituacaoDrive | null;
  sonda: SondaAtivaDrive | null;
  resultadoSonda: ResultadoSondaDrive | null;
  /** Aviso da última ação que o justifica (verificação, escolha de pasta, sonda emitida). */
  aviso: AvisoPagina | null;
  erro: ErroPaginaDrive | null;
}

export const ESTADO_INICIAL_DRIVE: EstadoPaginaDrive = {
  operacao: chaveAcaoDrive({ tipo: 'procurar' }),
  situacao: null,
  sonda: null,
  resultadoSonda: null,
  aviso: null,
  erro: null,
};

export type AcaoPaginaDrive =
  | { tipo: 'iniciou'; acao: AcaoDrive }
  | { tipo: 'terminou' }
  | { tipo: 'situacao'; situacao: SituacaoDrive }
  | { tipo: 'aviso'; aviso: AvisoPagina | null }
  | { tipo: 'sonda'; sonda: SondaAtivaDrive }
  | { tipo: 'resultadoSonda'; resultado: ResultadoSondaDrive }
  | { tipo: 'erro'; erro: ErroPaginaDrive };

export function reduzirDrive(estado: EstadoPaginaDrive, acao: AcaoPaginaDrive): EstadoPaginaDrive {
  switch (acao.tipo) {
    case 'iniciou':
      return { ...estado, operacao: chaveAcaoDrive(acao.acao), erro: null };
    case 'terminou':
      return { ...estado, operacao: null };
    case 'situacao':
      return {
        ...estado,
        situacao: acao.situacao,
        sonda: acao.situacao.sonda,
        // Vale a releitura de agora: uma "confirmada" antiga não sobrevive ao reinício da VM.
        resultadoSonda: acao.situacao.resultadoSonda ?? null,
        aviso: acao.situacao.aviso,
        erro: null,
      };
    case 'aviso':
      return { ...estado, aviso: acao.aviso };
    case 'sonda':
      return { ...estado, sonda: acao.sonda, resultadoSonda: null };
    case 'resultadoSonda':
      return { ...estado, resultadoSonda: acao.resultado, aviso: acao.resultado.aviso };
    case 'erro':
      // A emissão apaga a sonda anterior antes de gravar: se falhou, ela não pode continuar na tela.
      return acao.erro.acao.tipo === 'emitir'
        ? { ...estado, erro: acao.erro, sonda: null, resultadoSonda: null, aviso: null }
        : { ...estado, erro: acao.erro };
  }
}

/** Há uma pasta Meu Drive legível. Sem ela, os botões de pasta e de sonda ficam desabilitados. */
export function temRaizEfetiva(estado: EstadoPaginaDrive): boolean {
  return estado.situacao?.raiz.raizEfetiva !== null && estado.situacao?.raiz.raizEfetiva !== undefined;
}

function temRaizSalva(estado: EstadoPaginaDrive): boolean {
  return Boolean(estado.situacao?.raizSalva);
}

/** Motivo mostrado quando um botão depende da pasta Meu Drive. `null` quando há pasta. */
export function motivoSemRaiz(estado: EstadoPaginaDrive): string | null {
  const sugerida = estado.situacao?.raiz.raizSugerida;
  if (sugerida) {
    return `A pasta salva não é o Meu Drive. Use ${sugerida} para liberar estes botões.`;
  }
  if (temRaizEfetiva(estado)) {
    // O Rust só abre pastas e emite sonda na pasta salva: uma achada sozinha ainda precisa da escolha.
    return temRaizSalva(estado) ? null : 'Pasta encontrada, mas ainda não salva. Escolha a pasta para liberar estes botões.';
  }
  if (estado.situacao === null) {
    return 'Procure a pasta Meu Drive antes. Ainda não há leitura do Google Drive.';
  }
  return `Sem pasta Meu Drive legível: ${estado.situacao.raiz.detalhe}`;
}

export function ocupadoDrive(estado: EstadoPaginaDrive): boolean {
  return estado.operacao !== null;
}

/** A pasta salva serve para os botões: legível e sem um Meu Drive dentro dela. */
function raizSalvaUtilizavel(estado: EstadoPaginaDrive): boolean {
  return temRaizEfetiva(estado) && temRaizSalva(estado) && !estado.situacao?.raiz.raizSugerida;
}

export function podeEmitirSonda(estado: EstadoPaginaDrive): boolean {
  return !ocupadoDrive(estado) && raizSalvaUtilizavel(estado);
}

export function podeVerificarSonda(estado: EstadoPaginaDrive): boolean {
  return !ocupadoDrive(estado) && estado.sonda !== null;
}

export function podeAbrirPasta(estado: EstadoPaginaDrive): boolean {
  return !ocupadoDrive(estado) && raizSalvaUtilizavel(estado);
}

export function podeUsarCandidata(estado: EstadoPaginaDrive, candidata: CandidataDrive): boolean {
  return !ocupadoDrive(estado) && candidata.acessivel;
}

/** A candidata é a pasta salva nos ajustes (no Windows, sem diferenciar maiúsculas). */
export function candidataEmUso(estado: EstadoPaginaDrive, candidata: CandidataDrive): boolean {
  return estado.situacao?.raizSalva?.toLowerCase() === candidata.caminho.toLowerCase();
}

export interface SondaApresentada {
  rotulo: string;
  nivel: NivelItem;
  detalhe: string;
}

const ROTULO_SONDA: Record<EstadoSondaDrive, { rotulo: string; nivel: NivelItem }> = {
  aguardando: { rotulo: 'Aguardando resposta', nivel: 'desconhecido' },
  confirmada: { rotulo: 'Confirmada', nivel: 'ok' },
  semRetorno: { rotulo: 'Sem retorno', nivel: 'desconhecido' },
  rejeitada: { rotulo: 'Rejeitada', nivel: 'erro' },
  sessaoAnterior: { rotulo: 'Sessão anterior da VM', nivel: 'desconhecido' },
};

/** Estado da sonda com prazo. Sem sonda, o estado é desconhecido e nada é inventado. */
export function sondaApresentada(sonda: SondaAtivaDrive | null, resultado: ResultadoSondaDrive | null): SondaApresentada {
  if (sonda === null) {
    return { rotulo: 'Desconhecido', nivel: 'desconhecido', detalhe: 'Nenhum pedido de sonda pendente.' };
  }
  const prazo = `Prazo para a VM responder: ${formatarDataHoraPtBr(sonda.prazoLimiteUtc)}.`;
  if (resultado === null) {
    return {
      rotulo: 'Aguardando resposta',
      nivel: 'desconhecido',
      detalhe: `Pedido ${sonda.id} gravado. ${prazo}`,
    };
  }
  const { rotulo, nivel } = ROTULO_SONDA[resultado.estado];
  const motivo = resultado.motivoRejeicao ? ` Motivo: ${resultado.motivoRejeicao}.` : '';
  // O prazo de um pedido de outra sessão não interessa mais.
  const sufixo = resultado.estado === 'sessaoAnterior' ? '' : ` ${prazo}`;
  return { rotulo, nivel, detalhe: `${resultado.mensagem}${motivo}${sufixo}` };
}

/** Lista de origem da pasta Meu Drive: escolhida pela pessoa, achada sozinha, ou ausente. */
export function origemRaiz(situacao: SituacaoDrive): string {
  if (situacao.raiz.raizEfetiva === null) {
    return 'Nenhuma pasta encontrada';
  }
  return situacao.raiz.escolhaUsuarioPrevaleceu
    ? 'Escolhida manualmente (salva nos ajustes)'
    : 'Encontrada automaticamente (não salva)';
}

/**
 * Detalhe da linha "Pasta Meu Drive". O Rust já põe a origem no próprio detalhe ("Encontrada
 * automaticamente (não salva): C:\\..."), então ela só é prefixada quando o detalhe ainda não a traz.
 */
export function detalheRaizDrive(situacao: SituacaoDrive): string {
  const origem = origemRaiz(situacao);
  // A frase com os dois caminhos já está no aviso e nos motivos dos botões.
  if (situacao.raiz.raizSugerida) {
    return `${origem}. Não é o Meu Drive.`;
  }
  const detalhe = situacao.raiz.detalhe.trim();
  if (detalhe === '') {
    return origem;
  }
  if (detalhe.startsWith(origem)) {
    return detalhe;
  }
  const minusculo = detalhe.toLowerCase();
  if (situacao.raiz.raizEfetiva === null) {
    // "Nenhuma pasta encontrada. Nenhuma pasta Meu Drive acessível encontrada." diria a mesma coisa duas vezes.
    return minusculo.includes('nenhuma pasta') ? detalhe : `${origem}. ${detalhe}`;
  }
  const palavraDaOrigem = situacao.raiz.escolhaUsuarioPrevaleceu ? 'manualmente' : 'automaticamente';
  if (minusculo.includes(palavraDaOrigem)) {
    // Detalhe curto só repete a origem ("Pasta encontrada automaticamente."); o longo traz algo a mais.
    return detalhe.split(/\s+/).length <= 6 ? origem : detalhe;
  }
  return `${origem}. ${detalhe}`;
}

export const ROTULO_ULTIMO_SYNC = 'Último sincronismo';
export const TEXTO_SEM_REGISTRO_SYNC = 'Ainda não há registro de sincronismo.';

/** O Rust cita o nome do arquivo (`ultimo-sync.json`); na tela vira "registro de sincronismo". */
export function textoUltimoSync(detalhe: string | null | undefined): string {
  if (detalhe === null || detalhe === undefined || detalhe.trim() === '') {
    return TEXTO_SEM_REGISTRO_SYNC;
  }
  const semArquivo = detalhe
    .replace(/Sem registro ultimo-sync\.json ainda\./g, TEXTO_SEM_REGISTRO_SYNC)
    .replace(/Registro ultimo-sync\.json/g, 'Registro de sincronismo')
    .replace(/Arquivo ultimo-sync\.json/g, 'Registro de sincronismo')
    .replace(/ultimo-sync\.json/g, 'registro de sincronismo');
  return semArquivo;
}

export function textoDetalheCandidata(candidata: CandidataDrive): string {
  if (candidata.tempoEsgotado) {
    return 'Tempo esgotado ao verificar.';
  }
  return candidata.acessivel
    ? `${candidata.origem} • Acessível`
    : `${candidata.origem} • ${candidata.detalhe ?? 'Indisponível'}`;
}

export type ResultadoEscolha =
  | { tipo: 'cancelada' }
  | { tipo: 'concluida'; escolha: EscolhaPastaDrive; situacao: SituacaoDrive }
  | { tipo: 'releituraFalhou'; escolha: EscolhaPastaDrive; erro: unknown };

/**
 * Escolhe a pasta e relê a situação. Cancelar não grava nada. Se a pasta foi salva mas a releitura
 * falhar, devolve a escolha junto com o erro, para a tela mostrar as duas coisas.
 */
export function escolherPastaERelerDrive(): Promise<ResultadoEscolha> {
  return salvarERelerDrive(escolherPastaDrive);
}

/** O mesmo fluxo de escolher, para uma candidata da lista. */
export function usarCandidataERelerDrive(indice: number): Promise<ResultadoEscolha> {
  return salvarERelerDrive(() => usarCandidataDrive(indice));
}

async function salvarERelerDrive(salvar: () => Promise<EscolhaPastaDrive | null>): Promise<ResultadoEscolha> {
  const escolha = await salvar();
  if (escolha === null) {
    return { tipo: 'cancelada' };
  }
  try {
    return { tipo: 'concluida', escolha, situacao: await procurarDrive() };
  } catch (erro: unknown) {
    return { tipo: 'releituraFalhou', escolha, erro };
  }
}

/** Procura o cliente, a pasta e o último sync. Só lê. */
export function procurarSituacaoDrive(): Promise<SituacaoDrive> {
  return procurarDrive();
}

export function emitirSondaPagina(): Promise<SondaAtivaDrive> {
  return emitirSondaDrive();
}

export function verificarSondaPagina(): Promise<ResultadoSondaDrive> {
  return verificarSondaDrive();
}

export function abrirPastaPagina(destino: DestinoPastaDrive): Promise<void> {
  return abrirPastaDrive(destino);
}

export function abrirLinkPagina(destino: DestinoLinkDrive): Promise<void> {
  return abrirLinkDrive(destino);
}

/** Mensagem do erro quando ele é um `Error` com texto; senão, a mensagem padrão da operação. */
export function mensagemDeFalhaDrive(erro: unknown, padrao: string): string {
  return erro instanceof Error && erro.message.trim() !== '' ? erro.message : padrao;
}

export const MENSAGEM_MOTIVO_EMITIR = 'Configure ou procure a pasta Meu Drive antes de emitir a sonda.';

/** Mensagem padrão de cada ação, usada quando o erro não traz texto próprio. */
export function mensagemPadraoDrive(acao: AcaoDrive): string {
  switch (acao.tipo) {
    case 'procurar':
      return 'Não foi possível verificar o Google Drive. Tente de novo.';
    case 'escolher':
      return 'Não foi possível selecionar a pasta. Tente de novo.';
    case 'usarCandidata':
      return 'Não foi possível usar esta pasta. Tente de novo.';
    case 'emitir':
      return 'Não foi possível emitir a sonda. Tente de novo.';
    case 'verificar':
      return 'Não foi possível verificar a resposta da sonda. Tente de novo.';
    case 'pasta':
    case 'link':
      return 'Não foi possível abrir o item escolhido.';
  }
}


/**
 * O erro de uma ação sem pasta Meu Drive legível se resolve escolhendo a pasta à mão. Não se oferece quando
 * a própria escolha foi a ação que falhou: aí "Tentar de novo" já faz o mesmo.
 */
export function oferecerEscolherPasta(estado: EstadoPaginaDrive): boolean {
  return estado.erro !== null && estado.erro.acao.tipo !== 'escolher' && !temRaizEfetiva(estado);
}
