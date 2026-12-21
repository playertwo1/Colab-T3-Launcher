import { useCallback, useEffect, useRef, useState } from 'react';
import { Download, LoaderCircle, RefreshCw } from 'lucide-react';
import { Aviso } from '../components/Aviso';
import { EstadoIndicador } from '../components/EstadoIndicador';
import { Botao } from '../components/ui/button';
import { consultarDiagnostico, exportarDiagnostico } from '../lib/diagnostico';
import type { ConsultaDiagnostico, VerificacaoDiagnostico } from '../lib/contratos';
import {
  podeExportarDiagnostico,
  ROTULO_VERIFICAR_DE_NOVO,
  rotuloExportarDiagnostico,
  TEXTO_DEPOIS_DE_CORRIGIR,
  textoExportado,
  type SituacaoExportacao,
} from './estado-diagnostico';

type Situacao =
  | { tipo: 'carregando' }
  | { tipo: 'erro'; mensagem: string }
  | { tipo: 'pronto'; consulta: ConsultaDiagnostico };

function mensagemDe(erro: unknown): string {
  if (erro instanceof Error && erro.message.trim() !== '') {
    return erro.message;
  }
  return 'Erro desconhecido ao consultar o diagnóstico.';
}

function mensagemDeExportacao(erro: unknown): string {
  if (erro instanceof Error && erro.message.trim() !== '') {
    return erro.message;
  }
  return 'Não foi possível exportar o diagnóstico. Tente de novo.';
}

function ItemDiagnostico({ item }: { item: VerificacaoDiagnostico }) {
  const indisponivel = !item.medido && item.estado === 'desconhecido';
  return (
    <li className="rounded-lg border border-borda bg-superficie p-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="text-base font-semibold">{item.titulo}</h2>
        <div className="flex items-center gap-3">
          {item.opcional && (
            <span className="rounded border border-borda px-2 py-0.5 text-xs text-texto-suave">Opcional</span>
          )}
          <EstadoIndicador estado={item.estado} rotulo={indisponivel ? 'Indisponível nesta consulta' : undefined} />
        </div>
      </div>
      <p className="mt-2 text-sm text-texto-suave">{item.detalhe}</p>
      {!item.medido && (
        <p className="mt-1 text-xs text-texto-suave">
          Não medido: a sonda não obteve resposta do sistema. Não há valor a exibir.
        </p>
      )}
      {item.comoResolver && (
        <p className="mt-2 text-sm">
          <span className="font-medium">O que fazer:</span> {item.comoResolver}
        </p>
      )}
    </li>
  );
}

function resumoDe(consulta: ConsultaDiagnostico): string {
  const total = consulta.itens.length;
  const concluidos = consulta.itens.filter((item) => item.estado === 'ok').length;
  const obrigatoriosComProblema = consulta.itens.filter((item) => !item.opcional && item.estado !== 'ok').length;
  const alerta =
    obrigatoriosComProblema === 0
      ? 'Nenhum item obrigatório com problema.'
      : `${obrigatoriosComProblema} ${obrigatoriosComProblema === 1 ? 'item obrigatório com problema' : 'itens obrigatórios com problema'}.`;
  return `Verificação concluída: ${concluidos} de ${total} itens concluídos. ${alerta}`;
}

/** Diagnóstico de dependências locais: consulta real ao sistema por meio do Rust. Somente leitura. */
export function PaginaDiagnostico() {
  const [situacao, setSituacao] = useState<Situacao>({ tipo: 'carregando' });
  const [exportando, setExportando] = useState(false);
  const [exportacao, setExportacao] = useState<SituacaoExportacao>({ tipo: 'nenhuma' });
  // Trava síncrona: dois cliques antes do re-render não abrem dois diálogos.
  const exportandoRef = useRef(false);

  const consultar = useCallback(async () => {
    setSituacao({ tipo: 'carregando' });
    try {
      const consulta = await consultarDiagnostico();
      setSituacao({ tipo: 'pronto', consulta });
    } catch (erro: unknown) {
      setSituacao({ tipo: 'erro', mensagem: mensagemDe(erro) });
    }
  }, []);

  useEffect(() => {
    void consultar();
  }, [consultar]);

  const verificacaoConcluida = situacao.tipo === 'pronto';
  const podeExportar = podeExportarDiagnostico(verificacaoConcluida, exportando);

  // Cancelar o diálogo devolve `null`: não é erro e não mostra aviso.
  const exportar = useCallback(async () => {
    if (exportandoRef.current) {
      return;
    }
    exportandoRef.current = true;
    setExportando(true);
    setExportacao({ tipo: 'nenhuma' });
    try {
      const resultado = await exportarDiagnostico();
      if (resultado) {
        setExportacao({ tipo: 'exportado', nomeArquivo: resultado.nomeArquivo });
      }
    } catch (erro: unknown) {
      setExportacao({ tipo: 'erro', mensagem: mensagemDeExportacao(erro) });
    } finally {
      exportandoRef.current = false;
      setExportando(false);
    }
  }, []);

  return (
    <section aria-labelledby="titulo-diagnostico" className="space-y-5">
      <header>
        <h1 id="titulo-diagnostico" className="text-2xl font-semibold">
          Diagnóstico
        </h1>
        <p className="mt-1 text-sm text-texto-suave">
          Confere WSL, Ubuntu, colab, Google Drive, Tailscale, OpenCode e PowerShell 7 neste computador. Somente leitura.
        </p>
      </header>

      <div className="flex flex-wrap items-center gap-3">
        <Botao
          variante="fantasma"
          disabled={!podeExportar}
          aria-busy={exportando || undefined}
          aria-describedby="ajuda-exportar-diagnostico"
          onClick={() => void exportar()}
        >
          <Download aria-hidden="true" className="size-4" />
          {rotuloExportarDiagnostico(exportando)}
        </Botao>
        <p id="ajuda-exportar-diagnostico" className="text-xs text-texto-suave">
          {verificacaoConcluida
            ? 'Grava a última verificação em um arquivo .txt, com dados pessoais mascarados.'
            : 'Conclua uma verificação para liberar a exportação.'}
        </p>
      </div>

      {exportacao.tipo === 'exportado' && <Aviso nivel="ok">{textoExportado(exportacao.nomeArquivo)}</Aviso>}
      {exportacao.tipo === 'erro' && (
        <Aviso nivel="erro" papel="alert">
          {exportacao.mensagem}
        </Aviso>
      )}

      {situacao.tipo === 'carregando' && (
        <div role="status" aria-live="polite" className="flex items-center gap-3 rounded-lg border border-borda bg-superficie p-4 text-sm">
          <LoaderCircle aria-hidden="true" className="size-5 animate-spin text-andamento" />
          <span>Verificando dependências locais…</span>
        </div>
      )}

      {situacao.tipo === 'erro' && (
        <div role="alert" className="space-y-3 rounded-lg border border-erro/60 bg-superficie p-4">
          <p className="font-medium text-erro">Não foi possível concluir o diagnóstico.</p>
          <p className="text-sm text-texto-suave">{situacao.mensagem}</p>
          <Botao variante="fantasma" onClick={() => void consultar()}>
            <RefreshCw aria-hidden="true" className="size-4" />
            {ROTULO_VERIFICAR_DE_NOVO}
          </Botao>
        </div>
      )}

      {situacao.tipo === 'pronto' && (
        <>
          <div className="flex flex-wrap items-center justify-between gap-3">
            <p role="status" className="text-sm text-texto-suave">
              {resumoDe(situacao.consulta)}
            </p>
            <Botao variante="fantasma" onClick={() => void consultar()}>
              <RefreshCw aria-hidden="true" className="size-4" />
              {ROTULO_VERIFICAR_DE_NOVO}
            </Botao>
          </div>
          <ul className="space-y-3" aria-label="Itens verificados">
            {situacao.consulta.itens.map((item) => (
              <ItemDiagnostico key={item.id} item={item} />
            ))}
          </ul>
          {situacao.consulta.itens.some((item) => item.estado !== 'ok') && (
            <p className="text-sm text-texto-suave">{TEXTO_DEPOIS_DE_CORRIGIR}</p>
          )}
        </>
      )}
    </section>
  );
}
