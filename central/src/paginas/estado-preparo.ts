// Regras do assistente "Preparar este PC" do MVP (WSL + Ubuntu, Colab CLI, OpenCode CLI e PowerShell 7).

import type { ConsultaDiagnostico, EstadoItem } from '../lib/contratos';
import type { SlugPagina } from './catalogo';

export type Leitura<T> = { dados: T; erro: null } | { dados: null; erro: string };

export interface Leituras {
  diagnostico: Leitura<ConsultaDiagnostico>;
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
  const { diagnostico } = estado.leituras;
  return diagnostico.erro === null ? [] : [`Diagnóstico: ${diagnostico.erro}`];
}

export interface Medida {
  estado: EstadoItem;
  rotulo: string;
  detalhe: string | null;
}

export type IdPasso = 'wslUbuntu' | 'colabCli' | 'opencodeCli' | 'powershell7';

export interface PassoPreparo {
  id: IdPasso;
  titulo: string;
  opcional: boolean;
  instrucao: string;
  medida: Medida | null;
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

const medirWslUbuntu: Medidor = (leituras) => {
  const wsl = itemDoDiagnostico(leituras, 'wsl');
  const ubuntu = itemDoDiagnostico(leituras, 'ubuntu');
  if (!wsl && !ubuntu) {
    return semResposta(null);
  }
  if (wsl?.estado === 'ok' && ubuntu?.estado === 'ok') {
    return { estado: 'ok', rotulo: 'WSL e Ubuntu prontos', detalhe: ubuntu.detalhe };
  }
  if (wsl && wsl.estado !== 'ok') {
    return { estado: wsl.estado, rotulo: 'WSL pendente', detalhe: wsl.detalhe };
  }
  return {
    estado: ubuntu?.estado ?? 'desconhecido',
    rotulo: 'Ubuntu pendente',
    detalhe: ubuntu?.detalhe ?? null,
  };
};

function medidorSimples(id: string, okRotulo: string, pendenteRotulo: string): Medidor {
  return (leituras) => {
    const item = itemDoDiagnostico(leituras, id);
    if (!item) {
      return semResposta(leituras.diagnostico.dados?.itens.find((i) => i.id === id)?.detalhe ?? null);
    }
    return {
      estado: item.estado,
      rotulo: item.estado === 'ok' ? okRotulo : pendenteRotulo,
      detalhe: item.detalhe,
    };
  };
}

export function passosDoPreparo(estado: EstadoPreparo): PassoPreparo[] {
  return [
    {
      id: 'wslUbuntu',
      titulo: 'WSL 2 e Ubuntu',
      opcional: false,
      instrucao: 'Instale o WSL 2 com Ubuntu para hospedar o Google Colab CLI e abrir o túnel SSH local.',
      medida: medir(estado, medirWslUbuntu),
      confira: 'se o Ubuntu abre normalmente pelo Windows Terminal.',
      pagina: { slug: 'painel-vm', rotulo: 'Ir para Painel da VM' },
    },
    {
      id: 'colabCli',
      titulo: 'Google Colab CLI autenticado',
      opcional: false,
      instrucao: 'No Ubuntu (WSL), instale `google-colab-cli` via `uv tool install google-colab-cli` e faça `colab login`.',
      medida: medir(estado, medidorSimples('colab', 'CLI encontrada no Ubuntu', 'CLI pendente no Ubuntu')),
      confira: 'se `colab sessions` e `colab usage` respondem na sua conta Google.',
      pagina: { slug: 'painel-vm', rotulo: 'Ir para Painel da VM' },
    },
    {
      id: 'opencodeCli',
      titulo: 'OpenCode CLI no Windows',
      opcional: false,
      instrucao: 'Instale o OpenCode CLI no PC e aponte o provedor Ollama para `http://127.0.0.1:18100/v1`.',
      medida: medir(estado, medidorSimples('opencode', 'Instalado no PC', 'Não confirmado no PC')),
      confira: 'se o modelo aparece em `opencode models` e no T3 Code.',
      pagina: { slug: 'opencode-t3', rotulo: 'Ir para OpenCode e T3' },
    },
    {
      id: 'powershell7',
      titulo: 'PowerShell 7',
      opcional: true,
      instrucao: 'Necessário apenas para rodar o configurador automático (`configurar-opencode.ps1`) pelo botão.',
      medida: medir(estado, medidorSimples('powershell7', 'Instalado no PC', 'Ausente (opcional)')),
      confira: null,
      pagina: { slug: 'opencode-t3', rotulo: 'Ver configuração manual' },
    },
  ];
}
