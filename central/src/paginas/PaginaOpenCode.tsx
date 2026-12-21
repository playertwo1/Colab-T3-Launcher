import { useMemo } from 'react';
import { LoaderCircle, Bot, ExternalLink, RefreshCw } from 'lucide-react';
import { Aviso } from '../components/Aviso';
import { ErroAcao } from '../components/ErroAcao';
import { ListaEstado } from '../components/ListaEstado';
import { Botao } from '../components/ui/button';
import { consultarOpenCode } from '../lib/vm';
import { nivelDoAviso } from './apresentacao-aviso';
import { linhasOpenCode, motivoNotebookIndisponivel, podeExecutarVm, TEXTO_NOTA_NOTEBOOK, TEXTO_RELEITURA } from './estado-vm';
import { usarPaginaVm } from './usar-pagina-vm';

/** OpenCode: estado do vm.json gravado pelo notebook. Somente leitura. */
export function PaginaOpenCode() {
  const { estado, atualizar, abrirLink, tentarNovamente } = usarPaginaVm(consultarOpenCode);
  const { resposta, operacao, erro } = estado;
  const ocupado = operacao !== null;
  const primeiraLeitura = resposta === null && operacao === 'atualizar';
  const linhas = useMemo(() => linhasOpenCode(resposta), [resposta]);
  const motivoNotebook = motivoNotebookIndisponivel(resposta);
  const podeAbrirNotebook = motivoNotebook === null && podeExecutarVm(estado);

  return (
    <section aria-labelledby="titulo-opencode" aria-busy={ocupado || undefined} className="space-y-5">
      <header>
        <h1 id="titulo-opencode" className="text-2xl font-semibold">
          OpenCode
        </h1>
        <p className="mt-1 text-sm text-texto-suave">Estado gravado pelo notebook no Google Drive (somente leitura)</p>
        <p className="mt-1 text-xs text-texto-suave">{TEXTO_NOTA_NOTEBOOK}</p>
        <p className="mt-1 text-xs text-texto-suave">{TEXTO_RELEITURA}</p>
      </header>

      {primeiraLeitura && (
        <div role="status" aria-live="polite" className="flex items-center gap-3 rounded-lg border border-borda bg-superficie p-4 text-sm">
          <LoaderCircle aria-hidden="true" className="size-5 motion-safe:animate-spin text-andamento" />
          <span>Lendo o estado do OpenCode…</span>
        </div>
      )}

      {erro && (
        <ErroAcao
          titulo="Não foi possível concluir a ação no OpenCode."
          mensagem={erro.mensagem}
          ocupado={ocupado}
          onTentar={() => void tentarNovamente()}
        />
      )}

      {resposta?.aviso && <Aviso nivel={nivelDoAviso(resposta.aviso.nivel)}>{resposta.aviso.texto}</Aviso>}

      <div className="space-y-3">
        <div className="flex flex-wrap items-center gap-3">
          <Botao
            onClick={() => void atualizar()}
            disabled={!podeExecutarVm(estado)}
            aria-busy={operacao === 'atualizar' || undefined}
          >
            {operacao === 'atualizar' ? (
              <LoaderCircle aria-hidden="true" className="size-4 motion-safe:animate-spin" />
            ) : (
              <RefreshCw aria-hidden="true" className="size-4" />
            )}
            {operacao === 'atualizar' ? 'Atualizando…' : 'Atualizar'}
          </Botao>

          {resposta?.painelDisponivel && (
            <Botao
              variante="fantasma"
              onClick={() => void abrirLink('painelOpencode')}
              disabled={!podeExecutarVm(estado)}
              aria-busy={operacao === 'link:painelOpencode' || undefined}
            >
              <Bot aria-hidden="true" className="size-4" />
              {operacao === 'link:painelOpencode' ? 'Abrindo painel…' : 'Abrir painel'}
            </Botao>
          )}

          <Botao
            variante="fantasma"
            onClick={() => void abrirLink('notebookOpencode')}
            disabled={!podeAbrirNotebook}
            aria-describedby={motivoNotebook ? 'motivo-notebook-opencode' : undefined}
            aria-busy={operacao === 'link:notebookOpencode' || undefined}
          >
            <ExternalLink aria-hidden="true" className="size-4" />
            {operacao === 'link:notebookOpencode' ? 'Abrindo notebook…' : 'Abrir notebook'}
          </Botao>
        </div>
        {motivoNotebook && (
          <p id="motivo-notebook-opencode" className="text-xs text-texto-suave">
            {motivoNotebook}
          </p>
        )}
      </div>

      <section aria-labelledby="titulo-situacao-opencode" className="space-y-3">
        <h2 id="titulo-situacao-opencode" className="text-base font-semibold">
          Situação do OpenCode
        </h2>
        <ListaEstado linhas={linhas} />
      </section>
    </section>
  );
}
