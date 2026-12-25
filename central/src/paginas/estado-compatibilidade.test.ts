import { invoke } from '@tauri-apps/api/core';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { iniciarVm, pararVm, cancelarEsperaVm, situacaoVm } from '../lib/controle-vm';
import type { PerfilVm, SituacaoControleVm, StatusVm } from '../lib/contratos-controle-vm';
import {
  blocoEspera,
  comandoAposConfirmar,
  detalhePerfil,
  ESTADO_INICIAL_COMPATIBILIDADE,
  instrucaoIniciar,
  instrucaoParar,
  motivoControlesDesligados,
  perfilPrincipal,
  perfisSecundarios,
  podeCancelarEspera,
  podeIniciar,
  podeParar,
  podeReabrirTunel,
  reduzirCompatibilidade,
  resumoApresentado,
  situacaoPerfis,
  statusEhAnterior,
  TEXTO_VM_JA_LIGADA,
  textoDialogoIniciar,
  vmJaLigada,
  type EstadoCompatibilidade,
} from './estado-compatibilidade';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const invokeFalso = vi.mocked(invoke);

beforeEach(() => {
  invokeFalso.mockReset();
});

const perfis: PerfilVm[] = [1, 2, 3, 4, 5, 6, 7].map((indice) => ({
  indice,
  nome: `Perfil ${indice}`,
  gpu: 'L4',
  modelo: `modelo-${indice}`,
  vramMinimaMib: 21500,
  contexto: 4096,
  resumo: 'resumo',
}));

const situacaoLivre: SituacaoControleVm = {
  versaoContrato: 1,
  launcherDisponivel: true,
  operacao: null,
  fase: 'Sessão pronta',
  linhas: ['[Status] pronta'],
  status: null,
  sessaoAtivaConhecida: true,
  resumo: 'VM pronta (Perfil 1)',
  nivelResumo: 'ok',
  aviso: null,
};

function pronto(extra: Partial<EstadoCompatibilidade> = {}): EstadoCompatibilidade {
  let estado = reduzirCompatibilidade(ESTADO_INICIAL_COMPATIBILIDADE, { tipo: 'situacaoLida', situacao: situacaoLivre });
  estado = reduzirCompatibilidade(estado, { tipo: 'perfisLidos', perfis });
  return { ...estado, ...extra };
}

describe('confirmação de iniciar e parar', () => {
  it('iniciar sem confirmar não chama vm_iniciar: só abre o diálogo', () => {
    const estado = pronto();
    expect(instrucaoIniciar(estado)).toBe('iniciar');
    expect(invokeFalso).not.toHaveBeenCalled();
  });

  it('confirmar a inicialização gera o comando com o perfil escolhido e confirmado: true', async () => {
    const estado = reduzirCompatibilidade(pronto(), { tipo: 'selecionar', indice: 3 });
    expect(comandoAposConfirmar('iniciar', estado)).toEqual({ tipo: 'iniciar', perfil: 3, confirmado: true });

    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, idOperacao: 'op-7' });
    await iniciarVm(3, true);
    expect(invokeFalso).toHaveBeenCalledWith('vm_iniciar', { perfil: 3, confirmado: true });
  });

  it('parar sem confirmar não chama vm_parar; a confirmação manda confirmado: true', async () => {
    const estado = pronto();
    expect(instrucaoParar(estado)).toBe('parar');
    expect(invokeFalso).not.toHaveBeenCalled();
    expect(comandoAposConfirmar('parar', estado)).toEqual({ tipo: 'parar', confirmado: true });

    invokeFalso.mockResolvedValueOnce({
      versaoContrato: 1,
      idOperacao: 'op-8',
      confirmada: true,
      fase: 'Parada',
      aviso: { nivel: 'ok', texto: 'VM parada.' },
      status: null,
    });
    await pararVm(true);
    expect(invokeFalso).toHaveBeenCalledWith('vm_parar', { confirmado: true });
  });

  it('o texto de iniciar avisa que a VM consome unidades de computação', () => {
    const texto = textoDialogoIniciar(perfis[0]!);
    expect(texto.titulo).toBe('Iniciar VM no Colab');
    expect(texto.mensagem).toContain('consome unidades de computação');
    expect(texto.mensagem).toContain('"Perfil 1"');
  });

  it('sem launcher nada de iniciar ou parar é liberado', () => {
    const semLauncher = {
      ...pronto(),
      situacao: { ...situacaoLivre, launcherDisponivel: false },
    };
    expect(podeIniciar(semLauncher)).toBe(false);
    expect(podeParar(semLauncher)).toBe(false);
  });
});

describe('perfil, operação e restauração', () => {
  it('ler a situação não troca o perfil escolhido', () => {
    const escolhido = reduzirCompatibilidade(pronto(), { tipo: 'selecionar', indice: 6 });
    const relido = reduzirCompatibilidade(escolhido, { tipo: 'situacaoLida', situacao: situacaoLivre });
    expect(relido.perfilIndice).toBe(6);
  });

  it('não deixa trocar o perfil no meio de uma operação', () => {
    const emReserva = reduzirCompatibilidade(pronto(), {
      tipo: 'reservaIniciada',
      operacao: { versaoContrato: 1, idOperacao: 'op-1' },
      perfil: 1,
    });
    expect(reduzirCompatibilidade(emReserva, { tipo: 'selecionar', indice: 5 }).perfilIndice).toBe(1);
    expect(podeIniciar(emReserva)).toBe(false);
  });

  it('reabrir a página restaura a operação, a fase e as linhas sem perder nada', async () => {
    invokeFalso.mockResolvedValueOnce({
      ...situacaoLivre,
      versaoContrato: 1,
      operacao: { idOperacao: 'op-9', tipo: 'iniciar', perfil: 2, cancelamentoSolicitado: false },
      fase: 'Reservando GPU',
      linhas: ['[Início] Solicitado perfil 2', 'Aguardando a GPU'],
    });

    const situacao = await situacaoVm();
    const restaurado = reduzirCompatibilidade(ESTADO_INICIAL_COMPATIBILIDADE, { tipo: 'situacaoLida', situacao });

    expect(invokeFalso).toHaveBeenCalledWith('vm_situacao', {});
    expect(restaurado.operacaoVm?.idOperacao).toBe('op-9');
    expect(restaurado.fase).toBe('Reservando GPU');
    expect(restaurado.linhas).toEqual(['[Início] Solicitado perfil 2', 'Aguardando a GPU']);
    expect(podeCancelarEspera(restaurado)).toBe(true);
  });

  it('cancelar espera só aparece durante a reserva e só uma vez', async () => {
    const reservando = reduzirCompatibilidade(pronto(), {
      tipo: 'reservaIniciada',
      operacao: { versaoContrato: 1, idOperacao: 'op-2' },
      perfil: 1,
    });
    expect(podeCancelarEspera(reservando)).toBe(true);

    invokeFalso.mockResolvedValueOnce({ versaoContrato: 1, solicitado: true, mensagem: 'Espera cancelada.' });
    const cancelamento = await cancelarEsperaVm();
    const depois = reduzirCompatibilidade(reservando, { tipo: 'cancelamentoLido', cancelamento });
    expect(invokeFalso).toHaveBeenCalledWith('vm_cancelar_espera', {});
    expect(depois.operacaoVm?.cancelamentoSolicitado).toBe(true);
    expect(podeCancelarEspera(depois)).toBe(false);
  });

  it('evento de término libera a página; a resposta tardia de vm_iniciar não a reabre', () => {
    const reservando = reduzirCompatibilidade(pronto(), {
      tipo: 'evento',
      evento: { tipo: 'iniciada', idOperacao: 'op-3', operacao: 'iniciar', perfil: 1 },
    });
    expect(ocupadaLocal(reservando)).toBe(true);

    const terminou = reduzirCompatibilidade(reservando, {
      tipo: 'evento',
      evento: {
        tipo: 'terminou',
        idOperacao: 'op-3',
        operacao: 'iniciar',
        resultado: 'sucesso',
        fase: 'VM pronta',
        aviso: { nivel: 'ok', texto: 'VM pronta.' },
        bloqueio: null,
        status: null,
      },
    });
    expect(terminou.operacaoVm).toBeNull();
    expect(terminou.aviso?.texto).toBe('VM pronta.');

    // A resposta de vm_iniciar chega depois do término: não pode reabrir a operação.
    const tardia = reduzirCompatibilidade(terminou, {
      tipo: 'reservaIniciada',
      operacao: { versaoContrato: 1, idOperacao: 'op-3' },
      perfil: 1,
    });
    expect(tardia.operacaoVm).toBeNull();
  });

  it('linhas do registro entram em ordem e a fase é atualizada por evento', () => {
    let estado = pronto();
    estado = reduzirCompatibilidade(estado, { tipo: 'evento', evento: { tipo: 'fase', idOperacao: 'op', fase: 'Reservando GPU' } });
    estado = reduzirCompatibilidade(estado, { tipo: 'evento', evento: { tipo: 'linha', idOperacao: 'op', linha: 'primeira' } });
    estado = reduzirCompatibilidade(estado, { tipo: 'evento', evento: { tipo: 'linha', idOperacao: 'op', linha: 'segunda' } });
    expect(estado.fase).toBe('Reservando GPU');
    expect(estado.linhas.slice(-2)).toEqual(['primeira', 'segunda']);
  });
});

function ocupadaLocal(estado: EstadoCompatibilidade): boolean {
  return estado.operacaoVm !== null;
}

const statusPronta: StatusVm = {
  estado: 'pronta',
  estadoTexto: 'Pronta para uso',
  gpuTexto: 'GPU L4 disponível',
  vramTexto: '22 GB',
  ollamaTexto: 'Ollama respondendo',
  modelo: 'gemma4:26b-a4b-it-q4_K_M',
  portaLocal: 18100,
  endpointUrl: 'http://127.0.0.1:18100/v1',
  tunelAtivo: true,
  portaSshAberta: true,
  apiAcessivel: true,
  statusTunel: 'aberto',
  statusTunelTexto: 'Aberto e respondendo',
  ultimaLeitura: '2026-12-25T16:00:00Z',
  perfil: 'Perfil 1',
  fase: null,
  nivel: 'ok',
};
const operacaoReserva = { idOperacao: 'op-1', tipo: 'iniciar' as const, perfil: 2, cancelamentoSolicitado: false };

describe('diálogo de iniciar com saldo e VM já ligada', () => {
  it('com saldo da última leitura, o diálogo mostra a linha com a idade', () => {
    const linha = 'Saldo da última leitura: 98,60 UC (há 5 min). Pode ter mudado desde então.';
    expect(textoDialogoIniciar(perfis[0]!, { linhaSaldo: linha }).mensagem).toContain(linha);
  });

  it('sem leitura de saldo não há linha de saldo nem número inventado', () => {
    const mensagem = textoDialogoIniciar(perfis[0]!, { linhaSaldo: null }).mensagem;
    expect(mensagem).not.toContain('Saldo da última leitura');
    expect(mensagem).toContain('consome unidades de computação');
  });

  it('status pronta ou iniciando avisa que Iniciar reaproveita a VM; parada ou desconhecido não avisa', () => {
    expect(vmJaLigada(pronto({ status: statusPronta }))).toBe(true);
    expect(vmJaLigada(pronto({ status: { ...statusPronta, estado: 'iniciando' } }))).toBe(true);
    for (const estadoSessao of ['parada', 'desconhecido', 'naoRegistrada'] as const) {
      expect(vmJaLigada(pronto({ status: { ...statusPronta, estado: estadoSessao } }))).toBe(false);
    }
    expect(vmJaLigada(pronto())).toBe(false);
    const com = textoDialogoIniciar(perfis[0]!, { vmJaLigada: true }).mensagem;
    expect(com).toContain(TEXTO_VM_JA_LIGADA);
    expect(TEXTO_VM_JA_LIGADA).toBe(
      'Já há uma VM desta instalação ligada. Iniciar reaproveita essa VM em vez de criar outra; a GPU alocada não muda.',
    );
    expect(textoDialogoIniciar(perfis[0]!, { vmJaLigada: false }).mensagem).not.toContain('Já há uma VM');
  });

  it('o aviso não bloqueia o botão Iniciar', () => {
    expect(podeIniciar(pronto({ status: statusPronta }))).toBe(true);
  });
});

describe('leitura anterior durante a operação', () => {
  it('sem operação, o resumo mantém o nível e o texto lidos', () => {
    const estado = pronto({ status: statusPronta });
    expect(statusEhAnterior(estado)).toBe(false);
    expect(resumoApresentado(estado)).toEqual({ rotulo: 'VM pronta (Perfil 1)', nivel: 'ok', anterior: false });
  });

  it('durante a reserva (ou a chamada de iniciar) o resumo vira neutro e "Leitura anterior à operação"', () => {
    for (const parcial of [{ operacaoVm: operacaoReserva }, { operacao: { tipo: 'iniciar' as const } }, { operacao: { tipo: 'parar' as const } }]) {
      const estado = pronto({ status: statusPronta, ...parcial });
      expect(statusEhAnterior(estado)).toBe(true);
      expect(resumoApresentado(estado)).toEqual({
        rotulo: 'Leitura anterior à operação: VM pronta (Perfil 1)',
        nivel: 'desconhecido',
        anterior: true,
      });
    }
  });

  it('ler a situação ao abrir não marca nada como anterior', () => {
    expect(statusEhAnterior(pronto({ operacao: { tipo: 'situacao' } }))).toBe(false);
  });

  it('terminado o início e relido o status, volta ao resumo atual', () => {
    let estado = pronto({ status: statusPronta });
    estado = reduzirCompatibilidade(estado, { tipo: 'evento', evento: { tipo: 'iniciada', idOperacao: 'op-1', operacao: 'iniciar', perfil: 2 } });
    expect(statusEhAnterior(estado)).toBe(true);
    estado = reduzirCompatibilidade(estado, {
      tipo: 'evento',
      evento: { tipo: 'terminou', idOperacao: 'op-1', operacao: 'iniciar', resultado: 'sucesso', fase: 'Pronta', aviso: null, bloqueio: null, status: statusPronta },
    } as never);
    expect(statusEhAnterior(estado)).toBe(false);
  });
});

describe('perfis em erro', () => {
  it('perfis ainda não lidos, com a leitura em curso: "lendo"', () => {
    expect(situacaoPerfis(ESTADO_INICIAL_COMPATIBILIDADE)).toBe('lendo');
    expect(situacaoPerfis({ ...ESTADO_INICIAL_COMPATIBILIDADE, operacao: { tipo: 'situacao' } })).toBe('lendo');
    expect(motivoControlesDesligados(ESTADO_INICIAL_COMPATIBILIDADE)).toBeNull();
  });

  it('a leitura falhou: o estado vira "falhou" e explica por que os botões estão desligados', () => {
    const estado = reduzirCompatibilidade(ESTADO_INICIAL_COMPATIBILIDADE, {
      tipo: 'erro',
      erro: { mensagem: 'Não foi possível ler a situação da VM.', intencao: { tipo: 'situacao' } },
    });
    expect(situacaoPerfis(estado)).toBe('falhou');
    expect(motivoControlesDesligados(estado)).toContain('Iniciar, Parar e Atualizar estado ficam desligados');
    expect(podeIniciar(estado)).toBe(false);
  });

  it('com perfis lidos, "prontos"; com a lista vazia do Rust e sem erro, "vazio"', () => {
    expect(situacaoPerfis(pronto())).toBe('prontos');
    expect(situacaoPerfis({ ...pronto(), perfis: [] })).toBe('vazio');
  });
});

describe('bloco da espera longa', () => {
  const emReserva = pronto({ operacaoVm: operacaoReserva });

  it('não existe sem reserva em andamento nem durante parada', () => {
    expect(blocoEspera(pronto(), null, 0)).toBeNull();
    expect(blocoEspera(pronto({ operacaoVm: { ...operacaoReserva, tipo: 'parar' } }), 0, 0)).toBeNull();
  });

  it('mostra o perfil pelo rótulo do catálogo, o tempo em mm:ss e o cancelamento disponível', () => {
    const bloco = blocoEspera(emReserva, 1_000_000, 1_000_000 + 125_000);
    expect(bloco).toEqual({
      perfil: '2. Perfil 2',
      tempo: '02:05',
      desdeAbertura: false,
      podeCancelar: true,
      cancelamentoSolicitado: false,
    });
  });

  it('sem início anotado não inventa tempo; perfil fora do catálogo vira "Perfil desconhecido"', () => {
    const bloco = blocoEspera(pronto({ operacaoVm: { ...operacaoReserva, perfil: 99 } }), null, 5000);
    expect(bloco).toMatchObject({ perfil: 'Perfil desconhecido', tempo: null });
  });

  it('depois de pedir o cancelamento o botão fecha e o texto muda', () => {
    const bloco = blocoEspera(pronto({ operacaoVm: { ...operacaoReserva, cancelamentoSolicitado: true } }), 0, 1000);
    expect(bloco).toMatchObject({ podeCancelar: false, cancelamentoSolicitado: true });
  });

  it('operação restaurada ao abrir a página avisa que o tempo conta desde a abertura', () => {
    let estado = reduzirCompatibilidade(ESTADO_INICIAL_COMPATIBILIDADE, {
      tipo: 'situacaoLida',
      situacao: { ...situacaoLivre, operacao: operacaoReserva },
    });
    estado = reduzirCompatibilidade(estado, { tipo: 'perfisLidos', perfis });
    expect(blocoEspera(estado, 0, 61_000)).toMatchObject({ desdeAbertura: true, tempo: '01:01' });
  });
});

describe('aviso de uma operação anterior', () => {
  it('iniciar uma nova operação limpa o aviso da anterior; ler o estado não limpa', () => {
    const comAviso = pronto({ aviso: { nivel: 'ok', texto: 'Início simulado concluído.' } });
    expect(reduzirCompatibilidade(comAviso, { tipo: 'iniciou', intencao: { tipo: 'iniciar' } }).aviso).toBeNull();
    expect(reduzirCompatibilidade(comAviso, { tipo: 'iniciou', intencao: { tipo: 'parar' } }).aviso).toBeNull();
    expect(reduzirCompatibilidade(comAviso, { tipo: 'iniciou', intencao: { tipo: 'status' } }).aviso).not.toBeNull();
  });
});

describe('resumo da abertura depois da operação', () => {
  it('terminada a operação (ou relido o status), o resumo antigo sai da tela', () => {
    const emOperacao = pronto({ status: statusPronta, operacaoVm: operacaoReserva });
    expect(resumoApresentado(emOperacao)?.anterior).toBe(true);
    const terminou = reduzirCompatibilidade(emOperacao, {
      tipo: 'evento',
      evento: { tipo: 'terminou', idOperacao: 'op-1', operacao: 'iniciar', resultado: 'cancelada', fase: 'Espera cancelada', aviso: null, bloqueio: null, status: null },
    } as never);
    expect(terminou.operacaoVm).toBeNull();
    expect(resumoApresentado(terminou)).toBeNull();
    // Launcher e demais dados da situação continuam valendo.
    expect(podeIniciar(terminou)).toBe(true);
  });
});

describe('detalhe do perfil', () => {
  const perfil: PerfilVm = {
    indice: 7,
    nome: 'Muse Glimmer 1.5 30B Q4 / L4',
    gpu: 'L4',
    modelo: 'muse-glimmer-1.5:30b-q4_K',
    vramMinimaMib: 21500,
    contexto: 262144,
    resumo: 'GPU: L4 • Modelo: muse-glimmer-1.5:30b-q4_K • Contexto: 262144 tokens',
  };

  it('junta GPU, VRAM, contexto e modelo em uma só linha, com separador de milhar pt-BR', () => {
    expect(detalhePerfil(perfil)).toBe('GPU L4 • VRAM mínima 21.500 MiB • Contexto 262.144 tokens • Modelo muse-glimmer-1.5:30b-q4_K');
  });

  it('sem modelo informado, a linha termina no contexto', () => {
    expect(detalhePerfil({ ...perfil, modelo: ' ' })).toBe('GPU L4 • VRAM mínima 21.500 MiB • Contexto 262.144 tokens');
  });
});

describe('túnel SSH e catálogo MVP', () => {
  it('podeReabrirTunel exige launcher disponível e nenhuma operação ativa', () => {
    expect(podeReabrirTunel(pronto())).toBe(true);
    expect(podeReabrirTunel({ ...pronto(), situacao: { ...situacaoLivre, launcherDisponivel: false } })).toBe(false);
    expect(podeReabrirTunel(pronto({ operacaoVm: operacaoReserva }))).toBe(false);
    expect(podeReabrirTunel(pronto({ operacao: { tipo: 'reabrirTunel' } }))).toBe(false);
  });

  it('reabrirTunelLido limpa operação, atualiza status/fase/aviso e remove resumo antigo', () => {
    const comOperacao = pronto({ operacao: { tipo: 'reabrirTunel' }, operacaoVm: operacaoReserva });
    expect(statusEhAnterior(comOperacao)).toBe(true);
    const depois = reduzirCompatibilidade(comOperacao, {
      tipo: 'reabrirTunelLido',
      resultado: {
        versaoContrato: 1,
        idOperacao: 'op-tunel',
        sucesso: true,
        fase: 'Túnel SSH reaberto e API pronta',
        aviso: { nivel: 'ok', texto: 'Túnel reaberto.' },
        status: statusPronta,
      },
    });
    expect(depois.operacao).toBeNull();
    expect(depois.operacaoVm).toBeNull();
    expect(depois.status).toEqual(statusPronta);
    expect(depois.fase).toBe('Túnel SSH reaberto e API pronta');
    expect(depois.aviso?.texto).toBe('Túnel reaberto.');
    expect(depois.situacao?.resumo).toBe('');
  });

  it('perfilPrincipal seleciona o perfil 1 e perfisSecundarios lista os demais', () => {
    expect(perfilPrincipal(perfis)?.indice).toBe(1);
    expect(perfisSecundarios(perfis).map((p) => p.indice)).toEqual([2, 3, 4, 5, 6, 7]);
    expect(perfilPrincipal([])).toBeNull();
    expect(perfisSecundarios([])).toEqual([]);
  });
});
