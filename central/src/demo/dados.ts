// Dados sintéticos do modo de demonstração. Nada aqui é de uma conta real: caminhos usam
// `C:\Users\exemplo\...`, notebooks são placeholders e não há saldo real. Os textos de apresentação
// seguem o que o Rust devolveria, para a tela ficar igual à produção.

import type { AvisoVm, OperacaoVm, PerfilVm, PerfisVm, StatusVm, SituacaoControleVm, ResultadoStatusVm } from '../lib/contratos-controle-vm';
import type { ConsultaDiagnostico, VerificacaoDiagnostico } from '../lib/contratos';
import type { AjustesUsuario, EntradaAjustes, RespostaAjustes } from '../lib/contratos-ajustes';
import type {
  AtualizacaoConsumo,
  HistoricoConsumo,
  RegistroHistoricoConsumo,
  SituacaoConsumo,
} from '../lib/contratos-consumo';
import { DESTINOS_PASTA_DRIVE } from '../lib/contratos-drive';
import type {
  AvisoPagina,
  CandidataDrive,
  EscolhaPastaDrive,
  PastaDrive,
  ResultadoSondaDrive,
  SituacaoDrive,
  SondaAtivaDrive,
  UltimoSyncDrive,
} from '../lib/contratos-drive';
import type { EstadoVm, RespostaVm, RelatorioMidia } from '../lib/contratos-vm';
import type { ConferenciaSessoes, Modalidade, PassoTroca, SessaoEstado, SituacaoPasso, Troca, CartaoModalidade, DirecaoTroca } from '../lib/contratos-sessao';
import type { DesfechoTesteT3, InfoT3Code } from '../lib/contratos-t3code';

export const CAMINHO_DRIVE = 'C:\\Users\\exemplo\\Google Drive\\Meu Drive';
export const CAMINHO_PASTA_LOCAL = 'C:\\Users\\exemplo\\AppData\\Local\\Colab-T3';
export const NOTEBOOK_OPENCODE = 'https://colab.research.google.com/drive/EXEMPLO-OPENCODE';
export const NOTEBOOK_MIDIA = 'https://colab.research.google.com/drive/EXEMPLO-MIDIA';

/** Mensagem que deixa explícito que nada foi iniciado de verdade. */
export const AVISO_SIMULACAO = 'Simulação: nada foi iniciado nem gasto no Colab.';

/** Os sete perfis do catálogo do `central-core` (`analisadores/perfis.rs`). */
const PERFIS_CATALOGO: Array<Omit<PerfilVm, 'resumo'>> = [
  { indice: 1, nome: 'Gemma 4 26B Q4 / L4 (32K)', gpu: 'L4', modelo: 'gemma4:26b-a4b-it-q4_K_M', vramMinimaMib: 21500, contexto: 32768 },
  { indice: 2, nome: 'Gemma 4 26B Q8 / A100', gpu: 'A100', modelo: 'gemma4:26b-a4b-it-q8_0', vramMinimaMib: 35000, contexto: 4096 },
  { indice: 3, nome: 'Qwen3-Coder-Next 80B Q4 / H100', gpu: 'H100', modelo: 'qwen3-coder-next:q4_K_M', vramMinimaMib: 70000, contexto: 8192 },
  { indice: 4, nome: 'Gemma 4 12B Q4 / G4', gpu: 'G4', modelo: 'gemma4:12b-it-q4_K_M', vramMinimaMib: 13000, contexto: 4096 },
  { indice: 5, nome: 'Qwen3-Coder 30B Q4 / L4', gpu: 'L4', modelo: 'qwen3-coder:30b-a3b-q4_K_M', vramMinimaMib: 21500, contexto: 4096 },
  { indice: 6, nome: 'GLM-5.3-Flash Uncensored EXL3 2.51 bpw / G4 96 GB (Maya experimental)', gpu: 'G4', modelo: 'glm-5.3-flash-uncensored-2.51bpw', vramMinimaMib: 94000, contexto: 131072 },
  { indice: 7, nome: 'Muse Glimmer 1.5 30B Q4 / L4 (256K experimental)', gpu: 'L4', modelo: 'muse-glimmer-1.5:30b-q4_K', vramMinimaMib: 21500, contexto: 262144 },
];

export function iso(agora: number, deslocamentoMs = 0): string {
  return new Date(agora + deslocamentoMs).toISOString();
}

const MINUTO = 60_000;

// --- Diagnóstico ------------------------------------------------------------------------------

function verificacao(
  id: string,
  titulo: string,
  estado: VerificacaoDiagnostico['estado'],
  detalhe: string,
  opcoes: Partial<Pick<VerificacaoDiagnostico, 'medido' | 'opcional' | 'comoResolver'>> = {},
): VerificacaoDiagnostico {
  return {
    id,
    titulo,
    estado,
    detalhe,
    medido: opcoes.medido ?? true,
    opcional: opcoes.opcional ?? false,
    comoResolver: opcoes.comoResolver ?? null,
  };
}

export function diagnosticoNormal(): ConsultaDiagnostico {
  return {
    versaoContrato: 1,
    itens: [
      verificacao('windows', 'Windows', 'ok', 'Windows 11 Pro, build 26100.'),
      verificacao('webview2', 'WebView2', 'ok', 'Runtime instalado para este usuário.'),
      verificacao('launcher', 'Launcher do Colab-T3', 'ok', 'Encontrado em C:\\Users\\exemplo\\projetos\\Colab-T3-Launcher.'),
      verificacao('uv', 'uv', 'ok', 'Versão 0.9 disponível no PATH.'),
      verificacao('colab', 'Colab CLI', 'ok', 'Conta conectada e lendo o consumo.'),
      verificacao('drive', 'Google Drive', 'ok', 'Pasta Meu Drive encontrada.'),
      verificacao('powershell7', 'PowerShell 7', 'atencao', 'Não encontrado; o configurador do OpenCode não abre.', {
        opcional: true,
        comoResolver: 'Instale o PowerShell 7 para abrir o configurador do OpenCode.',
      }),
      verificacao('wsl', 'WSL', 'desconhecido', 'Não verificado nesta consulta.', { medido: false, opcional: true }),
    ],
  };
}

export function diagnosticoVazio(): ConsultaDiagnostico {
  return {
    versaoContrato: 1,
    itens: [
      verificacao('windows', 'Windows', 'ok', 'Windows 11 Pro, build 26100.'),
      verificacao('webview2', 'WebView2', 'ok', 'Runtime instalado para este usuário.'),
      verificacao('launcher', 'Launcher do Colab-T3', 'erro', 'Não encontrado.', {
        comoResolver: 'Clone o launcher em C:\\Users\\exemplo\\projetos\\Colab-T3-Launcher.',
      }),
      verificacao('uv', 'uv', 'erro', 'Não encontrado no PATH.', {
        comoResolver: 'Instale o uv e abra uma nova janela do terminal.',
      }),
      verificacao('colab', 'Colab CLI', 'erro', 'Não encontrado.', {
        comoResolver: 'Instale o Colab CLI e entre na conta pelo navegador.',
      }),
      verificacao('drive', 'Google Drive', 'desconhecido', 'Ainda não verificado.', { medido: false }),
      verificacao('powershell7', 'PowerShell 7', 'desconhecido', 'Ainda não verificado.', { medido: false, opcional: true }),
      verificacao('wsl', 'WSL', 'desconhecido', 'Ainda não verificado.', { medido: false, opcional: true }),
    ],
  };
}

// --- Ajustes ----------------------------------------------------------------------------------

export function ajustesNormais(): AjustesUsuario {
  return {
    notebookOpencode: NOTEBOOK_OPENCODE,
    notebookMidia: NOTEBOOK_MIDIA,
    alertasAtivos: true,
    saldoMinimo: 5,
    taxaHorariaMaxima: 2.5,
    intervaloConsultaSegundos: 300,
  };
}

export function ajustesVazios(): AjustesUsuario {
  return {
    notebookOpencode: null,
    notebookMidia: null,
    alertasAtivos: true,
    saldoMinimo: null,
    taxaHorariaMaxima: null,
    intervaloConsultaSegundos: 300,
  };
}

export function respostaAjustes(ajustes: AjustesUsuario, avisoLeitura: string | null = null): RespostaAjustes {
  return {
    versaoContrato: 1,
    ajustes,
    avisoLeitura,
    caminhoAjustes: `${CAMINHO_PASTA_LOCAL}\\ajustes.json`,
    caminhoHistoricoConsumo: `${CAMINHO_PASTA_LOCAL}\\consumo-historico.jsonl`,
  };
}

/** Entrada válida, como a pessoa digitaria na página Configurações. */
export function entradaAjustesExemplo(): EntradaAjustes {
  return {
    notebookOpencode: NOTEBOOK_OPENCODE,
    notebookMidia: NOTEBOOK_MIDIA,
    alertasAtivos: true,
    saldoMinimo: '5',
    taxaHorariaMaxima: '2,5',
    intervaloConsultaSegundos: '300',
  };
}

// --- Consumo ----------------------------------------------------------------------------------

const SALDO_ATUAL = 42.3;
const TAXA_HORARIA = 1.8;

export function atualizacaoConsumoNormal(agora: number): AtualizacaoConsumo {
  const autonomia = Math.round((SALDO_ATUAL / TAXA_HORARIA) * 10) / 10;
  return {
    versaoContrato: 1,
    operacao: 'consulta',
    leitura: {
      estado: 'disponivel',
      saldo: SALDO_ATUAL,
      taxaHoraria: TAXA_HORARIA,
      atribuicoesAtivas: 1,
      autonomiaHoras: autonomia,
      lidaEmUtc: iso(agora),
      mensagem: null,
      valida: true,
      totalCompartilhado: false,
    },
    ultimaValida: {
      saldo: SALDO_ATUAL,
      taxaHoraria: TAXA_HORARIA,
      atribuicoesAtivas: 1,
      autonomiaHoras: autonomia,
      lidaEmUtc: iso(agora),
    },
    leituraAntiga: false,
    leiturasValidas: 20,
    resumo: {
      estimativaSessao: 4.2,
      deltaSaldo: -5.7,
      totalRecargas: 0,
      lacunas: 0,
      totalCompartilhado: false,
    },
    estadoLeitura: 'disponivel',
    aviso: null,
    proximaEsperaMs: 300_000,
  };
}

export function atualizacaoConsumoVazia(agora: number): AtualizacaoConsumo {
  return {
    versaoContrato: 1,
    operacao: 'consulta',
    leitura: {
      estado: 'indisponivel',
      saldo: null,
      taxaHoraria: null,
      atribuicoesAtivas: null,
      autonomiaHoras: null,
      lidaEmUtc: iso(agora),
      mensagem: 'Colab CLI não encontrado. Instale-o para ler o consumo.',
      valida: false,
      totalCompartilhado: false,
    },
    ultimaValida: null,
    leituraAntiga: false,
    leiturasValidas: 0,
    resumo: { estimativaSessao: 0, deltaSaldo: 0, totalRecargas: 0, lacunas: 0, totalCompartilhado: false },
    estadoLeitura: 'indisponivel',
    aviso: null,
    proximaEsperaMs: null,
  };
}

/** Vinte pontos a cada 30 min, terminando no saldo atual. */
export function historicoConsumoNormal(agora: number): RegistroHistoricoConsumo[] {
  const registros: RegistroHistoricoConsumo[] = [];
  for (let i = 0; i < 20; i += 1) {
    registros.push({
      instanteUtc: iso(agora, -(19 - i) * 30 * MINUTO),
      estado: 'disponivel',
      saldo: Math.round((48 - i * 0.3) * 10) / 10,
      taxaHoraria: TAXA_HORARIA,
      atribuicoesAtivas: 1,
      mensagem: null,
    });
  }
  return registros;
}

export function historicoConsumo(registros: RegistroHistoricoConsumo[]): HistoricoConsumo {
  return { versaoContrato: 1, registros, linhasCorrompidas: 0 };
}

export function situacaoConsumo(monitorando: boolean, ultima: AtualizacaoConsumo | null): SituacaoConsumo {
  return {
    versaoContrato: 1,
    monitorando,
    operacao: monitorando ? 'monitoramento' : null,
    consultando: false,
    ultima,
  };
}

// --- Google Drive -----------------------------------------------------------------------------

const SYNC_OK: UltimoSyncDrive = { estado: 'ok', nivel: 'ok', detalhe: 'Último sincronismo há 12 min.' };

function pastasDrive(
  estados: PastaDrive['disponibilidade'][],
  motivoDesconhecida = 'A leitura não terminou a tempo (unidade lenta).',
): PastaDrive[] {
  const destinos = DESTINOS_PASTA_DRIVE.filter((destino) => destino !== 'raiz');
  const detalhes: Record<PastaDrive['disponibilidade'], string> = {
    disponivelLocalmente: 'Pasta encontrada neste PC. Em modo streaming o Windows não informa se o conteúdo já foi baixado, e isso não prova que ele chegou à nuvem.',
    somenteNaNuvem: 'Pasta marcada como disponível só na nuvem (nada foi baixado).',
    ausente: 'Pasta não encontrada neste PC. O aplicativo não a cria.',
    desconhecida: motivoDesconhecida,
    erro: 'Não foi possível ler os atributos: acesso negado.',
  };
  return destinos.map((destino, indice) => {
    const disponibilidade = estados[indice % estados.length]!;
    return { destino, disponibilidade, detalhe: detalhes[disponibilidade] };
  });
}

export function situacaoDriveNormal(): SituacaoDrive {
  const candidatas: CandidataDrive[] = [
    { caminho: CAMINHO_DRIVE, origem: 'Pasta padrão', acessivel: true, tempoEsgotado: false, detalhe: null },
  ];
  return {
    versaoContrato: 1,
    raizSalva: CAMINHO_DRIVE,
    cliente: { instalacao: 'instalado', execucao: 'emExecucao', nivel: 'ok', detalhe: 'Google Drive para computador em execução.' },
    raiz: {
      raizEfetiva: CAMINHO_DRIVE,
      escolhaUsuarioPrevaleceu: true,
      raizEscolhidaAusente: false,
      nivel: 'ok',
      detalhe: 'Pasta escolhida legível.',
      raizSugerida: null,
    },
    candidatas,
    ultimoSync: SYNC_OK,
    sonda: null,
    resultadoSonda: null,
    pastas: pastasDrive(['disponivelLocalmente', 'somenteNaNuvem', 'disponivelLocalmente', 'disponivelLocalmente', 'ausente', 'erro', 'desconhecida']),
    aviso: null,
  };
}

export function situacaoDriveVazia(): SituacaoDrive {
  return {
    versaoContrato: 1,
    raizSalva: null,
    cliente: { instalacao: 'naoInstalado', execucao: 'desconhecido', nivel: 'erro', detalhe: 'Google Drive para computador não está instalado.' },
    raiz: {
      raizEfetiva: null,
      escolhaUsuarioPrevaleceu: false,
      raizEscolhidaAusente: false,
      nivel: 'erro',
      detalhe: 'Nenhuma pasta do Meu Drive encontrada.',
      raizSugerida: null,
    },
    candidatas: [],
    ultimoSync: null,
    sonda: null,
    resultadoSonda: null,
    pastas: pastasDrive(['desconhecida'], 'Sem pasta Meu Drive legível.'),
    aviso: { nivel: 'atencao', texto: 'Escolha a pasta Meu Drive ou instale o Google Drive para computador.' },
  };
}

export function escolhaPastaDriveNormal(): EscolhaPastaDrive {
  return {
    versaoContrato: 1,
    raizSalva: CAMINHO_DRIVE,
    ultimoSync: SYNC_OK,
    sonda: null,
    aviso: { nivel: 'ok', texto: 'Pasta salva nos ajustes.' },
  };
}

export const RAIZ_ERRADA = 'X:\\';
export const RAIZ_CERTA = 'X:\\Meu Drive';

/** Cenário `pastaErrada`: antes da correção, a pasta salva está um nível acima do Meu Drive. */
export function situacaoDrivePastaErrada(corrigida: boolean): SituacaoDrive {
  const normal = situacaoDriveNormal();
  const candidatas: CandidataDrive[] = [
    { caminho: RAIZ_ERRADA, origem: 'Escolha do usuário', acessivel: true, tempoEsgotado: false, detalhe: null },
    { caminho: RAIZ_CERTA, origem: 'Dentro da pasta salva', acessivel: true, tempoEsgotado: false, detalhe: null },
  ];
  if (corrigida) {
    return { ...normal, raizSalva: RAIZ_CERTA, raiz: { ...normal.raiz, raizEfetiva: RAIZ_CERTA }, candidatas };
  }
  const frase = `A pasta salva é ${RAIZ_ERRADA}, mas o Meu Drive fica em ${RAIZ_CERTA}.`;
  return {
    ...normal,
    raizSalva: RAIZ_ERRADA,
    raiz: { ...normal.raiz, raizEfetiva: RAIZ_ERRADA, nivel: 'atencao', detalhe: frase, raizSugerida: RAIZ_CERTA },
    candidatas,
    ultimoSync: null,
    pastas: pastasDrive(['desconhecida'], 'A pasta salva não é o Meu Drive.'),
    aviso: { nivel: 'atencao', texto: `${frase} Use a pasta certa na lista de candidatas ou escolha manualmente.` },
  };
}

/** Escolha no cenário `pastaErrada`: a pasta de cima é corrigida para o Meu Drive, como no Rust. */
export function escolhaPastaDriveCorrigida(escolheuADeCima: boolean): EscolhaPastaDrive {
  const texto = escolheuADeCima
    ? `Você escolheu ${RAIZ_ERRADA}. Salvei ${RAIZ_CERTA}, que é onde ficam as pastas do projeto.`
    : 'Pasta do Google Drive salva nos ajustes.';
  return { ...escolhaPastaDriveNormal(), raizSalva: RAIZ_CERTA, aviso: { nivel: 'ok', texto } };
}

export function sondaAtiva(agora: number): SondaAtivaDrive {
  return { id: 'sonda-exemplo-001', prazoLimiteUtc: iso(agora, 10 * MINUTO) };
}

export function resultadoSonda(estado: ResultadoSondaDrive['estado'], aviso: AvisoPagina): ResultadoSondaDrive {
  return {
    estado,
    id: 'sonda-exemplo-001',
    mensagem:
      estado === 'sessaoAnterior'
        ? 'A resposta é de uma sessão anterior da VM, que reiniciou depois dela. Emita um novo pedido de sonda.'
        : estado === 'confirmada'
        ? 'A VM respondeu pela pasta do Drive.'
        : 'A VM ainda não respondeu. Tente de novo em alguns minutos.',
    motivoRejeicao: null,
    aviso,
  };
}

// --- VM (controle, status e perfis) -----------------------------------------------------------

export function perfisVm(): PerfisVm {
  return {
    versaoContrato: 1,
    perfis: PERFIS_CATALOGO.map((perfil) => ({
      ...perfil,
      resumo: `GPU: ${perfil.gpu} • Modelo: ${perfil.modelo} • Contexto: ${perfil.contexto} tokens`,
    })),
  };
}

export function nomePerfil(indice: number | null): string | null {
  const perfil = PERFIS_CATALOGO.find((item) => item.indice === indice);
  return perfil ? `Perfil ${perfil.indice} · ${perfil.nome}` : null;
}

export function statusVmPronta(indice: number): StatusVm {
  const perfil = PERFIS_CATALOGO.find((item) => item.indice === indice) ?? PERFIS_CATALOGO[0];
  return {
    estado: 'pronta',
    estadoTexto: 'Pronta para uso',
    gpuTexto: `GPU ${perfil?.gpu ?? 'L4'} disponível`,
    vramTexto: '23.034 MiB',
    ollamaTexto: '100% GPU',
    modelo: perfil?.modelo ?? 'gemma4:26b-a4b-it-q4_K_M',
    portaLocal: 18100,
    endpointUrl: 'http://127.0.0.1:18100/v1',
    tunelAtivo: true,
    portaSshAberta: true,
    apiAcessivel: true,
    statusTunel: 'aberto',
    statusTunelTexto: 'Aberto e respondendo',
    ultimaLeitura: new Date().toISOString(),
    perfil: nomePerfil(indice),
    fase: 'Pronta para uso',
    nivel: 'ok',
  };
}

export function statusVmIniciando(indice: number, fase: string): StatusVm {
  const perfil = PERFIS_CATALOGO.find((item) => item.indice === indice) ?? PERFIS_CATALOGO[0];
  return {
    estado: 'iniciando',
    estadoTexto: 'Iniciando',
    gpuTexto: 'GPU em reserva',
    vramTexto: 'VRAM ainda não confirmada',
    ollamaTexto: 'Ollama aguardando',
    modelo: perfil?.modelo ?? null,
    portaLocal: 18100,
    endpointUrl: 'http://127.0.0.1:18100/v1',
    tunelAtivo: false,
    portaSshAberta: false,
    apiAcessivel: false,
    statusTunel: 'fechado',
    statusTunelTexto: 'Fechado',
    ultimaLeitura: new Date().toISOString(),
    perfil: nomePerfil(indice),
    fase,
    nivel: 'andamento',
  };
}

export function statusVmParada(): StatusVm {
  return {
    estado: 'parada',
    estadoTexto: 'Parada',
    gpuTexto: 'Sem GPU reservada',
    vramTexto: '—',
    ollamaTexto: 'Desligado',
    modelo: null,
    portaLocal: 18100,
    endpointUrl: 'http://127.0.0.1:18100/v1',
    tunelAtivo: false,
    portaSshAberta: false,
    apiAcessivel: false,
    statusTunel: 'inativo',
    statusTunelTexto: 'Inativo',
    ultimaLeitura: new Date().toISOString(),
    perfil: null,
    fase: null,
    nivel: 'ok',
  };
}

export function sondaPortaNormal() {
  return {
    versaoContrato: 1 as const,
    porta: 18100,
    endpointUrl: 'http://127.0.0.1:18100/v1',
    portaAberta: true,
    apiRespondendo: true,
    modelos: ['gemma4:26b-a4b-it-q4_K_M'],
    latenciaMs: 42,
    detalhe: 'Porta 18100 aberta e API respondendo (1 modelo(s) disponível(is)).',
  };
}

export function sondaPortaFechada() {
  return {
    versaoContrato: 1 as const,
    porta: 18100,
    endpointUrl: 'http://127.0.0.1:18100/v1',
    portaAberta: false,
    apiRespondendo: false,
    modelos: [],
    latenciaMs: null,
    detalhe: 'Porta 18100 fechada (túnel SSH inativo ou não encaminhado).',
  };
}

export function resultadoTesteModeloNormal(modelo = 'gemma4:26b-a4b-it-q4_K_M') {
  return {
    versaoContrato: 1 as const,
    sucesso: true,
    modelo,
    resposta: 'OK.',
    latenciaMs: 380,
    detalhe: 'Modelo respondeu normalmente pelo túnel SSH local (simulação).',
  };
}

export function situacaoWatchdogDemo(parametros: {
  ativo: boolean;
  intervaloSegundos: number;
  agora: number;
  statusVm: StatusVm | null;
  aberta: boolean;
}) {
  return {
    versaoContrato: 1 as const,
    ativo: parametros.ativo,
    intervaloSegundos: parametros.intervaloSegundos,
    verificando: false,
    ultimaVerificacaoUtc: iso(parametros.agora),
    statusVm: parametros.statusVm,
    sondaPorta: parametros.aberta ? sondaPortaNormal() : sondaPortaFechada(),
    alerta: null,
  };
}

export function avisoVm(nivel: AvisoVm['nivel'], texto: string): AvisoVm {
  return { nivel, texto };
}

export function statusConsultadoVm(status: StatusVm | null, sucesso: boolean, aviso: AvisoVm): ResultadoStatusVm {
  return { versaoContrato: 1, idOperacao: 'status-exemplo-001', sucesso, fase: 'Status consultado', aviso, status };
}

export function operacaoVm(idOperacao: string, perfil: number, cancelamentoSolicitado = false): OperacaoVm {
  return { idOperacao, tipo: 'iniciar', perfil, cancelamentoSolicitado };
}

export function situacaoControleVm(parametros: {
  launcherDisponivel: boolean;
  operacao: OperacaoVm | null;
  fase: string;
  linhas: string[];
  status: StatusVm | null;
  resumo: string;
  nivelResumo: SituacaoControleVm['nivelResumo'];
  aviso: AvisoVm | null;
}): SituacaoControleVm {
  return {
    versaoContrato: 1,
    launcherDisponivel: parametros.launcherDisponivel,
    operacao: parametros.operacao,
    fase: parametros.fase,
    linhas: parametros.linhas,
    status: parametros.status,
    sessaoAtivaConhecida: parametros.launcherDisponivel,
    resumo: parametros.resumo,
    nivelResumo: parametros.nivelResumo,
    aviso: parametros.aviso,
  };
}

export const LINHAS_LOG_NORMAL = [
  'Sessão do Colab verificada.',
  'VM pronta; Ollama respondendo.',
  'Notebook do OpenCode aberto pela Central.',
];

export const LINHAS_LOG_INICIO = [
  'Reserva pedida ao Colab para o Perfil 2.',
  'Aguardando a GPU ser atribuída.',
];

// --- OpenCode e Mídia AV1 (somente leitura) ---------------------------------------------------

export function estadoOpencodeNormal(): EstadoVm {
  return {
    situacao: 'recente',
    situacaoTexto: 'Sessão recente',
    situacaoNivel: 'ok',
    idadeSegundos: 95,
    fase: 'Pronto',
    modelo: 'gemma4:26b-a4b-it-q8_0',
    contexto: 4096,
    servicos: { ollama: true, opencode: true },
    itemAtual: null,
    encoder: null,
    totais: null,
  };
}

export function respostaOpencodeNormal(): RespostaVm {
  return {
    versaoContrato: 1,
    raizConfigurada: true,
    notebookDisponivel: true,
    painelDisponivel: true,
    aviso: null,
    estado: estadoOpencodeNormal(),
    relatorio: null,
  };
}

export function respostaMidiaNormal(): RespostaVm {
  const relatorio: RelatorioMidia = {
    relatorioExiste: true,
    relatorioIlegivel: false,
    conversaoExiste: true,
    conversaoIlegivel: false,
    totalConvertidos: 12,
    totalFalhas: 1,
    totalSemLegendaPtBr: 2,
    totalConflitos: 0,
    economiaBytes: 3_221_225_472,
    quantidadeComEconomia: 11,
    linhasIlegiveis: 0,
    linhasIlegiveisTexto: null,
    textoSemProblemas: 'Nenhum problema no último relatório.',
    problemas: [
      {
        tipo: 'falha',
        rotulo: 'Falha',
        titulo: 'Episódio interrompido',
        detalhe: 'O encoder parou no meio do arquivo.',
        origem: 'C:\\Users\\exemplo\\Midia\\entrada\\episodio-07.mkv',
        destino: null,
      },
      {
        tipo: 'semLegendaPtBr',
        rotulo: 'Sem legenda',
        titulo: 'Sem legenda em português',
        detalhe: 'O arquivo não tem faixa de legenda pt-BR.',
        origem: 'C:\\Users\\exemplo\\Midia\\entrada\\episodio-03.mkv',
        destino: null,
      },
    ],
    avisos: [],
  };
  const estado: EstadoVm = {
    situacao: 'encerrada',
    situacaoTexto: 'Última sessão encerrada',
    situacaoNivel: 'ok',
    idadeSegundos: 7200,
    fase: 'Concluída',
    modelo: null,
    contexto: null,
    servicos: null,
    itemAtual: null,
    encoder: 'AV1 (exemplo)',
    totais: { convertidos: 12, falhas: 1, semLegendaPtBr: 2, conflitos: 0 },
  };
  return {
    versaoContrato: 1,
    raizConfigurada: true,
    notebookDisponivel: true,
    painelDisponivel: false,
    aviso: null,
    estado,
    relatorio,
  };
}

export function respostaVmSemRaiz(): RespostaVm {
  return {
    versaoContrato: 1,
    raizConfigurada: false,
    notebookDisponivel: false,
    painelDisponivel: false,
    aviso: { nivel: 'atencao', texto: 'Escolha a pasta do Google Drive antes de consultar.' },
    estado: null,
    relatorio: null,
  };
}

// --- Sessão e troca ---------------------------------------------------------------------------

export function cartoesNormais(): CartaoModalidade[] {
  return [
    {
      modalidade: 'openCode',
      titulo: 'OpenCode',
      descricao: 'Notebook do OpenCode no Colab.',
      situacao: 'recente',
      situacaoTexto: 'Sessão recente',
      nivel: 'ok',
      bloqueado: false,
      motivoBloqueio: null,
      exigeConfirmacao: false,
      notebookDisponivel: true,
    },
    {
      modalidade: 'midia',
      titulo: 'Mídia AV1',
      descricao: 'Notebook de conversão de vídeo.',
      situacao: 'encerrada',
      situacaoTexto: 'Última sessão encerrada',
      nivel: 'ok',
      bloqueado: false,
      motivoBloqueio: null,
      exigeConfirmacao: true,
      notebookDisponivel: true,
    },
  ];
}

export function cartoesVazios(): CartaoModalidade[] {
  return [
    {
      modalidade: 'openCode',
      titulo: 'OpenCode',
      descricao: 'Notebook do OpenCode no Colab.',
      situacao: null,
      situacaoTexto: 'Pasta do Drive não configurada',
      nivel: 'atencao',
      bloqueado: true,
      motivoBloqueio: 'Configure a pasta do Google Drive.',
      exigeConfirmacao: false,
      notebookDisponivel: false,
    },
    {
      modalidade: 'midia',
      titulo: 'Mídia AV1',
      descricao: 'Notebook de conversão de vídeo.',
      situacao: null,
      situacaoTexto: 'Pasta do Drive não configurada',
      nivel: 'atencao',
      bloqueado: true,
      motivoBloqueio: 'Configure a pasta do Google Drive.',
      exigeConfirmacao: false,
      notebookDisponivel: false,
    },
  ];
}

export const DIRECOES_TROCA: DirecaoTroca[] = [
  { origem: 'openCode', destino: 'midia', rotulo: 'OpenCode → Mídia AV1' },
  { origem: 'midia', destino: 'openCode', rotulo: 'Mídia AV1 → OpenCode' },
];

export function sessaoEstadoNormal(): SessaoEstado {
  return {
    versaoContrato: 1,
    raizConfigurada: true,
    cartoes: cartoesNormais(),
    direcoes: DIRECOES_TROCA,
    resumoTroca: 'Nenhuma troca em andamento.',
    troca: null,
    passos: [],
    operacaoEmAndamento: false,
    podeIniciarTroca: true,
    podeRetomarTroca: false,
    podeCancelarTroca: false,
    aviso: null,
  };
}

export function sessaoEstadoVazia(): SessaoEstado {
  return {
    versaoContrato: 1,
    raizConfigurada: false,
    cartoes: cartoesVazios(),
    direcoes: DIRECOES_TROCA,
    resumoTroca: 'Configure a pasta do Google Drive antes de trocar de VM.',
    troca: null,
    passos: [],
    operacaoEmAndamento: false,
    podeIniciarTroca: false,
    podeRetomarTroca: false,
    podeCancelarTroca: false,
    aviso: { nivel: 'atencao', texto: 'Nada está configurado ainda.' },
  };
}

export function conferenciaSessoesNormal(): ConferenciaSessoes {
  return {
    versaoContrato: 1,
    estado: 'ok',
    titulo: 'Uma VM aberta no Colab',
    detalhe: 'A conferência encontrou uma sessão ativa do OpenCode.',
    nivel: 'ok',
    sessoes: [
      {
        nome: 'OpenCode (exemplo)',
        endpoint: 'exemplo-endpoint-01',
        hardware: 'GPU A100',
        shape: 'Alta memória',
        variant: 'GPU',
        status: 'ativa',
      },
    ],
  };
}

export function conferenciaSessoesVazia(): ConferenciaSessoes {
  return {
    versaoContrato: 1,
    estado: 'desconhecido',
    titulo: 'Ainda não conferido',
    detalhe: 'Rode a conferência para ver as sessões abertas no Colab.',
    nivel: 'desconhecido',
    sessoes: [],
  };
}

const TEXTO_PASSO: Record<SituacaoPasso, { texto: string; nivel: PassoTroca['nivel'] }> = {
  concluido: { texto: 'Concluído', nivel: 'ok' },
  emAndamento: { texto: 'Em andamento', nivel: 'andamento' },
  pendente: { texto: 'Pendente', nivel: 'desconhecido' },
  interrompido: { texto: 'Interrompido', nivel: 'atencao' },
  cancelado: { texto: 'Cancelado', nivel: 'atencao' },
};

const TITULOS_PASSO = [
  { passo: 'encerrar', titulo: 'Encerrar a sessão atual' },
  { passo: 'liberar', titulo: 'Liberar a reserva' },
  { passo: 'reservar', titulo: 'Reservar a outra VM' },
  { passo: 'verificar', titulo: 'Verificar o notebook' },
] as const;

export function passosTroca(situacoes: SituacaoPasso[]): PassoTroca[] {
  return TITULOS_PASSO.map((item, indice) => {
    const situacao = situacoes[indice] ?? 'pendente';
    const texto = TEXTO_PASSO[situacao];
    return {
      numero: indice + 1,
      passo: item.passo,
      titulo: item.titulo,
      situacao,
      situacaoTexto: texto.texto,
      nivel: texto.nivel,
    };
  });
}

export function troca(parametros: {
  agora: number;
  origem: Modalidade;
  destino: Modalidade;
  estado: string;
  resumo: string;
  situacoes: SituacaoPasso[];
  emAndamento: boolean;
}): Troca {
  return {
    idTroca: 'troca-exemplo-001',
    origem: parametros.origem,
    destino: parametros.destino,
    estado: parametros.estado,
    resumo: parametros.resumo,
    motivo: null,
    proximaAcao: parametros.emAndamento ? null : 'Nenhuma ação pendente.',
    passos: passosTroca(parametros.situacoes),
    pendente: false,
    podeCancelar: parametros.emAndamento,
    podeRetomar: false,
    emAndamento: parametros.emAndamento,
    novaReservaLiberada: !parametros.emAndamento,
    atualizadoEm: iso(parametros.agora),
  };
}

// --- T3 Code ----------------------------------------------------------------------------------

export function infoT3CodeNormal(): InfoT3Code {
  return {
    versaoContrato: 1,
    launcherEncontrado: true,
    comando: 'uv',
    argumentos: 'run --script "C:\\Users\\exemplo\\projetos\\Colab-T3-Launcher\\t3code\\ponte.py" --conferir',
    aviso: null,
  };
}

export function infoT3CodeVazia(): InfoT3Code {
  return {
    versaoContrato: 1,
    launcherEncontrado: false,
    comando: 'uv',
    argumentos: null,
    aviso: { nivel: 'atencao', texto: 'Launcher não encontrado. Ajuste o caminho do launcher nas configurações.' },
  };
}

export function desfechoTesteT3Concluido(): DesfechoTesteT3 {
  return {
    situacao: 'concluido',
    ferramentas: 6,
    avisoPonte: null,
    estado: { opencode: { situacao: 'recente', painelDisponivel: true } },
  };
}
