import { describe, expect, it } from 'vitest';
import BUILD_RS from '../../src-tauri/build.rs?raw';
import { lerConsultaDiagnostico, lerExportacaoDiagnostico } from '../lib/contratos';
import { lerErroAjustes, lerRespostaAjustes } from '../lib/contratos-ajustes';
import { lerAtualizacaoConsumo, lerHistoricoConsumo, lerSituacaoConsumo } from '../lib/contratos-consumo';
import { lerPedidoFechamento, lerResultadoFechamento } from '../lib/contratos-janela';
import {
  lerCancelamentoVm,
  lerErroControle,
  lerEventoVm,
  lerOperacaoIniciada,
  lerPerfisVm,
  lerResultadoPararVm,
  lerResultadoReabrirTunel,
  lerResultadoStatusVm,
  lerResultadoTesteModelo,
  lerSituacaoControleVm,
  lerSituacaoWatchdog,
  lerSondaPorta,
} from '../lib/contratos-controle-vm';
import {
  lerEscolhaPastaDrive,
  lerResultadoSondaDrive,
  lerSituacaoDrive,
  lerSondaAtivaDrive,
} from '../lib/contratos-drive';
import { lerConferenciaSessoes, lerEventoTroca, lerCancelamentoTroca, lerResultadoAbrirNotebook, lerSessaoEstado } from '../lib/contratos-sessao';
import { lerDesfechoTesteT3, lerInfoT3Code } from '../lib/contratos-t3code';
import { lerRespostaVm } from '../lib/contratos-vm';
import { CENARIOS, lerCenario, type Cenario } from './cenarios';
import { entradaAjustesExemplo } from './dados';
import { COMANDOS_SIMULADOS, criarSimulacao, type OpcoesSimulacao } from './simulacao';

const AGORA = Date.parse('2026-12-21T12:00:00Z');

/** Lê a lista de `commands(&[...])` do `src-tauri/build.rs`, a fonte que o Tauri usa para liberar comandos. */
function comandosDoBuildRs(): string[] {
  const bloco = /commands\(&\[([\s\S]*?)\]\)/.exec(BUILD_RS);
  if (!bloco?.[1]) {
    throw new Error('Lista de comandos não encontrada em build.rs');
  }
  return [...bloco[1].matchAll(/"([a-z0-9_]+)"/g)].map((m) => m[1] ?? '');
}

type Leitor = (valor: unknown) => unknown;

/** Leitor de contrato de cada comando. `'vazio'` quer dizer que o comando não devolve nada. */
const LEITORES: Record<string, Leitor | 'vazio'> = {
  diagnostico_consultar: lerConsultaDiagnostico,
  diagnostico_exportar: lerExportacaoDiagnostico,
  ajustes_carregar: lerRespostaAjustes,
  ajustes_salvar: lerRespostaAjustes,
  consumo_consultar: lerAtualizacaoConsumo,
  consumo_iniciar_monitoramento: lerSituacaoConsumo,
  consumo_parar_monitoramento: lerSituacaoConsumo,
  consumo_situacao: lerSituacaoConsumo,
  consumo_historico: lerHistoricoConsumo,
  drive_procurar: lerSituacaoDrive,
  drive_escolher_pasta: lerEscolhaPastaDrive,
  drive_usar_candidata: lerEscolhaPastaDrive,
  drive_emitir_sonda: (valor) => lerSondaAtivaDrive(valor, 'sonda'),
  drive_verificar_sonda: lerResultadoSondaDrive,
  drive_abrir_pasta: 'vazio',
  drive_abrir_link: 'vazio',
  opencode_consultar: lerRespostaVm,
  midia_consultar: lerRespostaVm,
  vm_perfis: lerPerfisVm,
  vm_status: lerResultadoStatusVm,
  vm_iniciar: lerOperacaoIniciada,
  vm_cancelar_espera: lerCancelamentoVm,
  vm_parar: lerResultadoPararVm,
  vm_situacao: lerSituacaoControleVm,
  vm_reabrir_tunel: lerResultadoReabrirTunel,
  vm_sondar_porta: (valor) => lerSondaPorta(valor),
  vm_testar_modelo: lerResultadoTesteModelo,
  vm_watchdog_situacao: lerSituacaoWatchdog,
  vm_watchdog_iniciar: lerSituacaoWatchdog,
  vm_watchdog_parar: lerSituacaoWatchdog,
  vm_configurar_opencode: 'vazio',
  vm_abrir_central_antiga: 'vazio',
  sessao_estado: lerSessaoEstado,
  sessoes_conferir: lerConferenciaSessoes,
  sessao_abrir_notebook: lerResultadoAbrirNotebook,
  troca_iniciar: lerOperacaoIniciada,
  troca_retomar: lerOperacaoIniciada,
  troca_cancelar: lerCancelamentoTroca,
  janela_decidir_fechamento: lerResultadoFechamento,
  t3code_info: lerInfoT3Code,
  t3code_testar: lerDesfechoTesteT3,
  t3code_cancelar_teste: 'vazio',
};

/** Argumentos que a interface manda em cada comando (os mesmos que `src/lib` passa). */
const ARGUMENTOS: Record<string, Record<string, unknown>> = {
  consumo_historico: { limite: 5 },
  ajustes_salvar: { entrada: entradaAjustesExemplo() },
  drive_usar_candidata: { indice: 0 },
  drive_abrir_pasta: { destino: 'raiz' },
  drive_abrir_link: { destino: 'meuDriveWeb' },
  vm_iniciar: { perfil: 1, confirmado: true },
  vm_parar: { confirmado: true },
  vm_testar_modelo: { modelo: 'gemma4:26b-a4b-it-q4_K_M' },
  vm_watchdog_iniciar: { intervaloSegundos: 25 },
  sessao_abrir_notebook: { modalidade: 'openCode', confirmado: false },
  troca_iniciar: { destino: 'midia' },
  troca_retomar: { confirmacaoNavegador: true },
  janela_decidir_fechamento: { decisao: 'voltar' },
};

function simulacaoSemTempo(cenario: Cenario, extra: Partial<OpcoesSimulacao> = {}) {
  return criarSimulacao(cenario, {
    agora: AGORA,
    emitir: () => undefined,
    agendar: () => undefined,
    atrasar: async () => undefined,
    ...extra,
  });
}

/** Roda todos os comandos do build.rs, na ordem, na mesma simulação (o estado vale entre eles). */
async function executarSequencia(cenario: Cenario) {
  const sim = simulacaoSemTempo(cenario);
  const resultados: Array<{ comando: string; ok: boolean; valor?: unknown; erro?: unknown }> = [];
  for (const comando of comandosDoBuildRs()) {
    try {
      const valor = await sim.responder(comando, ARGUMENTOS[comando] ?? {});
      resultados.push({ comando, ok: true, valor });
    } catch (erro: unknown) {
      resultados.push({ comando, ok: false, erro });
    }
  }
  return resultados;
}

/** Um erro é válido se for texto não vazio ou tiver o formato `{ codigo, mensagem }` do contrato. */
function validarErro(comando: string, erro: unknown): void {
  if (typeof erro === 'string') {
    expect(erro.trim(), comando).not.toBe('');
    return;
  }
  if (comando === 'ajustes_salvar') {
    expect(() => lerErroAjustes(erro), comando).not.toThrow();
    return;
  }
  expect(() => lerErroControle(erro), comando).not.toThrow();
}

function validarResposta(comando: string, valor: unknown): void {
  const leitor = LEITORES[comando];
  if (leitor === undefined) {
    throw new Error(`Sem leitor de contrato para ${comando}`);
  }
  if (leitor === 'vazio') {
    expect(valor, comando).toBeUndefined();
    return;
  }
  expect(() => leitor(valor), comando).not.toThrow();
}

describe('cenários do modo de demonstração', () => {
  it('lê o parâmetro demo e recusa valores desconhecidos', () => {
    expect(lerCenario('normal')).toBe('normal');
    expect(lerCenario(null)).toBeNull();
    expect(lerCenario('desconhecido')).toBeNull();
    for (const cenario of CENARIOS) {
      expect(lerCenario(cenario)).toBe(cenario);
    }
  });

  it('a lista simulada é a mesma de src-tauri/build.rs (nenhum comando sem simulação)', () => {
    const doRust = comandosDoBuildRs();
    expect(new Set(doRust).size).toBe(doRust.length);
    expect([...COMANDOS_SIMULADOS].sort()).toEqual([...doRust].sort());
    expect(Object.keys(LEITORES).sort()).toEqual([...doRust].sort());
  });

  it('comando fora da lista é recusado', async () => {
    await expect(simulacaoSemTempo('normal').responder('comando_inexistente')).rejects.toThrow('Comando sem simulação');
  });

  for (const cenario of CENARIOS) {
    it(`cenário ${cenario}: cada comando do build.rs responde pelo contrato`, async () => {
      const resultados = await executarSequencia(cenario);
      expect(resultados).toHaveLength(comandosDoBuildRs().length);
      for (const resultado of resultados) {
        if (cenario === 'erros') {
          expect(resultado.ok, `${resultado.comando} deveria falhar em erros`).toBe(false);
          validarErro(resultado.comando, resultado.erro);
          continue;
        }
        if (!resultado.ok) {
          // Recusas esperadas: o cenário vazio não tem launcher; o lento já tem uma VM iniciando,
          // então um novo início ou reabertura de túnel é recusado (operacaoVmEmAndamento).
          const esperada =
            cenario === 'vazio' ||
            (cenario === 'lento' &&
              (resultado.comando === 'vm_iniciar' || resultado.comando === 'vm_reabrir_tunel'));
          expect(esperada, `${resultado.comando} recusou em ${cenario}`).toBe(true);
          validarErro(resultado.comando, resultado.erro);
          continue;
        }
        validarResposta(resultado.comando, resultado.valor);
      }
    });
  }

  it('erros: a consulta de consumo pede login e o Drive informa a pasta ausente', async () => {
    const sim = simulacaoSemTempo('erros');
    await expect(sim.responder('consumo_consultar')).rejects.toBe(
      'Login necessário no Colab para consultar o consumo. Autentique a CLI no Ubuntu.',
    );
    await expect(sim.responder('drive_procurar')).rejects.toMatchObject({ codigo: 'raizNaoConfigurada' });
  });

  it('pastaErrada: sugere o Meu Drive até a escolha, e aí vira a situação normal', async () => {
    for (const [comando, argumentos, aviso] of [
      ['drive_usar_candidata', { indice: 0 }, /^Você escolheu/],
      ['drive_usar_candidata', { indice: 1 }, /^Pasta do Google Drive salva/],
      ['drive_escolher_pasta', {}, /^Pasta do Google Drive salva/],
    ] as const) {
      const sim = simulacaoSemTempo('pastaErrada');
      const antes = lerSituacaoDrive(await sim.responder('drive_procurar'));
      expect(antes.raizSalva).toBe('X:\\');
      expect(antes.raiz.raizSugerida).toBe('X:\\Meu Drive');
      expect(antes.candidatas.map((c) => c.caminho)).toEqual(['X:\\', 'X:\\Meu Drive']);
      expect(antes.pastas.map((p) => p.disponibilidade)).toEqual(Array(7).fill('desconhecida'));

      const escolha = lerEscolhaPastaDrive(await sim.responder(comando, argumentos));
      expect(escolha.aviso.texto).toMatch(aviso);
      const depois = lerSituacaoDrive(await sim.responder('drive_procurar'));
      expect(depois.raizSalva).toBe('X:\\Meu Drive');
      expect(depois.raiz.raizSugerida).toBeNull();
    }
  });

  it('lento: atrasa cada chamada pelo tempo configurado', async () => {
    const atrasos: number[] = [];
    const sim = simulacaoSemTempo('lento', {
      atrasar: async (ms) => {
        atrasos.push(ms);
      },
    });
    await sim.responder('diagnostico_consultar');
    await sim.responder('consumo_consultar');
    expect(atrasos).toEqual([4000, 4000]);
  });

  it('lento: a Compatibilidade mostra operação em andamento e linhas chegando por evento', () => {
    const eventos: Array<[string, Record<string, unknown>]> = [];
    const acoes: Array<() => void> = [];
    const sim = criarSimulacao('lento', {
      agora: AGORA,
      emitir: (evento, payload) => eventos.push([evento, payload]),
      agendar: (acao) => acoes.push(acao),
      atrasar: async () => undefined,
    });
    sim.iniciar();
    // Cada ação agendada pode agendar a próxima (linhas a cada 2 s); o limite evita laço infinito.
    for (let passo = 0; passo < 100 && acoes.length > 0; passo += 1) {
      acoes.shift()?.();
    }
    expect(eventos.length).toBeGreaterThan(20);
    for (const [evento, payload] of eventos) {
      expect(evento).toBe('vm://progresso');
      expect(() => lerEventoVm(payload)).not.toThrow();
    }
    return sim.responder('vm_situacao').then((valor) => {
      const situacao = lerSituacaoControleVm(valor);
      expect(situacao.operacao).not.toBeNull();
      expect(situacao.linhas.length).toBeGreaterThan(20);
    });
  });

  it('fechamento: ao iniciar, emite janela://fechamento com sessão ativa', () => {
    const eventos: Array<[string, Record<string, unknown>]> = [];
    const acoes: Array<() => void> = [];
    const sim = criarSimulacao('fechamento', {
      agora: AGORA,
      emitir: (evento, payload) => eventos.push([evento, payload]),
      agendar: (acao) => acoes.push(acao),
      atrasar: async () => undefined,
    });
    sim.iniciar();
    acoes.forEach((acao) => acao());
    expect(eventos).toHaveLength(1);
    const [evento, payload] = eventos[0] ?? ['', {}];
    expect(evento).toBe('janela://fechamento');
    expect(lerPedidoFechamento(payload)).toMatchObject({ motivo: 'sessaoAtiva' });
  });

  it('normal: início de VM e troca emitem só eventos válidos e não gastam nada real', async () => {
    const eventos: Array<[string, Record<string, unknown>]> = [];
    const acoes: Array<() => void> = [];
    const sim = criarSimulacao('normal', {
      agora: AGORA,
      emitir: (evento, payload) => eventos.push([evento, payload]),
      agendar: (acao) => acoes.push(acao),
      atrasar: async () => undefined,
    });
    await sim.responder('vm_iniciar', { perfil: 2, confirmado: true });
    await sim.responder('troca_iniciar', { destino: 'midia' });
    for (let passo = 0; passo < 100 && acoes.length > 0; passo += 1) {
      acoes.shift()?.();
    }
    expect(eventos.map(([evento]) => evento)).toEqual([
      'vm://progresso',
      'vm://progresso',
      'vm://progresso',
      'vm://progresso',
      'vm://progresso',
      'sessao://troca',
      'sessao://troca',
      'sessao://troca',
      'sessao://troca',
    ]);
    for (const [evento, payload] of eventos) {
      if (evento === 'vm://progresso') {
        expect(() => lerEventoVm(payload)).not.toThrow();
      } else {
        expect(() => lerEventoTroca(payload)).not.toThrow();
      }
    }
  });

  it('vm_iniciar sem confirmação é recusado (a reserva consome unidades do Colab)', async () => {
    const sim = simulacaoSemTempo('normal');
    await expect(sim.responder('vm_iniciar', { perfil: 2, confirmado: false })).rejects.toMatchObject({
      codigo: 'confirmacaoNecessaria',
    });
  });

  it('ajustes_salvar: aceita vírgula decimal e recusa campos inválidos com a mensagem por campo', async () => {
    const sim = simulacaoSemTempo('normal');
    const salvo = lerRespostaAjustes(
      await sim.responder('ajustes_salvar', { entrada: entradaAjustesExemplo() }),
    );
    expect(salvo.ajustes.taxaHorariaMaxima).toBe(2.5);

    const invalido = await sim
      .responder('ajustes_salvar', { entrada: { ...entradaAjustesExemplo(), saldoMinimo: '-1', intervaloConsultaSegundos: '10' } })
      .catch((erro: unknown) => erro);
    expect(invalido).toMatchObject({ codigo: 'validacao' });
    expect(Object.keys((invalido as { campos: object }).campos).sort()).toEqual([
      'intervaloConsultaSegundos',
      'saldoMinimo',
    ]);
  });

  it('consumo_historico respeita o limite pedido', async () => {
    const sim = simulacaoSemTempo('normal');
    const historico = lerHistoricoConsumo(await sim.responder('consumo_historico', { limite: 5 }));
    expect(historico.registros).toHaveLength(5);
  });
});
