//! Último sync gravado pelo notebook em `ultimo-sync.json` (porte de `LeitorUltimoSync.cs`).
//!
//! Leitura só: o app nunca grava nem apaga este arquivo. Campo `quando` ausente ou
//! relógio da VM adiantado geram aviso, não erro.

use std::fs;
use std::path::Path;

use chrono::{DateTime, FixedOffset, TimeDelta, Utc};
use serde::{Deserialize, Serialize};

use super::destinos::{resolver_destino, DestinoDrive};
use super::{desserializar_sem_caixa, texto_sem_bom, Relogio};

pub const NOME_ARQUIVO: &str = "ultimo-sync.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoLeituraUltimoSync {
    Ok,
    Ausente,
    Parcial,
    Erro,
}

/// Campos gravados pelo notebook. Nomes iguais aos do JSON (`quando`, `motivo`, ...).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistroUltimoSync {
    pub quando: Option<DateTime<FixedOffset>>,
    pub motivo: Option<String>,
    pub resultado: Option<String>,
    pub geracao: Option<String>,
    pub detalhe: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoUltimoSync {
    pub estado: EstadoLeituraUltimoSync,
    pub registro: Option<RegistroUltimoSync>,
    pub idade: Option<TimeDelta>,
    pub relogio_adiantado: bool,
    pub texto_idade: String,
    pub aviso: Option<String>,
}

/// Lê `ultimo-sync.json` dentro da pasta de logs do OpenCode, sob a raiz do Drive.
pub fn ler_da_raiz(raiz: &Path, relogio: &dyn Relogio) -> ResultadoUltimoSync {
    let destino = resolver_destino(raiz, DestinoDrive::OpenCodeLogs);
    match destino.caminho_completo {
        Some(pasta) if destino.valido => ler_arquivo(&pasta.join(NOME_ARQUIVO), relogio),
        _ => ResultadoUltimoSync {
            estado: EstadoLeituraUltimoSync::Erro,
            registro: None,
            idade: None,
            relogio_adiantado: false,
            texto_idade: "idade desconhecida".to_owned(),
            aviso: destino.mensagem_erro,
        },
    }
}

pub fn ler_arquivo(caminho: &Path, relogio: &dyn Relogio) -> ResultadoUltimoSync {
    if !caminho.is_file() {
        return ResultadoUltimoSync {
            estado: EstadoLeituraUltimoSync::Ausente,
            registro: None,
            idade: None,
            relogio_adiantado: false,
            texto_idade: "sem registro".to_owned(),
            aviso: Some("Arquivo ultimo-sync.json ainda não existe.".to_owned()),
        };
    }

    let bytes = match fs::read(caminho) {
        Ok(bytes) => bytes,
        Err(erro) => {
            return ResultadoUltimoSync {
                estado: EstadoLeituraUltimoSync::Erro,
                registro: None,
                idade: None,
                relogio_adiantado: false,
                texto_idade: "idade desconhecida".to_owned(),
                aviso: Some(format!("Não foi possível ler ultimo-sync.json: {erro}")),
            };
        }
    };
    let conteudo = texto_sem_bom(&bytes);

    if conteudo.trim().is_empty() {
        return parcial("Arquivo ultimo-sync.json está vazio ou em gravação.");
    }

    let registro = match desserializar_sem_caixa::<RegistroUltimoSync>(&conteudo) {
        Ok(Some(registro)) => registro,
        Ok(None) => return parcial("Arquivo ultimo-sync.json sem conteúdo utilizável."),
        Err(erro) => {
            return parcial(&format!(
                "Arquivo ultimo-sync.json parcial ou inválido: {erro}"
            ))
        }
    };

    let agora = relogio.agora_utc();
    let (idade, relogio_adiantado, texto_idade, aviso_relogio) = match registro.quando {
        None => (
            None,
            false,
            "idade desconhecida".to_owned(),
            Some("Registro parcial: campo 'quando' ausente.".to_owned()),
        ),
        Some(quando) => {
            let diferenca = agora - quando.with_timezone(&Utc);
            if diferenca < TimeDelta::zero() {
                let adiantamento = -diferenca;
                let texto = format!("agora (relógio da VM +{})", formatar_duracao(adiantamento));
                let aviso = format!(
                    "O relógio da VM está adiantado em {} em relação a este PC.",
                    formatar_duracao(adiantamento)
                );
                (Some(TimeDelta::zero()), true, texto, Some(aviso))
            } else {
                (
                    Some(diferenca),
                    false,
                    format!("há {}", formatar_duracao(diferenca)),
                    None,
                )
            }
        }
    };

    let parcial = registro.quando.is_none()
        || registro
            .resultado
            .as_deref()
            .is_none_or(|r| r.trim().is_empty());
    let aviso = aviso_relogio
        .or_else(|| parcial.then(|| "Registro parcial: campo 'resultado' ausente.".to_owned()));

    ResultadoUltimoSync {
        estado: if parcial {
            EstadoLeituraUltimoSync::Parcial
        } else {
            EstadoLeituraUltimoSync::Ok
        },
        registro: Some(registro),
        idade,
        relogio_adiantado,
        texto_idade,
        aviso,
    }
}

fn parcial(aviso: &str) -> ResultadoUltimoSync {
    ResultadoUltimoSync {
        estado: EstadoLeituraUltimoSync::Parcial,
        registro: None,
        idade: None,
        relogio_adiantado: false,
        texto_idade: "idade desconhecida".to_owned(),
        aviso: Some(aviso.to_owned()),
    }
}

/// Mesmo formato do C#: `N s`, `N min`, `N h M min`, `N d H h`. Trunca como o `(int)` do C#.
fn formatar_duracao(duracao: TimeDelta) -> String {
    let segundos = duracao.num_seconds();
    if segundos < 60 {
        format!("{} s", segundos.max(0))
    } else if segundos < 3600 {
        format!("{} min", segundos / 60)
    } else if segundos < 86_400 {
        format!("{} h {} min", segundos / 3600, (segundos / 60) % 60)
    } else {
        format!("{} d {} h", segundos / 86_400, (segundos / 3600) % 24)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::drive::testes_comuns::RelogioFalso;
    use chrono::{Duration, TimeZone};
    use tempfile::TempDir;

    /// C#: DriveTestes.LeitorUltimoSync_AusenteParcialERelogioAdiantado (linha 227)
    #[test]
    fn leitor_ultimo_sync_ausente_parcial_e_relogio_adiantado() {
        let inicio = Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap();
        let relogio = RelogioFalso::new(inicio);
        let pasta = TempDir::new().unwrap();

        let ausente = ler_da_raiz(pasta.path(), &relogio);
        assert_eq!(ausente.estado, EstadoLeituraUltimoSync::Ausente);

        let logs = pasta.path().join("opencode-glimmer-colab").join("logs");
        fs::create_dir_all(&logs).unwrap();
        let caminho = logs.join(NOME_ARQUIVO);

        fs::write(&caminho, "{parcial").unwrap();
        assert_eq!(
            ler_da_raiz(pasta.path(), &relogio).estado,
            EstadoLeituraUltimoSync::Parcial
        );

        // Registro com `quando` 4 min no futuro (relógio da VM adiantado).
        let futuro = (inicio + Duration::minutes(4)).to_rfc3339();
        let json = format!(
            r#"{{"quando":"{futuro}","motivo":"autosync","resultado":"ok","geracao":"g2","detalhe":"tudo certo"}}"#
        );
        fs::write(&caminho, json).unwrap();

        let adiantado = ler_da_raiz(pasta.path(), &relogio);
        assert_eq!(adiantado.estado, EstadoLeituraUltimoSync::Ok);
        assert!(adiantado.relogio_adiantado);
        assert_eq!(adiantado.idade, Some(TimeDelta::zero()));
    }

    #[test]
    fn formatar_duracao_segue_o_formato_do_c() {
        assert_eq!(formatar_duracao(Duration::seconds(59)), "59 s");
        assert_eq!(formatar_duracao(Duration::seconds(60)), "1 min");
        assert_eq!(formatar_duracao(Duration::seconds(3600 + 125)), "1 h 2 min");
        assert_eq!(
            formatar_duracao(Duration::seconds(2 * 86_400 + 5 * 3600)),
            "2 d 5 h"
        );
    }

    #[test]
    fn registro_sem_quando_fica_parcial_com_aviso() {
        let pasta = TempDir::new().unwrap();
        let caminho = pasta.path().join(NOME_ARQUIVO);
        fs::write(&caminho, r#"{"resultado":"Ok"}"#).unwrap();
        let relogio = RelogioFalso::new(Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap());

        let lido = ler_arquivo(&caminho, &relogio);
        assert_eq!(lido.estado, EstadoLeituraUltimoSync::Parcial);
        assert_eq!(lido.texto_idade, "idade desconhecida");
        assert_eq!(
            lido.aviso.as_deref(),
            Some("Registro parcial: campo 'quando' ausente.")
        );
    }

    #[test]
    fn leitura_aceita_bom_e_nomes_de_campo_em_qualquer_caixa() {
        let pasta = TempDir::new().unwrap();
        let caminho = pasta.path().join(NOME_ARQUIVO);
        let conteudo = "\u{feff}{\"Quando\":\"2026-12-20T11:55:00Z\",\"RESULTADO\":\"Ok\"}";
        fs::write(&caminho, conteudo).unwrap();
        let relogio = RelogioFalso::new(Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap());

        let lido = ler_arquivo(&caminho, &relogio);
        assert_eq!(lido.estado, EstadoLeituraUltimoSync::Ok);
        assert_eq!(lido.texto_idade, "há 5 min");
    }
}
