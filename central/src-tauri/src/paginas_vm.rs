//! Comandos `opencode_consultar` e `midia_consultar` (porte de `OpenCodeViewModel.cs`,
//! `MidiaViewModel.cs` e da leitura em `PaginaVmBase.cs`). Somente leitura.
//!
//! Estados `ausente`, `recente`, `semSinalRecente`, `encerrada` e `ilegivel` seguem o core
//! sem alteração. Campo ausente no `vm.json` vira `null`, nunca zero nem texto inventado.
//! O painel não sai como URL: a interface só recebe `painelDisponivel` e abre pelo comando
//! de link do Drive.

use std::collections::BTreeMap;
use std::path::Path;

use central_core::analisadores::sessoes::ValidadorUrlNotebook;
use central_core::drive::Relogio;
use central_core::drive::RelogioSistema;
use central_core::midia::{ler_relatorio, ProblemaMidia, ResultadoRelatorioMidia, TipoProblemaMidia};
use central_core::vm::{self, EstadoVm, LeituraEstadoVm, ModalidadeVm, SituacaoEstadoVm};
use chrono::TimeDelta;
use serde::Serialize;
use tauri::State;

use crate::comum::{AvisoDto, ErroComando, NivelItem};
use crate::consumo::VERSAO_CONTRATO;
use crate::drive::raiz_salva;
use crate::estado::{bloquear, EstadoApp};

const TEXTO_SEM_RAIZ: &str = "Pasta do Google Drive não configurada. Configure a raiz em Google Drive para acompanhar o estado da VM.";
const TEXTO_SEM_PROBLEMAS: &str = "Nenhum problema no último relatório.";
const TEXTO_SEM_RELATORIO: &str = "Sem relatório legível. Rode o inventário no notebook.";

/// Situação do `vm.json` como o core a classifica.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SituacaoVmDto {
    Ausente,
    Ilegivel,
    SemSinalRecente,
    Recente,
    Encerrada,
}

impl From<SituacaoEstadoVm> for SituacaoVmDto {
    fn from(situacao: SituacaoEstadoVm) -> Self {
        match situacao {
            SituacaoEstadoVm::Ausente => Self::Ausente,
            SituacaoEstadoVm::Ilegivel => Self::Ilegivel,
            SituacaoEstadoVm::SemSinalRecente => Self::SemSinalRecente,
            SituacaoEstadoVm::Recente => Self::Recente,
            SituacaoEstadoVm::Encerrada => Self::Encerrada,
        }
    }
}

/// Estado do `vm.json`. Campos de OpenCode e de Mídia aparecem só na modalidade certa.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoVmDto {
    pub situacao: SituacaoVmDto,
    /// Texto da situação, como o `FormatarSituacao` do WPF.
    pub situacao_texto: String,
    pub situacao_nivel: NivelItem,
    pub idade_segundos: Option<i64>,
    pub fase: Option<String>,
    pub modelo: Option<String>,
    pub contexto: Option<i32>,
    pub servicos: Option<BTreeMap<String, bool>>,
    pub item_atual: Option<String>,
    pub encoder: Option<String>,
    pub totais: Option<BTreeMap<String, i64>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TipoProblemaDto {
    Falha,
    Conflito,
    SaidaDanificada,
    SemLegendaPtBr,
}

impl From<TipoProblemaMidia> for TipoProblemaDto {
    fn from(tipo: TipoProblemaMidia) -> Self {
        match tipo {
            TipoProblemaMidia::Falha => Self::Falha,
            TipoProblemaMidia::Conflito => Self::Conflito,
            TipoProblemaMidia::SaidaDanificada => Self::SaidaDanificada,
            TipoProblemaMidia::SemLegendaPtBr => Self::SemLegendaPtBr,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProblemaMidiaDto {
    pub tipo: TipoProblemaDto,
    pub rotulo: String,
    pub titulo: String,
    pub detalhe: String,
    pub origem: Option<String>,
    pub destino: Option<String>,
}

/// Totais e problemas de `_relatorio.json` + `_conversao.jsonl`. Totais `null` = fonte não lida.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelatorioMidiaDto {
    pub relatorio_existe: bool,
    pub relatorio_ilegivel: bool,
    pub conversao_existe: bool,
    pub conversao_ilegivel: bool,
    pub total_convertidos: Option<usize>,
    pub total_falhas: Option<usize>,
    pub total_sem_legenda_pt_br: Option<usize>,
    pub total_conflitos: Option<usize>,
    pub economia_bytes: Option<i64>,
    pub quantidade_com_economia: usize,
    pub linhas_ilegiveis: usize,
    /// Texto das linhas ignoradas, como o WPF (`null` quando não há nenhuma).
    pub linhas_ilegiveis_texto: Option<String>,
    pub texto_sem_problemas: String,
    pub problemas: Vec<ProblemaMidiaDto>,
    pub avisos: Vec<String>,
}

/// Resposta comum às duas páginas. `relatorio` só vem na Mídia; `painelDisponivel` só no OpenCode.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RespostaVmDto {
    pub versao_contrato: u8,
    pub raiz_configurada: bool,
    pub notebook_disponivel: bool,
    pub painel_disponivel: bool,
    pub aviso: Option<AvisoDto>,
    pub estado: Option<EstadoVmDto>,
    pub relatorio: Option<RelatorioMidiaDto>,
}

// ---------------------------------------------------------------------------------------------
// Funções puras.
// ---------------------------------------------------------------------------------------------

/// Texto e nível da situação, como o `FormatarSituacao` do WPF.
pub fn texto_situacao(situacao: SituacaoEstadoVm, idade: Option<TimeDelta>) -> (String, NivelItem) {
    let sufixo = idade
        .map(|d| format!(" ({})", formatar_idade(d.num_seconds())))
        .unwrap_or_default();
    match situacao {
        SituacaoEstadoVm::Recente => (format!("Sinal recente{sufixo}"), NivelItem::Ok),
        SituacaoEstadoVm::SemSinalRecente => (
            format!("Sem sinal recente{sufixo} — a VM pode ter caído ou o Drive pode estar atrasado"),
            NivelItem::Atencao,
        ),
        SituacaoEstadoVm::Encerrada => (format!("Encerrada{sufixo}"), NivelItem::Desconhecido),
        SituacaoEstadoVm::Ilegivel => ("Estado ilegível no Drive".to_owned(), NivelItem::Erro),
        SituacaoEstadoVm::Ausente => ("Nenhuma sessão registrada".to_owned(), NivelItem::Desconhecido),
    }
}

/// Idade em "há X s/min/h/d", como `FormatarIdade` do WPF.
pub fn formatar_idade(segundos: i64) -> String {
    if segundos < 60 {
        return format!("há {} s", segundos.max(0));
    }
    let minutos = segundos / 60;
    if minutos < 60 {
        return format!("há {minutos} min");
    }
    let horas = minutos / 60;
    if horas < 24 {
        return format!("há {horas} h");
    }
    format!("há {} d", horas / 24)
}

/// Aviso da página para cada situação (`Aviso` do `AplicarLeitura` do WPF).
pub fn aviso_da_situacao(leitura: &LeituraEstadoVm) -> Option<AvisoDto> {
    let nivel = match leitura.situacao {
        SituacaoEstadoVm::Recente => return None,
        SituacaoEstadoVm::SemSinalRecente => NivelItem::Atencao,
        SituacaoEstadoVm::Ilegivel => NivelItem::Erro,
        SituacaoEstadoVm::Encerrada | SituacaoEstadoVm::Ausente => NivelItem::Desconhecido,
    };
    Some(AvisoDto::new(nivel, leitura.mensagem.clone()))
}

fn montar_estado(leitura: &LeituraEstadoVm, modalidade: ModalidadeVm) -> EstadoVmDto {
    let (texto, nivel) = texto_situacao(leitura.situacao, leitura.idade);
    let estado: Option<&EstadoVm> = leitura.estado.as_ref();
    let midia = modalidade == ModalidadeVm::Midia;
    EstadoVmDto {
        situacao: leitura.situacao.into(),
        situacao_texto: texto,
        situacao_nivel: nivel,
        idade_segundos: leitura.idade.map(|d| d.num_seconds()),
        fase: estado.and_then(|e| e.fase.clone()),
        modelo: estado.and_then(|e| e.modelo.clone()),
        contexto: estado.and_then(|e| e.contexto),
        servicos: if midia { None } else { estado.and_then(|e| e.servicos.clone()) },
        item_atual: if midia { estado.and_then(|e| e.item_atual.clone()) } else { None },
        encoder: if midia { estado.and_then(|e| e.encoder.clone()) } else { None },
        totais: if midia { estado.and_then(|e| e.totais.clone()) } else { None },
    }
}

/// Número no formato pt-BR com ponto como separador de milhar (ex.: 1.234).
pub fn formatar_inteiro_ptbr(numero: usize) -> String {
    let digitos = numero.to_string();
    let mut saida = String::new();
    for (indice, digito) in digitos.chars().enumerate() {
        if indice > 0 && (digitos.len() - indice).is_multiple_of(3) {
            saida.push('.');
        }
        saida.push(digito);
    }
    saida
}

/// Texto das linhas ignoradas em `_conversao.jsonl` (mesmas frases do WPF).
pub fn texto_linhas_ilegiveis(linhas: usize) -> Option<String> {
    match linhas {
        0 => None,
        1 => Some("1 linha truncada ou ilegível ignorada em _conversao.jsonl.".to_owned()),
        n => Some(format!(
            "{} linhas truncadas ou ilegíveis ignoradas em _conversao.jsonl.",
            formatar_inteiro_ptbr(n)
        )),
    }
}

pub fn montar_relatorio(resultado: &ResultadoRelatorioMidia) -> RelatorioMidiaDto {
    RelatorioMidiaDto {
        relatorio_existe: resultado.relatorio_existe,
        relatorio_ilegivel: resultado.relatorio_ilegivel,
        conversao_existe: resultado.conversao_existe,
        conversao_ilegivel: resultado.conversao_ilegivel,
        total_convertidos: resultado.total_convertidos,
        total_falhas: resultado.total_falhas,
        total_sem_legenda_pt_br: resultado.total_sem_legenda_pt_br,
        total_conflitos: resultado.total_conflitos,
        economia_bytes: resultado.economia_bytes,
        quantidade_com_economia: resultado.quantidade_com_economia,
        linhas_ilegiveis: resultado.linhas_ilegiveis,
        linhas_ilegiveis_texto: texto_linhas_ilegiveis(resultado.linhas_ilegiveis),
        texto_sem_problemas: if resultado.relatorio_existe && !resultado.relatorio_ilegivel {
            TEXTO_SEM_PROBLEMAS.to_owned()
        } else {
            TEXTO_SEM_RELATORIO.to_owned()
        },
        problemas: resultado.problemas.iter().map(montar_problema).collect(),
        avisos: resultado.avisos.clone(),
    }
}

fn montar_problema(problema: &ProblemaMidia) -> ProblemaMidiaDto {
    ProblemaMidiaDto {
        tipo: problema.tipo.into(),
        rotulo: problema.tipo.rotulo().to_owned(),
        titulo: problema.titulo.clone(),
        detalhe: problema.detalhe.clone(),
        origem: problema.origem.clone(),
        destino: problema.destino.clone(),
    }
}

/// Resposta sem raiz: nada é lido e a interface mostra "Desconhecido".
fn resposta_sem_raiz(notebook_disponivel: bool) -> RespostaVmDto {
    RespostaVmDto {
        versao_contrato: VERSAO_CONTRATO,
        raiz_configurada: false,
        notebook_disponivel,
        painel_disponivel: false,
        aviso: Some(AvisoDto::new(NivelItem::Atencao, TEXTO_SEM_RAIZ)),
        estado: None,
        relatorio: None,
    }
}

fn notebook_disponivel(entrada: Option<&str>) -> bool {
    ValidadorUrlNotebook::validar(entrada.unwrap_or("")).valido
}

fn painel_disponivel(leitura: &LeituraEstadoVm) -> bool {
    leitura.situacao == SituacaoEstadoVm::Recente
        && leitura
            .estado
            .as_ref()
            .and_then(|estado| estado.painel_validado())
            .is_some()
}

// ---------------------------------------------------------------------------------------------
// Comandos.
// ---------------------------------------------------------------------------------------------

async fn ler_vm(
    raiz: String,
    modalidade: ModalidadeVm,
) -> Result<LeituraEstadoVm, ErroComando> {
    tauri::async_runtime::spawn_blocking(move || {
        vm::ler(Path::new(&raiz), modalidade, &RelogioSistema as &dyn Relogio)
    })
    .await
    .map_err(|_| ErroComando::falha("Falha interna ao ler o estado da VM."))
}

/// Estado da VM do OpenCode, lido de `opencode-glimmer-colab/logs/vm.json`.
#[tauri::command]
pub async fn opencode_consultar(estado: State<'_, EstadoApp>) -> Result<RespostaVmDto, ErroComando> {
    let notebook = bloquear(&estado.compartilhado.ajustes).notebook_opencode.clone();
    let disponivel = notebook_disponivel(notebook.as_deref());
    let Some(raiz) = raiz_salva(&estado) else {
        return Ok(resposta_sem_raiz(disponivel));
    };

    let leitura = ler_vm(raiz, ModalidadeVm::OpenCode).await?;
    Ok(RespostaVmDto {
        versao_contrato: VERSAO_CONTRATO,
        raiz_configurada: true,
        notebook_disponivel: disponivel,
        painel_disponivel: painel_disponivel(&leitura),
        aviso: aviso_da_situacao(&leitura),
        estado: Some(montar_estado(&leitura, ModalidadeVm::OpenCode)),
        relatorio: None,
    })
}

/// Estado da VM de mídia e o relatório de conversão, lidos do Drive (somente leitura).
#[tauri::command]
pub async fn midia_consultar(estado: State<'_, EstadoApp>) -> Result<RespostaVmDto, ErroComando> {
    let notebook = bloquear(&estado.compartilhado.ajustes).notebook_midia.clone();
    let disponivel = notebook_disponivel(notebook.as_deref());
    let Some(raiz) = raiz_salva(&estado) else {
        return Ok(resposta_sem_raiz(disponivel));
    };

    let leitura = ler_vm(raiz.clone(), ModalidadeVm::Midia).await?;
    let token = estado.encerramento.child_token();
    let relatorio = tauri::async_runtime::spawn_blocking(move || ler_relatorio(&raiz, &token))
        .await
        .map_err(|_| ErroComando::falha("Falha interna ao ler o relatório de mídia."))?
        .map_err(|_| ErroComando::cancelado())?;

    Ok(RespostaVmDto {
        versao_contrato: VERSAO_CONTRATO,
        raiz_configurada: true,
        notebook_disponivel: disponivel,
        painel_disponivel: false,
        aviso: aviso_da_situacao(&leitura),
        estado: Some(montar_estado(&leitura, ModalidadeVm::Midia)),
        relatorio: Some(montar_relatorio(&relatorio)),
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    use chrono::{TimeZone, Utc};
    use tempfile::TempDir;

    #[test]
    fn idade_segue_o_formato_do_wpf() {
        assert_eq!(formatar_idade(0), "há 0 s");
        assert_eq!(formatar_idade(-5), "há 0 s");
        assert_eq!(formatar_idade(59), "há 59 s");
        assert_eq!(formatar_idade(60), "há 1 min");
        assert_eq!(formatar_idade(3599), "há 59 min");
        assert_eq!(formatar_idade(3600), "há 1 h");
        assert_eq!(formatar_idade(86_400), "há 1 d");
    }

    #[test]
    fn texto_da_situacao_e_o_nivel_seguem_o_wpf() {
        let (texto, nivel) = texto_situacao(SituacaoEstadoVm::Recente, Some(TimeDelta::seconds(90)));
        assert_eq!(texto, "Sinal recente (há 1 min)");
        assert_eq!(nivel, NivelItem::Ok);

        let (texto, nivel) = texto_situacao(SituacaoEstadoVm::Ilegivel, None);
        assert_eq!(texto, "Estado ilegível no Drive");
        assert_eq!(nivel, NivelItem::Erro);

        let (texto, nivel) = texto_situacao(SituacaoEstadoVm::Ausente, None);
        assert_eq!(texto, "Nenhuma sessão registrada");
        assert_eq!(nivel, NivelItem::Desconhecido);

        let (texto, _) = texto_situacao(SituacaoEstadoVm::SemSinalRecente, Some(TimeDelta::minutes(20)));
        assert!(texto.starts_with("Sem sinal recente (há 20 min)"));
    }

    #[test]
    fn linhas_ilegiveis_usam_as_frases_do_wpf() {
        assert_eq!(texto_linhas_ilegiveis(0), None);
        assert_eq!(
            texto_linhas_ilegiveis(1).as_deref(),
            Some("1 linha truncada ou ilegível ignorada em _conversao.jsonl.")
        );
        assert_eq!(
            texto_linhas_ilegiveis(1234).as_deref(),
            Some("1.234 linhas truncadas ou ilegíveis ignoradas em _conversao.jsonl.")
        );
    }

    #[test]
    fn formatacao_de_milhar_ptbr() {
        assert_eq!(formatar_inteiro_ptbr(7), "7");
        assert_eq!(formatar_inteiro_ptbr(999), "999");
        assert_eq!(formatar_inteiro_ptbr(1000), "1.000");
        assert_eq!(formatar_inteiro_ptbr(1_234_567), "1.234.567");
    }

    #[test]
    fn aviso_so_aparece_fora_de_sinal_recente() {
        let leitura = |situacao| LeituraEstadoVm {
            situacao,
            estado: None,
            idade: None,
            mensagem: "msg".to_owned(),
        };

        assert!(aviso_da_situacao(&leitura(SituacaoEstadoVm::Recente)).is_none());
        assert_eq!(
            aviso_da_situacao(&leitura(SituacaoEstadoVm::SemSinalRecente)).unwrap().nivel,
            NivelItem::Atencao
        );
        assert_eq!(
            aviso_da_situacao(&leitura(SituacaoEstadoVm::Ilegivel)).unwrap().nivel,
            NivelItem::Erro
        );
        assert_eq!(
            aviso_da_situacao(&leitura(SituacaoEstadoVm::Encerrada)).unwrap().nivel,
            NivelItem::Desconhecido
        );
    }

    fn gravar_vm(raiz: &Path, modalidade: ModalidadeVm, json: &str) {
        let caminho = vm::caminho_vm(raiz, modalidade);
        std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
        std::fs::write(caminho, json).unwrap();
    }

    #[test]
    fn campos_ausentes_viram_nulos_e_nao_zero() {
        let pasta = TempDir::new().unwrap();
        let agora = Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap();
        let json = format!(
            r#"{{"modo":"midia","geracao_id":"g","atualizacao_utc":"{}","fase":"convertendo","item_atual":"a.mkv","totais":{{"fila":3}}}}"#,
            agora.format("%Y-%m-%dT%H:%M:%SZ")
        );
        gravar_vm(pasta.path(), ModalidadeVm::Midia, &json);
        let leitura = vm::ler(pasta.path(), ModalidadeVm::Midia, &FixoAgora(agora));

        let dto = montar_estado(&leitura, ModalidadeVm::Midia);

        assert_eq!(dto.situacao, SituacaoVmDto::Recente);
        assert_eq!(dto.item_atual.as_deref(), Some("a.mkv"));
        assert_eq!(dto.totais.as_ref().unwrap()["fila"], 3);
        assert_eq!(dto.encoder, None);
        assert_eq!(dto.contexto, None);
        assert_eq!(dto.servicos, None, "serviços são do OpenCode");
    }

    struct FixoAgora(chrono::DateTime<Utc>);

    impl Relogio for FixoAgora {
        fn agora_utc(&self) -> chrono::DateTime<Utc> {
            self.0
        }
    }

    #[test]
    fn ausente_e_ilegivel_chegam_como_estao() {
        let pasta = TempDir::new().unwrap();
        let agora = RelogioSistema;

        let ausente = vm::ler(pasta.path(), ModalidadeVm::OpenCode, &agora);
        let dto = montar_estado(&ausente, ModalidadeVm::OpenCode);
        assert_eq!(dto.situacao, SituacaoVmDto::Ausente);
        assert_eq!(dto.fase, None);
        assert_eq!(dto.idade_segundos, None);

        gravar_vm(pasta.path(), ModalidadeVm::OpenCode, "{\"modo\":");
        let ilegivel = vm::ler(pasta.path(), ModalidadeVm::OpenCode, &agora);
        let dto = montar_estado(&ilegivel, ModalidadeVm::OpenCode);
        assert_eq!(dto.situacao, SituacaoVmDto::Ilegivel);
        assert_eq!(dto.situacao_nivel, NivelItem::Erro);
    }

    #[test]
    fn relatorio_sem_arquivos_marca_fontes_como_ausentes() {
        let pasta = TempDir::new().unwrap();
        let token = tokio_util::sync::CancellationToken::new();
        let resultado = ler_relatorio(&pasta.path().to_string_lossy(), &token).unwrap();

        let dto = montar_relatorio(&resultado);

        assert!(!dto.relatorio_existe);
        assert_eq!(dto.total_convertidos, None);
        assert_eq!(dto.linhas_ilegiveis_texto, None);
        assert_eq!(dto.texto_sem_problemas, TEXTO_SEM_RELATORIO);
        assert!(dto.problemas.is_empty());
    }

    #[test]
    fn dto_da_vm_serializa_em_camel_case() {
        let resposta = resposta_sem_raiz(false);

        let json = serde_json::to_value(&resposta).unwrap();

        assert_eq!(json["versaoContrato"], 1);
        assert_eq!(json["raizConfigurada"], false);
        assert_eq!(json["notebookDisponivel"], false);
        assert_eq!(json["aviso"]["nivel"], "atencao");
        assert!(json["estado"].is_null());
        assert!(json["relatorio"].is_null());
    }

    #[test]
    fn situacao_vm_serializa_com_os_nomes_do_core() {
        let json = serde_json::to_value(SituacaoVmDto::from(SituacaoEstadoVm::SemSinalRecente)).unwrap();
        assert_eq!(json, "semSinalRecente");
        let json = serde_json::to_value(SituacaoVmDto::from(SituacaoEstadoVm::Ilegivel)).unwrap();
        assert_eq!(json, "ilegivel");
    }

    #[test]
    fn problema_de_midia_traz_rotulo_do_core() {
        let problema = ProblemaMidia {
            tipo: TipoProblemaMidia::SemLegendaPtBr,
            titulo: "Filme".to_owned(),
            detalhe: "sem legenda".to_owned(),
            origem: None,
            destino: Some("x.mkv".to_owned()),
        };

        let dto = montar_problema(&problema);

        assert_eq!(dto.rotulo, "Sem legenda pt-BR");
        assert_eq!(dto.tipo, TipoProblemaDto::SemLegendaPtBr);
    }

    #[test]
    fn notebook_so_e_disponivel_com_url_valida() {
        assert!(notebook_disponivel(Some("https://colab.research.google.com/drive/1AbCdEfGhIjKlMnOpQrStU")));
        assert!(!notebook_disponivel(Some("https://exemplo.com/x")));
        assert!(!notebook_disponivel(None));
    }
}
