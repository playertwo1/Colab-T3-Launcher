import { AnimatePresence, MotionConfig, motion, useReducedMotion } from 'motion/react';
import { useEffect, useRef } from 'react';
import { BarraLateral } from './components/BarraLateral';
import { useNavegacao } from './estado/navegacao';
import { type SlugPagina } from './paginas/catalogo';
import { conteudoDaPagina } from './paginas/conteudo-pagina';
import { PaginaConfiguracoes } from './paginas/PaginaConfiguracoes';
import { PaginaConsumo } from './paginas/PaginaConsumo';
import { PaginaDiagnostico } from './paginas/PaginaDiagnostico';
import { PaginaOpenCodeLocal } from './paginas/PaginaOpenCodeLocal';
import { PaginaPainelVm } from './paginas/PaginaPainelVm';
import { DialogoFechamentoJanela } from './paginas/DialogoFechamentoJanela';

/** Recebe o slug do pai para manter a página correta durante a saída do `AnimatePresence`. */
function ConteudoPagina({ slug }: { slug: SlugPagina }) {
  switch (conteudoDaPagina(slug)) {
    case 'painel-vm':
      return <PaginaPainelVm />;
    case 'consumo':
      return <PaginaConsumo />;
    case 'opencode-t3':
      return <PaginaOpenCodeLocal />;
    case 'diagnostico':
      return <PaginaDiagnostico />;
    case 'configuracoes':
      return <PaginaConfiguracoes />;
  }
}

export function App() {
  const slug = useNavegacao((estado) => estado.paginaAtual);
  const conteudoRef = useRef<HTMLElement>(null);
  const movimentoReduzido = useReducedMotion();

  // Ao trocar de página, a rolagem volta ao topo para o título da página nova aparecer. O foco não
  // é movido: quem trocou de página (a barra lateral) continua com o foco onde estava.
  useEffect(() => {
    const conteudo = conteudoRef.current;
    if (conteudo) {
      conteudo.scrollTop = 0;
    }
  }, [slug]);

  return (
    // reducedMotion="user" faz o motion respeitar prefers-reduced-motion.
    <MotionConfig reducedMotion="user">
      <a
        href="#conteudo"
        // Fica sempre com o mesmo tamanho e posição absoluta: ao receber foco só desliza para dentro da
        // janela, sem mudar padding nem empurrar a barra lateral ou o conteúdo.
        className="absolute top-3 left-3 z-50 -translate-y-20 rounded-md bg-destaque px-3 py-2 text-sm font-medium text-fundo focus:translate-y-0"
      >
        Ir para o conteúdo
      </a>
      <div className="flex h-full">
        <BarraLateral />
        <main
          ref={conteudoRef}
          id="conteudo"
          tabIndex={-1}
          className="min-w-0 flex-1 overflow-y-auto p-6 outline-none"
        >
          <AnimatePresence mode="wait">
            <motion.div
              key={slug}
              initial={movimentoReduzido ? false : { opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              exit={movimentoReduzido ? { opacity: 1 } : { opacity: 0 }}
              // Movimento reduzido: a página só troca, sem fade nem deslocamento.
              transition={{ duration: movimentoReduzido ? 0 : 0.18 }}
            >
              <ConteudoPagina slug={slug} />
            </motion.div>
          </AnimatePresence>
        </main>
      </div>
      {/* Sempre montado: o Rust pode pedir a decisão de fechamento em qualquer página. */}
      <DialogoFechamentoJanela />
    </MotionConfig>
  );
}
