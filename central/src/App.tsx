import { AnimatePresence, MotionConfig, motion } from 'motion/react';
import { BarraLateral } from './components/BarraLateral';
import { useNavegacao } from './estado/navegacao';
import { buscarPagina } from './paginas/catalogo';
import { PaginaConfiguracoes } from './paginas/PaginaConfiguracoes';
import { PaginaConsumo } from './paginas/PaginaConsumo';
import { PaginaDiagnostico } from './paginas/PaginaDiagnostico';
import { PaginaGoogleDrive } from './paginas/PaginaGoogleDrive';
import { PaginaMidia } from './paginas/PaginaMidia';
import { PaginaOpenCode } from './paginas/PaginaOpenCode';
import { PaginaNaoMigrada } from './paginas/PaginaNaoMigrada';

function ConteudoPagina() {
  const slug = useNavegacao((estado) => estado.paginaAtual);
  const pagina = buscarPagina(slug);
  if (pagina.slug === 'diagnostico') {
    return <PaginaDiagnostico />;
  }
  if (pagina.slug === 'consumo') {
    return <PaginaConsumo />;
  }
  if (pagina.slug === 'configuracoes') {
    return <PaginaConfiguracoes />;
  }
  if (pagina.slug === 'google-drive') {
    return <PaginaGoogleDrive />;
  }
  if (pagina.slug === 'opencode') {
    return <PaginaOpenCode />;
  }
  if (pagina.slug === 'midia-av1') {
    return <PaginaMidia />;
  }
  return <PaginaNaoMigrada nome={pagina.nome} />;
}

export function App() {
  const slug = useNavegacao((estado) => estado.paginaAtual);

  return (
    // reducedMotion="user" faz o motion respeitar prefers-reduced-motion.
    <MotionConfig reducedMotion="user">
      <a
        href="#conteudo"
        className="sr-only focus:not-sr-only focus:absolute focus:top-3 focus:left-3 focus:z-50 focus:rounded-md focus:bg-destaque focus:px-3 focus:py-2 focus:text-fundo"
      >
        Ir para o conteúdo
      </a>
      <div className="flex h-full">
        <BarraLateral />
        <main id="conteudo" tabIndex={-1} className="min-w-0 flex-1 overflow-y-auto p-6 outline-none">
          <AnimatePresence mode="wait">
            <motion.div
              key={slug}
              initial={{ opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0 }}
              transition={{ duration: 0.18 }}
            >
              <ConteudoPagina />
            </motion.div>
          </AnimatePresence>
        </main>
      </div>
    </MotionConfig>
  );
}
