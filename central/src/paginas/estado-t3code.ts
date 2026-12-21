// Estado da página T3 Code: redutor puro e apresentação. A análise da ponte (ferramentas, aviso,
// situação do OpenCode) vem pronta do Rust em `DesfechoTesteT3`; aqui se monta o resumo, as formas
// de uso e os avisos com os mesmos textos e regras do `T3CodeViewModel.cs`.
// Antes do primeiro teste nada é inventado: tudo fica em "Ainda não verificado".

import type { NivelAviso } from '../components/Aviso';
import type { EstadoItem } from '../lib/contratos';
import type { DesfechoTesteT3, EstadoPonteT3, InfoT3Code, OpenCodePonteT3 } from '../lib/contratos-t3code';
import { TEXTO_AINDA_NAO_VERIFICADO } from './estado-vm';

export const SUBTITULO_T3_CODE = 'Ligue os agentes do T3 Code às suas VMs';
export const TEXTO_INSTRUCAO_T3 =
  'No T3 Code, em Settings > MCP, adicione um servidor com o comando e os argumentos abaixo. A Central Colab nunca edita arquivos do T3 Code.';
export const TEXTO_NOTA_ESCOPO_T3 = 'O teste verifica apenas a ponte neste PC. Ele não testa o T3 Code nem a VM.';
export const TEXTO_TESTANDO_T3 = 'Testando a ponte local (limite de 120 segundos)...';
export const TEXTO_SEM_LAUNCHER_TESTE = 'Sem a pasta do launcher, o teste não pode rodar.';
export const TEXTO_SEM_LAUNCHER_ARGUMENTOS = 'Sem a pasta do launcher, não há argumentos para copiar.';
export const TEXTO_CONFIGURACAO_AGUARDANDO = 'Aguarde a leitura da configuração.';

const TEXTO_INDISPONIVEL_SEM_DRIVE = 'Indisponível. Configure a pasta do Google Drive na Central Colab.';
const TEXTO_SEM_DADOS_OPENCODE = 'Indisponível. Não há dados da VM do OpenCode.';
const TEXTO_ULTIMO_TESTE_FALHOU = 'Desconhecido. O último teste falhou.';
const TEXTO_FALHA_RESUMO = 'Falha ao testar ponte';
const TEXTO_CANCELADO = 'Teste cancelado';
const TEXTO_CANCELADO_AVISO = 'Teste cancelado.';
export const TEXTO_CANCELAR_FALHOU = 'Não foi possível cancelar o teste.';

/** Operações que bloqueiam a página. A cópia e o cancelamento não entram aqui. */
export type OperacaoT3 = 'info' | 'testar';

export interface ResumoT3 {
  texto: string;
  estado: EstadoItem;
}

export interface FormaUsoT3 {
  id: 'verEstado' | 'conversarOpenCode' | 'tarefaArquivo';
  rotulo: string;
  valor: string;
  estado: EstadoItem;
}

export interface AvisoT3 {
  nivel: NivelAviso;
  texto: string;
}

export interface EstadoPaginaT3 {
  info: InfoT3Code | null;
  erroInfo: string | null;
  /** Operação em curso (desabilita os botões de teste) ou `null`. */
  operacao: OperacaoT3 | null;
  /** Resultado do último teste, da cópia ou do cancelamento (não é erro de teste). */
  aviso: AvisoT3 | null;
  /** Falha do teste: mostrada com "Tentar de novo". */
  erroTeste: string | null;
  resumo: ResumoT3;
  ferramentas: number | null;
  formas: FormaUsoT3[];
}

/** As três formas com o mesmo texto e estado (antes do teste, ou sem dados do Drive, ou após falha). */
function mesmasFormas(valor: string, estado: EstadoItem): FormaUsoT3[] {
  return [
    { id: 'verEstado', rotulo: 'Ver o estado', valor, estado },
    { id: 'conversarOpenCode', rotulo: 'Conversar com o OpenCode', valor, estado },
    { id: 'tarefaArquivo', rotulo: 'Tarefa por arquivo', valor, estado },
  ];
}

export const ESTADO_INICIAL_T3CODE: EstadoPaginaT3 = {
  info: null,
  erroInfo: null,
  operacao: null,
  aviso: null,
  erroTeste: null,
  resumo: { texto: TEXTO_AINDA_NAO_VERIFICADO, estado: 'desconhecido' },
  ferramentas: null,
  formas: mesmasFormas(TEXTO_AINDA_NAO_VERIFICADO, 'desconhecido'),
};

/** Texto de "Conversar com o OpenCode" conforme a situação do vm.json (`ItemConversarOpenCode`). */
function textoSituacaoOpenCode(situacao: string | null): string {
  switch (situacao) {
    case 'ausente':
      return 'nenhuma sessão encontrada no Drive';
    case 'sem_sinal_recente':
      return 'sem sinal recente da VM';
    case 'encerrada':
      return 'sessão encerrada';
    case 'ilegivel':
      return 'estado ilegível no Drive';
    default:
      return 'estado desconhecido';
  }
}

function formaConversarOpenCode(opencode: OpenCodePonteT3 | null): Pick<FormaUsoT3, 'valor' | 'estado'> {
  if (opencode === null) {
    return { valor: TEXTO_SEM_DADOS_OPENCODE, estado: 'atencao' };
  }
  const recente = opencode.situacao?.toLowerCase() === 'recente';
  if (recente && opencode.painelDisponivel) {
    return { valor: 'Disponível. VM com sinal recente e painel privado publicado.', estado: 'ok' };
  }
  if (recente) {
    return { valor: 'Indisponível. VM recente, mas sem painel privado publicado.', estado: 'atencao' };
  }
  return { valor: `Indisponível (${textoSituacaoOpenCode(opencode.situacao)}).`, estado: 'atencao' };
}

/** As três formas de uso a partir do `estado` da ponte (`AtualizarFormasUso` do WPF). */
export function formasDeUso(estado: EstadoPonteT3 | null): FormaUsoT3[] {
  if (estado === null) {
    return mesmasFormas(TEXTO_INDISPONIVEL_SEM_DRIVE, 'atencao');
  }
  const conversar = formaConversarOpenCode(estado.opencode);
  return [
    {
      id: 'verEstado',
      rotulo: 'Ver o estado',
      valor: 'Disponível neste PC pela pasta do Google Drive.',
      estado: 'ok',
    },
    { id: 'conversarOpenCode', rotulo: 'Conversar com o OpenCode', ...conversar },
    {
      id: 'tarefaArquivo',
      rotulo: 'Tarefa por arquivo',
      valor: 'Disponível. Você roda a célula "Executar tarefa do PC" no notebook.',
      estado: 'ok',
    },
  ];
}

export type AcaoPaginaT3 =
  | { tipo: 'iniciou'; operacao: OperacaoT3 }
  | { tipo: 'terminou' }
  | { tipo: 'infoLida'; info: InfoT3Code }
  | { tipo: 'infoFalhou'; mensagem: string }
  | { tipo: 'testeConcluido'; desfecho: DesfechoTesteT3 }
  | { tipo: 'testeFalhou'; mensagem: string }
  | { tipo: 'copiou'; alvo: 'comando' | 'argumentos' }
  | { tipo: 'copiaFalhou'; alvo: 'comando' | 'argumentos' }
  | { tipo: 'avisoErro'; texto: string };

/** Resultado de um teste que chegou ao fim. Cancelado mantém as formas anteriores, como no WPF. */
function aplicarDesfecho(estado: EstadoPaginaT3, desfecho: DesfechoTesteT3): EstadoPaginaT3 {
  if (desfecho.situacao === 'cancelado') {
    return {
      ...estado,
      erroTeste: null,
      aviso: { nivel: 'atencao', texto: TEXTO_CANCELADO_AVISO },
      resumo: { texto: TEXTO_CANCELADO, estado: 'atencao' },
    };
  }
  const mensagem = `Ponte respondeu com ${desfecho.ferramentas} ferramentas`;
  const avisoPonte = desfecho.avisoPonte;
  return {
    ...estado,
    erroTeste: null,
    ferramentas: desfecho.ferramentas,
    aviso:
      avisoPonte === null
        ? { nivel: 'ok', texto: `${mensagem}.` }
        : { nivel: 'atencao', texto: `${mensagem}. Atenção: ${avisoPonte}` },
    resumo:
      avisoPonte === null
        ? { texto: mensagem, estado: 'ok' }
        : { texto: `${mensagem} (com aviso)`, estado: 'atencao' },
    formas: formasDeUso(desfecho.estado),
  };
}

/** Falha do teste: o erro aparece com "Tentar de novo" e as formas viram desconhecidas. */
function aplicarFalhaTeste(estado: EstadoPaginaT3, mensagem: string): EstadoPaginaT3 {
  return {
    ...estado,
    aviso: null,
    erroTeste: mensagem,
    resumo: { texto: TEXTO_FALHA_RESUMO, estado: 'erro' },
    ferramentas: null,
    formas: mesmasFormas(TEXTO_ULTIMO_TESTE_FALHOU, 'desconhecido'),
  };
}

export function reduzirT3Code(estado: EstadoPaginaT3, acao: AcaoPaginaT3): EstadoPaginaT3 {
  switch (acao.tipo) {
    case 'iniciou':
      return acao.operacao === 'testar'
        ? { ...estado, operacao: acao.operacao, aviso: null, erroTeste: null }
        : { ...estado, operacao: acao.operacao, erroInfo: acao.operacao === 'info' ? null : estado.erroInfo };
    case 'terminou':
      return { ...estado, operacao: null };
    case 'infoLida':
      return { ...estado, info: acao.info, erroInfo: null };
    case 'infoFalhou':
      return { ...estado, erroInfo: acao.mensagem };
    case 'testeConcluido':
      return aplicarDesfecho(estado, acao.desfecho);
    case 'testeFalhou':
      return aplicarFalhaTeste(estado, acao.mensagem);
    case 'copiou':
      return {
        ...estado,
        aviso: {
          nivel: 'ok',
          texto:
            acao.alvo === 'comando'
              ? 'Comando copiado para a área de transferência.'
              : 'Argumentos copiados para a área de transferência.',
        },
      };
    case 'copiaFalhou':
      return {
        ...estado,
        aviso: {
          nivel: 'erro',
          texto:
            acao.alvo === 'comando'
              ? 'Não foi possível copiar o comando. Selecione o texto e copie manualmente.'
              : 'Não foi possível copiar os argumentos. Selecione o texto e copie manualmente.',
        },
      };
    case 'avisoErro':
      return { ...estado, aviso: { nivel: 'erro', texto: acao.texto } };
  }
}

/** O teste só roda com o launcher achado e sem outra operação em curso. */
export function podeTestarT3(estado: EstadoPaginaT3): boolean {
  return estado.info !== null && estado.info.launcherEncontrado && estado.operacao === null;
}

/** Motivo visível de o teste estar desabilitado; `null` quando ele pode rodar (ou já roda). */
export function motivoTesteIndisponivelT3(estado: EstadoPaginaT3): string | null {
  if (estado.info === null) {
    return estado.erroInfo === null ? TEXTO_CONFIGURACAO_AGUARDANDO : null;
  }
  if (!estado.info.launcherEncontrado) {
    return TEXTO_SEM_LAUNCHER_TESTE;
  }
  return null;
}

/** Cancelar só faz sentido com o teste em curso. */
export function podeCancelarT3(estado: EstadoPaginaT3): boolean {
  return estado.operacao === 'testar';
}

/** Copiar o comando (`uv`) depende só de a configuração ter sido lida. */
export function podeCopiarComandoT3(estado: EstadoPaginaT3): boolean {
  return estado.info !== null;
}

/** Copiar os argumentos exige o launcher; sem ele não há texto a copiar. */
export function podeCopiarArgumentosT3(estado: EstadoPaginaT3): boolean {
  return estado.info !== null && estado.info.argumentos !== null;
}

export function motivoArgumentosIndisponivelT3(estado: EstadoPaginaT3): string | null {
  if (estado.info === null) {
    return TEXTO_CONFIGURACAO_AGUARDANDO;
  }
  return estado.info.argumentos === null ? TEXTO_SEM_LAUNCHER_ARGUMENTOS : null;
}
