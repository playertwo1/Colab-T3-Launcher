// Contrato dos comandos da página Sessão (estado das VMs, conferência, abrir notebook e troca de
// VM) e do evento `sessao://troca` (ver `central/src-tauri/src/sessao.rs`).

import {
  lerBooleano,
  lerCampo,
  lerInstante,
  lerInteiro,
  lerLista,
  lerOpcao,
  lerRegistro,
  lerTexto,
  lerTextoOuNulo,
  lerVersaoContrato,
  ContratoInvalidoError,
  type Registro,
} from './validacao';
import {
  lerAviso,
  lerAvisoOuNulo,
  lerNivelAviso,
  type AvisoVm,
  type NivelAviso,
} from './contratos-controle-vm';
import { SITUACOES_VM, type SituacaoVm } from './contratos-vm';

export const MODALIDADES = ['openCode', 'midia'] as const;
export type Modalidade = (typeof MODALIDADES)[number];

export function lerModalidade(valor: unknown, caminho: string): Modalidade {
  return lerOpcao(valor, MODALIDADES, caminho, 'modalidade');
}

export const SITUACOES_PASSO = ['concluido', 'interrompido', 'emAndamento', 'cancelado', 'pendente'] as const;
export type SituacaoPasso = (typeof SITUACOES_PASSO)[number];

export interface CartaoModalidade {
  modalidade: Modalidade;
  titulo: string;
  descricao: string;
  situacao: SituacaoVm | null;
  situacaoTexto: string;
  nivel: NivelAviso;
  bloqueado: boolean;
  motivoBloqueio: string | null;
  /** A abertura exige o diálogo "Abrir mesmo assim" / "Já conferi, abrir". */
  exigeConfirmacao: boolean;
  notebookDisponivel: boolean;
}

export interface PassoTroca {
  numero: number;
  passo: string;
  titulo: string;
  situacao: SituacaoPasso;
  situacaoTexto: string;
  nivel: NivelAviso;
}

export interface DirecaoTroca {
  origem: Modalidade;
  destino: Modalidade;
  rotulo: string;
}

export interface Troca {
  idTroca: string;
  origem: Modalidade;
  destino: Modalidade;
  estado: string;
  resumo: string;
  motivo: string | null;
  proximaAcao: string | null;
  passos: PassoTroca[];
  pendente: boolean;
  podeCancelar: boolean;
  podeRetomar: boolean;
  emAndamento: boolean;
  novaReservaLiberada: boolean;
  atualizadoEm: string;
}

export interface SessaoEstado {
  versaoContrato: 1;
  raizConfigurada: boolean;
  cartoes: CartaoModalidade[];
  direcoes: DirecaoTroca[];
  resumoTroca: string;
  troca: Troca | null;
  passos: PassoTroca[];
  operacaoEmAndamento: boolean;
  podeIniciarTroca: boolean;
  podeRetomarTroca: boolean;
  podeCancelarTroca: boolean;
  aviso: AvisoVm | null;
}

function lerCartao(valor: unknown, caminho: string): CartaoModalidade {
  const registro = lerRegistro(valor, caminho);
  const situacao = lerCampo(registro, 'situacao', caminho);
  return {
    modalidade: lerModalidade(lerCampo(registro, 'modalidade', caminho), `${caminho}.modalidade`),
    titulo: lerTexto(registro, 'titulo', caminho),
    descricao: lerTexto(registro, 'descricao', caminho),
    situacao: situacao === null ? null : lerOpcao(situacao, SITUACOES_VM, `${caminho}.situacao`, 'situação'),
    situacaoTexto: lerTexto(registro, 'situacaoTexto', caminho),
    nivel: lerNivelAviso(registro, 'nivel', caminho),
    bloqueado: lerBooleano(registro, 'bloqueado', caminho),
    motivoBloqueio: lerTextoOuNulo(registro, 'motivoBloqueio', caminho),
    exigeConfirmacao: lerBooleano(registro, 'exigeConfirmacao', caminho),
    notebookDisponivel: lerBooleano(registro, 'notebookDisponivel', caminho),
  };
}

function lerPasso(valor: unknown, caminho: string): PassoTroca {
  const registro = lerRegistro(valor, caminho);
  return {
    numero: lerInteiro(registro, 'numero', caminho),
    passo: lerTexto(registro, 'passo', caminho),
    titulo: lerTexto(registro, 'titulo', caminho),
    situacao: lerOpcao(lerCampo(registro, 'situacao', caminho), SITUACOES_PASSO, `${caminho}.situacao`, 'situação'),
    situacaoTexto: lerTexto(registro, 'situacaoTexto', caminho),
    nivel: lerNivelAviso(registro, 'nivel', caminho),
  };
}

function lerPassos(registro: Registro, nome: string, caminho: string): PassoTroca[] {
  return lerLista(registro, nome, caminho).map((passo, i) => lerPasso(passo, `${caminho}.${nome}[${i}]`));
}

function lerDirecao(valor: unknown, caminho: string): DirecaoTroca {
  const registro = lerRegistro(valor, caminho);
  return {
    origem: lerModalidade(lerCampo(registro, 'origem', caminho), `${caminho}.origem`),
    destino: lerModalidade(lerCampo(registro, 'destino', caminho), `${caminho}.destino`),
    rotulo: lerTexto(registro, 'rotulo', caminho),
  };
}

export function lerTroca(valor: unknown, caminho: string): Troca {
  const registro = lerRegistro(valor, caminho);
  return {
    idTroca: lerTexto(registro, 'idTroca', caminho),
    origem: lerModalidade(lerCampo(registro, 'origem', caminho), `${caminho}.origem`),
    destino: lerModalidade(lerCampo(registro, 'destino', caminho), `${caminho}.destino`),
    estado: lerTexto(registro, 'estado', caminho),
    resumo: lerTexto(registro, 'resumo', caminho),
    motivo: lerTextoOuNulo(registro, 'motivo', caminho),
    proximaAcao: lerTextoOuNulo(registro, 'proximaAcao', caminho),
    passos: lerPassos(registro, 'passos', caminho),
    pendente: lerBooleano(registro, 'pendente', caminho),
    podeCancelar: lerBooleano(registro, 'podeCancelar', caminho),
    podeRetomar: lerBooleano(registro, 'podeRetomar', caminho),
    emAndamento: lerBooleano(registro, 'emAndamento', caminho),
    novaReservaLiberada: lerBooleano(registro, 'novaReservaLiberada', caminho),
    atualizadoEm: lerInstante(registro, 'atualizadoEm', caminho),
  };
}

function lerTrocaOuNula(registro: Registro, nome: string, caminho: string): Troca | null {
  const valor = lerCampo(registro, nome, caminho);
  return valor === null ? null : lerTroca(valor, `${caminho}.${nome}`);
}

export function lerSessaoEstado(valor: unknown): SessaoEstado {
  const registro = lerRegistro(valor, 'sessao');
  return {
    versaoContrato: lerVersaoContrato(registro, 'sessao'),
    raizConfigurada: lerBooleano(registro, 'raizConfigurada', 'sessao'),
    cartoes: lerLista(registro, 'cartoes', 'sessao').map((c, i) => lerCartao(c, `sessao.cartoes[${i}]`)),
    direcoes: lerLista(registro, 'direcoes', 'sessao').map((d, i) => lerDirecao(d, `sessao.direcoes[${i}]`)),
    resumoTroca: lerTexto(registro, 'resumoTroca', 'sessao'),
    troca: lerTrocaOuNula(registro, 'troca', 'sessao'),
    passos: lerPassos(registro, 'passos', 'sessao'),
    operacaoEmAndamento: lerBooleano(registro, 'operacaoEmAndamento', 'sessao'),
    podeIniciarTroca: lerBooleano(registro, 'podeIniciarTroca', 'sessao'),
    podeRetomarTroca: lerBooleano(registro, 'podeRetomarTroca', 'sessao'),
    podeCancelarTroca: lerBooleano(registro, 'podeCancelarTroca', 'sessao'),
    aviso: lerAvisoOuNulo(registro, 'aviso', 'sessao'),
  };
}

// --- Conferir sessões -------------------------------------------------------------------------

export const ESTADOS_CONSULTA_SESSOES = ['ok', 'listaVazia', 'desconhecido'] as const;
export type EstadoConsultaSessoes = (typeof ESTADOS_CONSULTA_SESSOES)[number];

export interface SessaoColab {
  nome: string;
  endpoint: string;
  hardware: string;
  shape: string;
  variant: string;
  status: string | null;
}

export interface ConferenciaSessoes {
  versaoContrato: 1;
  estado: EstadoConsultaSessoes;
  titulo: string;
  detalhe: string;
  nivel: NivelAviso;
  sessoes: SessaoColab[];
}

function lerSessaoColab(valor: unknown, caminho: string): SessaoColab {
  const registro = lerRegistro(valor, caminho);
  return {
    nome: lerTexto(registro, 'nome', caminho),
    endpoint: lerTexto(registro, 'endpoint', caminho),
    hardware: lerTexto(registro, 'hardware', caminho),
    shape: lerTexto(registro, 'shape', caminho),
    variant: lerTexto(registro, 'variant', caminho),
    status: lerTextoOuNulo(registro, 'status', caminho),
  };
}

export function lerConferenciaSessoes(valor: unknown): ConferenciaSessoes {
  const registro = lerRegistro(valor, 'conferencia');
  return {
    versaoContrato: lerVersaoContrato(registro, 'conferencia'),
    estado: lerOpcao(
      lerCampo(registro, 'estado', 'conferencia'),
      ESTADOS_CONSULTA_SESSOES,
      'conferencia.estado',
      'estado',
    ),
    titulo: lerTexto(registro, 'titulo', 'conferencia'),
    detalhe: lerTexto(registro, 'detalhe', 'conferencia'),
    nivel: lerNivelAviso(registro, 'nivel', 'conferencia'),
    sessoes: lerLista(registro, 'sessoes', 'conferencia').map((s, i) => lerSessaoColab(s, `conferencia.sessoes[${i}]`)),
  };
}

// --- Abrir notebook ---------------------------------------------------------------------------

export const RESULTADOS_ABERTURA = ['aberto', 'bloqueado', 'confirmacaoNecessaria'] as const;
export type ResultadoAbertura = (typeof RESULTADOS_ABERTURA)[number];

/** Diálogo que a interface mostra antes de chamar de novo com `confirmado: true`. */
export interface Confirmacao {
  titulo: string;
  mensagem: string;
  rotuloConfirmar: string;
  rotuloCancelar: string;
  avisoSeCancelar: string;
}

export interface ResultadoAbrirNotebook {
  versaoContrato: 1;
  resultado: ResultadoAbertura;
  aviso: AvisoVm;
  confirmacao: Confirmacao | null;
}

function lerConfirmacao(valor: unknown, caminho: string): Confirmacao {
  const registro = lerRegistro(valor, caminho);
  return {
    titulo: lerTexto(registro, 'titulo', caminho),
    mensagem: lerTexto(registro, 'mensagem', caminho),
    rotuloConfirmar: lerTexto(registro, 'rotuloConfirmar', caminho),
    rotuloCancelar: lerTexto(registro, 'rotuloCancelar', caminho),
    avisoSeCancelar: lerTexto(registro, 'avisoSeCancelar', caminho),
  };
}

export function lerResultadoAbrirNotebook(valor: unknown): ResultadoAbrirNotebook {
  const registro = lerRegistro(valor, 'abertura');
  const resultado = lerOpcao(
    lerCampo(registro, 'resultado', 'abertura'),
    RESULTADOS_ABERTURA,
    'abertura.resultado',
    'resultado',
  );
  const confirmacao = lerCampo(registro, 'confirmacao', 'abertura');
  if (resultado === 'confirmacaoNecessaria' && confirmacao === null) {
    throw new ContratoInvalidoError('abertura.confirmacao', 'o diálogo é obrigatório quando a confirmação é necessária');
  }
  return {
    versaoContrato: lerVersaoContrato(registro, 'abertura'),
    resultado,
    aviso: lerAviso(lerCampo(registro, 'aviso', 'abertura'), 'abertura.aviso'),
    confirmacao: confirmacao === null ? null : lerConfirmacao(confirmacao, 'abertura.confirmacao'),
  };
}

// --- Troca ------------------------------------------------------------------------------------

export interface CancelamentoTroca {
  versaoContrato: 1;
  troca: Troca;
  aviso: AvisoVm;
}

export function lerCancelamentoTroca(valor: unknown): CancelamentoTroca {
  const registro = lerRegistro(valor, 'cancelamento');
  return {
    versaoContrato: lerVersaoContrato(registro, 'cancelamento'),
    troca: lerTroca(lerCampo(registro, 'troca', 'cancelamento'), 'cancelamento.troca'),
    aviso: lerAviso(lerCampo(registro, 'aviso', 'cancelamento'), 'cancelamento.aviso'),
  };
}

export const TIPOS_TROCA = ['iniciar', 'retomar'] as const;
export type TipoTroca = (typeof TIPOS_TROCA)[number];

export const RESULTADOS_TROCA = ['concluida', 'interrompida', 'cancelada', 'falha'] as const;
export type ResultadoTroca = (typeof RESULTADOS_TROCA)[number];

export type EventoTroca =
  | { tipo: 'iniciada'; idOperacao: string; operacao: TipoTroca }
  | { tipo: 'progresso'; idOperacao: string; troca: Troca }
  | {
      tipo: 'terminou';
      idOperacao: string;
      resultado: ResultadoTroca;
      troca: Troca | null;
      aviso: AvisoVm;
    };

export function lerEventoTroca(valor: unknown): EventoTroca {
  const registro = lerRegistro(valor, 'evento');
  lerVersaoContrato(registro, 'evento');
  const tipo = lerOpcao(
    lerCampo(registro, 'tipo', 'evento'),
    ['iniciada', 'progresso', 'terminou'] as const,
    'evento.tipo',
    'tipo de evento',
  );
  const idOperacao = lerTexto(registro, 'idOperacao', 'evento');
  switch (tipo) {
    case 'iniciada':
      return {
        tipo,
        idOperacao,
        operacao: lerOpcao(lerCampo(registro, 'operacao', 'evento'), TIPOS_TROCA, 'evento.operacao', 'operação'),
      };
    case 'progresso':
      return { tipo, idOperacao, troca: lerTroca(lerCampo(registro, 'troca', 'evento'), 'evento.troca') };
    case 'terminou':
      return {
        tipo,
        idOperacao,
        resultado: lerOpcao(
          lerCampo(registro, 'resultado', 'evento'),
          RESULTADOS_TROCA,
          'evento.resultado',
          'resultado',
        ),
        troca: lerTrocaOuNula(registro, 'troca', 'evento'),
        aviso: lerAviso(lerCampo(registro, 'aviso', 'evento'), 'evento.aviso'),
      };
  }
}
