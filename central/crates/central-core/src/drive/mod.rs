//! Google Drive (porte de `src/CentralColab.Core/Drive`).
//!
//! Submódulos:
//! - `ambiente`: unidades, pasta de perfil e existência de pasta (trait `IProvedorAmbienteDrive`).
//! - `localizador`: escolhe a raiz do "Meu Drive" (`LocalizadorDrive.cs`).
//! - `destinos`: valida caminhos dentro da raiz, sem sair por junction ou link (`DestinosDrive.cs`).
//! - `sonda`: pedido/resposta de sonda ponta a ponta (`SondaDrive.cs`).
//! - `ultimo_sync`: `ultimo-sync.json` (`LeitorUltimoSync.cs`).
//! - `verificador`: tamanho e SHA-256 de arquivo, com progresso (`VerificadorArquivoDrive.cs`).
//! - `estado_drive`: estados separados do Drive e transferências (`EstadoDrive.cs`).
//! - `cliente`: cliente para desktop instalado e aberto (`InspecionarClientePadrao` do WPF).
//!
//! Testes nunca tocam o Drive real: ambiente, relógio e atributos entram por trait.

pub mod ambiente;
pub mod cliente;
pub mod destinos;
pub mod estado_drive;
pub mod localizador;
pub mod sonda;
pub mod ultimo_sync;
pub mod verificador;

use std::io;

use chrono::{DateTime, FixedOffset, Utc};
use serde::de::DeserializeOwned;
use serde::Serializer;
use serde_json::Value;
use sha2::{Digest, Sha256};

pub use ambiente::{IProvedorAmbienteDrive, ProvedorAmbienteDriveSistema};

/// Hexadecimal minúsculo (`Convert.ToHexStringLower` do C#).
pub(crate) fn hex_minusculo(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut texto, byte| {
            let _ = write!(texto, "{byte:02x}");
            texto
        })
}

/// SHA-256 de uma vez só, em hexadecimal minúsculo (`SHA256.HashData` + hex do C#).
pub(crate) fn sha256_hex(dados: &[u8]) -> String {
    hex_minusculo(&Sha256::digest(dados))
}

/// `bytes` aleatórios do sistema (CSPRNG via `getrandom`), em hexadecimal minúsculo.
/// Equivale a `RandomNumberGenerator.GetBytes(n)` + `Convert.ToHexStringLower` do C#.
pub(crate) fn hex_aleatorio(bytes: usize) -> io::Result<String> {
    let mut saida = vec![0u8; bytes];
    getrandom::fill(&mut saida).map_err(|erro| {
        io::Error::other(format!("falha no gerador aleatório do sistema: {erro}"))
    })?;
    Ok(hex_minusculo(&saida))
}

/// Data/hora no formato do `System.Text.Json` do C# (`DateTimeOffset`):
/// fração com zeros finais removidos (sem ponto se zero), offset sempre explícito (`+00:00`, nunca `Z`).
/// Ex.: `2026-12-20T12:00:00.5+00:00`.
pub(crate) fn formatar_datetime_stj(dt: &DateTime<FixedOffset>) -> String {
    let base = dt.format("%Y-%m-%dT%H:%M:%S").to_string();
    // STJ usa ticks de 100 ns (7 dígitos).
    let ticks = dt.timestamp_subsec_nanos() / 100;
    let fracao = if ticks == 0 {
        String::new()
    } else {
        format!(".{}", format!("{ticks:07}").trim_end_matches('0'))
    };
    let offset = dt.offset().local_minus_utc();
    let sinal = if offset < 0 { '-' } else { '+' };
    let absoluto = offset.abs();
    format!(
        "{base}{fracao}{sinal}{:02}:{:02}",
        absoluto / 3600,
        (absoluto % 3600) / 60
    )
}

/// `serialize_with` para `DateTime<Utc>` no formato STJ.
pub(crate) fn serializar_datetime_stj<S: Serializer>(
    dt: &DateTime<Utc>,
    serializador: S,
) -> Result<S::Ok, S::Error> {
    serializador.serialize_str(&formatar_datetime_stj(&dt.fixed_offset()))
}

/// `serialize_with` para `Option<DateTime<FixedOffset>>` no formato STJ.
pub(crate) fn serializar_datetime_stj_opcional<S: Serializer>(
    dt: &Option<DateTime<FixedOffset>>,
    serializador: S,
) -> Result<S::Ok, S::Error> {
    match dt {
        Some(dt) => serializador.serialize_str(&formatar_datetime_stj(dt)),
        None => serializador.serialize_none(),
    }
}

/// Fonte de tempo. No C# era `TimeProvider`; nos testes usa-se um relógio fixo.
pub trait Relogio: Send + Sync {
    fn agora_utc(&self) -> DateTime<Utc>;
}

/// Relógio do sistema (`TimeProvider.System`).
#[derive(Debug, Default, Clone, Copy)]
pub struct RelogioSistema;

impl Relogio for RelogioSistema {
    fn agora_utc(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// Operação cancelada pelo `CancellationToken` (equivale a `OperationCanceledException`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("operação cancelada")]
pub struct OperacaoCancelada;

/// Texto UTF-8 sem BOM. `File.ReadAllText` do C# remove o BOM; `serde_json` não aceita BOM.
/// Bytes inválidos viram U+FFFD, como no C#.
pub(crate) fn texto_sem_bom(bytes: &[u8]) -> String {
    let texto = String::from_utf8_lossy(bytes);
    match texto.strip_prefix('\u{feff}') {
        Some(resto) => resto.to_owned(),
        None => texto.into_owned(),
    }
}

/// Desserializa JSON com nomes de campo sem diferenciar maiúsculas (`PropertyNameCaseInsensitive`).
/// Documento `null` vira `Ok(None)`, como o `Deserialize` do C#.
pub(crate) fn desserializar_sem_caixa<T: DeserializeOwned>(
    texto: &str,
) -> Result<Option<T>, serde_json::Error> {
    let valor: Value = serde_json::from_str(texto)?;
    let valor = match valor {
        Value::Object(mapa) => Value::Object(
            mapa.into_iter()
                .map(|(chave, v)| (chave.to_lowercase(), v))
                .collect(),
        ),
        outro => outro,
    };
    if valor.is_null() {
        return Ok(None);
    }
    serde_json::from_value(valor).map(Some)
}

#[cfg(test)]
mod testes_formato {
    use super::*;
    use chrono::{TimeDelta, TimeZone};

    // Vetores NIST e referência do `sha256sum` (coreutils). Os mesmos que valiam para a
    // implementação própria anterior, agora contra `sha2::Sha256`.
    #[test]
    fn sha256_vetor_vazio() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn sha256_vetor_abc() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn sha256_vetor_de_56_bytes() {
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn sha256_um_milhao_de_a() {
        let dados = vec![b'a'; 1_000_000];
        assert_eq!(
            sha256_hex(&dados),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn sha256_fronteiras_de_padding_conferidas_com_sha256sum() {
        let casos: [(usize, &str); 4] = [
            (
                55,
                "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318",
            ),
            (
                56,
                "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a",
            ),
            (
                63,
                "7d3e74a05d7db15bce4ad9ec0658ea98e3f06eeecf16b4c6fff2da457ddc2f34",
            ),
            (
                64,
                "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb",
            ),
        ];
        for (tamanho, esperado) in casos {
            assert_eq!(
                sha256_hex(&vec![b'a'; tamanho]),
                esperado,
                "tamanho {tamanho}"
            );
        }
    }

    #[test]
    fn sha256_streaming_em_pedacos_bate_com_uma_vez() {
        let dados: Vec<u8> = (0..1000u32).map(|i| (i * 31 % 251) as u8).collect();
        let esperado = sha256_hex(&dados);
        let mut sha = Sha256::new();
        for pedaco in dados.chunks(7) {
            sha.update(pedaco);
        }
        assert_eq!(hex_minusculo(&sha.finalize()), esperado);
    }

    /// Formato de `DateTimeOffset` do System.Text.Json (C# 10). Valores obtidos rodando o STJ
    /// com `new DateTimeOffset(...)` nos mesmos instantes (sem ticks, com .5, com 100 ns, com 1234567 ticks).
    #[test]
    fn formato_datetime_igual_ao_system_text_json() {
        let base = Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap();
        let casos = [
            (base, "2026-12-20T12:00:00+00:00"),
            (
                base + TimeDelta::milliseconds(500),
                "2026-12-20T12:00:00.5+00:00",
            ),
            (
                base + TimeDelta::nanoseconds(100),
                "2026-12-20T12:00:00.0000001+00:00",
            ),
            (
                base + TimeDelta::nanoseconds(123_456_700),
                "2026-12-20T12:00:00.1234567+00:00",
            ),
        ];
        for (dt, esperado) in casos {
            assert_eq!(formatar_datetime_stj(&dt.fixed_offset()), esperado);
        }
    }

    #[test]
    fn formato_datetime_com_offset_negativo_igual_ao_stj() {
        // STJ: new DateTimeOffset(2026,12,20,9,30,15, -03:00).AddTicks(1000000) -> ".1-03:00"
        let dt = FixedOffset::west_opt(3 * 3600)
            .unwrap()
            .with_ymd_and_hms(2026, 12, 20, 9, 30, 15)
            .unwrap()
            + TimeDelta::milliseconds(100);
        assert_eq!(formatar_datetime_stj(&dt), "2026-12-20T09:30:15.1-03:00");
    }
}

#[cfg(test)]
pub(crate) mod testes_comuns {
    use super::Relogio;
    use chrono::{DateTime, Duration, Utc};
    use std::sync::Mutex;

    /// Relógio que só anda quando o teste manda (`RelogioFalso` do C#).
    pub(crate) struct RelogioFalso {
        agora: Mutex<DateTime<Utc>>,
    }

    impl RelogioFalso {
        pub(crate) fn new(inicio: DateTime<Utc>) -> Self {
            Self {
                agora: Mutex::new(inicio),
            }
        }

        pub(crate) fn avancar(&self, quanto: Duration) {
            let mut agora = self.agora.lock().unwrap();
            *agora += quanto;
        }
    }

    impl Relogio for RelogioFalso {
        fn agora_utc(&self) -> DateTime<Utc> {
            *self.agora.lock().unwrap()
        }
    }
}
