//! Exportação do diagnóstico em texto (porte de `DiagnosticoViewModel.ExportarDiagnostico`
//! e `GerarTextoExportacao` do WPF).
//!
//! O relatório sai da última verificação guardada no Rust: a interface não manda texto nem
//! caminho. O local de gravação é escolhido no diálogo do próprio Rust; cancelar não grava nada.

use chrono::{DateTime, Utc};
use central_core::arquivo::gravar_texto;
use central_core::diagnostico::{ConsultaDiagnostico, Verificacao};
use central_core::registro_falhas::mascarar_tokens_longos;
use central_core::EstadoItem;
use regex::{NoExpand, Regex};
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::estado::{bloquear, EstadoApp};

/// Versão do contrato da resposta de `diagnostico_exportar`.
const VERSAO_CONTRATO: u8 = 1;
const TITULO_DIALOGO: &str = "Exportar diagnóstico";
const MENSAGEM_SEM_VERIFICACAO: &str =
    "Faça uma verificação antes de exportar o diagnóstico.";
const MENSAGEM_LOCAL_INVALIDO: &str = "O local escolhido não é um arquivo válido.";

/// Resultado de uma exportação feita. Cancelar não devolve nada (`null` na interface).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportacaoDiagnosticoDto {
    pub versao_contrato: u8,
    /// Só o nome do arquivo: o caminho completo fica no diálogo, não na tela.
    pub nome_arquivo: String,
}

/// Dados da máquina que o relatório mascara (`Environment.UserName` e a pasta de perfil no WPF).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mascaras {
    pub perfil: Option<String>,
    pub usuario: Option<String>,
}

impl Mascaras {
    /// Lê o perfil e o usuário do ambiente, como o WPF faz com o `Environment`.
    pub fn do_sistema() -> Self {
        Self {
            perfil: std::env::var("USERPROFILE").ok(),
            usuario: std::env::var("USERNAME").ok(),
        }
    }
}

/// Nome sugerido no diálogo: `diagnostico-central-colab-{yyyyMMdd-HHmmss}.txt`, em UTC.
pub fn nome_padrao(agora: DateTime<Utc>) -> String {
    format!("diagnostico-central-colab-{}.txt", agora.format("%Y%m%d-%H%M%S"))
}

/// Texto do relatório, com as mesmas linhas e a mesma ordem do WPF (fim de linha `\r\n`).
pub fn montar_relatorio(
    consulta: &ConsultaDiagnostico,
    agora: DateTime<Utc>,
    mascaras: &Mascaras,
) -> String {
    let mut linhas = vec![
        "Central Colab - Diagnóstico".to_string(),
        format!("Versão: {}", env!("CARGO_PKG_VERSION")),
        format!("Windows: {}", descricao_sistema()),
        format!("Data UTC: {}", agora.format("%Y-%m-%dT%H:%M:%SZ")),
        String::new(),
        "Itens:".to_string(),
    ];
    linhas.extend(
        consulta
            .itens
            .iter()
            .map(|item| linha_item(item, mascaras)),
    );
    let mut texto = linhas.join("\r\n");
    texto.push_str("\r\n");
    texto
}

/// Uma linha do relatório: `- {título} [{estado}]: {detalhe}`. Título e detalhe são mascarados.
fn linha_item(item: &Verificacao, mascaras: &Mascaras) -> String {
    let titulo = if item.opcional {
        format!("{} (opcional)", item.titulo)
    } else {
        item.titulo.clone()
    };
    let detalhe = match item.como_resolver.as_deref() {
        Some(como) if item.estado != EstadoItem::Ok && !como.trim().is_empty() => {
            format!("{} O que fazer: {como}", item.detalhe)
        }
        _ => item.detalhe.clone(),
    };
    format!(
        "- {} [{}]: {}",
        sanitizar_texto(&titulo, mascaras),
        nome_estado(item.estado),
        sanitizar_texto(&detalhe, mascaras),
    )
}

/// Nome de estado igual ao `ItemEstado.ObterNomeEstado` do WPF.
fn nome_estado(estado: EstadoItem) -> &'static str {
    match estado {
        EstadoItem::Ok => "Concluído",
        EstadoItem::Atencao => "Atenção",
        EstadoItem::Erro => "Erro",
        EstadoItem::Andamento => "Em andamento",
        EstadoItem::Desconhecido => "Ainda não verificado",
    }
}

/// Mesma ordem do `SanitizarTexto` do WPF: perfil, URL do Tailscale, e-mail, token longo, usuário.
pub fn sanitizar_texto(texto: &str, mascaras: &Mascaras) -> String {
    let mut resultado = texto.to_string();

    if let Some(perfil) = mascaras.perfil.as_deref().filter(|p| !p.trim().is_empty()) {
        let normalizado = perfil.trim_end_matches(['\\', '/']);
        let com_barra = normalizado.replace('\\', "/");
        resultado = substituir_sem_caixa(&resultado, normalizado, "%USERPROFILE%");
        if com_barra != normalizado {
            resultado = substituir_sem_caixa(&resultado, &com_barra, "%USERPROFILE%");
        }
    }

    resultado = regex_fixa(r"(?i)https://[a-zA-Z0-9.-]+\.ts\.net(?::\d+)?(?:/[^\s]*)?")
        .replace_all(&resultado, NoExpand("<painel-ts.net>"))
        .into_owned();
    resultado = regex_fixa(r"[a-zA-Z0-9._%+\-]+@[a-zA-Z0-9.\-]+\.[a-zA-Z]{2,}")
        .replace_all(&resultado, NoExpand("<email>"))
        .into_owned();
    resultado = mascarar_tokens_longos(&resultado);

    if let Some(usuario) = mascaras.usuario.as_deref().filter(|u| !u.trim().is_empty()) {
        let padrao = format!(r"(?i)\b{}\b", regex::escape(usuario));
        resultado = regex_fixa(&padrao)
            .replace_all(&resultado, NoExpand("<usuário>"))
            .into_owned();
    }

    resultado
}

fn substituir_sem_caixa(texto: &str, de: &str, para: &str) -> String {
    regex_fixa(&format!("(?i){}", regex::escape(de)))
        .replace_all(texto, NoExpand(para))
        .into_owned()
}

/// Padrões fixos do código: se algum não compilar, é erro de programação, não de entrada.
fn regex_fixa(padrao: &str) -> Regex {
    Regex::new(padrao).expect("padrão de máscara fixo do código")
}

/// Descrição do Windows para o cabeçalho. O WPF usa `RuntimeInformation.OSDescription`; aqui a
/// versão exata do sistema não é lida, só a arquitetura.
fn descricao_sistema() -> String {
    format!("Windows {}", std::env::consts::ARCH)
}

/// A verificação guardada no Rust. Sem nenhuma, a exportação é recusada com mensagem clara.
pub fn exigir_verificacao(
    guardada: Option<&ConsultaDiagnostico>,
) -> Result<&ConsultaDiagnostico, String> {
    guardada.ok_or_else(|| MENSAGEM_SEM_VERIFICACAO.to_string())
}

/// Abre o diálogo de salvar, grava o relatório da última verificação e devolve o nome do arquivo.
/// Cancelar devolve `null` e não grava nada.
#[tauri::command]
pub async fn diagnostico_exportar(
    app: AppHandle,
    estado: State<'_, EstadoApp>,
) -> Result<Option<ExportacaoDiagnosticoDto>, String> {
    let texto = {
        let guardada = bloquear(&estado.ultimo_diagnostico);
        let consulta = exigir_verificacao(guardada.as_ref())?;
        montar_relatorio(consulta, Utc::now(), &Mascaras::do_sistema())
    };
    let nome_sugerido = nome_padrao(Utc::now());

    let gravado = tauri::async_runtime::spawn_blocking(move || -> Result<Option<String>, String> {
        let escolhido = app
            .dialog()
            .file()
            .set_title(TITULO_DIALOGO)
            .set_file_name(nome_sugerido)
            .add_filter("Arquivo de texto (*.txt)", &["txt"])
            .blocking_save_file();
        let Some(escolhido) = escolhido else {
            return Ok(None);
        };
        let caminho = escolhido
            .into_path()
            .map_err(|_| MENSAGEM_LOCAL_INVALIDO.to_string())?;
        gravar_texto(&caminho, &texto)
            .map_err(|erro| format!("Não foi possível salvar o diagnóstico: {erro}."))?;
        Ok(Some(
            caminho
                .file_name()
                .map(|nome| nome.to_string_lossy().into_owned())
                .unwrap_or_default(),
        ))
    })
    .await
    .map_err(|_| "Não foi possível concluir a exportação do diagnóstico.".to_string())??;

    Ok(gravado.map(|nome_arquivo| ExportacaoDiagnosticoDto {
        versao_contrato: VERSAO_CONTRATO,
        nome_arquivo,
    }))
}

#[cfg(test)]
mod testes {
    use super::*;
    use chrono::TimeZone;

    fn instante() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 20, 17, 45, 0).single().expect("data válida")
    }

    fn mascaras() -> Mascaras {
        Mascaras {
            perfil: Some(r"C:\Users\rafael".to_string()),
            usuario: Some("rafael".to_string()),
        }
    }

    fn item(
        titulo: &str,
        estado: EstadoItem,
        detalhe: &str,
        como: Option<&str>,
        opcional: bool,
    ) -> Verificacao {
        Verificacao {
            id: titulo.to_lowercase(),
            titulo: titulo.to_string(),
            estado,
            detalhe: detalhe.to_string(),
            medido: true,
            opcional,
            como_resolver: como.map(str::to_string),
        }
    }

    #[test]
    fn nome_padrao_segue_o_formato_do_wpf_em_utc() {
        assert_eq!(
            nome_padrao(instante()),
            "diagnostico-central-colab-20261220-174500.txt"
        );
    }

    #[test]
    fn sanitizar_mascara_perfil_usuario_email_painel_e_token() {
        let texto = r"Pasta C:\Users\rafael\Drive e usuario rafael, email rafael@exemplo.com, painel https://vm-colab.tail1234.ts.net:8443/chat, token abcdefghij1234567890XYZ";

        let limpo = sanitizar_texto(texto, &mascaras());

        assert!(limpo.contains(r"%USERPROFILE%\Drive"), "{limpo}");
        assert!(limpo.contains("<usuário>"), "{limpo}");
        assert!(limpo.contains("<email>"), "{limpo}");
        assert!(limpo.contains("<painel-ts.net>"), "{limpo}");
        assert!(limpo.contains("<token>"), "{limpo}");
        assert!(!limpo.to_lowercase().contains(r"c:\users\rafael"), "{limpo}");
        assert!(!limpo.contains("rafael@exemplo.com"), "{limpo}");
        assert!(!limpo.contains("tail1234"), "{limpo}");
        assert!(!limpo.contains("abcdefghij1234567890XYZ"), "{limpo}");
    }

    #[test]
    fn perfil_com_barra_normal_tambem_e_mascarado() {
        let mascaras = Mascaras {
            perfil: Some("C:/Users/rafael/".to_string()),
            usuario: None,
        };

        let limpo = sanitizar_texto("Drive em C:/Users/rafael/Drive", &mascaras);

        assert_eq!(limpo, "Drive em %USERPROFILE%/Drive");
    }

    #[test]
    fn relatorio_tem_cabecalho_data_e_itens_com_estado_e_opcional() {
        let consulta = ConsultaDiagnostico {
            versao_contrato: 1,
            itens: vec![
                item("WSL", EstadoItem::Ok, "Instalado.", None, false),
                item(
                    "Tailscale",
                    EstadoItem::Atencao,
                    "Não instalado.",
                    Some("Instale o Tailscale."),
                    true,
                ),
            ],
        };

        let texto = montar_relatorio(&consulta, instante(), &mascaras());

        assert!(texto.starts_with("Central Colab - Diagnóstico\r\n"), "{texto}");
        assert!(texto.contains("\r\nVersão: "), "{texto}");
        assert!(texto.contains("\r\nWindows: "), "{texto}");
        assert!(texto.contains("\r\nData UTC: 2026-12-20T17:45:00Z\r\n"), "{texto}");
        assert!(texto.contains("\r\nItens:\r\n- WSL [Concluído]: Instalado.\r\n"), "{texto}");
        assert!(
            texto.contains(
                "- Tailscale (opcional) [Atenção]: Não instalado. O que fazer: Instale o Tailscale.\r\n"
            ),
            "{texto}"
        );
        assert!(texto.ends_with("\r\n"), "{texto}");
    }

    #[test]
    fn item_ok_nao_recebe_o_que_fazer_e_estado_nao_verificado_tem_nome_proprio() {
        let consulta = ConsultaDiagnostico {
            versao_contrato: 1,
            itens: vec![
                item("OpenCode", EstadoItem::Ok, "Pronto.", Some("nada"), false),
                item("colab", EstadoItem::Desconhecido, "Sem resposta.", None, false),
            ],
        };

        let texto = montar_relatorio(&consulta, instante(), &mascaras());

        assert!(texto.contains("- OpenCode [Concluído]: Pronto.\r\n"), "{texto}");
        assert!(texto.contains("- colab [Ainda não verificado]: Sem resposta.\r\n"), "{texto}");
    }

    #[test]
    fn relatorio_mascara_titulo_e_detalhe_dos_itens() {
        let consulta = ConsultaDiagnostico {
            versao_contrato: 1,
            itens: vec![item(
                "Google Drive",
                EstadoItem::Erro,
                r"Pasta C:\Users\rafael\Meu Drive",
                None,
                false,
            )],
        };

        let texto = montar_relatorio(&consulta, instante(), &mascaras());

        assert!(texto.contains(r"- Google Drive [Erro]: Pasta %USERPROFILE%\Meu Drive"), "{texto}");
    }

    #[test]
    fn exportar_sem_verificacao_feita_recusa_com_mensagem_clara() {
        let erro = exigir_verificacao(None).expect_err("sem verificação não exporta");

        assert_eq!(erro, MENSAGEM_SEM_VERIFICACAO);
    }

    #[test]
    fn exportar_com_verificacao_guardada_usa_a_consulta() {
        let consulta = ConsultaDiagnostico { versao_contrato: 1, itens: Vec::new() };

        let escolhida = exigir_verificacao(Some(&consulta)).expect("há verificação");

        assert_eq!(escolhida, &consulta);
    }
}
