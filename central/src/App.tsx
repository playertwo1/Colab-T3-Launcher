import { AnimatePresence, MotionConfig, motion, useReducedMotion } from 'motion/react';
import { useEffect, useRef } from 'react';
import { BarraLateral } from './components/BarraLateral';
import { useNavegacao } from './estado/navegacao';
import { buscarPagina, type SlugPagina } from './paginas/catalogo';
import { conteudoDaPagina } from './paginas/conteudo-pagina';
import { PaginaConfiguracoes } from './paginas/PaginaConfiguracoes';
import { PaginaCompatibilidade } from './paginas/PaginaCompatibilidade';
import { PaginaConsumo } from './paginas/PaginaConsumo';
import { PaginaDiagnostico } from './paginas/PaginaDiagnostico';
import { PaginaGoogleDrive } from './paginas/PaginaGoogleDrive';
import { PaginaMidia } from './paginas/PaginaMidia';
import { PaginaOpenCode } from './paginas/PaginaOpenCode';
import { PaginaNaoMigrada } from './paginas/PaginaNaoMigrada';
import { PaginaSessao } from './paginas/PaginaSessao';
import { PaginaT3Code } from './paginas/PaginaT3Code';
import { PaginaVisaoGeral } from './paginas/PaginaVisaoGeral';
import { DialogoFechamentoJanela } from './paginas/DialogoFechamentoJanela';

/**
 * Recebe o slug do pai em vez de ler o store. Durante a saída do `AnimatePresence`, o bloco que
 * sai mantém o slug antigo; se lesse o store, montaria a página nova duas vezes (e, no Google Drive,
 * a cópia que sai chamaria `drive_procurar` e seguraria a trava do Rust).
 */
function ConteudoPagina({ slug }: { slug: SlugPagina }) {
  const pagina = buscarPagina(slug);
  switch (conteudoDaPagina(slug)) {
    case 'visao-geral':
      return <PaginaVisaoGeral />;
    case 'sessao':
      return <PaginaSessao />;
    case 'compatibilidade':
      return <PaginaCompatibilidade />;
    case 'diagnostico':
      return <PaginaDiagnostico />;
    case 'consumo':
      return <PaginaConsumo />;
    case 'configuracoes':
      return <PaginaConfiguracoes />;
    case 'google-drive':
      return <PaginaGoogleDrive />;
    case 'opencode':
      return <PaginaOpenCode />;
    case 'midia-av1':
      return <PaginaMidia />;
    case 't3-code':
      return <PaginaT3Code />;
    case 'nao-migrada':
      return <PaginaNaoMigrada nome={pagina.nome} />;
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
