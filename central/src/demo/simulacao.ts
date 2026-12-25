// Simulação das respostas do Rust para o modo de demonstração. Não importa nada do Tauri: quem liga
// a simulação na janela é `modo-demonstracao.ts`, e os eventos e atrasos entram por opções. Assim o
// Vitest roda tudo em Node, sem timers reais.
//
// Nada aqui chama o sistema, o Colab ou o Drive. Ações que gastam unidades (iniciar/parar VM, troca)
// só mudam o estado simulado e emitem os eventos de volta.

import { EVENTO_CONSUMO } from '../lib/consumo';
import { DECISOES_FECHAMENTO, type DecisaoFechamento } from '../lib/contratos-janela';
import { EVENTO_FECHAMENTO } from '../lib/janela';
import { EVENTO_VM } from '../lib/controle-vm';
import { EVENTO_TROCA } from '../lib/sessao';
import { MODALIDADES, type Modalidade, type SituacaoPasso } from '../lib/contratos-sessao';
import type { AjustesUsuario, CampoAjuste, EntradaAjustes } from '../lib/contratos-ajustes';
import type { StatusVm } from '../lib/contratos-controle-vm';
import type { Cenario } from './cenarios';
import * as d from './dados';

/** Mesmos comandos de `src-tauri/build.rs`. O teste confere a lista nos dois lados. */
export const COMANDOS_SIMULADOS = [
  'diagnostico_consultar',
  'diagnostico_exportar',
  'ajustes_carregar',
  'ajustes_salvar',
  'consumo_consultar',
  'consumo_iniciar_monitoramento',
  'consumo_parar_monitoramento',
  'consumo_situacao',
  'consumo_historico',
  'drive_procurar',
  'drive_escolher_pasta',
  'drive_usar_candidata',
  'drive_emitir_sonda',
  'drive_verificar_sonda',
  'drive_abrir_pasta',
  'drive_abrir_link',
  'opencode_consultar',
  'midia_consultar',
  'vm_perfis',
  'vm_status',
  'vm_iniciar',
  'vm_cancelar_espera',
  'vm_parar',
  'vm_situacao',
  'vm_reabrir_tunel',
  'vm_sondar_porta',
  'vm_testar_modelo',
  'vm_watchdog_situacao',
  'vm_watchdog_iniciar',
  'vm_watchdog_parar',
  'vm_configurar_opencode',
  'vm_abrir_central_antiga',
  'sessao_estado',
  'sessoes_conferir',
  'sessao_abrir_notebook',
  'troca_iniciar',
  'troca_retomar',
  'troca_cancelar',
  'janela_decidir_fechamento',
  't3code_info',
  't3code_testar',
  't3code_cancelar_teste',
] as const;

/** Atraso de cada chamada no cenário `lento`. */
export const ATRASO_CENARIO_LENTO_MS = 4000;

const PERFIL_PADRAO = 1;
const OPERACAO_LENTA_ID = 'op-lenta-001';
const TOTAL_LINHAS_LENTAS = 28;
const MENSAGEM_DECIMAL = 'Informe um número positivo ou deixe em branco.';
const MENSAGEM_INTERVALO = 'Informe um número inteiro de pelo menos 60 segundos.';
const MENSAGEM_FECHAMENTO_SESSAO =
  'A sessão do OpenCode continua ativa no Colab. Fechar a Central não para a VM.';

export interface OpcoesSimulacao {
  /** Instante de referência para os dados com hora. Padrão: agora. */
  agora?: number;
  /** Entrega um evento aos ouvintes da janela. */
  emitir: (evento: string, payload: Record<string, unknown>) => void;
  /** Agenda uma ação futura (eventos simulados). */
  agendar: (acao: () => void, atrasoMs: number) => void;
  /** Espera antes de responder (só o cenário `lento` usa). */
  atrasar: (atrasoMs: number) => Promise<void>;
}

export interface Simulacao {
  /** Responde a um comando como o Rust faria. Rejeita com o erro no formato do comando. */
  responder: (comando: string, argumentos?: Record<string, unknown>) => Promise<unknown>;
  /** Liga os eventos que começam sozinhos (fechamento com sessão ativa, início lento, monitor). */
  iniciar: () => void;
}

interface EstadoSimulado {
  ajustes: AjustesUsuario;
  monitorando: boolean;
  geracaoMonitor: number;
  watchdogAtivo: boolean;
  watchdogIntervalo: number;
  sondaEmitida: boolean;
  verificacoesSonda: number;
  /** Só o cenário `pastaErrada` usa: a pessoa já salvou o Meu Drive certo. */
  pastaCorrigida: boolean;
  vmLigada: boolean;
  operacao: { idOperacao: string; perfil: number | null } | null;
  fase: string;
  linhas: string[];
  contadorOperacoes: number;
}

/** Erro de comando no formato do Rust: texto solto ou `{ codigo, mensagem }`. */
function erro(codigo: string, mensagem: string): { codigo: string; mensagem: string } {
  return { codigo, mensagem };
}

const ERROS_DEMO: Record<string, unknown> = {
  diagnostico_consultar: 'A Central não conseguiu concluir a consulta. Tente de novo.',
  diagnostico_exportar: 'Não foi possível exportar o diagnóstico. Tente de novo.',
  ajustes_carregar: 'Não foi possível carregar as configurações. Tente de novo.',
  ajustes_salvar: erro('gravacao', 'Não consegui salvar os ajustes neste computador. Os valores anteriores continuam valendo.'),
  consumo_consultar: 'Login necessário no Colab para consultar o consumo. Autentique a CLI no Ubuntu.',
  consumo_iniciar_monitoramento: 'Login necessário no Colab para consultar o consumo. Autentique a CLI no Ubuntu.',
  consumo_parar_monitoramento: 'Não foi possível alterar o monitoramento de consumo.',
  consumo_situacao: 'Login necessário no Colab para consultar o consumo. Autentique a CLI no Ubuntu.',
  consumo_historico: 'Não foi possível ler o histórico de consumo.',
  drive_procurar: erro('raizNaoConfigurada', 'Pasta do Google Drive não encontrada neste computador.'),
  drive_escolher_pasta: erro('falha', 'Não foi possível selecionar a pasta. Tente de novo.'),
  drive_usar_candidata: erro('pastaInvalida', 'A pasta escolhida não existe ou não está acessível. Escolha outra pasta.'),
  drive_emitir_sonda: erro('raizNaoConfigurada', 'Escolha a pasta do Google Drive antes de emitir a sonda.'),
  drive_verificar_sonda: erro('sondaAusente', 'Nenhuma sonda ativa. Emita uma sonda antes de verificar.'),
  drive_abrir_pasta: erro('pastaIndisponivel', 'Esta pasta não existe neste computador. O app não cria pastas.'),
  drive_abrir_link: erro('falha', 'Não foi possível abrir o item escolhido.'),
  opencode_consultar: 'Não foi possível ler o estado do OpenCode. Tente de novo.',
  midia_consultar: 'Não foi possível ler o estado da Mídia AV1. Tente de novo.',
  vm_perfis: erro('falha', 'Não foi possível ler os perfis de VM.'),
  vm_status: erro('falha', 'Não foi possível consultar o estado da VM. Tente de novo.'),
  vm_iniciar: erro('falha', 'Não foi possível iniciar a VM.'),
  vm_cancelar_espera: erro('falha', 'Não foi possível cancelar a espera.'),
  vm_parar: erro('falha', 'Não foi possível parar a VM.'),
  vm_situacao: erro('falha', 'Não foi possível ler a situação da VM.'),
  vm_reabrir_tunel: erro('falha', 'Não foi possível reabrir o túnel SSH.'),
  vm_sondar_porta: erro('falha', 'Não foi possível testar a porta local do túnel.'),
  vm_testar_modelo: erro('falha', 'Não foi possível testar a resposta do modelo.'),
  vm_watchdog_situacao: erro('falha', 'Não foi possível ler o monitoramento automático.'),
  vm_watchdog_iniciar: erro('falha', 'Não foi possível ativar o monitoramento automático.'),
  vm_watchdog_parar: erro('falha', 'Não foi possível pausar o monitoramento automático.'),
  vm_configurar_opencode: erro('falha', 'Não foi possível abrir a configuração do OpenCode.'),
  vm_abrir_central_antiga: erro('falha', 'Não foi possível abrir a central antiga.'),
  sessao_estado: erro('falha', 'Não consegui atualizar o estado da sessão.'),
  sessoes_conferir: erro('falha', 'Não consegui conferir as sessões no Colab.'),
  sessao_abrir_notebook: erro('falha', 'Não consegui abrir o notebook.'),
  troca_iniciar: erro('falha', 'Não consegui iniciar a troca.'),
  troca_retomar: erro('falha', 'Não consegui retomar a troca.'),
  troca_cancelar: erro('falha', 'Não consegui cancelar a troca.'),
  janela_decidir_fechamento: erro('falha', 'Não foi possível concluir o fechamento da janela.'),
  t3code_info: erro('falha', 'Não foi possível ler a configuração do T3 Code. Tente de novo.'),
  t3code_testar: erro('falha', 'Não foi possível testar a ponte. Tente de novo.'),
  t3code_cancelar_teste: erro('falha', 'Não foi possível cancelar o teste.'),
};

const AVISO_SESSAO_ANTERIOR = {
  nivel: 'desconhecido',
  texto: 'A resposta é de uma sessão anterior da VM. Emita um novo pedido de sonda.',
} as const;

type Decimal = number | null | 'invalido';

/** Texto digitado em pt-BR (vírgula decimal). Vazio vira `null`; negativo ou inválido vira `'invalido'`. */
function converterDecimal(texto: string | undefined): Decimal {
  const limpo = (texto ?? '').trim();
  if (limpo === '') {
    return null;
  }
  const valor = Number(limpo.replace(',', '.'));
  return Number.isFinite(valor) && valor >= 0 ? valor : 'invalido';
}

function textoOuNulo(texto: string | undefined): string | null {
  const limpo = (texto ?? '').trim();
  return limpo === '' ? null : limpo;
}

function ehModalidade(valor: unknown): valor is Modalidade {
  return (MODALIDADES as readonly unknown[]).includes(valor);
}

export function criarSimulacao(cenario: Cenario, opcoes: OpcoesSimulacao): Simulacao {
  const relogio = (): number => opcoes.agora ?? Date.now();
  const vazio = cenario === 'vazio';
  const lento = cenario === 'lento';

  const estado: EstadoSimulado = {
    ajustes: vazio ? d.ajustesVazios() : d.ajustesNormais(),
    monitorando: false,
    geracaoMonitor: 0,
    watchdogAtivo: !vazio && !lento,
    watchdogIntervalo: 25,
    sondaEmitida: false,
    verificacoesSonda: 0,
    pastaCorrigida: false,
    vmLigada: !vazio && !lento,
    operacao: lento ? { idOperacao: OPERACAO_LENTA_ID, perfil: PERFIL_PADRAO } : null,
    fase: vazio ? 'Pronto para começar' : lento ? 'Reservando a VM no Colab' : 'Pronta para uso',
    linhas: vazio ? [] : lento ? [...d.LINHAS_LOG_INICIO] : [...d.LINHAS_LOG_NORMAL],
    contadorOperacoes: 0,
  };

  function emitir(evento: string, payload: Record<string, unknown>): void {
    opcoes.emitir(evento, { versaoContrato: 1, ...payload });
  }

  function statusAtual(): StatusVm | null {
    if (vazio) {
      return null;
    }
    if (estado.operacao) {
      return d.statusVmIniciando(estado.operacao.perfil ?? PERFIL_PADRAO, estado.fase);
    }
    return estado.vmLigada ? d.statusVmPronta(PERFIL_PADRAO) : d.statusVmParada();
  }

  function situacaoDrive() {
    return cenario === 'pastaErrada' ? d.situacaoDrivePastaErrada(estado.pastaCorrigida) : d.situacaoDriveNormal();
  }

  function ultimaConsulta() {
    return vazio ? null : d.atualizacaoConsumoNormal(relogio());
  }

  // --- Eventos simulados da VM ----------------------------------------------------------------

  function registrarLinhaVm(idOperacao: string, linha: string): void {
    estado.linhas.push(linha);
    emitir(EVENTO_VM, { tipo: 'linha', idOperacao, linha });
  }

  function mudarFaseVm(idOperacao: string, fase: string): void {
    estado.fase = fase;
    emitir(EVENTO_VM, { tipo: 'fase', idOperacao, fase });
  }

  /** Início de VM simulado: reserva, fases e término de sucesso após ~4 s. */
  function simularInicioVm(perfil: number): string {
    estado.contadorOperacoes += 1;
    const idOperacao = `op-demo-${estado.contadorOperacoes}`;
    estado.operacao = { idOperacao, perfil };
    estado.fase = 'Reservando a VM no Colab';
    opcoes.agendar(() => emitir(EVENTO_VM, { tipo: 'iniciada', idOperacao, operacao: 'iniciar', perfil }), 600);
    opcoes.agendar(() => mudarFaseVm(idOperacao, 'Reservando a VM no Colab'), 1200);
    opcoes.agendar(() => registrarLinhaVm(idOperacao, `Perfil ${perfil} reservado (simulação).`), 2000);
    opcoes.agendar(() => mudarFaseVm(idOperacao, 'Confirmando a VM'), 3000);
    opcoes.agendar(() => {
      if (estado.operacao?.idOperacao !== idOperacao) {
        return;
      }
      estado.operacao = null;
      estado.vmLigada = true;
      estado.fase = 'Pronta para uso';
      emitir(EVENTO_VM, {
        tipo: 'terminou',
        idOperacao,
        operacao: 'iniciar',
        resultado: 'sucesso',
        fase: 'Pronta para uso',
        aviso: d.avisoVm('ok', `Início simulado concluído. ${d.AVISO_SIMULACAO}`),
        bloqueio: null,
        status: d.statusVmPronta(perfil),
      });
    }, 4000);
    return idOperacao;
  }

  /** Troca simulada: quatro passos e término, sem tocar em nenhuma VM. */
  function simularTroca(destino: Modalidade): string {
    estado.contadorOperacoes += 1;
    const idOperacao = `troca-op-${estado.contadorOperacoes}`;
    const origem: Modalidade = destino === 'midia' ? 'openCode' : 'midia';
    const passos = (situacoes: SituacaoPasso[]) =>
      d.troca({ agora: relogio(), origem, destino, estado: 'Em andamento', resumo: 'Troca simulada.', situacoes, emAndamento: true });
    opcoes.agendar(() => emitir(EVENTO_TROCA, { tipo: 'iniciada', idOperacao, operacao: 'iniciar' }), 600);
    opcoes.agendar(
      () => emitir(EVENTO_TROCA, { tipo: 'progresso', idOperacao, troca: passos(['emAndamento', 'pendente', 'pendente', 'pendente']) }),
      2000,
    );
    opcoes.agendar(
      () => emitir(EVENTO_TROCA, { tipo: 'progresso', idOperacao, troca: passos(['concluido', 'emAndamento', 'pendente', 'pendente']) }),
      4000,
    );
    opcoes.agendar(() => {
      const concluida = d.troca({
        agora: relogio(),
        origem,
        destino,
        estado: 'Concluída',
        resumo: 'Troca concluída (simulação).',
        situacoes: ['concluido', 'concluido', 'concluido', 'concluido'],
        emAndamento: false,
      });
      emitir(EVENTO_TROCA, {
        tipo: 'terminou',
        idOperacao,
        resultado: 'concluida',
        troca: concluida,
        aviso: d.avisoVm('ok', `Troca simulada concluída. ${d.AVISO_SIMULACAO}`),
      });
    }, 6000);
    return idOperacao;
  }

  // --- Eventos que começam sozinhos ------------------------------------------------------------

  function iniciarLentoEmLinhas(passo: number): void {
    const operacao = estado.operacao;
    if (!operacao || passo >= TOTAL_LINHAS_LENTAS) {
      return;
    }
    if (passo === 8) {
      mudarFaseVm(operacao.idOperacao, 'Aguardando a VM iniciar');
    }
    registrarLinhaVm(operacao.idOperacao, `Fila de reserva: verificação ${passo + 1} sem liberação da GPU.`);
    opcoes.agendar(() => iniciarLentoEmLinhas(passo + 1), 2000);
  }

  function ligarMonitorConsumo(): void {
    const geracao = estado.geracaoMonitor;
    const tique = (): void => {
      if (!estado.monitorando || geracao !== estado.geracaoMonitor) {
        return;
      }
      emitir(EVENTO_CONSUMO, { ...d.atualizacaoConsumoNormal(relogio()), tipo: 'atualizado' });
      opcoes.agendar(tique, 15_000);
    };
    opcoes.agendar(tique, 15_000);
  }

  // --- Respostas --------------------------------------------------------------------------------

  /** Respostas dos comandos. Lança o erro quando a resposta é uma rejeição do Rust. */
  function executar(comando: string, argumentos: Record<string, unknown>): unknown {
    switch (comando) {
      case 'diagnostico_consultar':
        return vazio ? d.diagnosticoVazio() : d.diagnosticoNormal();
      case 'diagnostico_exportar':
        return { versaoContrato: 1, nomeArquivo: `diagnostico-demo-${d.iso(relogio()).slice(0, 10)}.txt` };

      case 'ajustes_carregar':
        return d.respostaAjustes(estado.ajustes);
      case 'ajustes_salvar':
        return salvarAjustes(argumentos.entrada as Partial<EntradaAjustes> | undefined);

      case 'consumo_consultar':
        if (vazio) {
          return d.atualizacaoConsumoVazia(relogio());
        }
        return d.atualizacaoConsumoNormal(relogio());
      case 'consumo_iniciar_monitoramento':
        if (vazio) {
          throw 'Colab CLI não encontrado. Instale-o para monitorar o consumo.';
        }
        if (!estado.monitorando) {
          estado.monitorando = true;
          estado.geracaoMonitor += 1;
          ligarMonitorConsumo();
        }
        return d.situacaoConsumo(true, ultimaConsulta());
      case 'consumo_parar_monitoramento':
        estado.monitorando = false;
        estado.geracaoMonitor += 1;
        return d.situacaoConsumo(false, ultimaConsulta());
      case 'consumo_situacao':
        return d.situacaoConsumo(estado.monitorando, ultimaConsulta());
      case 'consumo_historico': {
        if (vazio) {
          return d.historicoConsumo([]);
        }
        const limite = argumentos.limite;
        if (limite !== undefined && (typeof limite !== 'number' || !Number.isInteger(limite) || limite < 1 || limite > 5000)) {
          throw 'Limite deve estar entre 1 e 5000.';
        }
        const registros = d.historicoConsumoNormal(relogio());
        return d.historicoConsumo(typeof limite === 'number' ? registros.slice(-limite) : registros);
      }

      case 'drive_procurar':
        if (vazio) {
          return d.situacaoDriveVazia();
        }
        if (!estado.sondaEmitida) {
          return situacaoDrive();
        }
        // Reler a página depois de confirmar mostra o caso de VM reiniciada (sessão anterior).
        return {
          ...situacaoDrive(),
          sonda: d.sondaAtiva(relogio()),
          resultadoSonda: estado.verificacoesSonda >= 2 ? d.resultadoSonda('sessaoAnterior', AVISO_SESSAO_ANTERIOR) : null,
        };
      case 'drive_escolher_pasta':
      case 'drive_usar_candidata':
        if (cenario === 'pastaErrada') {
          // Só a primeira candidata é a de cima; o seletor simulado devolve o Meu Drive certo.
          estado.pastaCorrigida = true;
          return d.escolhaPastaDriveCorrigida(argumentos.indice === 0);
        }
        return d.escolhaPastaDriveNormal();
      case 'drive_emitir_sonda':
        if (vazio) {
          throw erro('raizNaoConfigurada', 'Escolha a pasta do Google Drive antes de emitir a sonda.');
        }
        estado.sondaEmitida = true;
        estado.verificacoesSonda = 0;
        return d.sondaAtiva(relogio());
      case 'drive_verificar_sonda':
        if (!estado.sondaEmitida) {
          throw erro('sondaAusente', 'Nenhuma sonda ativa. Emita uma sonda antes de verificar.');
        }
        estado.verificacoesSonda += 1;
        if (estado.verificacoesSonda === 1) {
          return d.resultadoSonda('aguardando', { nivel: 'atencao', texto: 'Aguardando resposta da VM.' });
        }
        return d.resultadoSonda('confirmada', { nivel: 'ok', texto: 'Sonda confirmada: a VM enxerga a pasta do Drive.' });
      case 'drive_abrir_pasta':
        if (vazio) {
          throw erro('pastaIndisponivel', 'Esta pasta não existe neste computador. O app não cria pastas.');
        }
        return undefined;
      case 'drive_abrir_link':
        if (vazio) {
          throw erro('urlInvalida', 'Configure o endereço do notebook nos Ajustes.');
        }
        return undefined;

      case 'opencode_consultar':
        return vazio ? d.respostaVmSemRaiz() : d.respostaOpencodeNormal();
      case 'midia_consultar':
        return vazio ? d.respostaVmSemRaiz() : d.respostaMidiaNormal();

      case 'vm_perfis':
        return d.perfisVm();
      case 'vm_status':
        if (vazio) {
          return d.statusConsultadoVm(null, false, d.avisoVm('atencao', 'Launcher do Colab-T3 não encontrado.'));
        }
        return d.statusConsultadoVm(statusAtual(), true, d.avisoVm('ok', 'Status consultado.'));
      case 'vm_iniciar': {
        const perfil = argumentos.perfil;
        if (vazio) {
          throw erro('launcherAusente', 'Launcher do Colab-T3 não encontrado.');
        }
        if (argumentos.confirmado !== true) {
          throw erro('confirmacaoNecessaria', 'Confirme antes de iniciar a VM: a reserva consome unidades do Colab.');
        }
        if (typeof perfil !== 'number' || !Number.isInteger(perfil) || perfil < 1 || perfil > 7) {
          throw erro('perfilInvalido', 'Perfil inválido: o índice deve estar entre 1 e 7.');
        }
        if (estado.operacao) {
          throw erro('operacaoVmEmAndamento', 'Já existe uma operação de VM em andamento.');
        }
        return { versaoContrato: 1, idOperacao: simularInicioVm(perfil) };
      }
      case 'vm_cancelar_espera': {
        const operacao = estado.operacao;
        if (!operacao) {
          return { versaoContrato: 1, solicitado: false, mensagem: 'Nenhuma espera em andamento.' };
        }
        estado.operacao = null;
        estado.fase = 'Espera cancelada';
        opcoes.agendar(
          () =>
            emitir(EVENTO_VM, {
              tipo: 'terminou',
              idOperacao: operacao.idOperacao,
              operacao: 'iniciar',
              resultado: 'cancelada',
              fase: 'Espera cancelada',
              aviso: d.avisoVm('atencao', 'Espera cancelada (simulação).'),
              bloqueio: null,
              status: statusAtual(),
            }),
          500,
        );
        return { versaoContrato: 1, solicitado: true, mensagem: 'Cancelamento pedido. A reserva será encerrada.' };
      }
      case 'vm_parar':
        if (vazio) {
          throw erro('launcherAusente', 'Launcher do Colab-T3 não encontrado.');
        }
        if (argumentos.confirmado !== true) {
          throw erro('confirmacaoNecessaria', 'Confirme antes de parar a VM.');
        }
        estado.vmLigada = false;
        estado.operacao = null;
        estado.fase = 'VM parada';
        return {
          versaoContrato: 1,
          idOperacao: 'parada-demo-001',
          confirmada: true,
          fase: 'VM parada',
          aviso: d.avisoVm('ok', d.AVISO_SIMULACAO),
          status: statusAtual(),
        };
      case 'vm_situacao':
        if (vazio) {
          return d.situacaoControleVm({
            launcherDisponivel: false,
            operacao: null,
            fase: estado.fase,
            linhas: [],
            status: null,
            resumo: 'Launcher não encontrado.',
            nivelResumo: 'atencao',
            aviso: d.avisoVm('atencao', 'Instale o launcher do Colab-T3 para controlar a VM.'),
          });
        }
        return d.situacaoControleVm({
          launcherDisponivel: true,
          operacao: estado.operacao ? d.operacaoVm(estado.operacao.idOperacao, estado.operacao.perfil ?? PERFIL_PADRAO) : null,
          fase: estado.fase,
          linhas: [...estado.linhas],
          status: statusAtual(),
          resumo: estado.operacao ? 'Início em andamento.' : estado.vmLigada ? 'VM pronta para uso.' : 'VM parada.',
          nivelResumo: estado.operacao ? 'andamento' : 'ok',
          aviso: null,
        });
      case 'vm_reabrir_tunel': {
        if (vazio) {
          throw erro('launcherAusente', 'Launcher do Colab-T3 não encontrado.');
        }
        if (estado.operacao) {
          throw erro('operacaoVmEmAndamento', 'Já existe uma operação de VM em andamento.');
        }
        estado.fase = 'Túnel SSH reaberto';
        return {
          versaoContrato: 1,
          idOperacao: 'tunel-demo-001',
          sucesso: true,
          fase: 'Túnel SSH reaberto',
          aviso: d.avisoVm('ok', `Túnel SSH reaberto (simulação). ${d.AVISO_SIMULACAO}`),
          status: statusAtual(),
        };
      }
      case 'vm_sondar_porta':
        return estado.vmLigada ? d.sondaPortaNormal() : d.sondaPortaFechada();
      case 'vm_testar_modelo': {
        const modelo =
          typeof argumentos.modelo === 'string' && argumentos.modelo.trim() !== ''
            ? argumentos.modelo.trim()
            : 'gemma4:26b-a4b-it-q4_K_M';
        return d.resultadoTesteModeloNormal(modelo);
      }
      case 'vm_watchdog_situacao':
        return d.situacaoWatchdogDemo({
          ativo: estado.watchdogAtivo,
          intervaloSegundos: estado.watchdogIntervalo,
          agora: relogio(),
          statusVm: statusAtual(),
          aberta: estado.vmLigada,
        });
      case 'vm_watchdog_iniciar': {
        const intervalo =
          typeof argumentos.intervaloSegundos === 'number' && Number.isInteger(argumentos.intervaloSegundos)
            ? Math.min(300, Math.max(10, argumentos.intervaloSegundos))
            : estado.watchdogIntervalo;
        estado.watchdogAtivo = true;
        estado.watchdogIntervalo = intervalo;
        return d.situacaoWatchdogDemo({
          ativo: true,
          intervaloSegundos: intervalo,
          agora: relogio(),
          statusVm: statusAtual(),
          aberta: estado.vmLigada,
        });
      }
      case 'vm_watchdog_parar':
        estado.watchdogAtivo = false;
        return d.situacaoWatchdogDemo({
          ativo: false,
          intervaloSegundos: estado.watchdogIntervalo,
          agora: relogio(),
          statusVm: statusAtual(),
          aberta: estado.vmLigada,
        });
      case 'vm_configurar_opencode':
      case 'vm_abrir_central_antiga':
        if (vazio) {
          throw erro('launcherAusente', 'Launcher do Colab-T3 não encontrado.');
        }
        return undefined;

      case 'sessao_estado':
        return vazio ? d.sessaoEstadoVazia() : d.sessaoEstadoNormal();
      case 'sessoes_conferir':
        return vazio ? d.conferenciaSessoesVazia() : d.conferenciaSessoesNormal();
      case 'sessao_abrir_notebook': {
        const modalidade = argumentos.modalidade;
        if (vazio) {
          throw erro('falha', 'Configure o notebook nos Ajustes antes de abrir.');
        }
        if (!ehModalidade(modalidade)) {
          throw erro('falha', 'Modalidade desconhecida.');
        }
        if (modalidade === 'midia' && argumentos.confirmado !== true) {
          return {
            versaoContrato: 1,
            resultado: 'confirmacaoNecessaria',
            aviso: d.avisoVm('atencao', 'Confira antes de abrir o notebook de mídia.'),
            confirmacao: {
              titulo: 'Abrir mesmo assim?',
              mensagem: 'Confira no navegador se não há outra VM ligada antes de abrir.',
              rotuloConfirmar: 'Já conferi, abrir',
              rotuloCancelar: 'Cancelar',
              avisoSeCancelar: 'Nada foi aberto.',
            },
          };
        }
        return {
          versaoContrato: 1,
          resultado: 'aberto',
          aviso: d.avisoVm('ok', `Notebook aberto (simulação). Nenhuma VM foi iniciada.`),
          confirmacao: null,
        };
      }
      case 'troca_iniciar':
      case 'troca_retomar': {
        if (vazio) {
          throw erro('launcherAusente', 'Launcher do Colab-T3 não encontrado.');
        }
        const destino = comando === 'troca_iniciar' ? argumentos.destino : 'midia';
        if (!ehModalidade(destino)) {
          throw erro('trocaInvalida', 'Modalidade desconhecida.');
        }
        return { versaoContrato: 1, idOperacao: simularTroca(destino) };
      }
      case 'troca_cancelar':
        if (vazio) {
          throw erro('trocaInvalida', 'Não há troca em andamento para cancelar.');
        }
        return {
          versaoContrato: 1,
          troca: d.troca({
            agora: relogio(),
            origem: 'openCode',
            destino: 'midia',
            estado: 'Cancelada',
            resumo: 'Troca cancelada (simulação).',
            situacoes: ['cancelado', 'pendente', 'pendente', 'pendente'],
            emAndamento: false,
          }),
          aviso: d.avisoVm('atencao', 'Troca cancelada (simulação).'),
        };

      case 'janela_decidir_fechamento': {
        const decisao = argumentos.decisao;
        if (!(DECISOES_FECHAMENTO as readonly unknown[]).includes(decisao)) {
          throw erro('falha', 'Não foi possível concluir o fechamento da janela.');
        }
        return resultadoFechamento(decisao as DecisaoFechamento);
      }

      case 't3code_info':
        return vazio ? d.infoT3CodeVazia() : d.infoT3CodeNormal();
      case 't3code_testar':
        if (vazio) {
          throw erro('launcherAusente', 'Launcher não encontrado. Ajuste o caminho do launcher antes de testar.');
        }
        return d.desfechoTesteT3Concluido();
      case 't3code_cancelar_teste':
        return undefined;

      default:
        throw new Error(`Comando sem simulação: ${comando}`);
    }
  }

  function salvarAjustes(entrada: Partial<EntradaAjustes> | undefined): unknown {
    if (!entrada) {
      throw { codigo: 'validacao', mensagem: 'Revise os campos destacados.', campos: {} };
    }
    const saldo = converterDecimal(entrada.saldoMinimo);
    const taxa = converterDecimal(entrada.taxaHorariaMaxima);
    const intervalo = Number(entrada.intervaloConsultaSegundos);
    const intervaloValido = Number.isInteger(intervalo) && intervalo >= 60;
    const campos: Partial<Record<CampoAjuste, string>> = {};
    if (saldo === 'invalido') {
      campos.saldoMinimo = MENSAGEM_DECIMAL;
    }
    if (taxa === 'invalido') {
      campos.taxaHorariaMaxima = MENSAGEM_DECIMAL;
    }
    if (!intervaloValido) {
      campos.intervaloConsultaSegundos = MENSAGEM_INTERVALO;
    }
    if (saldo === 'invalido' || taxa === 'invalido' || !intervaloValido) {
      throw { codigo: 'validacao', mensagem: 'Revise os campos destacados.', campos };
    }
    estado.ajustes = {
      notebookOpencode: textoOuNulo(entrada.notebookOpencode),
      notebookMidia: textoOuNulo(entrada.notebookMidia),
      alertasAtivos: entrada.alertasAtivos === true,
      saldoMinimo: saldo,
      taxaHorariaMaxima: taxa,
      intervaloConsultaSegundos: intervalo,
    };
    return d.respostaAjustes(estado.ajustes);
  }

  function resultadoFechamento(decisao: DecisaoFechamento) {
    if (decisao === 'voltar') {
      return { versaoContrato: 1, fechando: false, titulo: null, aviso: null, irParaPagina: null };
    }
    if (decisao === 'manterLigada') {
      return {
        versaoContrato: 1,
        fechando: true,
        titulo: null,
        aviso: d.avisoVm('andamento', 'Simulação: a janela fecharia e a VM continuaria ligada.'),
        irParaPagina: null,
      };
    }
    return {
      versaoContrato: 1,
      fechando: true,
      titulo: null,
      aviso: d.avisoVm('ok', `Simulação: a VM seria parada antes de fechar. ${d.AVISO_SIMULACAO}`),
      irParaPagina: null,
    };
  }

  return {
    async responder(comando, argumentos = {}) {
      if (!(COMANDOS_SIMULADOS as readonly string[]).includes(comando)) {
        throw new Error(`Comando sem simulação: ${comando}`);
      }
      if (lento) {
        await opcoes.atrasar(ATRASO_CENARIO_LENTO_MS);
      }
      if (cenario === 'erros') {
        throw ERROS_DEMO[comando];
      }
      return executar(comando, argumentos);
    },
    iniciar() {
      if (cenario === 'fechamento') {
        opcoes.agendar(
          () =>
            emitir(EVENTO_FECHAMENTO, {
              motivo: 'sessaoAtiva',
              mensagem: MENSAGEM_FECHAMENTO_SESSAO,
            }),
          1000,
        );
      }
      if (lento) {
        opcoes.agendar(() => iniciarLentoEmLinhas(0), 1000);
      }
    },
  };
}
