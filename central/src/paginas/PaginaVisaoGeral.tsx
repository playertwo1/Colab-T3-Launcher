import { useCallback, useEffect, useReducer, useRef } from 'react';
import { ArrowRight, RefreshCw, ShieldCheck, Stethoscope } from 'lucide-react';
import { ErroAcao } from '../components/ErroAcao';
import { EstadoIndicador } from '../components/EstadoIndicador';
import { Botao } from '../components/ui/button';
import { consultarDiagnostico } from '../lib/diagnostico';
import { situacaoConsumo } from '../lib/consumo';
import { situacaoVm } from '../lib/controle-vm';
import { estadoSessao } from '../lib/sessao';
import { consultarMidia, consultarOpenCode } from '../lib/vm';
import { useNavegacao } from '../estado/navegacao';
import { procurarSituacaoDrive } from './estado-google-drive';
import {
  falhasPorCartao,
  introFalhasCartoes,
  leituraFalhou,
  leituraLida,
  LEITURAS_PENDENTES,
  montarItensVisaoGeral,
  reduzirVisaoGeral,
  TEXTO_NOTA_VISAO_GERAL,
  type FonteVisaoGeral,
  type ValorFonte,
} from './estado-visao-geral';

function mensagemDe(erro: unknown): string {
  return erro instanceof Error && erro.message.trim() !== ''
    ? erro.message
    : 'Não foi possível ler esta informação. Tente de novo.';
}

/**
 * Visão geral: um cartão por área, com o que já se sabe sobre cada uma. Abre lendo as fontes
 * baratas (situação, sessões gravadas, Drive, OpenCode, Mídia e diagnóstico). Nunca inicia VM
 * nem confere sessões no Colab.
 */
export function PaginaVisaoGeral() {
  const [leituras, despachar] = useReducer(reduzirVisaoGeral, LEITURAS_PENDENTES);
  const selecionar = useNavegacao((estado) => estado.selecionar);
  const iniciadoRef = useRef(false);

  const ler = useCallback(
    <F extends FonteVisaoGeral>(fonte: F, leitura: Promise<ValorFonte<F>>) => {
      leitura.then(
        (valor) => despachar(leituraLida(fonte, valor)),
        (erro: unknown) => despachar(leituraFalhou(fonte, mensagemDe(erro))),
      );
    },
    [],
  );

  const atualizar = useCallback(() => {
    despachar({ tipo: 'atualizar' });
    ler('vm', situacaoVm());
    ler('consumo', situacaoConsumo());
    ler('diagnostico', consultarDiagnostico());
    ler('sessao', estadoSessao());
    ler('drive', procurarSituacaoDrive());
    ler('openCode', consultarOpenCode());
    ler('midia', consultarMidia());
  }, [ler]);

  useEffect(() => {
    if (!iniciadoRef.current) {
      iniciadoRef.current = true;
      atualizar();
    }
  }, [atualizar]);

  const itens = montarItensVisaoGeral(leituras);
  const falhas = falhasPorCartao(leituras);
  const carregando = Object.values(leituras).some((leitura) => leitura.tipo === 'pendente');

  return (
    <section aria-labelledby="titulo-visao-geral" aria-busy={carregando || undefined} className="space-y-5">
      <header>
        <h1 id="titulo-visao-geral" className="text-2xl font-semibold">
          Visão geral
        </h1>
        <p className="mt-1 text-sm text-texto-suave">Resumo atual da VM Colab, consumo de unidades e dependências locais</p>
        <p className="mt-1 text-xs text-texto-suave">{TEXTO_NOTA_VISAO_GERAL}</p>
      </header>

      {falhas.length > 0 && (
        <ErroAcao
          titulo="Algumas informações não puderam ser lidas."
          mensagem={introFalhasCartoes(falhas.length)}
          itens={falhas}
          ocupado={carregando}
          onTentar={atualizar}
        />
      )}

      <div className="flex flex-wrap items-center gap-3">
        <Botao onClick={atualizar} disabled={carregando} aria-busy={carregando || undefined}>
          <RefreshCw aria-hidden="true" className="size-4" />
          {carregando ? 'Atualizando…' : 'Atualizar'}
        </Botao>
        <Botao variante="fantasma" onClick={() => selecionar('compatibilidade')}>
          <ShieldCheck aria-hidden="true" className="size-4" />
          Compatibilidade
        </Botao>
        <Botao variante="fantasma" onClick={() => selecionar('diagnostico')}>
          <Stethoscope aria-hidden="true" className="size-4" />
          Diagnóstico
        </Botao>
      </div>

      <ul className="grid gap-3 md:grid-cols-2">
        {itens.map((item) => (
          <li key={item.id} className="flex flex-col justify-between gap-3 rounded-lg border border-borda bg-superficie p-4">
            <div className="space-y-2">
              <h2 className="text-base font-semibold">{item.titulo}</h2>
              <EstadoIndicador estado={item.estado} />
              <p className="break-words text-sm text-texto-suave">{item.detalhe}</p>
            </div>
            <div>
              <Botao
                variante="fantasma"
                onClick={() => selecionar(item.pagina)}
                aria-label={`Abrir ${item.titulo}`}
              >
                Abrir
                <ArrowRight aria-hidden="true" className="size-4" />
              </Botao>
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}
