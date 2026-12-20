import { create } from 'zustand';
import { PAGINA_INICIAL, type SlugPagina } from '../paginas/catalogo';

interface EstadoNavegacao {
  paginaAtual: SlugPagina;
  selecionar: (slug: SlugPagina) => void;
}

export const useNavegacao = create<EstadoNavegacao>()((definir) => ({
  paginaAtual: PAGINA_INICIAL,
  selecionar: (slug) => definir({ paginaAtual: slug }),
}));
