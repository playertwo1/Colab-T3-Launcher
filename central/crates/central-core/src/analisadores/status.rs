//! Porte de `AnalisadorStatusColab` e `TradutorFaseColab`
//! (`src/CentralColab.Core/Status/AnalisadorStatusColab.cs` e `StatusColab.cs`).
//!
//! - `AnalisadorStatusColab`: lê o JSON emitido por `colab-t3.sh --status-json`
//!   (a última linha válida vence).
//! - `TradutorFaseColab`: converte linhas de fase do `--gui-start` em texto para a interface.
//!
//! Campos de entrada usam os nomes snake_case do contrato da CLI; a saída
//! (para a interface) usa camelCase.

use chrono::{DateTime, FixedOffset};
use serde::{Deserialize, Serialize};


/// Estado da sessão Colab, derivado de `session_listed` e `state`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EstadoSessaoColab {
    Desconhecido,
    Parada,
    Iniciando,
    Pronta,
    NaoRegistrada,
}

/// Bloco `usage` do status (consumo, quando consultado).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsumoNoStatus {
    pub status: Option<String>,
    #[serde(rename(serialize = "saldo", deserialize = "balance"))]
    pub saldo: Option<f64>,
    #[serde(rename(serialize = "taxaHoraria", deserialize = "hourly_rate"))]
    pub taxa_horaria: Option<f64>,
    #[serde(rename(serialize = "atribuicoesAtivas", deserialize = "active_assignments"))]
    pub atribuicoes_ativas: Option<i32>,
}

/// Uma linha de status do Colab já validada.
///
/// `estado_sessao` e `confirmada_parada` são métodos (no C# são `[JsonIgnore]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatusColab {
    #[serde(rename(serialize = "sessaoRegistrada", deserialize = "session_registered"))]
    pub sessao_registrada: Option<bool>,
    #[serde(rename(serialize = "sessaoListada", deserialize = "session_listed"))]
    pub sessao_listada: Option<bool>,
    #[serde(rename(serialize = "estadoBruto", deserialize = "state"))]
    pub estado_bruto: Option<String>,
    #[serde(rename(serialize = "indicePerfil", deserialize = "profile_index"))]
    pub indice_perfil: Option<i32>,
    #[serde(default, rename(serialize = "perfil", deserialize = "profile"), alias = "perfil")]
    pub perfil: Option<String>,
    #[serde(default, rename(serialize = "modelo", deserialize = "model"), alias = "modelo")]
    pub modelo: Option<String>,
    #[serde(rename(serialize = "gpuSolicitada", deserialize = "requested_gpu"))]
    pub gpu_solicitada: Option<String>,
    #[serde(rename(serialize = "gpuReal", deserialize = "actual_gpu"))]
    pub gpu_real: Option<String>,
    #[serde(rename(serialize = "vramTotalMib", deserialize = "vram_total_mib"))]
    pub vram_total_mib: Option<i32>,
    #[serde(rename(serialize = "processadorOllama", deserialize = "ollama_processor"))]
    pub processador_ollama: Option<String>,
    #[serde(rename(serialize = "statusTelemetria", deserialize = "telemetry_status"))]
    pub status_telemetria: Option<String>,
    #[serde(rename(serialize = "apiWindowsAcessivel", deserialize = "windows_api_accessible"))]
    pub api_windows_acessivel: Option<bool>,
    #[serde(default, rename(serialize = "tunelProcessoAtivo", deserialize = "tunnel_process_alive"))]
    pub tunel_processo_ativo: Option<bool>,
    #[serde(default, rename(serialize = "portaSshAberta", deserialize = "ssh_port_open"))]
    pub porta_ssh_aberta: Option<bool>,
    #[serde(default, rename(serialize = "portaLocal", deserialize = "local_port"))]
    pub porta_local: Option<u16>,
    #[serde(default, rename(serialize = "portaRemota", deserialize = "remote_port"))]
    pub porta_remota: Option<u16>,
    #[serde(default, rename(serialize = "endpointUrl", deserialize = "endpoint_url"))]
    pub endpoint_url: Option<String>,
    #[serde(default, rename(serialize = "statusTunel", deserialize = "tunnel_status"))]
    pub status_tunel: Option<String>,
    #[serde(rename(serialize = "ultimaLeitura", deserialize = "last_read"))]
    pub ultima_leitura: Option<DateTime<FixedOffset>>,
    #[serde(default, rename(serialize = "fase", deserialize = "phase"), alias = "fase")]
    pub fase: Option<String>,
    #[serde(rename(serialize = "consumo", deserialize = "usage"))]
    pub consumo: Option<ConsumoNoStatus>,
}

impl StatusColab {
    /// Estado da sessão. `session_listed` nulo é `Desconhecido` — jamais `Parada`.
    pub fn estado_sessao(&self) -> EstadoSessaoColab {
        match self.sessao_listada {
            None => EstadoSessaoColab::Desconhecido,
            Some(false) => EstadoSessaoColab::Parada,
            Some(true) => match self.estado_bruto.as_deref().map(str::to_ascii_lowercase) {
                Some(estado) => match estado.as_str() {
                    "ready" => EstadoSessaoColab::Pronta,
                    "starting" => EstadoSessaoColab::Iniciando,
                    "unregistered" => EstadoSessaoColab::NaoRegistrada,
                    "stopped" => EstadoSessaoColab::Parada,
                    _ => EstadoSessaoColab::Desconhecido,
                },
                None => EstadoSessaoColab::Desconhecido,
            },
        }
    }

    /// `true` só quando a CLI confirmou explicitamente que a sessão não está listada.
    pub fn confirmada_parada(&self) -> bool {
        self.sessao_listada == Some(false)
    }
}

/// Porte de `AnalisadorStatusColab`.
pub struct AnalisadorStatusColab;

impl AnalisadorStatusColab {
    /// Analisa uma linha. Devolve `None` quando não é um objeto JSON com a chave `state`,
    /// quando o JSON é inválido ou quando algum campo tem tipo incompatível.
    pub fn analisar_linha(linha: &str) -> Option<StatusColab> {
        let aparada = linha.trim();
        if !aparada.starts_with('{') || !aparada.ends_with('}') {
            return None;
        }

        let valor: serde_json::Value = serde_json::from_str(aparada).ok()?;
        if !valor.as_object()?.contains_key("state") {
            return None;
        }

        serde_json::from_value(valor).ok()
    }

    /// Devolve o último status válido entre as linhas.
    pub fn analisar_linhas<I, S>(linhas: I) -> Option<StatusColab>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut ultimo_valido = None;
        for linha in linhas {
            if let Some(analisado) = Self::analisar_linha(linha.as_ref()) {
                ultimo_valido = Some(analisado);
            }
        }
        ultimo_valido
    }
}

regex_estatica!(regex_fase, r"^Fase:\s*(.+)\n?$");
regex_estatica!(regex_gpu_alocada, r"^GPU alocada:");
regex_estatica!(regex_baixando, r"^Baixando\s");
regex_estatica!(
    regex_primeira_resposta,
    r"(?i)aguardando texto útil|Aguardando a primeira resposta"
);
regex_estatica!(regex_resposta_vm, r"^Resposta da VM:");
regex_estatica!(regex_pronto, r"^PRONTO:");
regex_estatica!(regex_tunel_reaberto, r"^TUNEL_REABERTO:");
regex_estatica!(regex_falha, r"(?i)Falha|Falhou|NAO CONFIRMADO|erro");
regex_estatica!(regex_parada_confirmada, r"(?i)confirmada fora da lista");

/// Porte de `TradutorFaseColab`.
pub struct TradutorFaseColab;

impl TradutorFaseColab {
    /// Traduz uma linha de fase. `None` quando a linha não é reconhecida ou está vazia.
    pub fn traduzir_linha(linha: &str) -> Option<String> {
        if linha.trim().is_empty() {
            return None;
        }

        if let Some(captura) = regex_fase().captures(linha) {
            return Some(captura[1].trim().to_string());
        }
        if regex_gpu_alocada().is_match(linha) {
            return Some("GPU real e VRAM verificadas".to_string());
        }
        if regex_baixando().is_match(linha) {
            return Some("download do modelo".to_string());
        }
        if regex_primeira_resposta().is_match(linha) {
            return Some("primeira resposta do modelo".to_string());
        }
        if regex_resposta_vm().is_match(linha) {
            return Some("resposta de texto validada".to_string());
        }
        if regex_pronto().is_match(linha) {
            return Some("pronto: resposta final e API Windows acessível".to_string());
        }
        if regex_tunel_reaberto().is_match(linha) {
            return Some("Túnel SSH reaberto e API pronta".to_string());
        }
        if regex_falha().is_match(linha) {
            return Some("falha ou confirmação necessária".to_string());
        }
        if regex_parada_confirmada().is_match(linha) {
            return Some("parada confirmada".to_string());
        }

        None
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// C#: `StatusTests.AnalisarLinhas_SessionListedNulo_EhDesconhecidoJamaisParada`.
    #[test]
    fn analisar_linhas_session_listed_nulo_e_desconhecido_jamais_parada() {
        let linhas = [
            "Status sem consulta de saldo/consumo; usando colab sessions.",
            r#"{"session_registered": true, "session_listed": null, "state": "unknown", "profile_index": null, "profile": null, "model": null, "requested_gpu": null, "actual_gpu": null, "vram_total_mib": null, "ollama_processor": null, "telemetry_status": "unavailable", "windows_api_accessible": null, "last_read": "2026-12-20T12:00:00-03:00", "phase": "consulta de sessoes falhou", "usage": {"status": "not_queried", "balance": null, "hourly_rate": null, "active_assignments": null}}"#,
            "[aviso] diagnostico posterior",
        ];

        let status = AnalisadorStatusColab::analisar_linhas(linhas).expect("status válido");

        assert_eq!(status.sessao_listada, None);
        assert_eq!(status.estado_sessao(), EstadoSessaoColab::Desconhecido);
        assert!(!status.confirmada_parada());
        assert_eq!(status.gpu_real, None);
        assert_eq!(status.vram_total_mib, None);
        assert_eq!(status.api_windows_acessivel, None);
        assert_eq!(status.tunel_processo_ativo, None);
        assert_eq!(status.porta_ssh_aberta, None);
        assert_eq!(status.porta_local, None);
        assert_eq!(
            status.consumo.as_ref().and_then(|c| c.status.as_deref()),
            Some("not_queried")
        );
    }

    /// C#: `StatusTests.AnalisarLinha_SessionListedFalse_EhConfirmadaParada`.
    #[test]
    fn analisar_linha_session_listed_false_e_confirmada_parada() {
        let json = r#"{"session_registered": false, "session_listed": false, "state": "stopped", "profile_index": null, "profile": null, "model": null, "requested_gpu": null, "actual_gpu": null, "vram_total_mib": null, "ollama_processor": null, "telemetry_status": "unavailable", "windows_api_accessible": null, "last_read": "2026-12-20T12:00:00-03:00", "phase": "sessao parada confirmada", "usage": {"status": "not_queried", "balance": null, "hourly_rate": null, "active_assignments": null}}"#;

        let status = AnalisadorStatusColab::analisar_linha(json).expect("status válido");

        assert_eq!(status.sessao_listada, Some(false));
        assert_eq!(status.estado_sessao(), EstadoSessaoColab::Parada);
        assert!(status.confirmada_parada());
    }

    #[test]
    fn analisar_linha_com_campos_de_tunel_ssh() {
        let json = r#"{"session_registered": true, "session_listed": true, "state": "ready", "profile_index": 1, "profile": "Gemma 4 26B Q4 / L4 (32K)", "model": "gemma4:26b-a4b-it-q4_K_M", "phase": "ready", "tunnel_process_alive": true, "ssh_port_open": true, "local_port": 18100, "remote_port": 11435, "endpoint_url": "http://127.0.0.1:18100/v1", "tunnel_status": "open", "windows_api_accessible": true}"#;

        let status = AnalisadorStatusColab::analisar_linha(json).expect("status válido");

        assert_eq!(status.perfil.as_deref(), Some("Gemma 4 26B Q4 / L4 (32K)"));
        assert_eq!(status.modelo.as_deref(), Some("gemma4:26b-a4b-it-q4_K_M"));
        assert_eq!(status.fase.as_deref(), Some("ready"));
        assert_eq!(status.tunel_processo_ativo, Some(true));
        assert_eq!(status.porta_ssh_aberta, Some(true));
        assert_eq!(status.porta_local, Some(18100));
        assert_eq!(status.porta_remota, Some(11435));
        assert_eq!(status.endpoint_url.as_deref(), Some("http://127.0.0.1:18100/v1"));
        assert_eq!(status.status_tunel.as_deref(), Some("open"));
    }

    /// C#: `StatusTests.TraduzirLinha_RetornaFaseEsperada` (Theory, 10 casos).
    #[test]
    fn traduzir_linha_retorna_fase_esperada() {
        let casos: [(&str, Option<&str>); 10] = [
            ("Fase: preparando VM", Some("preparando VM")),
            ("GPU alocada: NVIDIA L4 | VRAM: 23034 MiB", Some("GPU real e VRAM verificadas")),
            ("Baixando modelo...", Some("download do modelo")),
            ("Aguardando a primeira resposta", Some("primeira resposta do modelo")),
            ("Resposta da VM: ok", Some("resposta de texto validada")),
            ("PRONTO: tudo certo", Some("pronto: resposta final e API Windows acessível")),
            ("TUNEL_REABERTO: http://127.0.0.1:18100/v1 | gemma4", Some("Túnel SSH reaberto e API pronta")),
            ("Falha ao abrir túnel", Some("falha ou confirmação necessária")),
            ("VM deste lancador confirmada fora da lista de sessoes.", Some("parada confirmada")),
            ("linha comum de log", None),
        ];

        for (linha, esperado) in casos {
            assert_eq!(TradutorFaseColab::traduzir_linha(linha).as_deref(), esperado, "linha: {linha}");
        }
    }

    /// Complemento (sem análogo C#): linha de fase com quebra final e linha vazia.
    #[test]
    fn traduzir_linha_aceita_quebra_final_e_ignora_vazia() {
        assert_eq!(TradutorFaseColab::traduzir_linha("Fase: x\n").as_deref(), Some("x"));
        assert_eq!(TradutorFaseColab::traduzir_linha("   "), None);
    }

    /// Complemento (sem análogo C#): JSON sem `state` ou inválido é recusado.
    #[test]
    fn analisar_linha_recusa_json_sem_state_ou_invalido() {
        assert!(AnalisadorStatusColab::analisar_linha("{\"phase\": \"x\"}").is_none());
        assert!(AnalisadorStatusColab::analisar_linha("{linha corrompida}").is_none());
        assert!(AnalisadorStatusColab::analisar_linha("Status sem JSON").is_none());
    }
}
