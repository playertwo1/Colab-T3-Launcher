import { describe, expect, it } from 'vitest';
import {
  ordenarPorGravidade,
  podeExportarDiagnostico,
  resumoVerificacao,
  ROTULO_VERIFICAR_DE_NOVO,
  rotuloExportarDiagnostico,
  TEXTO_DEPOIS_DE_CORRIGIR,
  textoExportado,
} from './estado-diagnostico';

describe('estado do botão Exportar diagnóstico', () => {
  it('fica desabilitado sem verificação concluída', () => {
    expect(podeExportarDiagnostico(false, false)).toBe(false);
  });

  it('fica desabilitado durante uma exportação, mesmo com verificação', () => {
    expect(podeExportarDiagnostico(true, true)).toBe(false);
  });

  it('fica livre com verificação concluída e sem exportação em andamento', () => {
    expect(podeExportarDiagnostico(true, false)).toBe(true);
  });

  it('o rótulo muda enquanto exporta', () => {
    expect(rotuloExportarDiagnostico(false)).toBe('Exportar diagnóstico');
    expect(rotuloExportarDiagnostico(true)).toBe('Exportando…');
  });

  it('o aviso de sucesso traz o nome do arquivo', () => {
    expect(textoExportado('diagnostico-central-colab-20261220-174500.txt')).toBe(
      'Diagnóstico exportado com sucesso: diagnostico-central-colab-20261220-174500.txt.',
    );
  });
});

describe('rótulo da nova verificação', () => {
  it('é o mesmo na falha da consulta e no resultado, e a nota diz o que fazer depois de corrigir', () => {
    expect(ROTULO_VERIFICAR_DE_NOVO).toBe('Verificar de novo');
    expect(TEXTO_DEPOIS_DE_CORRIGIR).toBe('Depois de corrigir um item, use Verificar de novo.');
  });
});

describe('ordem dos itens por gravidade', () => {
  const itens = [
    { id: 'a', estado: 'ok' as const },
    { id: 'b', estado: 'atencao' as const },
    { id: 'c', estado: 'desconhecido' as const },
    { id: 'd', estado: 'erro' as const },
    { id: 'e', estado: 'ok' as const },
    { id: 'f', estado: 'atencao' as const },
    { id: 'g', estado: 'erro' as const },
  ];

  it('põe erro e atenção primeiro, mantendo a ordem original dentro de cada grupo', () => {
    expect(ordenarPorGravidade(itens).map((item) => item.id)).toEqual(['d', 'g', 'b', 'f', 'c', 'a', 'e']);
  });

  it('não altera a lista recebida', () => {
    const copia = [...itens];
    ordenarPorGravidade(itens);
    expect(itens).toEqual(copia);
  });

  it('lista já em ordem e lista vazia ficam como estão', () => {
    expect(ordenarPorGravidade([])).toEqual([]);
    expect(ordenarPorGravidade(itens.filter((item) => item.estado === 'ok')).map((item) => item.id)).toEqual(['a', 'e']);
  });
});

describe('resumo da verificação', () => {
  it('destaca os obrigatórios com problema e conta os concluídos', () => {
    const resumo = resumoVerificacao([
      { estado: 'ok', opcional: false },
      { estado: 'erro', opcional: false },
      { estado: 'atencao', opcional: true },
    ]);
    expect(resumo).toMatchObject({
      concluidos: 1,
      total: 3,
      obrigatoriosComProblema: 1,
      alerta: '1 item obrigatório com problema.',
      apoio: 'Verificação concluída: 1 de 3 itens concluídos.',
      nivel: 'erro',
    });
  });

  it('sem obrigatório com problema o destaque é positivo, mesmo com opcional pendente', () => {
    const resumo = resumoVerificacao([
      { estado: 'ok', opcional: false },
      { estado: 'atencao', opcional: true },
    ]);
    expect(resumo.alerta).toBe('Nenhum item obrigatório com problema.');
    expect(resumo.nivel).toBe('ok');
  });

  it('usa o plural e o nível de atenção quando não há erro', () => {
    const resumo = resumoVerificacao([
      { estado: 'atencao', opcional: false },
      { estado: 'desconhecido', opcional: false },
    ]);
    expect(resumo.alerta).toBe('2 itens obrigatórios com problema.');
    expect(resumo.nivel).toBe('atencao');
  });
});
