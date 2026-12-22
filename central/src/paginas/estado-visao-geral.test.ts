import { describe, expect, it } from 'vitest';
import type { ConsultaDiagnostico } from '../lib/contratos';
import type { SituacaoControleVm } from '../lib/contratos-controle-vm';
import type { SituacaoConsumo } from '../lib/contratos-consumo';
import type { SituacaoDrive } from '../lib/contratos-drive';
import type { SessaoEstado } from '../lib/contratos-sessao';
import type { RespostaVm } from '../lib/contratos-vm';
import {
  falhasDeLeitura,
  falhasPorCartao,
  introFalhasCartoes,
  LEITURAS_PENDENTES,
  leituraFalhou,
  leituraLida,
  montarItensVisaoGeral,
  reduzirVisaoGeral,
  resumoConsumo,
  resumoDiagnostico,
  resumoDrive,
  resumoSessao,
  resumoVmDrive,
  type LeiturasVisaoGeral,
} from './estado-visao-geral';

const situacaoVmPronta: SituacaoControleVm = {
  versaoContrato: 1,
  launcherDisponivel: true,
  operacao: null,
  fase: 'Sessão pronta',
  linhas: [],
  status: null,
  sessaoAtivaConhecida: true,
  resumo: 'VM pronta (Gemma 4 26B Q4)',
  nivelResumo: 'ok',
  aviso: null,
};

const drive: SituacaoDrive = {
  versaoContrato: 1,
  raizSalva: null,
  cliente: { instalacao: 'instalado', execucao: 'emExecucao', nivel: 'ok', detalhe: 'Instalado e aberto neste PC.' },
  raiz: { raizEfetiva: 'D:\\Meu Drive', escolhaUsuarioPrevaleceu: true, raizEscolhidaAusente: false, nivel: 'ok', detalhe: 'Pasta legível', raizSugerida: null },
  candidatas: [],
  ultimoSync: null,
  sonda: null,
  resultadoSonda: null,
  pastas: [],
  aviso: null,
};

const driveComErro: SituacaoDrive = {
  ...drive,
  raiz: { raizEfetiva: null, escolhaUsuarioPrevaleceu: false, raizEscolhidaAusente: true, nivel: 'erro', detalhe: 'Pasta salva não existe mais.', raizSugerida: null },
};

function sessaoComCartoes(openCode: 'ok' | 'atencao' | null, midia: 'ok' | 'atencao' | 'erro' | null): SessaoEstado {
  const cartao = (modalidade: 'openCode' | 'midia', nivel: 'ok' | 'atencao' | 'erro' | null) => ({
    modalidade,
    titulo: modalidade === 'openCode' ? 'OpenCode' : 'Mídia AV1',
    descricao: '',
    situacao: nivel === null ? null : ('recente' as const),
    situacaoTexto:
      nivel === null ? 'Ainda não verificado' : nivel === 'ok' ? 'Sinal recente' : nivel === 'atencao' ? 'Sinal antigo' : 'Sem sinal recente',
    nivel: nivel ?? ('desconhecido' as const),
    bloqueado: false,
    motivoBloqueio: null,
    exigeConfirmacao: false,
    notebookDisponivel: true,
  });
  return {
    versaoContrato: 1,
    raizConfigurada: true,
    cartoes: [cartao('openCode', openCode), cartao('midia', midia)],
    direcoes: [],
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

const diagnosticoComUmaPendencia: ConsultaDiagnostico = {
  versaoContrato: 1,
  itens: [
    { id: 'wsl', titulo: 'WSL', estado: 'ok', detalhe: '', medido: true, opcional: false, comoResolver: null },
    { id: 'uv', titulo: 'uv', estado: 'erro', detalhe: '', medido: true, opcional: false, comoResolver: null },
    { id: 'ollama', titulo: 'Ollama', estado: 'atencao', detalhe: '', medido: true, opcional: true, comoResolver: null },
  ],
};

const consumoSemLeitura: SituacaoConsumo = { versaoContrato: 1, monitorando: false, operacao: null, consultando: false, ultima: null };

const todasPendentes = LEITURAS_PENDENTES;

describe('resumos da Visão geral', () => {
  it('drive com erro aparece antes de um item bom (como o WPF)', () => {
    const resumo = resumoDrive(driveComErro);
    expect(resumo.estado).toBe('erro');
    expect(resumo.texto).toContain('Pasta salva não existe mais');
  });

  it('drive sem nada de ruim mostra o primeiro item ok', () => {
    expect(resumoDrive(drive).estado).toBe('ok');
  });

  it('consumo sem leitura não inventa número', () => {
    expect(resumoConsumo(consumoSemLeitura)).toEqual({ texto: 'Ainda não consultado', estado: 'desconhecido' });
  });

  it('diagnóstico conta só pendências obrigatórias', () => {
    expect(resumoDiagnostico(diagnosticoComUmaPendencia)).toEqual({ texto: '1 pendência obrigatória', estado: 'atencao' });
  });

  it('diagnóstico sem obrigatórios pendentes mostra ok e a contagem', () => {
    const tudoOk: ConsultaDiagnostico = {
      versaoContrato: 1,
      itens: [{ id: 'a', titulo: 'a', estado: 'ok', detalhe: '', medido: true, opcional: false, comoResolver: null }],
    };
    expect(resumoDiagnostico(tudoOk)).toEqual({ texto: '1 de 1 itens disponíveis', estado: 'ok' });
  });

  it('diagnóstico com opcional em atenção ou indisponível não mostra "Concluído"', () => {
    const opcionalComProblema: ConsultaDiagnostico = {
      versaoContrato: 1,
      itens: [
        { id: 'a', titulo: 'a', estado: 'ok', detalhe: '', medido: true, opcional: false, comoResolver: null },
        { id: 'b', titulo: 'b', estado: 'atencao', detalhe: '', medido: true, opcional: true, comoResolver: null },
        { id: 'c', titulo: 'c', estado: 'desconhecido', detalhe: '', medido: false, opcional: true, comoResolver: null },
      ],
    };
    expect(resumoDiagnostico(opcionalComProblema)).toEqual({
      texto: '1 de 3 itens disponíveis; 2 itens opcionais em atenção ou indisponíveis',
      estado: 'atencao',
    });
    const umSo: ConsultaDiagnostico = { versaoContrato: 1, itens: opcionalComProblema.itens.slice(0, 2) };
    expect(resumoDiagnostico(umSo).texto).toBe('1 de 2 itens disponíveis; 1 item opcional em atenção ou indisponível');
  });

  it('o cartão de Drive sem registro de sincronismo não cita o nome do arquivo', () => {
    const semRegistro = { ...drive, ultimoSync: null };
    expect(resumoDrive(semRegistro).texto).not.toContain('.json');
    const ausente = { ...drive, cliente: { ...drive.cliente, nivel: 'desconhecido' as const }, raiz: { ...drive.raiz, nivel: 'desconhecido' as const }, ultimoSync: { estado: 'ausente' as const, nivel: 'erro' as const, detalhe: 'Arquivo ultimo-sync.json ainda não existe.' } };
    expect(resumoDrive(ausente).texto).not.toContain('.json');
  });

  it('sessão com troca pendente tem prioridade e fica em atenção', () => {
    const sessao = { ...sessaoComCartoes('ok', 'ok'), resumoTroca: 'Troca interrompida (OpenCode → Mídia AV1)' };
    sessao.troca = {
      idTroca: 't1',
      origem: 'openCode',
      destino: 'midia',
      estado: 'interrompida',
      resumo: 'Troca interrompida',
      motivo: null,
      proximaAcao: null,
      passos: [],
      pendente: true,
      podeCancelar: false,
      podeRetomar: true,
      emAndamento: false,
      novaReservaLiberada: false,
      atualizadoEm: '2026-12-21T10:00:00Z',
    };
    expect(resumoSessao(sessao)).toEqual({ texto: 'Troca interrompida (OpenCode → Mídia AV1)', estado: 'atencao' });
  });

  it('sessão sem cartão lido mostra "Ainda não verificado"', () => {
    expect(resumoSessao(sessaoComCartoes(null, null))).toEqual({
      texto: 'Ainda não verificado',
      estado: 'desconhecido',
    });
  });

  it('sessão com OpenCode ok mostra só o OpenCode', () => {
    expect(resumoSessao(sessaoComCartoes('ok', 'erro'))).toEqual({ texto: 'OpenCode: Sinal recente', estado: 'ok' });
  });

  it('sessão com os dois lidos e nenhum ok usa o pior estado', () => {
    const resumo = resumoSessao(sessaoComCartoes('atencao', 'erro'));
    expect(resumo.estado).toBe('erro');
    expect(resumo.texto).toBe('OpenCode: Sinal antigo | Mídia AV1: Sem sinal recente');
  });

  it('OpenCode/Mídia sem vm.json mostra "Ainda não verificado"', () => {
    const semLeitura: RespostaVm = {
      versaoContrato: 1,
      raizConfigurada: false,
      notebookDisponivel: false,
      painelDisponivel: false,
      aviso: null,
      estado: null,
      relatorio: null,
    };
    expect(resumoVmDrive(semLeitura)).toEqual({ texto: 'Ainda não verificado', estado: 'desconhecido' });
  });
});

describe('montarItensVisaoGeral', () => {
  it('monta os oito itens na ordem do WPF, com "Lendo…" enquanto as leituras estão pendentes', () => {
    const itens = montarItensVisaoGeral(todasPendentes);
    expect(itens.map((item) => item.titulo)).toEqual([
      'VM e Compatibilidade',
      'Consumo de unidades',
      'Ambiente e diagnóstico',
      'Sessão',
      'Google Drive',
      'OpenCode',
      'Mídia AV1',
      'T3 Code',
    ]);
    expect(itens.slice(0, 7).every((item) => item.detalhe === 'Lendo…' && item.estado === 'andamento')).toBe(true);
  });

  it('falha de leitura aparece como erro com a mensagem, sem apagar as outras linhas', () => {
    const leituras: LeiturasVisaoGeral = {
      ...todasPendentes,
      vm: { tipo: 'lida', valor: situacaoVmPronta },
      drive: { tipo: 'falhou', mensagem: 'O Google Drive não respondeu.' },
    };
    const itens = montarItensVisaoGeral(leituras);
    const vm = itens.find((item) => item.id === 'vm');
    const drv = itens.find((item) => item.id === 'drive');
    expect(vm).toMatchObject({ detalhe: 'VM pronta (Gemma 4 26B Q4)', estado: 'ok', pagina: 'compatibilidade' });
    expect(drv).toMatchObject({ detalhe: 'O Google Drive não respondeu.', estado: 'erro', pagina: 'google-drive' });
    expect(falhasDeLeitura(leituras)).toEqual(['O Google Drive não respondeu.']);
  });

  it('o T3 Code não é lido: fica em "Ainda não verificado" e leva à página dele', () => {
    const t3 = montarItensVisaoGeral(todasPendentes).find((item) => item.id === 't3Code');
    expect(t3).toMatchObject({ detalhe: 'Ainda não verificado', estado: 'desconhecido', pagina: 't3-code' });
  });
});

describe('reduzirVisaoGeral', () => {
  it('uma leitura substitui só a sua fonte', () => {
    const proximo = reduzirVisaoGeral(todasPendentes, leituraLida('consumo', consumoSemLeitura));
    expect(proximo.consumo).toEqual({ tipo: 'lida', valor: consumoSemLeitura });
    expect(proximo.vm).toEqual({ tipo: 'pendente' });
  });

  it('atualizar volta tudo a pendente', () => {
    const lido = reduzirVisaoGeral(todasPendentes, leituraFalhou('midia', 'falha'));
    expect(reduzirVisaoGeral(lido, { tipo: 'atualizar' })).toEqual(LEITURAS_PENDENTES);
  });
});

describe('falhas por cartão', () => {
  it('cada falha vira um item com o nome do cartão, em vez de um parágrafo único', () => {
    const leituras = reduzirVisaoGeral(
      reduzirVisaoGeral(LEITURAS_PENDENTES, leituraFalhou('consumo', 'Login necessário no Colab.')),
      leituraFalhou('drive', 'Pasta do Google Drive não encontrada.'),
    );
    expect(falhasPorCartao(leituras)).toEqual([
      'Consumo de unidades: Login necessário no Colab.',
      'Google Drive: Pasta do Google Drive não encontrada.',
    ]);
    expect(falhasPorCartao(LEITURAS_PENDENTES)).toEqual([]);
  });

  it('a introdução conta os cartões', () => {
    expect(introFalhasCartoes(1)).toBe('Um cartão não foi lido:');
    expect(introFalhasCartoes(3)).toBe('3 cartões não foram lidos:');
  });
});
