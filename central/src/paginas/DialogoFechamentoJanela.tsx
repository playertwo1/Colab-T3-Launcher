import { useEffect, useReducer, useRef } from 'react';
import { ErroAcao } from '../components/ErroAcao';
import { Dialogo } from '../components/Dialogo';
import { Aviso } from '../components/Aviso';
import { useNavegacao } from '../estado/navegacao';
import { decidirFechamento, ouvirPedidosDeFechamento } from '../lib/janela';
import type { DecisaoFechamento } from '../lib/contratos-janela';
import { nivelDaFaixa } from './apresentacao-aviso';
import {
  decisaoDeEsc,
  ESTADO_INICIAL_FECHAMENTO,
  MENSAGEM_PEDIDO_GENERICO,
  reduzirFechamento,
  TEXTO_MANTER_CONSOME,
  TITULO_DIALOGO_FECHAMENTO,
  instrucaoAposResultado,
} from './estado-fechamento';

const MENSAGEM_DECISAO = 'Não foi possível concluir o fechamento da janela.';

/**
 * Diálogo de fechamento, montado no App (sempre presente). Quando o Rust pede uma decisão, mostra
 * "Voltar", "Manter sessão ligada" ou "Encerrar VM e verificar". Fechar a janela nunca para a VM
 * sozinho: só a decisão de encerrar pede a parada.
 */
export function DialogoFechamentoJanela() {
  const [estado, despachar] = useReducer(reduzirFechamento, ESTADO_INICIAL_FECHAMENTO);
  const selecionar = useNavegacao((navegacao) => navegacao.selecionar);
  // Trava síncrona: dois cliques antes do re-render não mandam duas decisões.
  const ocupadoRef = useRef(false);

  const decidir = async (decisao: DecisaoFechamento) => {
    if (ocupadoRef.current) {
      return;
    }
    ocupadoRef.current = true;
    despachar({ tipo: 'decidindo', decisao });
    try {
      const resultado = await decidirFechamento(decisao);
      const instrucao = instrucaoAposResultado(resultado);
      despachar({ tipo: 'decidiu', resultado });
      if (instrucao.tipo === 'mostrarFalha' && instrucao.irPara !== null) {
        selecionar(instrucao.irPara);
      }
    } catch (erro: unknown) {
      despachar({
        tipo: 'erro',
        mensagem: erro instanceof Error && erro.message.trim() !== '' ? erro.message : MENSAGEM_DECISAO,
        decisao,
      });
    } finally {
      ocupadoRef.current = false;
      despachar({ tipo: 'terminou' });
    }
  };

  // Assina o pedido do Rust enquanto a Central estiver aberta e remove a assinatura ao desmontar.
  useEffect(() => {
    let ativo = true;
    const inscricao = ouvirPedidosDeFechamento(
      (pedido) => {
        if (ativo) {
          despachar({ tipo: 'pedido', pedido });
        }
      },
      () => {
        if (ativo) {
          despachar({
            tipo: 'pedido',
            pedido: { motivo: 'sessaoAtiva', mensagem: MENSAGEM_PEDIDO_GENERICO },
          });
        }
      },
    );
    return () => {
      ativo = false;
      void inscricao.then((remover) => remover()).catch(() => undefined);
    };
  }, []);

  const { pedido, decidindo, erro, resultado } = estado;
  const aberto = pedido !== null || resultado !== null;
  const ocupado = decidindo !== null;

  if (resultado !== null) {
    return (
      <Dialogo
        aberto
        titulo={resultado.titulo}
        descricao={
          resultado.aviso ? (
            <Aviso nivel={nivelDaFaixa(resultado.aviso.nivel)}>{resultado.aviso.texto}</Aviso>
          ) : (
            'O encerramento da VM não pôde ser confirmado. A janela permanecerá aberta para que você acompanhe o estado.'
          )
        }
        acoes={[{ rotulo: 'Fechar aviso', onAcionar: () => despachar({ tipo: 'fechar' }) }]}
        aoFechar={() => despachar({ tipo: 'fechar' })}
      />
    );
  }

  return (
    <Dialogo
      aberto={aberto}
      titulo={TITULO_DIALOGO_FECHAMENTO}
      descricao={
        <div className="space-y-3">
          <p>{pedido?.mensagem ?? ''}</p>
          <p className="font-medium text-texto">{TEXTO_MANTER_CONSOME}</p>
          {erro && (
            <ErroAcao
              titulo="Não foi possível aplicar a escolha."
              mensagem={erro.mensagem}
              ocupado={ocupado}
              onTentar={() => void decidir(erro.decisao)}
            />
          )}
        </div>
      }
      ocupado={ocupado}
      acoes={[
        { rotulo: 'Voltar', variante: 'fantasma', cancelar: true, onAcionar: () => void decidir('voltar') },
        { rotulo: 'Manter sessão ligada', variante: 'fantasma', onAcionar: () => void decidir('manterLigada') },
        { rotulo: 'Encerrar VM e verificar', onAcionar: () => void decidir('encerrarEVerificar') },
      ]}
      aoFechar={() => {
        const decisao = decisaoDeEsc(estado);
        if (decisao !== null) {
          void decidir(decisao);
        }
      }}
    />
  );
}

