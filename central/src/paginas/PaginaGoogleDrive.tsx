import { useCallback, useEffect, useMemo, useReducer, useRef } from 'react';
import { ExternalLink, FolderOpen, FolderSearch, LoaderCircle, RefreshCw, ShieldCheck, Send } from 'lucide-react';
import { Aviso } from '../components/Aviso';
import { ErroAcao } from '../components/ErroAcao';
import { EstadoIndicador } from '../components/EstadoIndicador';
import { ListaEstado, type LinhaEstado } from '../components/ListaEstado';
import { Botao } from '../components/ui/button';
import type { EstadoItem } from '../lib/contratos';
import { DESTINOS_PASTA_DRIVE, type NivelItem } from '../lib/contratos-drive';
import { nivelDoAviso } from './apresentacao-aviso';
import {
  abrirLinkPagina,
  abrirPastaPagina,
  candidataEmUso,
  chaveAcaoDrive,
  emitirSondaPagina,
  ESTADO_INICIAL_DRIVE,
  escolherPastaERelerDrive,
  mensagemDeFalhaDrive,
  mensagemPadraoDrive,
  MENSAGEM_MOTIVO_EMITIR,
  motivoSemRaiz,
  detalheRaizDrive,
  ocupadoDrive,
  oferecerEscolherPasta,
  pastaApresentada,
  podeAbrirPasta,
  podeEmitirSonda,
  podeUsarCandidata,
  podeVerificarSonda,
  procurarSituacaoDrive,
  reduzirDrive,
  ROTULO_ULTIMO_SYNC,
  TEXTO_SEM_REGISTRO_SYNC,
  textoUltimoSync,
  sondaApresentada,
  TEXTO_ESTADO_PASTAS,
  textoDetalheCandidata,
  TEXTO_ORIENTACAO_STREAMING,
  TEXTO_PASTAS_SO_EXISTENTES,
  TITULOS_DESTINO_PASTA,
  usarCandidataERelerDrive,
  verificarSondaPagina,
  type AcaoDrive,
} from './estado-google-drive';

const TEXTO_AVISO_SONDA =
  'Pedido de sonda gravado na pasta de diagnóstico. Clique em "Verificar resposta" após a VM responder.';

const NIVEL_PARA_ESTADO: Record<NivelItem, EstadoItem> = {
  ok: 'ok',
  atencao: 'atencao',
  erro: 'erro',
  desconhecido: 'desconhecido',
};

/** Google Drive: pasta Meu Drive, pastas candidatas, último sync, sonda ponta a ponta e atalhos. */
export function PaginaGoogleDrive() {
  const [estado, despachar] = useReducer(reduzirDrive, ESTADO_INICIAL_DRIVE);
  // Trava síncrona: dois cliques antes do re-render não disparam duas operações.
  const ocupadoRef = useRef(false);
  const paginaRef = useRef<HTMLElement>(null);
  const erroRef = useRef<HTMLDivElement>(null);
  // Botão que iniciou a operação: desabilitar ou remover um botão joga o foco no `body`.
  const origemFocoRef = useRef<Element | null>(null);

  const executar = useCallback(async (acao: AcaoDrive) => {
    if (ocupadoRef.current) {
      return;
    }
    ocupadoRef.current = true;
    origemFocoRef.current = document.activeElement;
    despachar({ tipo: 'iniciou', acao });
    try {
      switch (acao.tipo) {
        case 'procurar':
          despachar({ tipo: 'situacao', situacao: await procurarSituacaoDrive() });
          break;
        case 'escolher':
        case 'usarCandidata': {
          const resultado =
            acao.tipo === 'escolher'
              ? await escolherPastaERelerDrive()
              : await usarCandidataERelerDrive(acao.indice);
          if (resultado.tipo === 'concluida') {
            despachar({ tipo: 'situacao', situacao: resultado.situacao });
            despachar({ tipo: 'aviso', aviso: resultado.escolha.aviso });
          } else if (resultado.tipo === 'releituraFalhou') {
            // A pasta já foi salva: mostra o aviso dela e oferece reler, não escolher de novo.
            despachar({ tipo: 'aviso', aviso: resultado.escolha.aviso });
            despachar({
              tipo: 'erro',
              erro: {
                mensagem: mensagemDeFalhaDrive(
                  resultado.erro,
                  'Pasta salva, mas não foi possível reler a situação do Google Drive. Tente de novo.',
                ),
                acao: { tipo: 'procurar' },
              },
            });
          }
          break;
        }
        case 'emitir':
          despachar({ tipo: 'sonda', sonda: await emitirSondaPagina() });
          despachar({ tipo: 'aviso', aviso: { nivel: 'atencao', texto: TEXTO_AVISO_SONDA } });
          break;
        case 'verificar':
          despachar({ tipo: 'resultadoSonda', resultado: await verificarSondaPagina() });
          break;
        case 'pasta':
          await abrirPastaPagina(acao.destino);
          break;
        case 'link':
          await abrirLinkPagina(acao.destino);
          break;
      }
    } catch (erro: unknown) {
      despachar({ tipo: 'erro', erro: { mensagem: mensagemDeFalhaDrive(erro, mensagemPadraoDrive(acao)), acao } });
    } finally {
      ocupadoRef.current = false;
      despachar({ tipo: 'terminou' });
    }
  }, []);

  useEffect(() => {
    void executar({ tipo: 'procurar' });
  }, [executar]);

  const { situacao, sonda, resultadoSonda, aviso, erro, operacao } = estado;
  const ocupado = ocupadoDrive(estado);
  const motivoRaiz = motivoSemRaiz(estado);
  // Ação disparada lá embaixo: o erro aparece no topo e precisa entrar na tela.
  useEffect(() => {
    erroRef.current?.scrollIntoView?.({ block: 'nearest' });
  }, [erro]);

  useEffect(() => {
    const origem = origemFocoRef.current;
    if (operacao !== null || !(origem instanceof HTMLElement) || origem === document.body) {
      return;
    }
    origemFocoRef.current = null;
    if (document.activeElement !== document.body) {
      return;
    }
    if (origem.isConnected && !origem.matches(':disabled')) {
      origem.focus({ preventScroll: true });
      return;
    }
    // O botão sumiu: o foco vai para onde o resultado aparece.
    const pagina = paginaRef.current;
    const emUso = origem.hasAttribute('data-usar-candidata') ? pagina?.querySelector<HTMLElement>('[data-em-uso]') : null;
    const resultado = pagina?.querySelector<HTMLElement>('[data-resultado]');
    // Sem aviso nem erro (ex.: "Tentar de novo" de um atalho que abriu), volta ao título da página.
    (emUso ?? resultado ?? pagina?.querySelector<HTMLElement>('h1'))?.focus();
  }, [operacao]);

  const sondaVista = useMemo(() => sondaApresentada(sonda, resultadoSonda), [sonda, resultadoSonda]);

  const linhas: LinhaEstado[] = situacao
    ? [
        {
          rotulo: 'Cliente Google Drive',
          valor: situacao.cliente.detalhe,
          estado: NIVEL_PARA_ESTADO[situacao.cliente.nivel],
        },
        {
          rotulo: 'Pasta Meu Drive',
          valor: situacao.raiz.raizEfetiva ?? 'Não encontrada',
          estado: NIVEL_PARA_ESTADO[situacao.raiz.nivel],
          detalhe: detalheRaizDrive(situacao),
        },
        {
          rotulo: ROTULO_ULTIMO_SYNC,
          valor: situacao.ultimoSync ? textoUltimoSync(situacao.ultimoSync.detalhe) : TEXTO_SEM_REGISTRO_SYNC,
          estado: situacao.ultimoSync ? NIVEL_PARA_ESTADO[situacao.ultimoSync.nivel] : 'desconhecido',
        },
      ]
    : [
        { rotulo: 'Cliente Google Drive', valor: 'Ainda não verificado.', estado: 'desconhecido' },
        { rotulo: 'Pasta Meu Drive', valor: 'Ainda não verificada.', estado: 'desconhecido' },
        { rotulo: ROTULO_ULTIMO_SYNC, valor: 'Ainda não verificado.', estado: 'desconhecido' },
      ];

  const procurando = operacao === 'procurar';
  // Em erro sem pasta, "Escolher pasta manualmente" já aparece junto da causa: não repete na barra.
  const escolhaNoErro = oferecerEscolherPasta(estado);

  // Pasta salva um nível acima: a correção vira a ação principal, junto do aviso que a explica.
  const sugerida = situacao?.raiz.raizSugerida ?? null;
  const indiceSugerida =
    situacao?.candidatas.findIndex((c) => c.caminho.toLowerCase() === sugerida?.toLowerCase()) ?? -1;
  const salvandoSugerida = operacao === chaveAcaoDrive({ tipo: 'usarCandidata', indice: indiceSugerida });
  // Sem raiz que sirva, as pastas não foram conferidas e o motivo do grupo já diz por quê.
  const semConferencia = situacao !== null && (sugerida !== null || situacao.raiz.raizEfetiva === null);
  const icone = (chave: string, Icone: typeof FolderOpen) =>
    operacao === chave ? (
      <LoaderCircle aria-hidden="true" className="size-4 motion-safe:animate-spin" />
    ) : (
      <Icone aria-hidden="true" className="size-4" />
    );

  return (
    <section
      ref={paginaRef}
      aria-labelledby="titulo-google-drive"
      aria-busy={ocupado || undefined}
      className="space-y-5"
    >
      <header>
        <h1 id="titulo-google-drive" tabIndex={-1} className="text-2xl font-semibold">
          Google Drive
        </h1>
        <p className="mt-1 text-sm text-texto-suave">Localização da pasta Meu Drive, atalhos e sonda ponta a ponta</p>
        <p className="mt-1 text-xs text-texto-suave">{TEXTO_ORIENTACAO_STREAMING}</p>
      </header>

      {procurando && !situacao && (
        <div role="status" aria-live="polite" className="flex items-center gap-3 rounded-lg border border-borda bg-superficie p-4 text-sm">
          <LoaderCircle aria-hidden="true" className="size-5 motion-safe:animate-spin text-andamento" />
          <span>Procurando o Google Drive…</span>
        </div>
      )}

      {erro && (
        <div ref={erroRef} data-resultado tabIndex={-1}>
          <ErroAcao
            titulo="Não foi possível concluir a ação no Google Drive."
            mensagem={erro.mensagem}
            ocupado={ocupado}
            onTentar={() => void executar(erro.acao)}
            acaoExtra={
              escolhaNoErro && (
                <Botao variante="fantasma" disabled={ocupado} onClick={() => void executar({ tipo: 'escolher' })}>
                  <FolderSearch aria-hidden="true" className="size-4" />
                  Escolher pasta manualmente
                </Botao>
              )
            }
          />
        </div>
      )}

      {aviso && (
        <div data-resultado tabIndex={-1}>
          <Aviso
            nivel={nivelDoAviso(aviso.nivel)}
            acao={
              indiceSugerida >= 0 && aviso === situacao?.aviso
                ? {
                    rotulo: (
                      <>
                        {icone(chaveAcaoDrive({ tipo: 'usarCandidata', indice: indiceSugerida }), FolderOpen)}
                        {salvandoSugerida ? 'Salvando…' : 'Usar o Meu Drive'}
                      </>
                    ),
                    nome: `Usar o Meu Drive: ${sugerida}`,
                    principal: true,
                    desabilitada: ocupado,
                    aoAcionar: () => void executar({ tipo: 'usarCandidata', indice: indiceSugerida }),
                  }
                : undefined
            }
          >
            {aviso.texto}
          </Aviso>
        </div>
      )}

      <div className="flex flex-wrap items-center gap-3">
        <Botao
          variante={sugerida ? 'fantasma' : 'primario'}
          onClick={() => void executar({ tipo: 'procurar' })}
          disabled={ocupado}
          aria-busy={procurando || undefined}
        >
          {procurando ? <LoaderCircle aria-hidden="true" className="size-4 motion-safe:animate-spin" /> : <RefreshCw aria-hidden="true" className="size-4" />}
          {procurando ? 'Procurando…' : 'Procurar de novo'}
        </Botao>
        {!escolhaNoErro && (
          <Botao
            variante="fantasma"
            onClick={() => void executar({ tipo: 'escolher' })}
            disabled={ocupado}
            aria-busy={operacao === 'escolher' || undefined}
          >
            {icone('escolher', FolderSearch)}
            {operacao === 'escolher' ? 'Escolhendo…' : 'Escolher pasta manualmente'}
          </Botao>
        )}
        <Botao
          variante="fantasma"
          onClick={() => void executar({ tipo: 'link', destino: 'meuDriveWeb' })}
          disabled={ocupado}
          aria-busy={operacao === 'link:meuDriveWeb' || undefined}
        >
          {icone('link:meuDriveWeb', ExternalLink)}
          Abrir Meu Drive na web
        </Botao>
      </div>

      <section aria-labelledby="titulo-situacao-drive" className="space-y-3">
        <h2 id="titulo-situacao-drive" className="text-base font-semibold">
          Situação da pasta
        </h2>
        <ListaEstado linhas={linhas} />
        {situacao && (
          <p className="text-xs text-texto-suave">
            Pasta salva nos ajustes: {situacao.raizSalva ?? 'nenhuma'}.
          </p>
        )}
      </section>

      <section aria-labelledby="titulo-candidatas-drive" className="space-y-3">
        <h2 id="titulo-candidatas-drive" className="text-base font-semibold">
          Pastas candidatas encontradas
        </h2>
        {!situacao ? (
          <p className="text-sm text-texto-suave">Ainda não verificado.</p>
        ) : situacao.candidatas.length === 0 ? (
          <p className="text-sm text-texto-suave">Nenhuma pasta candidata foi encontrada.</p>
        ) : (
          <ul className="space-y-2">
            {situacao.candidatas.map((candidata, indice) => {
              const salvando = operacao === chaveAcaoDrive({ tipo: 'usarCandidata', indice });
              return (
                <li
                  key={candidata.caminho}
                  className="flex flex-wrap items-center gap-x-4 gap-y-2 rounded-lg border border-borda bg-superficie p-4"
                >
                  <div className="min-w-0 flex-1 basis-64">
                    <p className="break-all font-mono text-sm">{candidata.caminho}</p>
                    <p className={candidata.acessivel ? 'mt-1 text-sm text-ok' : 'mt-1 text-sm text-atencao'}>
                      {textoDetalheCandidata(candidata)}
                    </p>
                  </div>
                  {candidataEmUso(estado, candidata) ? (
                    <p data-em-uso tabIndex={-1} className="text-sm text-texto-suave">
                      Pasta em uso
                    </p>
                  ) : (
                    candidata.acessivel && (
                      <Botao
                        variante="fantasma"
                        data-usar-candidata
                        onClick={() => void executar({ tipo: 'usarCandidata', indice })}
                        disabled={!podeUsarCandidata(estado, candidata)}
                        aria-label={`Usar esta pasta: ${candidata.caminho}`}
                        aria-busy={salvando || undefined}
                      >
                        {icone(chaveAcaoDrive({ tipo: 'usarCandidata', indice }), FolderOpen)}
                        {salvando ? 'Salvando…' : 'Usar esta pasta'}
                      </Botao>
                    )
                  )}
                </li>
              );
            })}
          </ul>
        )}
        <p className="text-xs text-texto-suave">Para usar uma pasta fora da lista, escolha-a manualmente acima.</p>
      </section>

      <section aria-labelledby="titulo-sonda-drive" className="space-y-3 rounded-lg border border-borda bg-superficie p-4">
        <h2 id="titulo-sonda-drive" className="text-base font-semibold">
          Sonda ponta a ponta
        </h2>
        <EstadoIndicador estado={NIVEL_PARA_ESTADO[sondaVista.nivel]} rotulo={sondaVista.rotulo} />
        <p className="text-sm text-texto-suave">{sondaVista.detalhe}</p>
        <div className="flex flex-wrap items-center gap-3">
          <Botao
            onClick={() => void executar({ tipo: 'emitir' })}
            disabled={!podeEmitirSonda(estado)}
            aria-describedby={!podeEmitirSonda(estado) ? 'motivo-emitir-sonda' : undefined}
            aria-busy={operacao === 'emitir' || undefined}
          >
            <Send aria-hidden="true" className="size-4" />
            {operacao === 'emitir' ? 'Emitindo…' : 'Emitir pedido de sonda'}
          </Botao>
          <Botao
            variante="fantasma"
            onClick={() => void executar({ tipo: 'verificar' })}
            disabled={!podeVerificarSonda(estado)}
            aria-busy={operacao === 'verificar' || undefined}
          >
            <ShieldCheck aria-hidden="true" className="size-4" />
            {operacao === 'verificar' ? 'Verificando…' : 'Verificar resposta'}
          </Botao>
        </div>
        {!podeEmitirSonda(estado) && (
          <p id="motivo-emitir-sonda" className="text-xs text-texto-suave">
            {ocupado ? 'Aguarde a operação em curso terminar.' : (motivoRaiz ?? MENSAGEM_MOTIVO_EMITIR)}
          </p>
        )}
      </section>

      <section aria-labelledby="titulo-pastas-drive" className="space-y-3">
        <h2 id="titulo-pastas-drive" className="text-base font-semibold">
          Abrir pastas no Explorador
        </h2>
        <p className="text-xs text-texto-suave">
          {TEXTO_PASTAS_SO_EXISTENTES} {TEXTO_ESTADO_PASTAS}
        </p>
        {motivoRaiz && <p className="text-xs text-texto-suave">{motivoRaiz}</p>}
        <div className="grid gap-x-2 gap-y-3 md:grid-cols-2">
          {DESTINOS_PASTA_DRIVE.map((destino) => {
            const titulo = TITULOS_DESTINO_PASTA[destino];
            const chave = chaveAcaoDrive({ tipo: 'pasta', destino });
            const pasta = pastaApresentada(situacao?.pastas, destino);
            const idEstado = pasta ? `estado-pasta-${destino}` : undefined;
            return (
              <div key={destino} className="min-w-0 space-y-1">
                <Botao
                  variante="fantasma"
                  className="w-full justify-start"
                  onClick={() => void executar({ tipo: 'pasta', destino })}
                  disabled={!podeAbrirPasta(estado)}
                  aria-label={`Abrir pasta ${titulo} no Explorador de Arquivos`}
                  aria-describedby={idEstado}
                  aria-busy={operacao === chave || undefined}
                >
                  {icone(chave, FolderOpen)}
                  {titulo}
                </Botao>
                {pasta && (
                  <p id={idEstado} title={pasta.detalhe} className="px-1 text-xs text-texto-suave">
                    <EstadoIndicador estado={NIVEL_PARA_ESTADO[pasta.nivel]} rotulo={pasta.rotulo} className="text-xs" />
                    {pasta.mostrarDetalhe && !semConferencia && <span className="ml-2">{pasta.detalhe}</span>}
                  </p>
                )}
              </div>
            );
          })}
        </div>
      </section>
    </section>
  );
}
