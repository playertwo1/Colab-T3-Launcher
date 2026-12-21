//! Sonda ponta a ponta pelo Drive (porte de `SondaDrive.cs`).
//!
//! O app grava `pedido-{id}.json` com um nonce; a VM responde com `resposta-{id}.json`
//! contendo o SHA-256 do pedido exato. Confirmação exige ID, hash e geração compatíveis.
//! O app só apaga os próprios `pedido-`/`resposta-` que registrou.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, FixedOffset, TimeDelta, Utc};
use serde::{Deserialize, Serialize};

use super::destinos::{resolver_destino, DestinoDrive};
use super::ultimo_sync::RegistroUltimoSync;
use super::{
    desserializar_sem_caixa, hex_aleatorio, serializar_datetime_stj,
    serializar_datetime_stj_opcional, sha256_hex, texto_sem_bom, Relogio,
};
use crate::arquivo::{self, ErroEscrita};

const TAMANHO_MAXIMO_ID: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoSondaDrive {
    Aguardando,
    Confirmada,
    SemRetorno,
    Rejeitada,
    /// Resposta correta, mas a VM reiniciou depois dela (ver [`reavaliar_sessao`]).
    SessaoAnterior,
}

/// Pedido gravado em `pedido-{id}.json`. Campos e formato de data iguais ao STJ do C#
/// (`criado_em` com `+00:00`, fração sem zeros finais), para o notebook ler sem diferença.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PedidoSondaDrive {
    pub id: String,
    pub nonce: String,
    #[serde(serialize_with = "serializar_datetime_stj")]
    pub criado_em: DateTime<Utc>,
}

/// Resposta da VM. Todos os campos são opcionais: resposta incompleta é tratada, não erro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RespostaSondaDrive {
    pub id: Option<String>,
    pub geracao: Option<String>,
    pub sha256: Option<String>,
    #[serde(serialize_with = "serializar_datetime_stj_opcional")]
    pub respondido_em: Option<DateTime<FixedOffset>>,
}

/// Bytes exatos do pedido, como o C# grava (`JsonSerializer.SerializeToUtf8Bytes`, sem indentação).
/// Separado de `emitir_pedido` para o teste comparar byte a byte com nonce e relógio fixos.
pub(crate) fn montar_pedido_bytes(
    id: &str,
    nonce: &str,
    criado_em: DateTime<Utc>,
) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(&PedidoSondaDrive {
        id: id.to_owned(),
        nonce: nonce.to_owned(),
        criado_em,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistroSondaAtiva {
    pub pedido: PedidoSondaDrive,
    pub sha256_pedido: String,
    pub caminho_pedido: PathBuf,
    pub caminho_resposta: PathBuf,
    pub prazo_limite: DateTime<Utc>,
    pub geracao_esperada: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoSondaDrive {
    pub estado: EstadoSondaDrive,
    pub id: String,
    pub motivo_rejeicao: Option<String>,
    pub resposta: Option<RespostaSondaDrive>,
    pub mensagem: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ErroSonda {
    #[error("o prazo da sonda deve ser positivo")]
    PrazoInvalido,
    #[error("o ID da sonda deve corresponder ao formato ^[A-Za-z0-9_-]{{1,64}}$")]
    IdInvalido,
    #[error("diretório de diagnóstico inválido: {0}")]
    DiretorioInvalido(String),
    #[error(transparent)]
    Escrita(#[from] ErroEscrita),
    #[error(transparent)]
    Io(#[from] io::Error),
}

pub struct SondaDrive {
    diretorio_diagnostico: PathBuf,
    relogio: Arc<dyn Relogio>,
    arquivos_criados: Vec<PathBuf>,
}

impl SondaDrive {
    /// Falha se a raiz ou a pasta `diagnostico` for inválida (`DiretorioInvalido`).
    /// Não cria a pasta: ela é criada ao emitir o primeiro pedido.
    pub fn new(raiz: &Path, relogio: Arc<dyn Relogio>) -> Result<Self, ErroSonda> {
        let destino = resolver_destino(raiz, DestinoDrive::OpenCodeDiagnostico);
        match destino.caminho_completo {
            Some(diretorio) if destino.valido => Ok(Self {
                diretorio_diagnostico: diretorio,
                relogio,
                arquivos_criados: Vec::new(),
            }),
            _ => Err(ErroSonda::DiretorioInvalido(
                destino
                    .mensagem_erro
                    .unwrap_or_else(|| "Diretório de diagnóstico inválido.".to_owned()),
            )),
        }
    }

    pub fn diretorio_diagnostico(&self) -> &Path {
        &self.diretorio_diagnostico
    }

    /// Regra `^[A-Za-z0-9_-]{1,64}$`, sem a exceção do .NET que aceita `\n` final.
    pub fn id_valido(id: &str) -> bool {
        (1..=TAMANHO_MAXIMO_ID).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    }

    /// Grava o pedido de forma atômica e devolve o registro da sonda ativa.
    pub fn emitir_pedido(
        &mut self,
        prazo: Duration,
        id: Option<&str>,
        geracao_esperada: Option<&str>,
    ) -> Result<RegistroSondaAtiva, ErroSonda> {
        if prazo.is_zero() {
            return Err(ErroSonda::PrazoInvalido);
        }
        let prazo = TimeDelta::from_std(prazo).map_err(|_| ErroSonda::PrazoInvalido)?;

        let id_efetivo = match id {
            Some(id) => id.to_owned(),
            None => gerar_id()?,
        };
        if !Self::id_valido(&id_efetivo) {
            return Err(ErroSonda::IdInvalido);
        }

        fs::create_dir_all(&self.diretorio_diagnostico)?;

        let agora = self.relogio.agora_utc();
        let pedido = PedidoSondaDrive {
            id: id_efetivo.clone(),
            nonce: hex_aleatorio(16)?,
            criado_em: agora,
        };
        let bytes = montar_pedido_bytes(&pedido.id, &pedido.nonce, pedido.criado_em)
            .map_err(io::Error::other)?;
        let sha256 = sha256_hex(&bytes);

        let caminho_pedido = self
            .diretorio_diagnostico
            .join(format!("pedido-{id_efetivo}.json"));
        let caminho_resposta = self
            .diretorio_diagnostico
            .join(format!("resposta-{id_efetivo}.json"));

        arquivo::gravar_bytes(&caminho_pedido, &bytes)?;
        self.registrar(caminho_pedido.clone());
        self.registrar(caminho_resposta.clone());

        Ok(RegistroSondaAtiva {
            pedido,
            sha256_pedido: sha256,
            caminho_pedido,
            caminho_resposta,
            prazo_limite: agora + prazo,
            geracao_esperada: geracao_esperada
                .filter(|geracao| !geracao.trim().is_empty())
                .map(str::to_owned),
        })
    }

    /// Lê a resposta e decide o estado. Nunca lança erro por resposta ruim: vira estado.
    pub fn verificar_resposta(&self, sonda: &RegistroSondaAtiva) -> ResultadoSondaDrive {
        let agora = self.relogio.agora_utc();
        let vencido = agora >= sonda.prazo_limite;
        let id = sonda.pedido.id.clone();
        let resultado =
            |estado, motivo: Option<&str>, resposta, mensagem: &str| ResultadoSondaDrive {
                estado,
                id: id.clone(),
                motivo_rejeicao: motivo.map(str::to_owned),
                resposta,
                mensagem: mensagem.to_owned(),
            };

        if !sonda.caminho_resposta.is_file() {
            return if vencido {
                resultado(
                    EstadoSondaDrive::SemRetorno,
                    Some("SemResposta"),
                    None,
                    "A VM não retornou a resposta da sonda dentro do prazo.",
                )
            } else {
                resultado(
                    EstadoSondaDrive::Aguardando,
                    None,
                    None,
                    "Aguardando resposta da VM.",
                )
            };
        }

        let lida = fs::read(&sonda.caminho_resposta)
            .map_err(|erro| erro.to_string())
            .and_then(|bytes| {
                desserializar_sem_caixa::<RespostaSondaDrive>(&texto_sem_bom(&bytes))
                    .map_err(|erro| erro.to_string())
            });
        let resposta = match lida {
            Ok(resposta) => resposta,
            Err(erro) => {
                return if vencido {
                    resultado(
                        EstadoSondaDrive::SemRetorno,
                        Some("RespostaParcial"),
                        None,
                        &format!("Resposta parcial ou ilegível até o fim do prazo: {erro}"),
                    )
                } else {
                    resultado(
                        EstadoSondaDrive::Aguardando,
                        Some("RespostaParcial"),
                        None,
                        "Resposta parcial ou em gravação; aguardando conclusão.",
                    )
                };
            }
        };

        let incompleta = match &resposta {
            None => true,
            Some(r) => {
                vazio(r.id.as_deref()) || vazio(r.sha256.as_deref()) || r.respondido_em.is_none()
            }
        };
        if incompleta {
            return if vencido {
                resultado(
                    EstadoSondaDrive::SemRetorno,
                    Some("RespostaIncompleta"),
                    resposta,
                    "Resposta da sonda permaneceu incompleta até o fim do prazo.",
                )
            } else {
                resultado(
                    EstadoSondaDrive::Aguardando,
                    Some("RespostaIncompleta"),
                    resposta,
                    "Resposta da sonda ainda está incompleta; aguardando.",
                )
            };
        }

        // Com `incompleta == false`, `resposta` e os campos estão presentes.
        let r = resposta.expect("resposta completa");
        let id_resposta = r.id.clone().unwrap_or_default();
        let sha_resposta = r.sha256.clone().unwrap_or_default();

        if id_resposta != sonda.pedido.id {
            return resultado(
                EstadoSondaDrive::Rejeitada,
                Some("IdDivergente"),
                Some(r),
                "A resposta recebida pertence a outra sonda (ID divergente).",
            );
        }

        if !sha_resposta.eq_ignore_ascii_case(&sonda.sha256_pedido) {
            return resultado(
                EstadoSondaDrive::Rejeitada,
                Some("HashDivergente"),
                Some(r),
                "O hash SHA-256 da resposta não confere com os bytes do pedido.",
            );
        }

        // O carimbo de `respondido_em` não é comparado: relógios da VM e do PC divergem e a VM
        // arredonda para segundos. O hash do pedido, com nonce aleatório, já prova que é recente.

        if let Some(esperada) = &sonda.geracao_esperada {
            if r.geracao.as_deref() != Some(esperada.as_str()) {
                let veio = r.geracao.clone().unwrap_or_else(|| "ausente".to_owned());
                let mensagem = format!(
                    "A resposta veio da geração '{veio}', diferente da geração atual '{esperada}'."
                );
                return ResultadoSondaDrive {
                    estado: EstadoSondaDrive::Rejeitada,
                    id: id.clone(),
                    motivo_rejeicao: Some("OutraGeracao".to_owned()),
                    resposta: Some(r),
                    mensagem,
                };
            }
        }

        resultado(
            EstadoSondaDrive::Confirmada,
            None,
            Some(r),
            "Sonda ponta a ponta confirmada com ID, hash e geração compatíveis.",
        )
    }

    /// Remove só os `pedido-`/`resposta-` registrados por esta instância. Devolve quantos apagou.
    pub fn limpar_proprios_arquivos(&mut self) -> usize {
        let mut removidos = 0;
        for caminho in std::mem::take(&mut self.arquivos_criados) {
            let nome = caminho
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if !nome.starts_with("pedido-") && !nome.starts_with("resposta-") {
                continue;
            }
            if caminho.is_file() && fs::remove_file(&caminho).is_ok() {
                removidos += 1;
            }
        }
        removidos
    }

    fn registrar(&mut self, caminho: PathBuf) {
        let chave = caminho.to_string_lossy().to_lowercase();
        if !self
            .arquivos_criados
            .iter()
            .any(|existente| existente.to_string_lossy().to_lowercase() == chave)
        {
            self.arquivos_criados.push(caminho);
        }
    }
}

/// Rebaixa uma confirmação quando o último sync é de outra geração e posterior à resposta.
/// Os dois instantes vêm do relógio da VM. Sem geração ou data, o resultado não muda.
pub fn reavaliar_sessao(
    mut resultado: ResultadoSondaDrive,
    ultimo: Option<&RegistroUltimoSync>,
) -> ResultadoSondaDrive {
    let anterior = resultado.estado == EstadoSondaDrive::Confirmada
        && resultado
            .resposta
            .as_ref()
            .zip(ultimo)
            .is_some_and(|(resposta, sync)| {
                !vazio(resposta.geracao.as_deref())
                    && !vazio(sync.geracao.as_deref())
                    && resposta.geracao != sync.geracao
                    && resposta
                        .respondido_em
                        .zip(sync.quando)
                        .is_some_and(|(respondido, quando)| quando > respondido)
            });
    if anterior {
        resultado.estado = EstadoSondaDrive::SessaoAnterior;
        resultado.mensagem = "A resposta é de uma sessão anterior da VM, que reiniciou depois dela. \
                              Emita um novo pedido de sonda."
            .to_owned();
    }
    resultado
}

/// ID novo no formato `sonda-` + 32 hex: 16 bytes aleatórios, como `Guid.NewGuid():N` do C#.
pub fn gerar_id() -> io::Result<String> {
    Ok(format!("sonda-{}", hex_aleatorio(16)?))
}

fn vazio(texto: Option<&str>) -> bool {
    texto.is_none_or(|t| t.trim().is_empty())
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::drive::testes_comuns::RelogioFalso;
    use chrono::{Duration as CronoDuracao, TimeZone};
    use tempfile::TempDir;

    fn sonda_em(pasta: &TempDir, relogio: Arc<RelogioFalso>) -> SondaDrive {
        SondaDrive::new(pasta.path(), relogio).expect("sonda")
    }

    /// C#: DriveTestes.SondaDrive_IdInvalido_Rejeita (linha 167)
    #[test]
    fn sonda_drive_id_invalido_rejeita() {
        let pasta = TempDir::new().unwrap();
        let relogio = Arc::new(RelogioFalso::new(
            Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap(),
        ));
        let mut sonda = sonda_em(&pasta, relogio);

        assert!(!SondaDrive::id_valido("../ruim"));
        assert!(!SondaDrive::id_valido(""));
        assert!(SondaDrive::id_valido("sonda_abc-123"));
        // Diferença do C#: o .NET aceitaria "abc\n" (o `$` casa antes de \n final). Aqui não.
        assert!(!SondaDrive::id_valido("abc\n"));
        assert!(!SondaDrive::id_valido(&"a".repeat(65)));
        assert!(SondaDrive::id_valido(&"a".repeat(64)));

        let erro = sonda
            .emitir_pedido(Duration::from_secs(5), Some("invalido/id"), None)
            .unwrap_err();
        assert!(matches!(erro, ErroSonda::IdInvalido));
    }

    /// C#: DriveTestes.SondaDrive_SondaAntigaOutraGeracaoParcialEConfirmada (linha 178)
    #[test]
    fn sonda_drive_sonda_antiga_outra_geracao_parcial_e_confirmada() {
        let inicio = Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap();
        let relogio = Arc::new(RelogioFalso::new(inicio));
        let pasta = TempDir::new().unwrap();
        let mut sonda = sonda_em(&pasta, Arc::clone(&relogio));

        let ativa = sonda
            .emitir_pedido(Duration::from_secs(30), Some("teste-1"), Some("ger-atual"))
            .unwrap();

        // Resposta ainda ausente -> Aguardando.
        assert_eq!(
            sonda.verificar_resposta(&ativa).estado,
            EstadoSondaDrive::Aguardando
        );

        // Resposta parcial dentro do prazo -> Aguardando.
        fs::write(&ativa.caminho_resposta, r#"{"id":"teste-1""#).unwrap();
        assert_eq!(
            sonda.verificar_resposta(&ativa).estado,
            EstadoSondaDrive::Aguardando
        );

        // Resposta de um pedido anterior (outro hash) -> Rejeitada por hash.
        let antiga = RespostaSondaDrive {
            id: Some("teste-1".into()),
            geracao: Some("ger-atual".into()),
            sha256: Some("a".repeat(64)),
            respondido_em: Some(inicio.fixed_offset() + CronoDuracao::seconds(2)),
        };
        gravar_resposta(&ativa, &antiga);
        let res_antiga = sonda.verificar_resposta(&ativa);
        assert_eq!(res_antiga.estado, EstadoSondaDrive::Rejeitada);
        assert_eq!(
            res_antiga.motivo_rejeicao.as_deref(),
            Some("HashDivergente")
        );

        // Outra geração -> Rejeitada por geração.
        let outra_geracao = RespostaSondaDrive {
            id: Some("teste-1".into()),
            geracao: Some("ger-velha".into()),
            sha256: Some(ativa.sha256_pedido.clone()),
            respondido_em: Some(inicio.fixed_offset() + CronoDuracao::seconds(2)),
        };
        gravar_resposta(&ativa, &outra_geracao);
        let res_geracao = sonda.verificar_resposta(&ativa);
        assert_eq!(res_geracao.estado, EstadoSondaDrive::Rejeitada);
        assert_eq!(res_geracao.motivo_rejeicao.as_deref(), Some("OutraGeracao"));

        // Válida, com relógio da VM atrasado -> Confirmada (carimbo não é comparado).
        let valida = RespostaSondaDrive {
            id: Some("teste-1".into()),
            geracao: Some("ger-atual".into()),
            sha256: Some(ativa.sha256_pedido.clone()),
            respondido_em: Some(inicio.fixed_offset() - CronoDuracao::seconds(3)),
        };
        gravar_resposta(&ativa, &valida);
        assert_eq!(
            sonda.verificar_resposta(&ativa).estado,
            EstadoSondaDrive::Confirmada
        );

        // Prazo esgotado com resposta parcial -> SemRetorno.
        let ativa2 = sonda
            .emitir_pedido(Duration::from_secs(10), Some("teste-2"), Some("ger-atual"))
            .unwrap();
        let alheio = sonda
            .diretorio_diagnostico()
            .join("pedido-de-outra-instancia.json");
        fs::write(&alheio, "{}").unwrap();
        fs::write(&ativa2.caminho_resposta, "{parcial").unwrap();
        relogio.avancar(CronoDuracao::seconds(11));
        assert_eq!(
            sonda.verificar_resposta(&ativa2).estado,
            EstadoSondaDrive::SemRetorno
        );

        // Limpa somente os próprios arquivos (2 pedidos + 2 respostas).
        assert_eq!(sonda.limpar_proprios_arquivos(), 4);
        assert!(alheio.is_file());
    }

    #[test]
    fn confirmacao_vira_sessao_anterior_so_com_outra_geracao_e_sync_posterior() {
        let respondido = Utc
            .with_ymd_and_hms(2026, 12, 20, 12, 0, 0)
            .unwrap()
            .fixed_offset();
        let depois = Some(respondido + CronoDuracao::seconds(1));
        let avaliar = |estado, geracao: Option<&str>, do_sync: Option<&str>, quando| {
            let resultado = ResultadoSondaDrive {
                estado,
                id: "s".into(),
                motivo_rejeicao: None,
                resposta: Some(RespostaSondaDrive {
                    id: Some("s".into()),
                    geracao: geracao.map(str::to_owned),
                    sha256: Some("a".into()),
                    respondido_em: Some(respondido),
                }),
                mensagem: String::new(),
            };
            let sync = RegistroUltimoSync {
                quando,
                motivo: None,
                resultado: None,
                geracao: do_sync.map(str::to_owned),
                detalhe: None,
            };
            reavaliar_sessao(resultado, Some(&sync)).estado
        };
        use EstadoSondaDrive as E;

        assert_eq!(avaliar(E::Confirmada, Some("g1"), Some("g2"), depois), E::SessaoAnterior);
        // Mesma geração, sync anterior ou no mesmo instante, ou dado ausente: não muda.
        assert_eq!(avaliar(E::Confirmada, Some("g1"), Some("g1"), depois), E::Confirmada);
        assert_eq!(avaliar(E::Confirmada, Some("g1"), Some("g2"), Some(respondido)), E::Confirmada);
        let antes = Some(respondido - CronoDuracao::seconds(1));
        assert_eq!(avaliar(E::Confirmada, Some("g1"), Some("g2"), antes), E::Confirmada);
        assert_eq!(avaliar(E::Confirmada, None, Some("g2"), depois), E::Confirmada);
        assert_eq!(avaliar(E::Confirmada, Some("g1"), None, depois), E::Confirmada);
        assert_eq!(avaliar(E::Confirmada, Some("g1"), Some(" "), depois), E::Confirmada);
        assert_eq!(avaliar(E::Confirmada, Some("g1"), Some("g2"), None), E::Confirmada);
        // Só uma confirmação pode ser rebaixada.
        assert_eq!(avaliar(E::Rejeitada, Some("g1"), Some("g2"), depois), E::Rejeitada);
    }

    fn gravar_resposta(ativa: &RegistroSondaAtiva, resposta: &RespostaSondaDrive) {
        fs::write(
            &ativa.caminho_resposta,
            serde_json::to_string(resposta).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn pedido_gravado_tem_hash_dos_bytes_e_campos_do_contrato() {
        let inicio = Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap();
        let pasta = TempDir::new().unwrap();
        let mut sonda = sonda_em(&pasta, Arc::new(RelogioFalso::new(inicio)));

        let ativa = sonda
            .emitir_pedido(Duration::from_secs(30), None, Some("  "))
            .unwrap();
        let bytes = fs::read(&ativa.caminho_pedido).unwrap();
        assert_eq!(sha256_hex(&bytes), ativa.sha256_pedido);
        assert!(
            ativa.geracao_esperada.is_none(),
            "geração em branco vira ausente"
        );

        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["id"].as_str().unwrap().len(), "sonda-".len() + 32);
        assert_eq!(json["nonce"].as_str().unwrap().len(), 32);
        assert!(json["criado_em"].is_string());
        assert_eq!(ativa.prazo_limite, inicio + CronoDuracao::seconds(30));
    }

    #[test]
    fn emitir_com_prazo_zero_e_recusado() {
        let pasta = TempDir::new().unwrap();
        let mut sonda = sonda_em(&pasta, Arc::new(RelogioFalso::new(Utc::now())));
        let erro = sonda.emitir_pedido(Duration::ZERO, None, None).unwrap_err();
        assert!(matches!(erro, ErroSonda::PrazoInvalido));
    }

    /// Bytes do pedido batem com o que o `System.Text.Json` do C# grava para o mesmo
    /// `PedidoSondaDrive` (id, nonce e `criado_em` fixos). Esperado derivado do C#:
    /// `JsonSerializer.Serialize(new PedidoSondaDrive(id, nonce, criadoEm), OpcoesJson)`
    /// com `WriteIndented = false`, rodado com System.Text.Json 10 no SDK do .NET.
    #[test]
    fn pedido_bytes_identicos_ao_stj_do_csharp() {
        const NONCE: &str = "00112233445566778899aabbccddeeff";
        let base = Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap();
        let casos = [
            (
                base,
                r#"{"id":"teste-1","nonce":"00112233445566778899aabbccddeeff","criado_em":"2026-12-20T12:00:00+00:00"}"#,
            ),
            (
                base + CronoDuracao::milliseconds(500),
                r#"{"id":"teste-1","nonce":"00112233445566778899aabbccddeeff","criado_em":"2026-12-20T12:00:00.5+00:00"}"#,
            ),
            (
                base + CronoDuracao::nanoseconds(100),
                r#"{"id":"teste-1","nonce":"00112233445566778899aabbccddeeff","criado_em":"2026-12-20T12:00:00.0000001+00:00"}"#,
            ),
            (
                base + CronoDuracao::nanoseconds(123_456_700),
                r#"{"id":"teste-1","nonce":"00112233445566778899aabbccddeeff","criado_em":"2026-12-20T12:00:00.1234567+00:00"}"#,
            ),
        ];
        for (criado_em, esperado) in casos {
            let bytes = montar_pedido_bytes("teste-1", NONCE, criado_em).unwrap();
            assert_eq!(
                String::from_utf8(bytes).unwrap(),
                esperado,
                "criado_em {criado_em}"
            );
        }
    }

    #[test]
    fn resposta_com_respondido_em_usa_formato_stj() {
        let resposta = RespostaSondaDrive {
            id: Some("teste-1".into()),
            geracao: Some("g1".into()),
            sha256: Some("ab".into()),
            respondido_em: Some(
                Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0)
                    .unwrap()
                    .fixed_offset(),
            ),
        };
        assert_eq!(
            serde_json::to_string(&resposta).unwrap(),
            r#"{"id":"teste-1","geracao":"g1","sha256":"ab","respondido_em":"2026-12-20T12:00:00+00:00"}"#
        );
    }

    #[test]
    fn hex_aleatorio_tem_tamanho_e_nao_repete() {
        let a = hex_aleatorio(16).unwrap();
        let b = hex_aleatorio(16).unwrap();
        assert_eq!(a.len(), 32);
        assert!(a
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        assert_ne!(a, b);
    }
}
