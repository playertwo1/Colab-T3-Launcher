import { describe, expect, it } from 'vitest';
import { PAGINAS } from './catalogo';
import { conteudoDaPagina } from './conteudo-pagina';

describe('conteudoDaPagina', () => {
  it('páginas migradas escolhem o próprio conteúdo', () => {
    expect(conteudoDaPagina('google-drive')).toBe('google-drive');
    expect(conteudoDaPagina('opencode')).toBe('opencode');
    expect(conteudoDaPagina('midia-av1')).toBe('midia-av1');
    expect(conteudoDaPagina('consumo')).toBe('consumo');
    expect(conteudoDaPagina('configuracoes')).toBe('configuracoes');
    expect(conteudoDaPagina('diagnostico')).toBe('diagnostico');
    expect(conteudoDaPagina('visao-geral')).toBe('visao-geral');
    expect(conteudoDaPagina('sessao')).toBe('sessao');
    expect(conteudoDaPagina('compatibilidade')).toBe('compatibilidade');
  });

  it('páginas ainda não portadas caem no aviso de versão WPF', () => {
    expect(conteudoDaPagina('t3-code')).toBe('nao-migrada');
  });

  it('toda página marcada como migrada tem conteúdo próprio', () => {
    for (const pagina of PAGINAS.filter((item) => item.migrada)) {
      expect(conteudoDaPagina(pagina.slug)).not.toBe('nao-migrada');
    }
  });

  it('todo slug do catálogo tem um conteúdo definido', () => {
    for (const pagina of PAGINAS) {
      expect(conteudoDaPagina(pagina.slug)).toBeTruthy();
    }
  });
});
