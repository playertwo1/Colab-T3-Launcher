// Hook das páginas OpenCode e Mídia: lê o estado ao abrir, relê a cada 30 s enquanto a janela estiver
// visível e executa as ações (Atualizar, abrir notebook/painel) sem clique duplo.

import { useCallback, useEffect, useReducer, useRef } from 'react';
import { abrirLinkDrive } from '../lib/drive';
import type { DestinoLinkDrive } from '../lib/contratos-drive';
import type { RespostaVm } from '../lib/contratos-vm';
import { chaveAcaoVm, ESTADO_INICIAL_VM, reduzirVm, type AcaoVm } from './estado-vm';
import { INTERVALO_RELEITURA_MS, iniciarReleituraPeriodica } from './releitura';

const MENSAGEM_PADRAO = 'Não foi possível concluir a ação. Tente de novo.';

function mensagemDe(erro: unknown): string {
  return erro instanceof Error && erro.message.trim() !== '' ? erro.message : MENSAGEM_PADRAO;
}

export function usarPaginaVm(consultar: () => Promise<RespostaVm>) {
  const [estado, despachar] = useReducer(reduzirVm, ESTADO_INICIAL_VM);
  // Trava síncrona: dois cliques antes do re-render não disparam duas operações.
  const ocupadoRef = useRef(false);

  const executarAcao = useCallback(
    async (acao: AcaoVm) => {
      if (ocupadoRef.current) {
        return;
      }
      ocupadoRef.current = true;
      despachar({ tipo: 'iniciou', chave: chaveAcaoVm(acao) });
      try {
        if (acao.tipo === 'atualizar') {
          despachar({ tipo: 'resposta', resposta: await consultar() });
        } else {
          await abrirLinkDrive(acao.destino);
        }
      } catch (erro: unknown) {
        despachar({ tipo: 'erro', erro: { mensagem: mensagemDe(erro), acao } });
      } finally {
        ocupadoRef.current = false;
        despachar({ tipo: 'terminou' });
      }
    },
    [consultar],
  );

  useEffect(() => {
    void executarAcao({ tipo: 'atualizar' });
  }, [executarAcao]);

  // Releitura só com a janela visível; para ao sair da página (desmontagem).
  useEffect(
    () =>
      iniciarReleituraPeriodica({
        intervaloMs: INTERVALO_RELEITURA_MS,
        visivel: () => document.visibilityState === 'visible',
        aoLer: () => void executarAcao({ tipo: 'atualizar' }),
        agendar: (aoTique, intervaloMs) => window.setInterval(aoTique, intervaloMs),
        cancelar: (id) => window.clearInterval(id as number),
        observarVisibilidade: (aoMudar) => {
          document.addEventListener('visibilitychange', aoMudar);
          return () => document.removeEventListener('visibilitychange', aoMudar);
        },
      }),
    [executarAcao],
  );

  return {
    estado,
    atualizar: () => executarAcao({ tipo: 'atualizar' }),
    abrirLink: (destino: DestinoLinkDrive) => executarAcao({ tipo: 'link', destino }),
    tentarNovamente: () => (estado.erro ? executarAcao(estado.erro.acao) : Promise.resolve()),
  };
}
