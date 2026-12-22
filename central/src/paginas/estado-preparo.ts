// Regras do assistente "Preparar este PC", separadas do componente para serem testadas sem o WebView.
// Cada passo tem até duas partes: o que um comando mede e o que só a pessoa consegue conferir.

import type { ConsultaDiagnostico, EstadoItem } from '../lib/contratos';
import type { RespostaAjustes } from '../lib/contratos-ajustes';
import type { SituacaoDrive } from '../lib/contratos-drive';
import type { SlugPagina } from './catalogo';

/** Cada leitura termina com os dados ou com a mensagem de erro. */
export type Leitura<T> = { dados: T; erro: null } | { dados: null; erro: string };

export interface Leituras {
  diagnostico: Leitura<ConsultaDiagnostico>;
  drive: Leitura<SituacaoDrive>;
  ajustes: Leitura<RespostaAjustes>;
}

export type EstadoPreparo =
  | { tipo: 'naoVerificado' }
  | { tipo: 'verificando' }
  | { tipo: 'verificado'; leituras: Leituras };

export type AcaoPreparo = { tipo: 'iniciou' } | { tipo: 'terminou'; leituras: Leituras };

export const ESTADO_INICIAL_PREPARO: EstadoPreparo = { tipo: 'naoVerificado' };

export function reduzirPreparo(_estado: EstadoPreparo, acao: AcaoPreparo): EstadoPreparo {
  return acao.tipo === 'iniciou' ? { tipo: 'verificando' } : { tipo: 'verificado', leituras: acao.leituras };
}

/** Converte o resultado de `Promise.allSettled`: a falha de uma leitura não apaga as outras. */
export function paraLeitura<T>(resultado: PromiseSettledResult<T>): Leitura<T> {
  if (resultado.status === 'fulfilled') {
    return { dados: resultado.value, erro: null };
  }
  const motivo: unknown = resultado.reason;
  const erro = motivo instanceof Error && motivo.message.trim() !== '' ? motivo.message : 'A leitura não respondeu.';
  return { dados: null, erro };
}

export function falhasDoPreparo(estado: EstadoPreparo): string[] {
  if (estado.tipo !== 'verificado') {
    return [];
  }
  const { diagnostico, drive, ajustes } = estado.leituras;
  return [
    { nome: 'Diagnóstico', erro: diagnostico.erro },
    { nome: 'Google Drive', erro: drive.erro },
    { nome: 'Configurações', erro: ajustes.erro },
  ].flatMap(({ nome, erro }) => (erro === null ? [] : [`${nome}: ${erro}`]));
}

export interface Medida {
  estado: EstadoItem;
  /** Diz o que foi medido. "Concluído" sozinho faria o passo inteiro parecer pronto. */
  rotulo: string;
  detalhe: string | null;
}

export type IdPasso = 'driveApp' | 'pastaMeuDrive' | 'streaming' | 'notebooks' | 'tailscale' | 'telegram';

export interface PassoPreparo {
  id: IdPasso;
  titulo: string;
  opcional: boolean;
  instrucao: string;
  /** `null` quando nenhum comando mede o passo. */
  medida: Medida | null;
  /** O que só a pessoa confere. Nunca vira verde nem concluído. */
  confira: string | null;
  pagina: { slug: SlugPagina; rotulo: string } | null;
}

type Medidor = (leituras: Leituras) => Medida;

function medir(estado: EstadoPreparo, medidor: Medidor): Medida {
  if (estado.tipo === 'naoVerificado') {
    return { estado: 'desconhecido', rotulo: 'Ainda não verificado', detalhe: null };
  }
  if (estado.tipo === 'verificando') {
    return { estado: 'andamento', rotulo: 'Verificando…', detalhe: null };
  }
  return medidor(estado.leituras);
}

function semResposta(detalhe: string | null): Medida {
  return { estado: 'desconhecido', rotulo: 'Desconhecido', detalhe };
}

function itemDoDiagnostico(leituras: Leituras, id: string) {
  return leituras.diagnostico.dados?.itens.find((item) => item.id === id && item.medido) ?? null;
}

/** O `cliente` do Drive separa instalado de aberto; o diagnóstico só olha o processo, e serve de reserva. */
const medirAppDrive: Medidor = (leituras) => {
  const cliente = leituras.drive.dados?.cliente;
  if (cliente && cliente.nivel !== 'desconhecido') {
    const rotulos = { ok: 'App instalado e aberto', atencao: 'App fechado', erro: 'App não instalado' };
    return { estado: cliente.nivel, rotulo: rotulos[cliente.nivel], detalhe: cliente.detalhe };
  }
  const item = itemDoDiagnostico(leituras, 'google-drive');
  if (item) {
    return { estado: item.estado, rotulo: item.estado === 'ok' ? 'App aberto' : 'App não está aberto', detalhe: item.detalhe };
  }
  return semResposta(cliente?.detalhe ?? null);
};

const medirPasta: Medidor = ({ drive }) => {
  if (!drive.dados) {
    return semResposta(null);
  }
  const { raiz, raizSalva } = drive.dados;
  if (raiz.raizSugerida) {
    return { estado: 'atencao', rotulo: 'Pasta salva não é o Meu Drive', detalhe: raiz.detalhe };
  }
  if (raiz.raizEfetiva !== null) {
    return raizSalva !== null && raiz.escolhaUsuarioPrevaleceu
      ? { estado: 'ok', rotulo: 'Pasta escolhida e legível', detalhe: raiz.detalhe }
      : { estado: 'atencao', rotulo: 'Pasta encontrada, ainda não escolhida', detalhe: raiz.detalhe };
  }
  if (raiz.nivel === 'desconhecido') {
    return semResposta(raiz.detalhe);
  }
  return { estado: raiz.nivel === 'erro' ? 'erro' : 'atencao', rotulo: 'Pasta não encontrada', detalhe: raiz.detalhe };
};

const medirNotebooks: Medidor = ({ ajustes }) => {
  if (!ajustes.dados) {
    return semResposta(null);
  }
  const { notebookOpencode, notebookMidia } = ajustes.dados.ajustes;
  const salvos = [notebookOpencode && 'OpenCode', notebookMidia && 'Mídia AV1'].filter(Boolean);
  return salvos.length > 0
    ? { estado: 'ok', rotulo: 'Endereço salvo', detalhe: `Notebook salvo: ${salvos.join(' e ')}.` }
    : { estado: 'atencao', rotulo: 'Nenhum endereço salvo', detalhe: null };
};

/** `tailscale version` só prova que o programa responde: conta e conexão ficam para a pessoa. */
const medirTailscale: Medidor = (leituras) => {
  const item = itemDoDiagnostico(leituras, 'tailscale');
  if (!item) {
    return semResposta(leituras.diagnostico.dados?.itens.find((i) => i.id === 'tailscale')?.detalhe ?? null);
  }
  return {
    estado: item.estado,
    rotulo: item.estado === 'ok' ? 'Instalado no PC' : 'Não confirmado no PC',
    detalhe: item.detalhe,
  };
};

export function passosDoPreparo(estado: EstadoPreparo): PassoPreparo[] {
  return [
    {
      id: 'driveApp',
      titulo: 'Google Drive para computador',
      opcional: false,
      instrucao: 'Instale o Google Drive para computador e deixe-o aberto, na mesma conta que você usa no Colab.',
      medida: medir(estado, medirAppDrive),
      confira: 'se a conta do aplicativo é a mesma do Colab.',
      pagina: { slug: 'google-drive', rotulo: 'Ir para Google Drive' },
    },
    {
      id: 'pastaMeuDrive',
      titulo: 'Pasta Meu Drive',
      opcional: false,
      instrucao: 'Escolha na Central a pasta Meu Drive que o aplicativo criou neste computador.',
      medida: medir(estado, medirPasta),
      confira: null,
      pagina: { slug: 'google-drive', rotulo: 'Ir escolher a pasta' },
    },
    {
      id: 'streaming',
      titulo: 'Modo streaming',
      opcional: false,
      instrucao:
        'No modo streaming os arquivos ficam na nuvem e baixam quando você abre. Marque "Disponível off-line" só no que usa todo dia (por exemplo, opencode-glimmer-colab\\workspace). Espelhar 5 TB ocuparia 5 TB do disco.',
      medida: null,
      confira: 'nas preferências do Google Drive, se o modo é streaming.',
      pagina: null,
    },
    {
      id: 'notebooks',
      titulo: 'Notebooks no Colab com GPU L4',
      opcional: false,
      instrucao:
        'Salve o endereço do notebook em Configurações. No Colab, escolha L4 em Ambiente de execução > Alterar o tipo de ambiente. A L4 depende do plano e da disponibilidade, e gasta UC enquanto está ligada.',
      medida: medir(estado, medirNotebooks),
      confira: 'no Colab, se o ambiente está com GPU L4.',
      pagina: { slug: 'configuracoes', rotulo: 'Ir para Configurações' },
    },
    {
      id: 'tailscale',
      titulo: 'Tailscale no PC e no celular',
      opcional: true,
      instrucao: 'Só para o painel privado: instale o Tailscale no PC e no celular e entre com a mesma conta nos dois.',
      medida: medir(estado, medirTailscale),
      confira: 'se o PC e o celular estão conectados na mesma conta.',
      pagina: null,
    },
    {
      id: 'telegram',
      titulo: 'Telegram',
      opcional: true,
      instrucao: 'Só para o bot: coloque o token e o ID nos Segredos do Colab, nunca numa célula nem na Central.',
      medida: null,
      confira: 'nos Segredos do Colab, se o token e o ID estão salvos.',
      pagina: null,
    },
  ];
}
