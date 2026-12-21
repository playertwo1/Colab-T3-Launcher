import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import './index.css';
import { App } from './App';

function renderizar(): void {
  const raiz = document.getElementById('root');
  if (!raiz) {
    throw new Error('Elemento #root ausente no index.html.');
  }

  createRoot(raiz).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}

// Modo de demonstração: só em `npm run dev` com `?demo=<cenario>`. Sem o import dinâmico no build de
// produção, `import.meta.env.DEV` vira `false` e o ramo inteiro (com o módulo) é descartado.
if (import.meta.env.DEV && new URLSearchParams(window.location.search).has('demo')) {
  void import('./demo/modo-demonstracao').then(({ ativarModoDemonstracao }) => {
    ativarModoDemonstracao(new URLSearchParams(window.location.search).get('demo'));
    renderizar();
  });
} else {
  renderizar();
}
