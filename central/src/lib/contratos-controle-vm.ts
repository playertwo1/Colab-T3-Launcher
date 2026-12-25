// Contrato dos comandos de controle da VM (página Compatibilidade) e do evento `vm://progresso`
// (ver `central/src-tauri/src/vm_controle.rs`). Validação em tempo de execução: campo ausente,
// tipo errado, versão diferente ou evento desconhecido viram ContratoInvalidoError.

import {
  lerBooleano,
  lerCampo,
  lerInteiro,
  lerInteiroOuNulo,
  lerLista,
  lerOpcao,
  lerRegistro,
  lerTexto,
  lerTextoOuNulo,
  lerVersaoContrato,
  ContratoInvalidoError,
  type Registro,
} from './validacao';
import { NIVEIS_ITEM } from './contratos-drive';

/** Os quatro níveis do `EstadoItem` mais `andamento` (operação em curso). */
export const NIVEIS_AVISO = [...NIVEIS_ITEM, 'andamento'] as const;
export type NivelAviso = (typeof NIVEIS_AVISO)[number];

export interface AvisoVm {
  nivel: NivelAviso;
  texto: string;
}

/**
 * Códigos de `ErroComando` do Rust. Valor fora da lista não é aceito: a mensagem padrão da
 * operação é usada no lugar.
 */
export const CODIGOS_ERRO_CONTROLE = [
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
  'launcherAusente',
  'perfilInvalido',
  'operacaoVmEmAndamento',
  'confirmacaoNecessaria',
  'trocaInvalida',
] as const;
export type CodigoErroControle = (typeof CODIGOS_ERRO_CONTROLE)[number];

export interface ErroControleRust {
  codigo: CodigoErroControle;
  mensagem: string;
}

export function lerErroControle(valor: unknown): ErroControleRust {
  const registro = lerRegistro(valor, 'erro');
  return {
    codigo: lerOpcao(lerCampo(registro, 'codigo', 'erro'), CODIGOS_ERRO_CONTROLE, 'erro.codigo', 'código'),
    mensagem: lerTexto(registro, 'mensagem', 'erro'),
  };
}

export function lerAviso(valor: unknown, caminho: string): AvisoVm {
  const registro = lerRegistro(valor, caminho);
  return {
    nivel: lerOpcao(lerCampo(registro, 'nivel', caminho), NIVEIS_AVISO, `${caminho}.nivel`, 'nível'),
    texto: lerTexto(registro, 'texto', caminho),
  };
}

export function lerAvisoOuNulo(registro: Registro, nome: string, caminho: string): AvisoVm | null {
  const valor = lerCampo(registro, nome, caminho);
  return valor === null ? null : lerAviso(valor, `${caminho}.${nome}`);
}

export function lerNivelAviso(registro: Registro, nome: string, caminho: string): NivelAviso {
  return lerOpcao(lerCampo(registro, nome, caminho), NIVEIS_AVISO, `${caminho}.${nome}`, 'nível');
}

// --- Perfis -----------------------------------------------------------------------------------

export interface PerfilVm {
  indice: number;
  nome: string;
  gpu: string;
  modelo: string;
  vramMinimaMib: number;
  contexto: number;
  resumo: string;
}

export interface PerfisVm {
  versaoContrato: 1;
  perfis: PerfilVm[];
}

function lerPerfilVm(valor: unknown, caminho: string): PerfilVm {
  const registro = lerRegistro(valor, caminho);
  return {
    indice: lerInteiro(registro, 'indice', caminho),
    nome: lerTexto(registro, 'nome', caminho),
    gpu: lerTexto(registro, 'gpu', caminho),
    modelo: lerTexto(registro, 'modelo', caminho),
    vramMinimaMib: lerInteiro(registro, 'vramMinimaMib', caminho),
    contexto: lerInteiro(registro, 'contexto', caminho),
    resumo: lerTexto(registro, 'resumo', caminho),
  };
}

export function lerPerfisVm(valor: unknown): PerfisVm {
  const registro = lerRegistro(valor, 'perfis');
  return {
    versaoContrato: lerVersaoContrato(registro, 'perfis'),
    perfis: lerLista(registro, 'perfis', 'perfis').map((perfil, i) => lerPerfilVm(perfil, `perfis.perfis[${i}]`)),
  };
}

// --- Status -----------------------------------------------------------------------------------

export const ESTADOS_SESSAO_COLAB = ['desconhecido', 'parada', 'iniciando', 'pronta', 'naoRegistrada'] as const;
export type EstadoSessaoColab = (typeof ESTADOS_SESSAO_COLAB)[number];

export const STATUS_TUNEL = ['aberto', 'somentePorta', 'fechado', 'inativo', 'orfao', 'desconhecido'] as const;
export type StatusTunel = (typeof STATUS_TUNEL)[number];

/** Estado de `--status-json`. Texto ausente vem como "Desconhecido", nunca vazio. */
export interface StatusVm {
  estado: EstadoSessaoColab;
  estadoTexto: string;
  gpuTexto: string;
  vramTexto: string;
  ollamaTexto: string;
  modelo: string | null;
  portaLocal: number;
  endpointUrl: string;
  tunelAtivo: boolean | null;
  portaSshAberta: boolean | null;
  apiAcessivel: boolean | null;
  statusTunel: StatusTunel;
  statusTunelTexto: string;
  ultimaLeitura: string | null;
  perfil: string | null;
  fase: string | null;
  nivel: NivelAviso;
}

function lerBooleanoOuNulo(registro: Registro, nome: string, caminho: string): boolean | null {
  const valor = lerCampo(registro, nome, caminho);
  if (valor === null) {
    return null;
  }
  if (typeof valor !== 'boolean') {
    throw new ContratoInvalidoError(`${caminho}.${nome}`, 'esperado booleano ou nulo');
  }
  return valor;
}

export function lerStatusVm(valor: unknown, caminho: string): StatusVm {
  const registro = lerRegistro(valor, caminho);
  return {
    estado: lerOpcao(lerCampo(registro, 'estado', caminho), ESTADOS_SESSAO_COLAB, `${caminho}.estado`, 'estado'),
    estadoTexto: lerTexto(registro, 'estadoTexto', caminho),
    gpuTexto: lerTexto(registro, 'gpuTexto', caminho),
    vramTexto: lerTexto(registro, 'vramTexto', caminho),
    ollamaTexto: lerTexto(registro, 'ollamaTexto', caminho),
    modelo: lerTextoOuNulo(registro, 'modelo', caminho),
    portaLocal: lerInteiro(registro, 'portaLocal', caminho),
    endpointUrl: lerTexto(registro, 'endpointUrl', caminho),
    tunelAtivo: lerBooleanoOuNulo(registro, 'tunelAtivo', caminho),
    portaSshAberta: lerBooleanoOuNulo(registro, 'portaSshAberta', caminho),
    apiAcessivel: lerBooleanoOuNulo(registro, 'apiAcessivel', caminho),
    statusTunel: lerOpcao(lerCampo(registro, 'statusTunel', caminho), STATUS_TUNEL, `${caminho}.statusTunel`, 'status do túnel'),
    statusTunelTexto: lerTexto(registro, 'statusTunelTexto', caminho),
    ultimaLeitura: lerTextoOuNulo(registro, 'ultimaLeitura', caminho),
    perfil: lerTextoOuNulo(registro, 'perfil', caminho),
    fase: lerTextoOuNulo(registro, 'fase', caminho),
    nivel: lerNivelAviso(registro, 'nivel', caminho),
  };
}

function lerStatusOuNulo(registro: Registro, caminho: string): StatusVm | null {
  const valor = lerCampo(registro, 'status', caminho);
  return valor === null ? null : lerStatusVm(valor, `${caminho}.status`);
}

// --- Operações --------------------------------------------------------------------------------

export const TIPOS_OPERACAO_VM = ['iniciar', 'parar', 'status', 'reabrirTunel'] as const;
export type TipoOperacaoVm = (typeof TIPOS_OPERACAO_VM)[number];

export const RESULTADOS_OPERACAO_VM = ['sucesso', 'falha', 'cancelada'] as const;
export type ResultadoOperacaoVm = (typeof RESULTADOS_OPERACAO_VM)[number];

/** Por que o início nem chegou a reservar a VM. */
export const BLOQUEIOS_INICIO = ['outraInstancia', 'sessaoExistente', 'consultaDesconhecida'] as const;
export type BloqueioInicio = (typeof BLOQUEIOS_INICIO)[number];

export interface OperacaoVm {
  idOperacao: string;
  tipo: TipoOperacaoVm;
  perfil: number | null;
  cancelamentoSolicitado: boolean;
}

/** Tudo para reabrir a página sem perder a operação, a fase e o registro. */
export interface SituacaoControleVm {
  versaoContrato: 1;
  launcherDisponivel: boolean;
  operacao: OperacaoVm | null;
  fase: string;
  linhas: string[];
  status: StatusVm | null;
  sessaoAtivaConhecida: boolean;
  resumo: string;
  nivelResumo: NivelAviso;
  aviso: AvisoVm | null;
}

function lerOperacaoVm(valor: unknown, caminho: string): OperacaoVm {
  const registro = lerRegistro(valor, caminho);
  return {
    idOperacao: lerTexto(registro, 'idOperacao', caminho),
    tipo: lerOpcao(lerCampo(registro, 'tipo', caminho), TIPOS_OPERACAO_VM, `${caminho}.tipo`, 'tipo'),
    perfil: lerInteiroOuNulo(registro, 'perfil', caminho),
    cancelamentoSolicitado: lerBooleano(registro, 'cancelamentoSolicitado', caminho),
  };
}

export function lerSituacaoControleVm(valor: unknown): SituacaoControleVm {
  const registro = lerRegistro(valor, 'situacao');
  const operacao = lerCampo(registro, 'operacao', 'situacao');
  return {
    versaoContrato: lerVersaoContrato(registro, 'situacao'),
    launcherDisponivel: lerBooleano(registro, 'launcherDisponivel', 'situacao'),
    operacao: operacao === null ? null : lerOperacaoVm(operacao, 'situacao.operacao'),
    fase: lerTexto(registro, 'fase', 'situacao'),
    linhas: lerLista(registro, 'linhas', 'situacao').map((linha, i) => {
      if (typeof linha !== 'string') {
        throw new ContratoInvalidoError(`situacao.linhas[${i}]`, 'esperado texto');
      }
      return linha;
    }),
    status: lerStatusOuNulo(registro, 'situacao'),
    sessaoAtivaConhecida: lerBooleano(registro, 'sessaoAtivaConhecida', 'situacao'),
    resumo: lerTexto(registro, 'resumo', 'situacao'),
    nivelResumo: lerNivelAviso(registro, 'nivelResumo', 'situacao'),
    aviso: lerAvisoOuNulo(registro, 'aviso', 'situacao'),
  };
}

/** Resposta de `vm_iniciar` e `troca_iniciar`/`troca_retomar`: o resto chega por evento. */
export interface OperacaoIniciada {
  versaoContrato: 1;
  idOperacao: string;
}

export function lerOperacaoIniciada(valor: unknown): OperacaoIniciada {
  const registro = lerRegistro(valor, 'operacao');
  return {
    versaoContrato: lerVersaoContrato(registro, 'operacao'),
    idOperacao: lerTexto(registro, 'idOperacao', 'operacao'),
  };
}

export interface ResultadoStatusVm {
  versaoContrato: 1;
  idOperacao: string;
  sucesso: boolean;
  fase: string;
  aviso: AvisoVm;
  status: StatusVm | null;
}

export function lerResultadoStatusVm(valor: unknown): ResultadoStatusVm {
  const registro = lerRegistro(valor, 'status');
  return {
    versaoContrato: lerVersaoContrato(registro, 'status'),
    idOperacao: lerTexto(registro, 'idOperacao', 'status'),
    sucesso: lerBooleano(registro, 'sucesso', 'status'),
    fase: lerTexto(registro, 'fase', 'status'),
    aviso: lerAviso(lerCampo(registro, 'aviso', 'status'), 'status.aviso'),
    status: lerStatusOuNulo(registro, 'status'),
  };
}

export interface ResultadoPararVm {
  versaoContrato: 1;
  idOperacao: string;
  confirmada: boolean;
  fase: string;
  aviso: AvisoVm;
  status: StatusVm | null;
}

export function lerResultadoPararVm(valor: unknown): ResultadoPararVm {
  const registro = lerRegistro(valor, 'parada');
  return {
    versaoContrato: lerVersaoContrato(registro, 'parada'),
    idOperacao: lerTexto(registro, 'idOperacao', 'parada'),
    confirmada: lerBooleano(registro, 'confirmada', 'parada'),
    fase: lerTexto(registro, 'fase', 'parada'),
    aviso: lerAviso(lerCampo(registro, 'aviso', 'parada'), 'parada.aviso'),
    status: lerStatusOuNulo(registro, 'parada'),
  };
}

export interface CancelamentoVm {
  versaoContrato: 1;
  solicitado: boolean;
  mensagem: string;
}

export function lerCancelamentoVm(valor: unknown): CancelamentoVm {
  const registro = lerRegistro(valor, 'cancelamento');
  return {
    versaoContrato: lerVersaoContrato(registro, 'cancelamento'),
    solicitado: lerBooleano(registro, 'solicitado', 'cancelamento'),
    mensagem: lerTexto(registro, 'mensagem', 'cancelamento'),
  };
}

// --- Evento `vm://progresso` ------------------------------------------------------------------

export type EventoVm =
  | { tipo: 'iniciada'; idOperacao: string; operacao: TipoOperacaoVm; perfil: number | null }
  | { tipo: 'fase'; idOperacao: string; fase: string }
  | { tipo: 'linha'; idOperacao: string; linha: string }
  | {
      tipo: 'terminou';
      idOperacao: string;
      operacao: TipoOperacaoVm;
      resultado: ResultadoOperacaoVm;
      fase: string;
      aviso: AvisoVm;
      bloqueio: BloqueioInicio | null;
      status: StatusVm | null;
    };

export function lerEventoVm(valor: unknown): EventoVm {
  const registro = lerRegistro(valor, 'evento');
  lerVersaoContrato(registro, 'evento');
  const tipo = lerOpcao(
    lerCampo(registro, 'tipo', 'evento'),
    ['iniciada', 'fase', 'linha', 'terminou'] as const,
    'evento.tipo',
    'tipo de evento',
  );
  const idOperacao = lerTexto(registro, 'idOperacao', 'evento');
  switch (tipo) {
    case 'iniciada':
      return {
        tipo,
        idOperacao,
        operacao: lerOpcao(lerCampo(registro, 'operacao', 'evento'), TIPOS_OPERACAO_VM, 'evento.operacao', 'operação'),
        perfil: lerInteiroOuNulo(registro, 'perfil', 'evento'),
      };
    case 'fase':
      return { tipo, idOperacao, fase: lerTexto(registro, 'fase', 'evento') };
    case 'linha':
      return { tipo, idOperacao, linha: lerTexto(registro, 'linha', 'evento') };
    case 'terminou': {
      const bloqueio = lerCampo(registro, 'bloqueio', 'evento');
      return {
        tipo,
        idOperacao,
        operacao: lerOpcao(lerCampo(registro, 'operacao', 'evento'), TIPOS_OPERACAO_VM, 'evento.operacao', 'operação'),
        resultado: lerOpcao(
          lerCampo(registro, 'resultado', 'evento'),
          RESULTADOS_OPERACAO_VM,
          'evento.resultado',
          'resultado',
        ),
        fase: lerTexto(registro, 'fase', 'evento'),
        aviso: lerAviso(lerCampo(registro, 'aviso', 'evento'), 'evento.aviso'),
        bloqueio: bloqueio === null ? null : lerOpcao(bloqueio, BLOQUEIOS_INICIO, 'evento.bloqueio', 'bloqueio'),
        status: lerStatusOuNulo(registro, 'evento'),
      };
    }
  }
}

// --- Reabertura do túnel SSH, sonda de porta, teste de modelo e watchdog ----------------------

export interface ResultadoReabrirTunel {
  versaoContrato: 1;
  idOperacao: string;
  sucesso: boolean;
  fase: string;
  aviso: AvisoVm;
  status: StatusVm | null;
}

export function lerResultadoReabrirTunel(valor: unknown): ResultadoReabrirTunel {
  const registro = lerRegistro(valor, 'reabertura');
  return {
    versaoContrato: lerVersaoContrato(registro, 'reabertura'),
    idOperacao: lerTexto(registro, 'idOperacao', 'reabertura'),
    sucesso: lerBooleano(registro, 'sucesso', 'reabertura'),
    fase: lerTexto(registro, 'fase', 'reabertura'),
    aviso: lerAviso(lerCampo(registro, 'aviso', 'reabertura'), 'reabertura.aviso'),
    status: lerStatusOuNulo(registro, 'reabertura'),
  };
}

export interface SondaPorta {
  versaoContrato: 1;
  porta: number;
  endpointUrl: string;
  portaAberta: boolean;
  apiRespondendo: boolean;
  modelos: string[];
  latenciaMs: number | null;
  detalhe: string;
}

export function lerSondaPorta(valor: unknown, caminho = 'sondaPorta'): SondaPorta {
  const registro = lerRegistro(valor, caminho);
  return {
    versaoContrato: lerVersaoContrato(registro, caminho),
    porta: lerInteiro(registro, 'porta', caminho),
    endpointUrl: lerTexto(registro, 'endpointUrl', caminho),
    portaAberta: lerBooleano(registro, 'portaAberta', caminho),
    apiRespondendo: lerBooleano(registro, 'apiRespondendo', caminho),
    modelos: lerLista(registro, 'modelos', caminho).map((modelo, i) => {
      if (typeof modelo !== 'string') {
        throw new ContratoInvalidoError(`${caminho}.modelos[${i}]`, 'esperado texto');
      }
      return modelo;
    }),
    latenciaMs: lerInteiroOuNulo(registro, 'latenciaMs', caminho),
    detalhe: lerTexto(registro, 'detalhe', caminho),
  };
}

export interface ResultadoTesteModelo {
  versaoContrato: 1;
  sucesso: boolean;
  modelo: string;
  resposta: string | null;
  latenciaMs: number | null;
  detalhe: string;
}

export function lerResultadoTesteModelo(valor: unknown): ResultadoTesteModelo {
  const registro = lerRegistro(valor, 'testeModelo');
  return {
    versaoContrato: lerVersaoContrato(registro, 'testeModelo'),
    sucesso: lerBooleano(registro, 'sucesso', 'testeModelo'),
    modelo: lerTexto(registro, 'modelo', 'testeModelo'),
    resposta: lerTextoOuNulo(registro, 'resposta', 'testeModelo'),
    latenciaMs: lerInteiroOuNulo(registro, 'latenciaMs', 'testeModelo'),
    detalhe: lerTexto(registro, 'detalhe', 'testeModelo'),
  };
}

export const TIPOS_ALERTA_WATCHDOG = ['vmFechou', 'tunelCaiu', 'apiSemResposta', 'falhaConsulta'] as const;
export type TipoAlertaWatchdog = (typeof TIPOS_ALERTA_WATCHDOG)[number];

export interface AlertaWatchdog {
  tipo: TipoAlertaWatchdog;
  nivel: NivelAviso;
  mensagem: string;
}

function lerAlertaWatchdogOuNulo(registro: Registro, caminho: string): AlertaWatchdog | null {
  const valor = lerCampo(registro, 'alerta', caminho);
  if (valor === null) {
    return null;
  }
  const obj = lerRegistro(valor, `${caminho}.alerta`);
  return {
    tipo: lerOpcao(lerCampo(obj, 'tipo', `${caminho}.alerta`), TIPOS_ALERTA_WATCHDOG, `${caminho}.alerta.tipo`, 'alerta'),
    nivel: lerNivelAviso(obj, 'nivel', `${caminho}.alerta`),
    mensagem: lerTexto(obj, 'mensagem', `${caminho}.alerta`),
  };
}

export interface SituacaoWatchdog {
  versaoContrato: 1;
  ativo: boolean;
  intervaloSegundos: number;
  verificando: boolean;
  ultimaVerificacaoUtc: string | null;
  statusVm: StatusVm | null;
  sondaPorta: SondaPorta | null;
  alerta: AlertaWatchdog | null;
}

export function lerSituacaoWatchdog(valor: unknown): SituacaoWatchdog {
  const registro = lerRegistro(valor, 'watchdog');
  const statusVmBruto = lerCampo(registro, 'statusVm', 'watchdog');
  const sondaBruta = lerCampo(registro, 'sondaPorta', 'watchdog');
  return {
    versaoContrato: lerVersaoContrato(registro, 'watchdog'),
    ativo: lerBooleano(registro, 'ativo', 'watchdog'),
    intervaloSegundos: lerInteiro(registro, 'intervaloSegundos', 'watchdog'),
    verificando: lerBooleano(registro, 'verificando', 'watchdog'),
    ultimaVerificacaoUtc: lerTextoOuNulo(registro, 'ultimaVerificacaoUtc', 'watchdog'),
    statusVm: statusVmBruto === null ? null : lerStatusVm(statusVmBruto, 'watchdog.statusVm'),
    sondaPorta: sondaBruta === null ? null : lerSondaPorta(sondaBruta, 'watchdog.sondaPorta'),
    alerta: lerAlertaWatchdogOuNulo(registro, 'watchdog'),
  };
}
