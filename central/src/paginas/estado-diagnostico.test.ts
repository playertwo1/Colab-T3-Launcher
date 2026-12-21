import { describe, expect, it } from 'vitest';
import {
  podeExportarDiagnostico,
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
