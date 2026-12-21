import { useMemo } from 'react';
import { LoaderCircle, ExternalLink, RefreshCw } from 'lucide-react';
import { Aviso } from '../components/Aviso';
import { ErroAcao } from '../components/ErroAcao';
import { ListaEstado } from '../components/ListaEstado';
import { Botao } from '../components/ui/button';
import { consultarMidia } from '../lib/vm';
import { nivelDoAviso } from './apresentacao-aviso';
import {
  linhasMidia,
  motivoNotebookIndisponivel,
  podeExecutarVm,
  problemasDoRelatorio,
  resumoRelatorio,
  TEXTO_NOTA_NOTEBOOK,
  TEXTO_RELEITURA,
  textoSemProblemas,
} from './estado-vm';
import { usarPaginaVm } from './usar-pagina-vm';

/** Mídia AV1: estado da VM e relatório de conversão gravados no Google Drive. Somente leitura. */
export function PaginaMidia() {
  const { estado, atualizar, abrirLink, tentarNovamente } = usarPaginaVm(consultarMidia);
  const { resposta, operacao, erro } = estado;
  const ocupado = operacao !== null;
  const primeiraLeitura = resposta === null && operacao === 'atualizar';
  const relatorio = resposta?.relatorio ?? null;
  const linhas = useMemo(() => linhasMidia(resposta), [resposta]);
  const resumo = useMemo(() => resumoRelatorio(relatorio), [relatorio]);
  const problemas = useMemo(() => problemasDoRelatorio(relatorio), [relatorio]);
  const motivoNotebook = motivoNotebookIndisponivel(resposta);
  const podeAbrirNotebook = motivoNotebook === null && podeExecutarVm(estado);

  return (
    <section aria-labelledby="titulo-midia" aria-busy={ocupado || undefined} className="space-y-5">
      <header>
        <h1 id="titulo-midia" className="text-2xl font-semibold">
          Mídia AV1
        </h1>
        <p className="mt-1 text-sm text-texto-suave">
          Estado da VM e relatório de conversão gravados no Google Drive (somente leitura)
        </p>
        <p className="mt-1 text-xs text-texto-suave">{TEXTO_NOTA_NOTEBOOK}</p>
        <p className="mt-1 text-xs text-texto-suave">{TEXTO_RELEITURA}</p>
      </header>

      {primeiraLeitura && (
        <div role="status" aria-live="polite" className="flex items-center gap-3 rounded-lg border border-borda bg-superficie p-4 text-sm">
          <LoaderCircle aria-hidden="true" className="size-5 motion-safe:animate-spin text-andamento" />
          <span>Lendo o estado da Mídia AV1…</span>
        </div>
      )}

      {erro && (
        <ErroAcao
          titulo="Não foi possível concluir a ação na Mídia AV1."
          mensagem={erro.mensagem}
          ocupado={ocupado}
          onTentar={() => void tentarNovamente()}
        />
      )}

      {resposta?.aviso && <Aviso nivel={nivelDoAviso(resposta.aviso.nivel)}>{resposta.aviso.texto}</Aviso>}
      {relatorio && relatorio.avisos.length > 0 && <Aviso nivel="atencao">{relatorio.avisos.join(' ')}</Aviso>}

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

          <Botao
            variante="fantasma"
            onClick={() => void abrirLink('notebookMidia')}
            disabled={!podeAbrirNotebook}
            aria-describedby={motivoNotebook ? 'motivo-notebook-midia' : undefined}
            aria-busy={operacao === 'link:notebookMidia' || undefined}
          >
            <ExternalLink aria-hidden="true" className="size-4" />
            {operacao === 'link:notebookMidia' ? 'Abrindo notebook…' : 'Abrir notebook'}
          </Botao>
        </div>
        {motivoNotebook && (
          <p id="motivo-notebook-midia" className="text-xs text-texto-suave">
            {motivoNotebook}
          </p>
        )}
      </div>

      <section aria-labelledby="titulo-situacao-midia" className="space-y-3">
        <h2 id="titulo-situacao-midia" className="text-base font-semibold">
          Situação da VM
        </h2>
        <ListaEstado linhas={linhas} />
      </section>

      <section aria-labelledby="titulo-resumo-midia" className="space-y-3">
        <h2 id="titulo-resumo-midia" className="text-base font-semibold">
          Resumo do relatório
        </h2>
        <dl className="grid gap-3 md:grid-cols-2">
          {resumo.map((item) => (
            <div key={item.rotulo} className="rounded-lg border border-borda bg-superficie p-4">
              <dt className="text-sm text-texto-suave">{item.rotulo}</dt>
              <dd className="mt-1 break-words text-base font-medium text-texto">{item.valor}</dd>
            </div>
          ))}
        </dl>
        {relatorio?.linhasIlegiveisTexto && (
          <p className="text-sm text-atencao">{relatorio.linhasIlegiveisTexto}</p>
        )}
      </section>

      <section aria-labelledby="titulo-problemas-midia" className="space-y-3 rounded-lg border border-borda bg-superficie p-4">
        <h2 id="titulo-problemas-midia" className="text-base font-semibold">
          Itens com problema
        </h2>
        {problemas.length === 0 ? (
          <p className="text-sm text-texto-suave">{textoSemProblemas(relatorio)}</p>
        ) : (
          <ul className="space-y-3">
            {problemas.map((problema, indice) => (
              <li key={`${problema.tipo}-${indice}`} className="rounded-md border border-borda p-3">
                <p className="text-xs font-medium uppercase tracking-wide text-atencao">{problema.rotulo}</p>
                <p className="mt-1 font-medium">{problema.titulo}</p>
                <p className="mt-1 text-sm text-texto-suave">{problema.detalhe}</p>
                {(problema.origem || problema.destino) && (
                  <p className="mt-1 break-all text-xs text-texto-suave">
                    {problema.origem ?? ''}
                    {problema.origem && problema.destino ? ' → ' : ''}
                    {problema.destino ?? ''}
                  </p>
                )}
              </li>
            ))}
          </ul>
        )}
      </section>
    </section>
  );
}
