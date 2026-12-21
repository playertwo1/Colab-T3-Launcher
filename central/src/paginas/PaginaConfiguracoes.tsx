import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { CircleDot, LoaderCircle, Save } from 'lucide-react';
import { Aviso, type NivelAviso } from '../components/Aviso';
import { Botao } from '../components/ui/button';
import { carregarAjustes, ErroSalvarAjustes, salvarAjustes } from '../lib/ajustes';
import { ErroComando } from '../lib/comando';
import { ContratoInvalidoError } from '../lib/validacao';
import type { CampoAjuste, EntradaAjustes, RespostaAjustes } from '../lib/contratos-ajustes';
import { usePreferenciaAltoContraste, usePreferenciaMovimentoReduzido } from '../lib/preferencias';
import { cn } from '../lib/utils';
import { formularioDe, temAlteracaoPendente } from './estado-configuracoes';

type Situacao =
  | { tipo: 'carregando' }
  | { tipo: 'erro'; mensagem: string }
  | { tipo: 'pronto'; resposta: RespostaAjustes };

type Erros = Partial<Record<CampoAjuste, string>>;

const CLASSE_CAMPO =
  'mt-1 w-full rounded-md border border-borda bg-fundo px-3 py-2 text-sm text-texto placeholder:text-texto-suave';

const CAMPOS_ORDEM: CampoAjuste[] = [
  'notebookOpencode',
  'notebookMidia',
  'saldoMinimo',
  'taxaHorariaMaxima',
  'intervaloConsultaSegundos',
];

function mensagemDe(erro: unknown, padrao: string): string {
  if (erro instanceof ErroComando || erro instanceof ContratoInvalidoError) {
    return erro.message;
  }
  return padrao;
}

interface PropsCampoTexto {
  id: string;
  rotulo: string;
  valor: string;
  onChange: (valor: string) => void;
  dica: string;
  erro?: string;
  inputMode?: 'text' | 'decimal' | 'numeric';
  referencia: (elemento: HTMLInputElement | null) => void;
}

function CampoTexto({ id, rotulo, valor, onChange, dica, erro, inputMode = 'text', referencia }: PropsCampoTexto) {
  const idDica = `${id}-dica`;
  const idErro = `${id}-erro`;
  return (
    <div>
      <label htmlFor={id} className="block text-sm text-texto">
        {rotulo}
      </label>
      <input
        ref={referencia}
        id={id}
        type="text"
        value={valor}
        inputMode={inputMode}
        autoComplete="off"
        spellCheck={false}
        onChange={(evento) => onChange(evento.target.value)}
        aria-invalid={erro ? true : undefined}
        aria-describedby={erro ? `${idDica} ${idErro}` : idDica}
        className={cn(CLASSE_CAMPO, erro && 'border-erro')}
      />
      <p id={idDica} className="mt-1 text-xs text-texto-suave">
        {dica}
      </p>
      {erro && (
        <p id={idErro} className="mt-1 text-xs font-medium text-erro">
          {erro}
        </p>
      )}
    </div>
  );
}

/** Tela de Configurações: porte da `ConfiguracoesViewModel` do WPF, validação no Rust. */
export function PaginaConfiguracoes() {
  const [situacao, setSituacao] = useState<Situacao>({ tipo: 'carregando' });
  const [formulario, setFormulario] = useState<EntradaAjustes | null>(null);
  const [erros, setErros] = useState<Erros>({});
  const [salvando, setSalvando] = useState(false);
  const [status, setStatus] = useState<{ nivel: NivelAviso; texto: string; papel: 'alert' | 'status' } | null>(null);
  const campos = useRef<Partial<Record<CampoAjuste, HTMLInputElement | null>>>({});
  const movimentoReduzido = usePreferenciaMovimentoReduzido();
  const altoContraste = usePreferenciaAltoContraste();

  const carregar = useCallback(async () => {
    setSituacao({ tipo: 'carregando' });
    try {
      const resposta = await carregarAjustes();
      setFormulario(formularioDe(resposta.ajustes));
      setSituacao({ tipo: 'pronto', resposta });
    } catch (erro: unknown) {
      setSituacao({
        tipo: 'erro',
        mensagem: mensagemDe(erro, 'Não foi possível carregar as configurações. Tente de novo.'),
      });
    }
  }, []);

  useEffect(() => {
    void carregar();
  }, [carregar]);

  function alterar(campo: keyof EntradaAjustes, valor: string | boolean) {
    setFormulario((atual) => (atual ? { ...atual, [campo]: valor } : atual));
    // "Configurações salvas." deixa de valer assim que a pessoa mexe de novo.
    setStatus((atual) => (atual?.nivel === 'ok' ? null : atual));
    setErros((atuais) => {
      if (!(campo in atuais)) {
        return atuais;
      }
      const proximos = { ...atuais };
      delete proximos[campo as CampoAjuste];
      return proximos;
    });
  }

  async function salvar(evento: FormEvent<HTMLFormElement>) {
    evento.preventDefault();
    if (formulario === null || salvando) {
      return;
    }
    setSalvando(true);
    setStatus(null);
    setErros({});
    try {
      const resposta = await salvarAjustes(formulario);
      setFormulario(formularioDe(resposta.ajustes));
      setSituacao({ tipo: 'pronto', resposta });
      setStatus({ nivel: 'ok', texto: 'Configurações salvas.', papel: 'status' });
    } catch (erro: unknown) {
      if (erro instanceof ErroSalvarAjustes) {
        const { codigo, mensagem, campos: camposInvalidos } = erro.erro;
        setErros(camposInvalidos);
        const texto =
          codigo === 'validacao'
            ? mensagem
            : `${mensagem}${codigo === 'campoSensivel' ? ' Nada foi gravado.' : ' Os valores digitados foram mantidos.'}`;
        setStatus({ nivel: 'erro', texto, papel: 'alert' });
        const primeiroInvalido = CAMPOS_ORDEM.find((campo) => camposInvalidos[campo] !== undefined);
        if (primeiroInvalido) {
          campos.current[primeiroInvalido]?.focus();
        }
      } else {
        // Erro de comando ou resposta fora do contrato: o que foi digitado continua na tela.
        setStatus({
          nivel: 'erro',
          texto: `${mensagemDe(erro, 'Não foi possível salvar.')} Os valores digitados foram mantidos.`,
          papel: 'alert',
        });
      }
    } finally {
      setSalvando(false);
    }
  }

  const pendente =
    situacao.tipo === 'pronto' && formulario !== null && temAlteracaoPendente(formulario, situacao.resposta.ajustes);

  return (
    <section aria-labelledby="titulo-configuracoes" className="space-y-5">
      <header>
        <h1 id="titulo-configuracoes" className="text-2xl font-semibold">
          Configurações
        </h1>
        <p className="mt-1 text-sm text-texto-suave">
          Notebooks, alertas de consumo e preferências locais do aplicativo
        </p>
      </header>

      {situacao.tipo === 'carregando' && (
        <div role="status" aria-live="polite" className="flex items-center gap-3 rounded-lg border border-borda bg-superficie p-4 text-sm">
          <LoaderCircle aria-hidden="true" className="size-5 motion-safe:animate-spin text-andamento" />
          <span>Carregando configurações…</span>
        </div>
      )}

      {situacao.tipo === 'erro' && (
        <div role="alert" className="space-y-3 rounded-lg border border-erro/60 bg-superficie p-4">
          <p className="font-medium text-erro">Não foi possível carregar as configurações.</p>
          <p className="text-sm text-texto-suave">{situacao.mensagem}</p>
          <Botao variante="fantasma" onClick={() => void carregar()}>
            Tentar de novo
          </Botao>
        </div>
      )}

      {situacao.tipo === 'pronto' && formulario !== null && (
        <form onSubmit={(evento) => void salvar(evento)} noValidate aria-label="Configurações da Central" className="space-y-5">
          {situacao.resposta.avisoLeitura && <Aviso nivel="atencao">{situacao.resposta.avisoLeitura}</Aviso>}

          {status && (
            <Aviso nivel={status.nivel} papel={status.papel}>
              {status.texto}
            </Aviso>
          )}

          <fieldset className="rounded-lg border border-borda bg-superficie p-4">
            <legend className="px-1 text-base font-semibold">Notebooks do Colab</legend>
            <div className="mt-2 space-y-4">
              <CampoTexto
                id="notebook-opencode"
                rotulo="Notebook OpenCode (URL do Colab/Drive ou ID do arquivo)"
                valor={formulario.notebookOpencode}
                onChange={(valor) => alterar('notebookOpencode', valor)}
                dica="Deixe vazio para não usar um notebook OpenCode."
                erro={erros.notebookOpencode}
                referencia={(elemento) => {
                  campos.current.notebookOpencode = elemento;
                }}
              />
              <CampoTexto
                id="notebook-midia"
                rotulo="Notebook Mídia AV1 (URL do Colab/Drive ou ID do arquivo)"
                valor={formulario.notebookMidia}
                onChange={(valor) => alterar('notebookMidia', valor)}
                dica="Deixe vazio para não usar um notebook de mídia AV1."
                erro={erros.notebookMidia}
                referencia={(elemento) => {
                  campos.current.notebookMidia = elemento;
                }}
              />
            </div>
          </fieldset>

          <fieldset className="rounded-lg border border-borda bg-superficie p-4">
            <legend className="px-1 text-base font-semibold">Alertas de consumo e consulta</legend>
            <div className="mt-2 space-y-4">
              <label className="flex items-center gap-3 text-sm">
                <input
                  type="checkbox"
                  checked={formulario.alertasAtivos}
                  onChange={(evento) => alterar('alertasAtivos', evento.target.checked)}
                  className="size-4 accent-destaque"
                />
                <span>Alertas de consumo ligados (apenas avisam, nunca encerram a VM)</span>
              </label>

              <div className="grid gap-4 md:grid-cols-3">
                <CampoTexto
                  id="saldo-minimo"
                  rotulo="Saldo mínimo (UC)"
                  valor={formulario.saldoMinimo}
                  onChange={(valor) => alterar('saldoMinimo', valor)}
                  dica="Vazio desativa o alerta."
                  inputMode="decimal"
                  erro={erros.saldoMinimo}
                  referencia={(elemento) => {
                    campos.current.saldoMinimo = elemento;
                  }}
                />
                <CampoTexto
                  id="taxa-maxima"
                  rotulo="Taxa máxima (UC/h)"
                  valor={formulario.taxaHorariaMaxima}
                  onChange={(valor) => alterar('taxaHorariaMaxima', valor)}
                  dica="Vazio desativa o alerta."
                  inputMode="decimal"
                  erro={erros.taxaHorariaMaxima}
                  referencia={(elemento) => {
                    campos.current.taxaHorariaMaxima = elemento;
                  }}
                />
                <CampoTexto
                  id="intervalo-consulta"
                  rotulo="Intervalo de consulta (s)"
                  valor={formulario.intervaloConsultaSegundos}
                  onChange={(valor) => alterar('intervaloConsultaSegundos', valor)}
                  dica="Mínimo de 5 segundos."
                  inputMode="numeric"
                  erro={erros.intervaloConsultaSegundos}
                  referencia={(elemento) => {
                    campos.current.intervaloConsultaSegundos = elemento;
                  }}
                />
              </div>

              <p className="text-xs text-texto-suave">
                Use vírgula para decimais (pt-BR). Deixe saldo mínimo ou taxa máxima em branco para não alertar.
              </p>
            </div>
          </fieldset>

          <section aria-labelledby="titulo-preferencias" className="rounded-lg border border-borda bg-superficie p-4">
            <h2 id="titulo-preferencias" className="text-base font-semibold">
              Preferências e caminhos locais
            </h2>
            <dl className="mt-3 grid gap-3 text-sm">
              <div>
                <dt className="font-medium">Tema e alto contraste</dt>
                <dd className="text-texto-suave">
                  {altoContraste
                    ? 'Alto contraste ativo (seguindo o Windows).'
                    : 'Tema escuro padrão. Com o alto contraste do Windows ativo, a Central segue as cores do sistema.'}
                </dd>
              </div>
              <div>
                <dt className="font-medium">Animações e movimento</dt>
                <dd className="text-texto-suave">
                  {movimentoReduzido
                    ? 'Movimento reduzido ativo (animações desabilitadas).'
                    : 'Animações habilitadas (seguindo o Windows).'}
                </dd>
              </div>
              <div>
                <dt className="font-medium">Histórico de consumo</dt>
                <dd className="break-all text-texto-suave">{situacao.resposta.caminhoHistoricoConsumo}</dd>
              </div>
              <div>
                <dt className="font-medium">Arquivo de ajustes</dt>
                <dd className="break-all text-texto-suave">{situacao.resposta.caminhoAjustes}</dd>
              </div>
            </dl>
            <p className="mt-3 text-xs text-texto-suave">
              Alertas apenas avisam e nunca encerram a VM.
            </p>
          </section>

          <div className="barra-fixa sticky -bottom-6 z-10 -mx-6 flex items-center justify-end gap-4 border-t border-borda bg-fundo px-6 py-3">
            <p role="status" aria-live="polite" className="flex items-center gap-2 text-sm text-atencao">
              {pendente && (
                <>
                  <CircleDot aria-hidden="true" className="size-4 shrink-0" />
                  <span>Alterações não salvas</span>
                </>
              )}
            </p>
            <Botao type="submit" disabled={salvando} aria-busy={salvando || undefined}>
              {salvando ? (
                <LoaderCircle aria-hidden="true" className="size-4 motion-safe:animate-spin" />
              ) : (
                <Save aria-hidden="true" className="size-4" />
              )}
              {salvando ? 'Salvando…' : 'Salvar configurações'}
            </Botao>
          </div>
        </form>
      )}
    </section>
  );
}
