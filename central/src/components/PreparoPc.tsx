import { useReducer, useRef } from 'react';
import { Hand, RefreshCw } from 'lucide-react';
import { carregarAjustes } from '../lib/ajustes';
import { consultarDiagnostico } from '../lib/diagnostico';
import { procurarDrive } from '../lib/drive';
import { useNavegacao } from '../estado/navegacao';
import {
  ESTADO_INICIAL_PREPARO,
  falhasDoPreparo,
  paraLeitura,
  passosDoPreparo,
  reduzirPreparo,
  type PassoPreparo,
} from '../paginas/estado-preparo';
import { ErroAcao } from './ErroAcao';
import { EstadoIndicador } from './EstadoIndicador';
import { Botao } from './ui/button';

function Passo({ passo }: { passo: PassoPreparo }) {
  const irPara = useNavegacao((navegacao) => navegacao.selecionar);
  const { titulo, instrucao, medida, confira, pagina } = passo;
  return (
    <li className="py-4 pl-1">
      <h3 className="text-base font-semibold">{titulo}</h3>
      <p className="mt-1 max-w-prose text-sm text-texto-suave">{instrucao}</p>
      {medida && (
        <div className="mt-2">
          <EstadoIndicador estado={medida.estado} rotulo={medida.rotulo} />
          {medida.detalhe && <p className="mt-1 break-words text-xs text-texto-suave">{medida.detalhe}</p>}
        </div>
      )}
      {confira && (
        <p className="mt-2 flex items-start gap-1.5 text-sm">
          <Hand aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-texto-suave" />
          <span>
            <span className="font-medium">Confira você:</span> {confira}
          </span>
        </p>
      )}
      {pagina && (
        <Botao variante="fantasma" className="mt-3" onClick={() => irPara(pagina.slug)}>
          {pagina.rotulo}
        </Botao>
      )}
    </li>
  );
}

/**
 * Assistente "Preparar este PC": guia da primeira configuração, recolhido por padrão. As leituras só
 * rodam pelo botão, porque o diagnóstico abre vários processos.
 */
export function PreparoPc() {
  const [estado, despachar] = useReducer(reduzirPreparo, ESTADO_INICIAL_PREPARO);
  // Trava síncrona: dois cliques antes do re-render não disparam duas verificações.
  const ocupadoRef = useRef(false);
  const ocupado = estado.tipo === 'verificando';

  const verificar = async () => {
    if (ocupadoRef.current) {
      return;
    }
    ocupadoRef.current = true;
    despachar({ tipo: 'iniciou' });
    const [diagnostico, drive, ajustes] = await Promise.allSettled([
      consultarDiagnostico(),
      procurarDrive(),
      carregarAjustes(),
    ]);
    ocupadoRef.current = false;
    despachar({
      tipo: 'terminou',
      leituras: { diagnostico: paraLeitura(diagnostico), drive: paraLeitura(drive), ajustes: paraLeitura(ajustes) },
    });
  };

  const passos = passosDoPreparo(estado);
  const falhas = falhasDoPreparo(estado);
  const grupos = [
    { id: 'preparo-obrigatorios', rotulo: 'Obrigatórios', itens: passos.filter((p) => !p.opcional), inicio: 1 },
    {
      id: 'preparo-opcionais',
      rotulo: 'Opcionais',
      itens: passos.filter((p) => p.opcional),
      inicio: passos.filter((p) => !p.opcional).length + 1,
    },
  ];

  return (
    <details className="border-y border-borda py-3">
      <summary className="cursor-pointer">
        <h2 className="inline text-lg font-semibold">Preparar este PC</h2>
      </summary>

      <div className="mt-3 space-y-5">
        <p className="max-w-prose text-sm text-texto-suave">
          Passos da primeira configuração. A verificação só lê; o que a Central não consegue medir aparece como
          "Confira você".
        </p>
        <Botao variante="fantasma" disabled={ocupado} aria-busy={ocupado || undefined} onClick={() => void verificar()}>
          <RefreshCw aria-hidden="true" className="size-4" />
          {ocupado ? 'Verificando…' : estado.tipo === 'verificado' ? 'Verificar de novo' : 'Verificar este PC'}
        </Botao>
        <p role="status" className="sr-only">
          {ocupado ? 'Verificando este PC…' : estado.tipo === 'verificado' ? 'Verificação terminada.' : ''}
        </p>

        {falhas.length > 0 && (
          <ErroAcao
            titulo="Parte da verificação falhou."
            mensagem=""
            itens={falhas}
            ocupado={ocupado}
            onTentar={() => void verificar()}
          />
        )}

        {grupos.map((grupo) => (
          <div key={grupo.id}>
            <p id={grupo.id} className="text-sm font-semibold">
              {grupo.rotulo}
            </p>
            <ol
              aria-labelledby={grupo.id}
              start={grupo.inicio}
              className="mt-1 list-decimal divide-y divide-borda border-t border-borda pl-5"
            >
              {grupo.itens.map((passo) => (
                <Passo key={passo.id} passo={passo} />
              ))}
            </ol>
          </div>
        ))}
      </div>
    </details>
  );
}
