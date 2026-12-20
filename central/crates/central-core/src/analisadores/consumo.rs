//! Porte de `AnalisadorConsumoColab` (`src/CentralColab.Core/Consumo/AnalisadorConsumoColab.cs`),
//! somente a análise da saída de `colab usage`.
//!
//! Histórico (`HistoricoConsumoJsonl`), calculadora e monitor de alertas ficam fora deste módulo.
//!
//! Divergência conhecida: saldo e taxa são `f64` (o C# usa `decimal`). Para os valores
//! reais da CLI (poucas casas decimais) o resultado é o mesmo; o limite de magnitude
//! de `decimal` (~7,9e28) não é reproduzido.

use chrono::{DateTime, FixedOffset, Utc};
use serde::Serialize;

use super::contem_sem_caixa;
use super::sanitizador::sanitizar;

/// Estado de uma leitura de consumo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EstadoConsumo {
    Disponivel,
    AutenticacaoNecessaria,
    Indisponivel,
    FormatoDesconhecido,
}

/// Resultado da leitura de `colab usage`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeituraConsumo {
    pub estado: EstadoConsumo,
    pub saldo: Option<f64>,
    pub taxa_horaria: Option<f64>,
    pub atribuicoes_ativas: Option<i32>,
    pub lida_em_utc: DateTime<Utc>,
    pub mensagem: Option<String>,
    pub avisos: Vec<String>,
}

impl LeituraConsumo {
    /// `true` quando a leitura é `Disponivel` e traz saldo, taxa e atribuições.
    pub fn valida(&self) -> bool {
        self.estado == EstadoConsumo::Disponivel
            && self.saldo.is_some()
            && self.taxa_horaria.is_some()
            && self.atribuicoes_ativas.is_some()
    }

    /// Horas de autonomia (saldo / taxa), quando a leitura é válida e a taxa é positiva.
    pub fn autonomia_horas(&self) -> Option<f64> {
        if !self.valida() {
            return None;
        }
        match (self.saldo, self.taxa_horaria) {
            (Some(saldo), Some(taxa)) if taxa > 0.0 => Some(saldo / taxa),
            _ => None,
        }
    }

    /// `true` quando há mais de uma atribuição ativa (o total não pertence só a esta VM).
    pub fn total_compartilhado(&self) -> bool {
        matches!(self.atribuicoes_ativas, Some(atribuicoes) if atribuicoes > 1)
    }
}

regex_estatica!(
    regex_saldo,
    r"(?i)^Current balance:\s*([0-9]+(?:\.[0-9]+)?)\s+compute units\b"
);
regex_estatica!(regex_taxa, r"(?i)^Usage rate:\s*([0-9]+(?:\.[0-9]+)?)\s*/\s*hr\b");
regex_estatica!(regex_atribuicoes, r"(?i)^Active assignments:\s*([0-9]+)\b");
regex_estatica!(regex_status_auth, r"\b(401|403)\b");

/// Porte de `AnalisadorConsumoColab`.
pub struct AnalisadorConsumoColab;

impl AnalisadorConsumoColab {
    /// Analisa as linhas de `colab usage` com o código de saída do processo (`None` se desconhecido).
    pub fn analisar<I, S>(
        linhas: I,
        codigo_saida: Option<i32>,
        lida_em_utc: DateTime<FixedOffset>,
    ) -> LeituraConsumo
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let todas_linhas: Vec<String> = linhas.into_iter().map(|l| l.as_ref().to_owned()).collect();
        let texto_completo = todas_linhas.join("\n");
        let lida_em = lida_em_utc.with_timezone(&Utc);
        let mut avisos: Vec<String> = Vec::new();

        let mut saldo: Option<f64> = None;
        let mut taxa: Option<f64> = None;
        let mut atribuicoes: Option<i32> = None;

        for linha in &todas_linhas {
            let sanitizada = sanitizar(linha.trim());
            if sanitizada.is_empty() {
                continue;
            }

            if contem_sem_caixa(&sanitizada, "Warning") {
                avisos.push(sanitizada.clone());
            }

            if let Some(valor) = capturar_f64(regex_saldo(), &sanitizada) {
                saldo = Some(valor);
                continue;
            }

            if let Some(valor) = capturar_f64(regex_taxa(), &sanitizada) {
                taxa = Some(valor);
                continue;
            }

            if let Some(valor) = capturar_i32(regex_atribuicoes(), &sanitizada) {
                atribuicoes = Some(valor);
            }
        }

        // Um simples aviso de Keyring seguido das três linhas válidas é Disponivel.
        if let (Some(saldo_lido), Some(taxa_lida), Some(atribuicoes_lidas)) = (saldo, taxa, atribuicoes) {
            let mensagem = (atribuicoes_lidas > 1)
                .then(|| "Mais de uma atribuição ativa: o total não pertence apenas a esta VM.".to_string());
            return LeituraConsumo {
                estado: EstadoConsumo::Disponivel,
                saldo: Some(saldo_lido),
                taxa_horaria: Some(taxa_lida),
                atribuicoes_ativas: Some(atribuicoes_lidas),
                lida_em_utc: lida_em,
                mensagem,
                avisos,
            };
        }

        if indica_autenticacao_necessaria(&texto_completo) {
            return sem_leitura(
                EstadoConsumo::AutenticacaoNecessaria,
                lida_em,
                "Autenticação necessária para consultar o consumo do Colab.",
                avisos,
            );
        }

        if contem_sem_caixa(&texto_completo, "failed to fetch compute-unit info")
            || codigo_saida.is_some_and(|codigo| codigo != 0)
        {
            return sem_leitura(
                EstadoConsumo::Indisponivel,
                lida_em,
                "Informações de consumo indisponíveis no momento.",
                avisos,
            );
        }

        let texto_sanitizado = sanitizar(&texto_completo);
        let mensagem = if texto_sanitizado.trim().is_empty() {
            "Saída vazia ao consultar consumo."
        } else {
            "Formato de saída de consumo não reconhecido."
        };
        sem_leitura(EstadoConsumo::FormatoDesconhecido, lida_em, mensagem, avisos)
    }
}

fn sem_leitura(
    estado: EstadoConsumo,
    lida_em_utc: DateTime<Utc>,
    mensagem: &str,
    avisos: Vec<String>,
) -> LeituraConsumo {
    LeituraConsumo {
        estado,
        saldo: None,
        taxa_horaria: None,
        atribuicoes_ativas: None,
        lida_em_utc,
        mensagem: Some(mensagem.to_string()),
        avisos,
    }
}

fn indica_autenticacao_necessaria(texto: &str) -> bool {
    contem_sem_caixa(texto, "Keyring")
        || contem_sem_caixa(texto, "To authorize colab-cli")
        || contem_sem_caixa(texto, "authorization code")
        || regex_status_auth().is_match(texto)
}

fn capturar_f64(regex: &regex::Regex, linha: &str) -> Option<f64> {
    let captura = regex.captures(linha)?;
    captura.get(1)?.as_str().parse::<f64>().ok()
}

fn capturar_i32(regex: &regex::Regex, linha: &str) -> Option<i32> {
    let captura = regex.captures(linha)?;
    captura.get(1)?.as_str().parse::<i32>().ok()
}

#[cfg(test)]
mod testes {
    use super::*;
    use chrono::TimeZone;

    fn base_utc() -> DateTime<FixedOffset> {
        FixedOffset::east_opt(0)
            .expect("fuso válido")
            .with_ymd_and_hms(2026, 12, 20, 12, 0, 0)
            .single()
            .expect("data válida")
    }

    /// C#: `ConsumoTests.Analisar_ZeroReal_EhDisponivelComSaldoZero`.
    #[test]
    fn analisar_zero_real_e_disponivel_com_saldo_zero() {
        let linhas = [
            "Current balance: 0.00 compute units",
            "Usage rate: 0.00/hr",
            "Active assignments: 0",
        ];

        let leitura = AnalisadorConsumoColab::analisar(linhas, Some(0), base_utc());

        assert_eq!(leitura.estado, EstadoConsumo::Disponivel);
        assert_eq!(leitura.saldo, Some(0.0));
        assert_eq!(leitura.taxa_horaria, Some(0.0));
        assert_eq!(leitura.autonomia_horas(), None);
    }

    /// C#: `ConsumoTests.Analisar_AvisoKeyringSeguidoDeTresLinhasValidas_EhDisponivel`.
    #[test]
    fn analisar_aviso_keyring_seguido_de_tres_linhas_validas_e_disponivel() {
        let linhas = [
            "[colab] Warning: Keyring is locked, falling back to cache",
            "Current balance: 123.45 compute units",
            "Usage rate: 4.20/hr",
            "Active assignments: 1",
        ];

        let leitura = AnalisadorConsumoColab::analisar(linhas, Some(0), base_utc());

        assert_eq!(leitura.estado, EstadoConsumo::Disponivel);
        assert_eq!(leitura.saldo, Some(123.45));
        assert_eq!(leitura.avisos.len(), 1);
    }

    /// C#: `ConsumoTests.Analisar_FailedToFetchComCodigoZero_NuncaEhSaldoZero`.
    #[test]
    fn analisar_failed_to_fetch_com_codigo_zero_nunca_e_saldo_zero() {
        let linhas = ["[colab] Warning: failed to fetch compute-unit info"];

        let leitura = AnalisadorConsumoColab::analisar(linhas, Some(0), base_utc());

        assert_eq!(leitura.estado, EstadoConsumo::Indisponivel);
        assert_eq!(leitura.saldo, None);
    }

    /// C#: `ConsumoTests.Analisar_AutenticacaoVencida_RetornaAutenticacaoNecessariaESanitiza` (Theory, 4 casos).
    #[test]
    fn analisar_autenticacao_vencida_retorna_autenticacao_necessaria_e_sanitiza() {
        let casos = [
            "To authorize colab-cli visit https://accounts.google.com/o/oauth2/auth?code=secret user@example.com",
            "Enter authorization code:",
            "HTTP 401 Unauthorized",
            "HTTP 403 Forbidden",
        ];

        for linha in casos {
            let leitura = AnalisadorConsumoColab::analisar([linha], Some(1), base_utc());

            assert_eq!(leitura.estado, EstadoConsumo::AutenticacaoNecessaria, "linha: {linha}");
            assert_eq!(leitura.saldo, None, "linha: {linha}");
            let mensagem = leitura.mensagem.unwrap_or_default().to_lowercase();
            assert!(!mensagem.contains("accounts.google.com"), "linha: {linha}");
            assert!(!mensagem.contains("user@example.com"), "linha: {linha}");
        }
    }

    /// Complemento (sem análogo C#): mais de uma atribuição ativa gera mensagem de total compartilhado.
    #[test]
    fn total_compartilhado_quando_ha_mais_de_uma_atribuicao() {
        let linhas = [
            "Current balance: 10 compute units",
            "Usage rate: 2/hr",
            "Active assignments: 2",
        ];

        let leitura = AnalisadorConsumoColab::analisar(linhas, Some(0), base_utc());

        assert!(leitura.total_compartilhado());
        assert!(leitura.mensagem.is_some());
        assert_eq!(leitura.autonomia_horas(), Some(5.0));
    }
}
