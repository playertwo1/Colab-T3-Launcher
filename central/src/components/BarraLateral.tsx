import { PAGINAS, type PaginaCatalogo, type SlugPagina } from '../paginas/catalogo';
import { useNavegacao } from '../estado/navegacao';
import { cn } from '../lib/utils';

function ItemNavegacao({ pagina, ativa }: { pagina: PaginaCatalogo; ativa: boolean }) {
  const selecionar = useNavegacao((estado) => estado.selecionar);
  const Icone = pagina.icone;
  return (
    <li>
      <button
        type="button"
        aria-current={ativa ? 'page' : undefined}
        onClick={() => selecionar(pagina.slug as SlugPagina)}
        className={cn(
          'flex w-full items-center gap-3 rounded-md px-3 py-2 text-left text-sm transition-colors',
          ativa
            ? 'bg-superficie-elevada text-texto font-medium'
            : 'text-texto-suave hover:bg-superficie-elevada hover:text-texto',
        )}
      >
        <Icone aria-hidden="true" className="size-4 shrink-0" />
        <span className="flex-1">{pagina.nome}</span>
        {!pagina.migrada && (
          <span className="sr-only">(ainda não migrada)</span>
        )}
      </button>
    </li>
  );
}

/** Barra lateral com as páginas na mesma ordem da versão WPF. */
export function BarraLateral() {
  const paginaAtual = useNavegacao((estado) => estado.paginaAtual);
  const principais = PAGINAS.filter((pagina) => pagina.grupo === 'principal');
  const rodape = PAGINAS.filter((pagina) => pagina.grupo === 'rodape');

  return (
    <nav aria-label="Páginas da Central" className="flex w-60 shrink-0 flex-col border-r border-borda bg-superficie">
      <div className="px-4 py-5">
        <p className="text-base font-semibold">Central Colab</p>
        <p className="text-xs text-texto-suave">VM WSL · SSH · UC · OpenCode</p>
      </div>
      <ul className="flex-1 space-y-1 px-2" aria-label="Páginas principais">
        {principais.map((pagina) => (
          <ItemNavegacao key={pagina.slug} pagina={pagina} ativa={pagina.slug === paginaAtual} />
        ))}
      </ul>
      <ul className="space-y-1 border-t border-borda px-2 py-3" aria-label="Páginas de apoio">
        {rodape.map((pagina) => (
          <ItemNavegacao key={pagina.slug} pagina={pagina} ativa={pagina.slug === paginaAtual} />
        ))}
      </ul>
    </nav>
  );
}
