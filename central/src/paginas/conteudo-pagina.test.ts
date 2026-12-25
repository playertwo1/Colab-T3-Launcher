import { describe, expect, it } from 'vitest';
import { PAGINAS } from './catalogo';
import { conteudoDaPagina } from './conteudo-pagina';

describe('conteudoDaPagina', () => {
  it('mapeia as 5 páginas enxutas do MVP para seus respectivos conteúdos', () => {
    expect(conteudoDaPagina('painel-vm')).toBe('painel-vm');
    expect(conteudoDaPagina('consumo')).toBe('consumo');
    expect(conteudoDaPagina('opencode-t3')).toBe('opencode-t3');
    expect(conteudoDaPagina('diagnostico')).toBe('diagnostico');
    expect(conteudoDaPagina('configuracoes')).toBe('configuracoes');
  });

  it('mantém apenas 5 páginas no catálogo do MVP', () => {
    expect(PAGINAS).toHaveLength(5);
    for (const pagina of PAGINAS) {
      expect(pagina.migrada).toBe(true);
      expect(conteudoDaPagina(pagina.slug)).toBeTruthy();
    }
  });
});
