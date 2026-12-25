import { describe, expect, it } from 'vitest';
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
} from './contratos-controle-vm';
import { ContratoInvalidoError } from './validacao';

const status = {
  estado: 'pronta',
  estadoTexto: 'Pronta',
  gpuTexto: 'NVIDIA L4',
  vramTexto: '23.034 MiB',
  ollamaTexto: '100% GPU',
  modelo: 'gemma4:26b-a4b-it-q4_K_M',
  portaLocal: 18100,
  endpointUrl: 'http://127.0.0.1:18100/v1',
  tunelAtivo: true,
  portaSshAberta: true,
  apiAcessivel: true,
  statusTunel: 'aberto',
  statusTunelTexto: 'Aberto e respondendo',
  ultimaLeitura: '2026-12-25T16:00:00Z',
  perfil: 'Gemma 4 26B Q4 / L4 (32K)',
  fase: null,
  nivel: 'ok',
};

const aviso = { nivel: 'andamento', texto: 'Iniciando Gemma. Acompanhe o registro abaixo.' };

const perfil = {
  indice: 1,
  nome: 'Gemma 4 26B Q4 / L4',
  gpu: 'L4',
  modelo: 'gemma4:26b-a4b-it-q4_K_M',
  vramMinimaMib: 21500,
  contexto: 4096,
  resumo: 'GPU: L4   •   Modelo: gemma4   •   Contexto: 4.096 tokens',
};

const situacao = {
  versaoContrato: 1,
  launcherDisponivel: true,
  operacao: { idOperacao: 'vm-1', tipo: 'iniciar', perfil: 3, cancelamentoSolicitado: false },
  fase: 'Iniciando Qwen',
  linhas: ['[Início] Solicitado perfil Qwen (H100).'],
  status: null,
  sessaoAtivaConhecida: false,
  resumo: 'Ainda não verificado',
  nivelResumo: 'desconhecido',
  aviso,
};

describe('lerPerfisVm', () => {
  it('aceita o catálogo e preserva os rótulos', () => {
    const lido = lerPerfisVm({ versaoContrato: 1, perfis: [perfil] });

    expect(lido.perfis[0]).toEqual(perfil);
  });

  it('recusa versão diferente, campo ausente e tipo errado', () => {
    expect(() => lerPerfisVm({ versaoContrato: 2, perfis: [] })).toThrow(ContratoInvalidoError);
    const { gpu: _gpu, ...semGpu } = perfil;
    expect(() => lerPerfisVm({ versaoContrato: 1, perfis: [semGpu] })).toThrow(/perfis\.perfis\[0\]\.gpu/);
    expect(() => lerPerfisVm({ versaoContrato: 1, perfis: [{ ...perfil, indice: '1' }] })).toThrow(
      ContratoInvalidoError,
    );
  });
});

describe('lerSituacaoControleVm', () => {
  it('aceita a situação com operação em curso e aviso de andamento', () => {
    const lida = lerSituacaoControleVm(situacao);

    expect(lida.operacao?.tipo).toBe('iniciar');
    expect(lida.aviso?.nivel).toBe('andamento');
    expect(lida.linhas).toHaveLength(1);
  });

  it('aceita situação sem operação nem status', () => {
    const lida = lerSituacaoControleVm({ ...situacao, operacao: null, aviso: null });

    expect(lida.operacao).toBeNull();
    expect(lida.status).toBeNull();
  });

  it('recusa campo ausente, tipo errado e valores fora do enum', () => {
    const { fase: _fase, ...semFase } = situacao;
    expect(() => lerSituacaoControleVm(semFase)).toThrow(/situacao\.fase/);
    expect(() => lerSituacaoControleVm({ ...situacao, linhas: [1] })).toThrow(ContratoInvalidoError);
    expect(() => lerSituacaoControleVm({ ...situacao, launcherDisponivel: 'sim' })).toThrow(ContratoInvalidoError);
    expect(() =>
      lerSituacaoControleVm({ ...situacao, operacao: { ...situacao.operacao, tipo: 'reiniciar' } }),
    ).toThrow(/situacao\.operacao\.tipo/);
    expect(() => lerSituacaoControleVm({ ...situacao, nivelResumo: 'critico' })).toThrow(ContratoInvalidoError);
  });
});

describe('resultados de status, parada, cancelamento e início', () => {
  it('aceita o resultado do status com e sem o status', () => {
    const base = { versaoContrato: 1, idOperacao: 'vm-2', sucesso: true, fase: 'Pronta', aviso: { nivel: 'ok', texto: 'x' } };

    expect(lerResultadoStatusVm({ ...base, status }).status?.estado).toBe('pronta');
    expect(lerResultadoStatusVm({ ...base, status: null }).status).toBeNull();
    expect(() => lerResultadoStatusVm({ ...base, status: { ...status, estado: 'ligada' } })).toThrow(
      ContratoInvalidoError,
    );
  });

  it('aceita a parada e exige o campo confirmada', () => {
    const base = { versaoContrato: 1, idOperacao: 'vm-3', fase: 'Parada confirmada', aviso: { nivel: 'ok', texto: 'x' }, status: null };

    expect(lerResultadoPararVm({ ...base, confirmada: true }).confirmada).toBe(true);
    expect(() => lerResultadoPararVm(base)).toThrow(/parada\.confirmada/);
  });

  it('aceita o cancelamento e a operação iniciada', () => {
    expect(lerCancelamentoVm({ versaoContrato: 1, solicitado: false, mensagem: 'Nenhuma reserva em andamento para cancelar.' }).solicitado).toBe(false);
    expect(lerOperacaoIniciada({ versaoContrato: 1, idOperacao: 'vm-9' }).idOperacao).toBe('vm-9');
    expect(() => lerOperacaoIniciada({ versaoContrato: 1 })).toThrow(/operacao\.idOperacao/);
    expect(() => lerOperacaoIniciada({ versaoContrato: 1, idOperacao: 4 })).toThrow(ContratoInvalidoError);
  });
});

describe('lerErroControle', () => {
  it('aceita os códigos novos e recusa código desconhecido', () => {
    expect(lerErroControle({ codigo: 'operacaoVmEmAndamento', mensagem: 'Já há uma operação.' }).codigo).toBe(
      'operacaoVmEmAndamento',
    );
    expect(lerErroControle({ codigo: 'confirmacaoNecessaria', mensagem: 'x' }).codigo).toBe('confirmacaoNecessaria');
    expect(() => lerErroControle({ codigo: 'explodiu', mensagem: 'x' })).toThrow(ContratoInvalidoError);
    expect(() => lerErroControle({ codigo: 'falha' })).toThrow(/erro\.mensagem/);
  });
});

describe('lerEventoVm', () => {
  const terminou = {
    tipo: 'terminou',
    versaoContrato: 1,
    idOperacao: 'vm-1',
    operacao: 'iniciar',
    resultado: 'cancelada',
    fase: 'Reserva cancelada',
    aviso: { nivel: 'atencao', texto: 'Reserva cancelada.' },
    bloqueio: null,
    status: null,
  };

  it('aceita os quatro tipos de evento', () => {
    expect(lerEventoVm({ tipo: 'iniciada', versaoContrato: 1, idOperacao: 'vm-1', operacao: 'iniciar', perfil: 2 })).toEqual({
      tipo: 'iniciada',
      idOperacao: 'vm-1',
      operacao: 'iniciar',
      perfil: 2,
    });
    expect(lerEventoVm({ tipo: 'fase', versaoContrato: 1, idOperacao: 'vm-1', fase: 'Aguardando GPU' }).tipo).toBe('fase');
    expect(lerEventoVm({ tipo: 'linha', versaoContrato: 1, idOperacao: 'vm-1', linha: 'texto' }).tipo).toBe('linha');
    expect(lerEventoVm(terminou).tipo).toBe('terminou');
  });

  it('aceita o bloqueio do início e o status no término', () => {
    const lido = lerEventoVm({ ...terminou, resultado: 'falha', bloqueio: 'sessaoExistente', status });

    expect(lido.tipo === 'terminou' && lido.bloqueio).toBe('sessaoExistente');
    expect(lido.tipo === 'terminou' && lido.status?.gpuTexto).toBe('NVIDIA L4');
  });

  it('recusa evento fora do contrato', () => {
    expect(() => lerEventoVm({ ...terminou, tipo: 'cancelou' })).toThrow(/evento\.tipo/);
    expect(() => lerEventoVm({ ...terminou, versaoContrato: 2 })).toThrow(ContratoInvalidoError);
    expect(() => lerEventoVm({ ...terminou, resultado: 'talvez' })).toThrow(/evento\.resultado/);
    expect(() => lerEventoVm({ ...terminou, bloqueio: 'outro' })).toThrow(/evento\.bloqueio/);
    expect(() => lerEventoVm({ ...terminou, aviso: { nivel: 'ok' } })).toThrow(/evento\.aviso\.texto/);
    expect(() => lerEventoVm({ tipo: 'linha', versaoContrato: 1, idOperacao: 'vm-1' })).toThrow(/evento\.linha/);
    expect(() => lerEventoVm('texto')).toThrow(ContratoInvalidoError);
  });
});

describe('túnel SSH, sonda de porta, teste de modelo e watchdog', () => {
  const sonda = {
    versaoContrato: 1,
    porta: 18100,
    endpointUrl: 'http://127.0.0.1:18100/v1',
    portaAberta: true,
    apiRespondendo: true,
    modelos: ['gemma4:26b-a4b-it-q4_K_M'],
    latenciaMs: 42,
    detalhe: 'Porta aberta e API respondendo.',
  };

  it('valida resultado de reabertura do túnel', () => {
    const lido = lerResultadoReabrirTunel({
      versaoContrato: 1,
      idOperacao: 'vm-tunel-1',
      sucesso: true,
      fase: 'Túnel SSH reaberto',
      aviso: { nivel: 'ok', texto: 'Pronto' },
      status,
    });
    expect(lido.sucesso).toBe(true);
    expect(lido.status?.portaLocal).toBe(18100);
    expect(() =>
      lerResultadoReabrirTunel({
        versaoContrato: 1,
        idOperacao: 'vm-tunel-1',
        sucesso: true,
        fase: 'x',
        aviso: { nivel: 'ok', texto: 'x' },
        status: { ...status, statusTunel: 'invalido' },
      }),
    ).toThrow(/statusTunel/);
  });

  it('valida sonda de porta e recusa lista de modelos inválida', () => {
    expect(lerSondaPorta(sonda).modelos).toEqual(['gemma4:26b-a4b-it-q4_K_M']);
    expect(() => lerSondaPorta({ ...sonda, modelos: [123] })).toThrow(/modelos\[0\]/);
  });

  it('valida teste de modelo e situação do watchdog', () => {
    const teste = lerResultadoTesteModelo({
      versaoContrato: 1,
      sucesso: true,
      modelo: 'gemma4:26b-a4b-it-q4_K_M',
      resposta: 'OK',
      latenciaMs: 510,
      detalhe: 'Modelo respondeu.',
    });
    expect(teste.resposta).toBe('OK');

    const wd = lerSituacaoWatchdog({
      versaoContrato: 1,
      ativo: true,
      intervaloSegundos: 25,
      verificando: false,
      ultimaVerificacaoUtc: '2026-12-25T16:00:00Z',
      statusVm: status,
      sondaPorta: sonda,
      alerta: { tipo: 'tunelCaiu', nivel: 'atencao', mensagem: 'Túnel caiu.' },
    });
    expect(wd.alerta?.tipo).toBe('tunelCaiu');
    expect(() =>
      lerSituacaoWatchdog({
        versaoContrato: 1,
        ativo: true,
        intervaloSegundos: 25,
        verificando: false,
        ultimaVerificacaoUtc: null,
        statusVm: null,
        sondaPorta: null,
        alerta: { tipo: 'desconhecido', nivel: 'erro', mensagem: 'x' },
      }),
    ).toThrow(/alerta\.tipo/);
  });
});
