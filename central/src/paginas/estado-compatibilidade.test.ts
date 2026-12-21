import { invoke } from '@tauri-apps/api/core';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { iniciarVm, pararVm, cancelarEsperaVm, situacaoVm } from '../lib/controle-vm';
import type { PerfilVm, SituacaoControleVm } from '../lib/contratos-controle-vm';
import {
  comandoAposConfirmar,
  ESTADO_INICIAL_COMPATIBILIDADE,
  instrucaoIniciar,
  instrucaoParar,
  podeCancelarEspera,
  podeIniciar,
  podeParar,
  reduzirCompatibilidade,
  textoDialogoIniciar,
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
