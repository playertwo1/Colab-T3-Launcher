//! Estado das VMs lido de `vm.json` (porte de `src/CentralColab.Core/Vm/EstadoVm.cs`).
//!
//! O notebook grava `vm.json` no Drive a cada ~60 s. O app só lê. Campos ausentes ficam
//! `None` (desconhecidos, não zero). O painel só é aceito como HTTPS na rede Tailscale.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, FixedOffset, TimeDelta, Utc};
use serde::{Deserialize, Serialize};

use crate::drive::{texto_sem_bom, Relogio};

/// Modalidade de VM. Cada uma tem sua própria pasta de `vm.json` no Drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalidadeVm {
    OpenCode,
    Midia,
}

/// Conteúdo de `vm.json`. Nomes de campo iguais aos do notebook (snake_case).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EstadoVm {
    pub modo: Option<String>,
    pub geracao_id: Option<String>,
    pub inicio_utc: Option<DateTime<FixedOffset>>,
    pub atualizacao_utc: Option<DateTime<FixedOffset>>,
    pub fase: Option<String>,
    pub contexto: Option<i32>,
    pub modelo: Option<String>,
    pub servicos: Option<BTreeMap<String, bool>>,
    pub painel_url: Option<String>,
    pub item_atual: Option<String>,
    pub encoder: Option<String>,
    pub totais: Option<BTreeMap<String, i64>>,
}

impl EstadoVm {
    pub fn encerrada(&self) -> bool {
        self.fase.as_deref() == Some("encerrado")
    }

    /// URL do painel só se for `https://…ts.net` (porta 443, sem usuário e senha).
    /// O arquivo fica no Drive e pode ter sido alterado, por isso a checagem é aqui.
    /// Devolve a string original, sem normalizar como `Uri` faria no C#.
    pub fn painel_validado(&self) -> Option<&str> {
        self.painel_url
            .as_deref()
            .filter(|url| painel_https_tailscale(url))
    }
}

/// Situação do estado da VM vista pelo app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SituacaoEstadoVm {
    /// Nunca houve uma sessão desta modalidade nesta pasta.
    Ausente,
    Ilegivel,
    /// O último sinal é antigo: a VM pode ter caído ou o Drive pode estar atrasado.
    SemSinalRecente,
    Recente,
    Encerrada,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeituraEstadoVm {
    pub situacao: SituacaoEstadoVm,
    pub estado: Option<EstadoVm>,
    pub idade: Option<TimeDelta>,
    pub mensagem: String,
}

/// O notebook renova a cada 60 s; a folga de 5 min cobre o atraso normal do Drive.
pub fn idade_maxima_recente() -> TimeDelta {
    TimeDelta::minutes(5)
}

/// Caminho de `vm.json` da modalidade, sob a raiz do Drive.
pub fn caminho_vm(raiz_drive: &Path, modalidade: ModalidadeVm) -> PathBuf {
    match modalidade {
        ModalidadeVm::OpenCode => raiz_drive
            .join("opencode-glimmer-colab")
            .join("logs")
            .join("vm.json"),
        ModalidadeVm::Midia => raiz_drive.join("midia-av1").join("estado").join("vm.json"),
    }
}

/// Lê e classifica o `vm.json` da modalidade. Nunca lança erro: problemas viram `Ilegivel`.
pub fn ler(raiz_drive: &Path, modalidade: ModalidadeVm, relogio: &dyn Relogio) -> LeituraEstadoVm {
    let caminho = caminho_vm(raiz_drive, modalidade);
    if !caminho.is_file() {
        return LeituraEstadoVm {
            situacao: SituacaoEstadoVm::Ausente,
            estado: None,
            idade: None,
            mensagem: "Nenhuma sessão registrada ainda.".to_owned(),
        };
    }

    let ilegivel = || LeituraEstadoVm {
        situacao: SituacaoEstadoVm::Ilegivel,
        estado: None,
        idade: None,
        mensagem: "Não consegui ler o estado da VM no Drive.".to_owned(),
    };
    let incompleto = || LeituraEstadoVm {
        situacao: SituacaoEstadoVm::Ilegivel,
        estado: None,
        idade: None,
        mensagem: "O estado da VM no Drive está incompleto.".to_owned(),
    };

    let estado = match fs::read(&caminho) {
        Ok(bytes) => match serde_json::from_str::<Option<EstadoVm>>(&texto_sem_bom(&bytes)) {
            Ok(estado) => estado,
            Err(_) => return ilegivel(),
        },
        Err(_) => return ilegivel(),
    };

    let modo_esperado = match modalidade {
        ModalidadeVm::OpenCode => "opencode",
        ModalidadeVm::Midia => "midia",
    };
    let Some(estado) = estado else {
        return incompleto();
    };
    let atualizacao = match estado.atualizacao_utc {
        Some(atualizacao)
            if estado.modo.as_deref() == Some(modo_esperado)
                && estado
                    .geracao_id
                    .as_deref()
                    .is_some_and(|g| !g.trim().is_empty()) =>
        {
            atualizacao
        }
        _ => return incompleto(),
    };

    let mut idade = relogio.agora_utc() - atualizacao.with_timezone(&Utc);
    if idade < TimeDelta::zero() {
        idade = TimeDelta::zero();
    }

    if estado.encerrada() {
        return LeituraEstadoVm {
            situacao: SituacaoEstadoVm::Encerrada,
            estado: Some(estado),
            idade: Some(idade),
            mensagem: "O notebook informou que salvou e encerrou.".to_owned(),
        };
    }

    if idade <= idade_maxima_recente() {
        LeituraEstadoVm {
            situacao: SituacaoEstadoVm::Recente,
            estado: Some(estado),
            idade: Some(idade),
            mensagem: "A VM deu sinal recentemente.".to_owned(),
        }
    } else {
        LeituraEstadoVm {
            situacao: SituacaoEstadoVm::SemSinalRecente,
            estado: Some(estado),
            idade: Some(idade),
            mensagem: "Sem sinal recente: a VM pode ter caído ou o Drive pode estar atrasado."
                .to_owned(),
        }
    }
}

/// Aceita só `https://` com host terminando em `.ts.net`, porta padrão, sem usuário e senha.
/// Sem a crate `url`: a regra é simples o bastante para conferir à mão.
fn painel_https_tailscale(url: &str) -> bool {
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Some(prefixo) = url.get(..8) else {
        return false;
    };
    if !prefixo.eq_ignore_ascii_case("https://") {
        return false;
    }
    let resto = &url[8..];

    let fim_autoridade = resto.find(['/', '?', '#', '\\']).unwrap_or(resto.len());
    let autoridade = &resto[..fim_autoridade];
    if autoridade.contains('@') || autoridade.contains('[') {
        return false;
    }

    let (host, porta) = match autoridade.rsplit_once(':') {
        Some((host, porta)) => (host, Some(porta)),
        None => (autoridade, None),
    };
    if porta.is_some_and(|p| p != "443") {
        return false;
    }

    let host = host.to_ascii_lowercase();
    const SUFIXO: &str = ".ts.net";
    host.len() > SUFIXO.len()
        && host.ends_with(SUFIXO)
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::drive::testes_comuns::RelogioFalso;
    use chrono::{Duration, TimeZone};
    use tempfile::TempDir;

    fn relogio() -> RelogioFalso {
        RelogioFalso::new(Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap())
    }

    /// Escreve o `vm.json` da modalidade e lê de volta, como o C# `Gravar`.
    fn gravar(raiz: &Path, modalidade: ModalidadeVm, json: &str) -> LeituraEstadoVm {
        let caminho = caminho_vm(raiz, modalidade);
        fs::create_dir_all(caminho.parent().unwrap()).unwrap();
        fs::write(&caminho, json).unwrap();
        ler(raiz, modalidade, &relogio())
    }

    /// `atualizacao_utc` = agora (do relógio fixo) menos `idade`.
    fn json(modo: &str, idade: Duration, fase: &str, extra: &str) -> String {
        let atualizacao = relogio().agora_utc() - idade;
        format!(
            r#"{{"modo":"{modo}","geracao_id":"g1","inicio_utc":"2026-12-20T10:00:00Z","atualizacao_utc":"{}","fase":"{fase}"{extra}}}"#,
            atualizacao.format("%Y-%m-%dT%H:%M:%SZ")
        )
    }

    /// C#: EstadoVmTestes.ClassificaAusenteRecenteAntigaEncerradaEIlegivel (linha 25)
    #[test]
    fn classifica_ausente_recente_antiga_encerrada_e_ilegivel() {
        let raiz = TempDir::new().unwrap();
        let raiz = raiz.path();

        assert_eq!(
            ler(raiz, ModalidadeVm::Midia, &relogio()).situacao,
            SituacaoEstadoVm::Ausente
        );
        assert_eq!(
            gravar(
                raiz,
                ModalidadeVm::OpenCode,
                &json("opencode", Duration::minutes(1), "pronto", "")
            )
            .situacao,
            SituacaoEstadoVm::Recente
        );
        assert_eq!(
            gravar(
                raiz,
                ModalidadeVm::OpenCode,
                &json("opencode", Duration::minutes(20), "pronto", "")
            )
            .situacao,
            SituacaoEstadoVm::SemSinalRecente
        );
        assert_eq!(
            gravar(
                raiz,
                ModalidadeVm::OpenCode,
                &json("opencode", Duration::days(2), "encerrado", "")
            )
            .situacao,
            SituacaoEstadoVm::Encerrada
        );
        assert_eq!(
            gravar(raiz, ModalidadeVm::OpenCode, "{\"modo\":").situacao,
            SituacaoEstadoVm::Ilegivel
        );
        // Modo do arquivo não bate com a modalidade pedida.
        assert_eq!(
            gravar(
                raiz,
                ModalidadeVm::Midia,
                &json("opencode", Duration::zero(), "pronto", "")
            )
            .situacao,
            SituacaoEstadoVm::Ilegivel
        );
    }

    /// C#: EstadoVmTestes.LeCamposDaMidiaEMantemAusentesComoDesconhecidos (linha 36)
    #[test]
    fn le_campos_da_midia_e_mantem_ausentes_como_desconhecidos() {
        let raiz = TempDir::new().unwrap();
        let extra = ",\"item_atual\":\"a.mkv\",\"encoder\":null,\"totais\":{\"fila\":3}";
        let leitura = gravar(
            raiz.path(),
            ModalidadeVm::Midia,
            &json("midia", Duration::zero(), "convertendo", extra),
        );
        let estado = leitura.estado.expect("estado");

        assert_eq!(estado.item_atual.as_deref(), Some("a.mkv"));
        assert_eq!(estado.totais.as_ref().unwrap()["fila"], 3);
        assert_eq!(estado.encoder, None);
        assert_eq!(estado.contexto, None);
    }

    fn painel_aceito(url: &str) -> bool {
        let raiz = TempDir::new().unwrap();
        let extra = format!(",\"painel_url\":\"{url}\"");
        let leitura = gravar(
            raiz.path(),
            ModalidadeVm::OpenCode,
            &json("opencode", Duration::zero(), "pronto", &extra),
        );
        leitura.estado.expect("estado").painel_validado().is_some()
    }

    /// C#: EstadoVmTestes.PainelSoAceitaHttpsDaRedeTailscale (Theory, caso 1)
    #[test]
    fn painel_aceita_https_tailscale() {
        // C#: EstadoVmTestes.PainelSoAceitaHttpsDaRedeTailscale (linha 52, Theory)
        assert!(painel_aceito("https://opencode-colab.exemplo.ts.net/"));
    }

    /// C#: EstadoVmTestes.PainelSoAceitaHttpsDaRedeTailscale (Theory, caso 2)
    #[test]
    fn painel_recusa_http() {
        assert!(!painel_aceito("http://opencode-colab.exemplo.ts.net/"));
    }

    /// C#: EstadoVmTestes.PainelSoAceitaHttpsDaRedeTailscale (Theory, caso 3)
    #[test]
    fn painel_recusa_dominio_que_so_termina_o_caminho_com_ts_net() {
        assert!(!painel_aceito("https://exemplo.com/.ts.net"));
    }

    /// C#: EstadoVmTestes.PainelSoAceitaHttpsDaRedeTailscale (Theory, caso 4)
    #[test]
    fn painel_recusa_usuario_e_senha_na_url() {
        assert!(!painel_aceito("https://a:b@x.ts.net/"));
    }

    /// C#: EstadoVmTestes.PainelSoAceitaHttpsDaRedeTailscale (Theory, caso 5)
    #[test]
    fn painel_recusa_esquema_file() {
        assert!(!painel_aceito("file:///C:/x.exe"));
    }

    #[test]
    fn painel_recusa_porta_nao_padrao() {
        assert!(!painel_aceito("https://vm.exemplo.ts.net:8443/"));
        assert!(painel_aceito("https://vm.exemplo.ts.net:443/"));
    }

    #[test]
    fn vm_json_com_bom_e_lido() {
        let raiz = TempDir::new().unwrap();
        let caminho = caminho_vm(raiz.path(), ModalidadeVm::OpenCode);
        fs::create_dir_all(caminho.parent().unwrap()).unwrap();
        let conteudo = format!(
            "\u{feff}{}",
            json("opencode", Duration::zero(), "pronto", "")
        );
        fs::write(&caminho, conteudo).unwrap();
        assert_eq!(
            ler(raiz.path(), ModalidadeVm::OpenCode, &relogio()).situacao,
            SituacaoEstadoVm::Recente
        );
    }

    #[test]
    fn caminhos_seguem_as_pastas_do_notebook() {
        let raiz = Path::new("R");
        assert_eq!(
            caminho_vm(raiz, ModalidadeVm::OpenCode),
            Path::new("R")
                .join("opencode-glimmer-colab")
                .join("logs")
                .join("vm.json")
        );
        assert_eq!(
            caminho_vm(raiz, ModalidadeVm::Midia),
            Path::new("R")
                .join("midia-av1")
                .join("estado")
                .join("vm.json")
        );
    }
}
