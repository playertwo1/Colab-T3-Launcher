// Contrato dos comandos do Google Drive (ver `central/src-tauri/src/drive.rs`).
// Validação em tempo de execução: campo ausente, tipo errado ou versão diferente viram ContratoInvalidoError.
// Os textos de apresentação vêm prontos do Rust (mesmos do WPF); a interface só mostra.

import {
  lerBooleano,
  lerCampo,
  lerInstante,
  lerOpcao,
  lerRegistro,
  lerTexto,
  lerTextoOuNulo,
  ContratoInvalidoError,
  lerVersaoContrato,
  type Registro,
} from './validacao';

export const NIVEIS_ITEM = ['ok', 'atencao', 'erro', 'desconhecido'] as const;
export type NivelItem = (typeof NIVEIS_ITEM)[number];

export const INSTALACOES_DRIVE = ['desconhecido', 'instalado', 'naoInstalado'] as const;
export type InstalacaoDrive = (typeof INSTALACOES_DRIVE)[number];

export const EXECUCOES_DRIVE = ['desconhecido', 'emExecucao', 'parado'] as const;
export type ExecucaoDrive = (typeof EXECUCOES_DRIVE)[number];

export const ESTADOS_ULTIMO_SYNC = ['ok', 'ausente', 'parcial', 'erro'] as const;
export type EstadoUltimoSync = (typeof ESTADOS_ULTIMO_SYNC)[number];

export const ESTADOS_SONDA_DRIVE = ['aguardando', 'confirmada', 'semRetorno', 'rejeitada', 'sessaoAnterior'] as const;
export type EstadoSondaDrive = (typeof ESTADOS_SONDA_DRIVE)[number];

/** Pastas que a interface pode pedir para abrir. `raiz` é a própria pasta Meu Drive. */
export const DESTINOS_PASTA_DRIVE = [
  'raiz',
  'openCodeWorkspace',
  'openCodeOutputs',
  'openCodeLogs',
  'openCodeDiagnostico',
  'midiaEntrada',
  'midiaBiblioteca',
  'midiaEstado',
] as const;
export type DestinoPastaDrive = (typeof DESTINOS_PASTA_DRIVE)[number];

export const DISPONIBILIDADES_PASTA_DRIVE = [
  'desconhecida',
  'somenteNaNuvem',
  'disponivelLocalmente',
  'ausente',
  'erro',
] as const;
export type DisponibilidadePastaDrive = (typeof DISPONIBILIDADES_PASTA_DRIVE)[number];

/** Links que a interface pode pedir para abrir. O Rust monta a URL; a interface nunca envia uma. */
export const DESTINOS_LINK_DRIVE = [
  'meuDriveWeb',
  'notebookOpencode',
  'notebookMidia',
  'painelOpencode',
] as const;
export type DestinoLinkDrive = (typeof DESTINOS_LINK_DRIVE)[number];

/** Códigos de `ErroComando` do Rust. Desconhecido não é aceito: cai no erro genérico. */
export const CODIGOS_ERRO_DRIVE = [
  'raizNaoConfigurada',
  'operacaoEmAndamento',
  'pastaInvalida',
  'pastaIndisponivel',
  'destinoInvalido',
  'urlInvalida',
  'painelIndisponivel',
  'sondaAusente',
  'cancelado',
  'falha',
] as const;
export type CodigoErroDrive = (typeof CODIGOS_ERRO_DRIVE)[number];

export interface ErroComandoRust {
  codigo: CodigoErroDrive;
  mensagem: string;
}

export interface AvisoPagina {
  nivel: NivelItem;
  texto: string;
}

export interface ClienteDrive {
  instalacao: InstalacaoDrive;
  execucao: ExecucaoDrive;
  nivel: NivelItem;
  detalhe: string;
}

export interface RaizDrive {
  raizEfetiva: string | null;
  escolhaUsuarioPrevaleceu: boolean;
  raizEscolhidaAusente: boolean;
  nivel: NivelItem;
  detalhe: string;
  /** Meu Drive dentro da pasta salva, quando a salva está um nível acima. */
  raizSugerida: string | null;
}

export interface CandidataDrive {
  caminho: string;
  origem: string;
  acessivel: boolean;
  tempoEsgotado: boolean;
  detalhe: string | null;
}

export interface UltimoSyncDrive {
  estado: EstadoUltimoSync;
  nivel: NivelItem;
  detalhe: string;
}

export interface SondaAtivaDrive {
  id: string;
  /** Instante em ISO 8601 (UTC), até quando a VM pode responder. */
  prazoLimiteUtc: string;
}

export interface ResultadoSondaDrive {
  estado: EstadoSondaDrive;
  id: string;
  mensagem: string;
  motivoRejeicao: string | null;
  aviso: AvisoPagina;
}

/** Estado local de uma pasta de atalho (só atributos; não prova envio à nuvem). */
export interface PastaDrive {
  destino: DestinoPastaDrive;
  disponibilidade: DisponibilidadePastaDrive;
  detalhe: string;
}

/** Resposta de `drive_procurar`. */
export interface SituacaoDrive {
  versaoContrato: 1;
  /** Pasta salva nos ajustes. Pode diferir da efetiva encontrada automaticamente. */
  raizSalva: string | null;
  cliente: ClienteDrive;
  raiz: RaizDrive;
  candidatas: CandidataDrive[];
  ultimoSync: UltimoSyncDrive | null;
  sonda: SondaAtivaDrive | null;
  /** Sonda ativa relida agora; nulo sem sonda ou se a leitura não terminou. */
  resultadoSonda: ResultadoSondaDrive | null;
  pastas: PastaDrive[];
  aviso: AvisoPagina | null;
}

/** Resposta de `drive_usar_candidata` e de `drive_escolher_pasta` quando uma pasta foi escolhida (cancelar devolve `null`). */
export interface EscolhaPastaDrive {
  versaoContrato: 1;
  raizSalva: string;
  ultimoSync: UltimoSyncDrive | null;
  /** Nula quando a raiz mudou e a sonda anterior foi descartada. */
  sonda: SondaAtivaDrive | null;
  aviso: AvisoPagina;
}

function lerNivel(registro: Registro, nome: string, caminho: string): NivelItem {
  return lerOpcao(lerCampo(registro, nome, caminho), NIVEIS_ITEM, `${caminho}.${nome}`, 'nível');
}

export function lerErroComando(valor: unknown): ErroComandoRust {
  const registro = lerRegistro(valor, 'erro');
  return {
    codigo: lerOpcao(lerCampo(registro, 'codigo', 'erro'), CODIGOS_ERRO_DRIVE, 'erro.codigo', 'código'),
    mensagem: lerTexto(registro, 'mensagem', 'erro'),
  };
}

export function lerAvisoPagina(valor: unknown, caminho: string): AvisoPagina {
  const registro = lerRegistro(valor, caminho);
  return {
    nivel: lerNivel(registro, 'nivel', caminho),
    texto: lerTexto(registro, 'texto', caminho),
  };
}

function lerAvisoOuNulo(registro: Registro, nome: string, caminho: string): AvisoPagina | null {
  const valor = lerCampo(registro, nome, caminho);
  return valor === null ? null : lerAvisoPagina(valor, `${caminho}.${nome}`);
}

function lerClienteDrive(valor: unknown, caminho: string): ClienteDrive {
  const registro = lerRegistro(valor, caminho);
  return {
    instalacao: lerOpcao(lerCampo(registro, 'instalacao', caminho), INSTALACOES_DRIVE, `${caminho}.instalacao`, 'instalação'),
    execucao: lerOpcao(lerCampo(registro, 'execucao', caminho), EXECUCOES_DRIVE, `${caminho}.execucao`, 'execução'),
    nivel: lerNivel(registro, 'nivel', caminho),
    detalhe: lerTexto(registro, 'detalhe', caminho),
  };
}

function lerRaizDrive(valor: unknown, caminho: string): RaizDrive {
  const registro = lerRegistro(valor, caminho);
  return {
    raizEfetiva: lerTextoOuNulo(registro, 'raizEfetiva', caminho),
    escolhaUsuarioPrevaleceu: lerBooleano(registro, 'escolhaUsuarioPrevaleceu', caminho),
    raizEscolhidaAusente: lerBooleano(registro, 'raizEscolhidaAusente', caminho),
    nivel: lerNivel(registro, 'nivel', caminho),
    detalhe: lerTexto(registro, 'detalhe', caminho),
    raizSugerida: lerTextoOuNulo(registro, 'raizSugerida', caminho),
  };
}

function lerCandidataDrive(valor: unknown, caminho: string): CandidataDrive {
  const registro = lerRegistro(valor, caminho);
  return {
    caminho: lerTexto(registro, 'caminho', caminho),
    origem: lerTexto(registro, 'origem', caminho),
    acessivel: lerBooleano(registro, 'acessivel', caminho),
    tempoEsgotado: lerBooleano(registro, 'tempoEsgotado', caminho),
    detalhe: lerTextoOuNulo(registro, 'detalhe', caminho),
  };
}

function lerUltimoSync(valor: unknown, caminho: string): UltimoSyncDrive {
  const registro = lerRegistro(valor, caminho);
  return {
    estado: lerOpcao(lerCampo(registro, 'estado', caminho), ESTADOS_ULTIMO_SYNC, `${caminho}.estado`, 'estado'),
    nivel: lerNivel(registro, 'nivel', caminho),
    detalhe: lerTexto(registro, 'detalhe', caminho),
  };
}

function lerUltimoSyncOuNulo(registro: Registro, nome: string, caminho: string): UltimoSyncDrive | null {
  const valor = lerCampo(registro, nome, caminho);
  return valor === null ? null : lerUltimoSync(valor, `${caminho}.${nome}`);
}

/** Valida uma sonda ativa (a ausência de sonda é tratada pelo chamador, com `null`). */
export function lerSondaAtivaDrive(valor: unknown, caminho: string): SondaAtivaDrive {
  const registro = lerRegistro(valor, caminho);
  return {
    id: lerTexto(registro, 'id', caminho),
    prazoLimiteUtc: lerInstante(registro, 'prazoLimiteUtc', caminho),
  };
}

function lerSondaOuNula(registro: Registro, nome: string, caminho: string): SondaAtivaDrive | null {
  const valor = lerCampo(registro, nome, caminho);
  return valor === null ? null : lerSondaAtivaDrive(valor, `${caminho}.${nome}`);
}

export function lerResultadoSondaDrive(valor: unknown): ResultadoSondaDrive {
  const registro = lerRegistro(valor, 'sonda');
  const aviso = lerAvisoPagina(lerCampo(registro, 'aviso', 'sonda'), 'sonda.aviso');
  return {
    estado: lerOpcao(lerCampo(registro, 'estado', 'sonda'), ESTADOS_SONDA_DRIVE, 'sonda.estado', 'estado da sonda'),
    id: lerTexto(registro, 'id', 'sonda'),
    mensagem: lerTexto(registro, 'mensagem', 'sonda'),
    motivoRejeicao: lerTextoOuNulo(registro, 'motivoRejeicao', 'sonda'),
    aviso,
  };
}

function lerPastaDrive(valor: unknown, caminho: string): PastaDrive {
  const registro = lerRegistro(valor, caminho);
  return {
    destino: lerOpcao(lerCampo(registro, 'destino', caminho), DESTINOS_PASTA_DRIVE, `${caminho}.destino`, 'destino'),
    disponibilidade: lerOpcao(
      lerCampo(registro, 'disponibilidade', caminho),
      DISPONIBILIDADES_PASTA_DRIVE,
      `${caminho}.disponibilidade`,
      'disponibilidade',
    ),
    detalhe: lerTexto(registro, 'detalhe', caminho),
  };
}

/** Valida a resposta de `drive_procurar`. */
export function lerSituacaoDrive(valor: unknown): SituacaoDrive {
  const registro = lerRegistro(valor, 'situacao');
  lerVersaoContrato(registro, 'situacao');
  const candidatas = lerCampo(registro, 'candidatas', 'situacao');
  if (!Array.isArray(candidatas)) {
    throw new ContratoInvalidoError('situacao.candidatas', 'esperada uma lista');
  }
  const pastas = lerCampo(registro, 'pastas', 'situacao');
  if (!Array.isArray(pastas)) {
    throw new ContratoInvalidoError('situacao.pastas', 'esperada uma lista');
  }
  const resultadoSonda = lerCampo(registro, 'resultadoSonda', 'situacao');
  return {
    versaoContrato: 1,
    raizSalva: lerTextoOuNulo(registro, 'raizSalva', 'situacao'),
    cliente: lerClienteDrive(lerCampo(registro, 'cliente', 'situacao'), 'situacao.cliente'),
    raiz: lerRaizDrive(lerCampo(registro, 'raiz', 'situacao'), 'situacao.raiz'),
    candidatas: candidatas.map((item, indice) => lerCandidataDrive(item, `situacao.candidatas[${indice}]`)),
    ultimoSync: lerUltimoSyncOuNulo(registro, 'ultimoSync', 'situacao'),
    sonda: lerSondaOuNula(registro, 'sonda', 'situacao'),
    resultadoSonda: resultadoSonda === null ? null : lerResultadoSondaDrive(resultadoSonda),
    pastas: pastas.map((item, indice) => lerPastaDrive(item, `situacao.pastas[${indice}]`)),
    aviso: lerAvisoOuNulo(registro, 'aviso', 'situacao'),
  };
}

/** Valida a resposta de `drive_escolher_pasta` (sem o caso de cancelamento, que é `null`). */
export function lerEscolhaPastaDrive(valor: unknown): EscolhaPastaDrive {
  const registro = lerRegistro(valor, 'escolha');
  lerVersaoContrato(registro, 'escolha');
  return {
    versaoContrato: 1,
    raizSalva: lerTexto(registro, 'raizSalva', 'escolha'),
    ultimoSync: lerUltimoSyncOuNulo(registro, 'ultimoSync', 'escolha'),
    sonda: lerSondaOuNula(registro, 'sonda', 'escolha'),
    aviso: lerAvisoPagina(lerCampo(registro, 'aviso', 'escolha'), 'escolha.aviso'),
  };
}
