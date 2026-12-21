//! Estados do Google Drive Desktop (porte de `EstadoDrive.cs`).
//!
//! Instalação, execução do app e sincronização ficam separados: app aberto não prova que o
//! arquivo chegou. Sem prova válida da outra ponta, a transferência fica `Desconhecido`.

use std::io;
use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EstadoInstalacaoDrive {
    Desconhecido,
    Instalado,
    NaoInstalado,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EstadoExecucaoDrive {
    Desconhecido,
    EmExecucao,
    Parado,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EstadoAcessoRaizDrive {
    Desconhecido,
    NaoConfigurada,
    Acessivel,
    Inacessivel,
    Ausente,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DisponibilidadeLocalArquivo {
    Desconhecida,
    SomenteNaNuvem,
    DisponivelLocalmente,
    Ausente,
    Erro,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EstadoTransferenciaArquivo {
    Desconhecido,
    Enviado,
    RecebidoPelaVm,
    RecebidoPeloPc,
    Pendente,
    Erro,
}

/// Prova emitida pela outra ponta (VM ou PC) para comprovar envio ou recebimento.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvaTransferencia {
    pub emitida_pela_vm: bool,
    pub sha256: Option<String>,
    pub tamanho_bytes: Option<i64>,
    pub quando: Option<DateTime<Utc>>,
    pub geracao: Option<String>,
    pub origem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoArquivoDrive {
    pub caminho: String,
    pub disponibilidade_local: DisponibilidadeLocalArquivo,
    pub transferencia: EstadoTransferenciaArquivo,
    pub detalhe: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoDrive {
    pub instalacao: EstadoInstalacaoDrive,
    pub execucao: EstadoExecucaoDrive,
    pub acesso_raiz: EstadoAcessoRaizDrive,
    pub raiz_selecionada: Option<String>,
    pub raiz_escolhida_ausente: bool,
    pub sincronizacao_vm: EstadoTransferenciaArquivo,
    pub mensagem: Option<String>,
}

impl EstadoDrive {
    /// Transferência vista do lado de quem recebe (`AvaliarTransferencia`).
    pub fn avaliar_transferencia(
        vm_conectada: bool,
        erro_detectado: bool,
        pendencia_local: bool,
        prova: Option<&ProvaTransferencia>,
    ) -> EstadoTransferenciaArquivo {
        if erro_detectado {
            return EstadoTransferenciaArquivo::Erro;
        }
        if pendencia_local {
            return EstadoTransferenciaArquivo::Pendente;
        }
        let prova = match prova {
            Some(prova) if vm_conectada => prova,
            _ => return EstadoTransferenciaArquivo::Desconhecido,
        };
        if vazio(prova.sha256.as_deref()) && prova.tamanho_bytes.is_none() {
            return EstadoTransferenciaArquivo::Desconhecido;
        }
        if prova.emitida_pela_vm {
            EstadoTransferenciaArquivo::RecebidoPelaVm
        } else {
            EstadoTransferenciaArquivo::RecebidoPeloPc
        }
    }

    /// Envio confirmado só com prova de recebimento emitida pela VM (`ConfirmarEnvio`).
    pub fn confirmar_envio(
        gravacao_local_concluida: bool,
        erro_detectado: bool,
        prova_recebimento_vm: Option<&ProvaTransferencia>,
    ) -> EstadoTransferenciaArquivo {
        if erro_detectado {
            return EstadoTransferenciaArquivo::Erro;
        }
        if !gravacao_local_concluida {
            return EstadoTransferenciaArquivo::Pendente;
        }
        let prova = match prova_recebimento_vm {
            Some(prova) if prova.emitida_pela_vm => prova,
            _ => return EstadoTransferenciaArquivo::Desconhecido,
        };
        if vazio(prova.sha256.as_deref()) {
            EstadoTransferenciaArquivo::Enviado
        } else {
            EstadoTransferenciaArquivo::RecebidoPelaVm
        }
    }
}

/// Bits de atributo do Windows que indicam conteúdo só na nuvem (sem baixar o arquivo).
pub const ATRIBUTO_RECALL_ON_OPEN: u32 = 0x0004_0000;
pub const ATRIBUTO_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
pub const ATRIBUTO_OFFLINE: u32 = 0x0000_1000;

/// Fonte de existência e atributos (`IProvedorAtributosArquivo`). Falsos nos testes.
pub trait IProvedorAtributosArquivo: Send + Sync {
    fn existe(&self, caminho: &Path) -> bool;
    /// Atributos do Windows (`FileAttributes` como bits). Erro de E/S vira `Erro` no resultado.
    fn obter_atributos(&self, caminho: &Path) -> io::Result<u32>;
}

/// Implementação real. Fora do Windows os atributos são zero (não há conteúdo sob demanda).
#[derive(Debug, Default, Clone, Copy)]
pub struct ProvedorAtributosArquivoSistema;

impl IProvedorAtributosArquivo for ProvedorAtributosArquivoSistema {
    fn existe(&self, caminho: &Path) -> bool {
        // Só "não encontrado" é ausência; outro erro segue para `obter_atributos` e vira `Erro`.
        !matches!(std::fs::metadata(caminho), Err(erro) if erro.kind() == io::ErrorKind::NotFound)
    }

    fn obter_atributos(&self, caminho: &Path) -> io::Result<u32> {
        atributos_do_sistema(caminho)
    }
}

#[cfg(windows)]
fn atributos_do_sistema(caminho: &Path) -> io::Result<u32> {
    use std::os::windows::fs::MetadataExt;
    Ok(std::fs::metadata(caminho)?.file_attributes())
}

#[cfg(not(windows))]
fn atributos_do_sistema(caminho: &Path) -> io::Result<u32> {
    std::fs::metadata(caminho).map(|_| 0)
}

/// Inspeciona atributos sem abrir nem baixar o conteúdo (`InspetorAtributosDrive`).
pub struct InspetorAtributosDrive;

impl InspetorAtributosDrive {
    pub fn classificar_atributos(atributos: u32) -> DisponibilidadeLocalArquivo {
        let somente_nuvem = atributos & ATRIBUTO_RECALL_ON_DATA_ACCESS != 0
            || atributos & ATRIBUTO_RECALL_ON_OPEN != 0
            || atributos & ATRIBUTO_OFFLINE != 0;
        if somente_nuvem {
            DisponibilidadeLocalArquivo::SomenteNaNuvem
        } else {
            DisponibilidadeLocalArquivo::DisponivelLocalmente
        }
    }

    pub fn inspecionar(
        caminho: &str,
        provedor: &dyn IProvedorAtributosArquivo,
        transferencia: EstadoTransferenciaArquivo,
    ) -> EstadoArquivoDrive {
        let erro = |detalhe: String| EstadoArquivoDrive {
            caminho: caminho.to_owned(),
            disponibilidade_local: DisponibilidadeLocalArquivo::Erro,
            transferencia,
            detalhe: Some(detalhe),
        };

        if caminho.trim().is_empty() {
            return erro("Caminho não informado.".to_owned());
        }

        let caminho_fs = Path::new(caminho);
        if !provedor.existe(caminho_fs) {
            return EstadoArquivoDrive {
                caminho: caminho.to_owned(),
                disponibilidade_local: DisponibilidadeLocalArquivo::Ausente,
                transferencia,
                detalhe: Some("Caminho não encontrado.".to_owned()),
            };
        }

        match provedor.obter_atributos(caminho_fs) {
            Ok(atributos) => {
                let disponibilidade = Self::classificar_atributos(atributos);
                let detalhe = if disponibilidade == DisponibilidadeLocalArquivo::SomenteNaNuvem {
                    "Item disponível apenas na nuvem (não foi baixado)."
                } else {
                    "Item disponível localmente."
                };
                EstadoArquivoDrive {
                    caminho: caminho.to_owned(),
                    disponibilidade_local: disponibilidade,
                    transferencia,
                    detalhe: Some(detalhe.to_owned()),
                }
            }
            Err(erro_io) => erro(format!("Não foi possível ler os atributos: {erro_io}")),
        }
    }
}

/// Estado de uma pasta pelos atributos: nada é aberto, listado, baixado ou criado.
/// O detalhe nunca afirma que o conteúdo chegou à nuvem: o atributo local não prova isso.
pub fn inspecionar_pasta(
    caminho: &Path,
    provedor: &dyn IProvedorAtributosArquivo,
) -> (DisponibilidadeLocalArquivo, String) {
    use DisponibilidadeLocalArquivo as D;
    let estado = InspetorAtributosDrive::inspecionar(
        &caminho.to_string_lossy(),
        provedor,
        EstadoTransferenciaArquivo::Desconhecido,
    );
    let detalhe = match estado.disponibilidade_local {
        D::DisponivelLocalmente if caminho.is_file() => {
            return (D::Erro, "Existe um arquivo no lugar desta pasta.".to_owned());
        }
        D::DisponivelLocalmente => {
            // O Drive em streaming apresenta tudo com atributos comuns (conferido em 135.0.1.0).
            "Pasta encontrada neste PC. Em modo streaming o Windows não informa se o conteúdo já foi \
             baixado, e isso não prova que ele chegou à nuvem."
                .to_owned()
        }
        D::SomenteNaNuvem => {
            "Pasta marcada como disponível só na nuvem (nada foi baixado).".to_owned()
        }
        D::Ausente => "Pasta não encontrada neste PC. O aplicativo não a cria.".to_owned(),
        D::Desconhecida | D::Erro => estado.detalhe.unwrap_or_default(),
    };
    (estado.disponibilidade_local, detalhe)
}

fn vazio(texto: Option<&str>) -> bool {
    texto.is_none_or(|t| t.trim().is_empty())
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn prova(
        emitida_pela_vm: bool,
        sha256: Option<&str>,
        tamanho: Option<i64>,
    ) -> ProvaTransferencia {
        ProvaTransferencia {
            emitida_pela_vm,
            sha256: sha256.map(str::to_owned),
            tamanho_bytes: tamanho,
            quando: None,
            geracao: Some("g1".to_owned()),
            origem: Some("vm1".to_owned()),
        }
    }

    /// C#: DriveTestes.EstadosSeparados_AppAbertoSemVm_PermaneceDesconhecido (linha 28)
    #[test]
    fn estados_separados_app_aberto_sem_vm_permanece_desconhecido() {
        let estado = EstadoDrive::avaliar_transferencia(false, false, false, None);
        assert_eq!(estado, EstadoTransferenciaArquivo::Desconhecido);

        let envio_sem_prova = EstadoDrive::confirmar_envio(true, false, None);
        assert_eq!(envio_sem_prova, EstadoTransferenciaArquivo::Desconhecido);

        let prova_vm = prova(true, Some("abc123"), Some(10));
        assert_eq!(
            EstadoDrive::avaliar_transferencia(true, false, false, Some(&prova_vm)),
            EstadoTransferenciaArquivo::RecebidoPelaVm
        );
    }

    /// C#: DriveTestes.InspetorAtributos_PastaOuArquivoOffline_ClassificaSomenteNaNuvemSemAbrir (linha 62, caso RecallOnDataAccess)
    #[test]
    fn inspetor_atributos_recall_on_data_access_classifica_somente_na_nuvem_sem_abrir() {
        verificar_somente_nuvem(ATRIBUTO_RECALL_ON_DATA_ACCESS);
    }

    /// C#: DriveTestes.InspetorAtributos_PastaOuArquivoOffline_ClassificaSomenteNaNuvemSemAbrir (linha 62, caso RecallOnOpen)
    #[test]
    fn inspetor_atributos_recall_on_open_classifica_somente_na_nuvem_sem_abrir() {
        verificar_somente_nuvem(ATRIBUTO_RECALL_ON_OPEN);
    }

    /// C#: DriveTestes.InspetorAtributos_PastaOuArquivoOffline_ClassificaSomenteNaNuvemSemAbrir (linha 62, caso Offline)
    #[test]
    fn inspetor_atributos_offline_classifica_somente_na_nuvem_sem_abrir() {
        verificar_somente_nuvem(ATRIBUTO_OFFLINE);
    }

    fn verificar_somente_nuvem(atributos: u32) {
        let provedor = ProvedorAtributosFalso {
            existe: true,
            atributos,
            chamadas: AtomicUsize::new(0),
        };
        let resultado = InspetorAtributosDrive::inspecionar(
            r"Z:\Meu Drive\arquivo.bin",
            &provedor,
            EstadoTransferenciaArquivo::Desconhecido,
        );
        assert_eq!(
            resultado.disponibilidade_local,
            DisponibilidadeLocalArquivo::SomenteNaNuvem
        );
        assert_eq!(
            resultado.transferencia,
            EstadoTransferenciaArquivo::Desconhecido
        );
        assert_eq!(provedor.chamadas.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn inspetor_caminho_ausente_e_vazio_nao_consulta_atributos() {
        let provedor = ProvedorAtributosFalso {
            existe: false,
            atributos: 0,
            chamadas: AtomicUsize::new(0),
        };
        let ausente = InspetorAtributosDrive::inspecionar(
            r"Z:\nada.bin",
            &provedor,
            EstadoTransferenciaArquivo::Desconhecido,
        );
        assert_eq!(
            ausente.disponibilidade_local,
            DisponibilidadeLocalArquivo::Ausente
        );
        let vazio = InspetorAtributosDrive::inspecionar(
            "  ",
            &provedor,
            EstadoTransferenciaArquivo::Desconhecido,
        );
        assert_eq!(
            vazio.disponibilidade_local,
            DisponibilidadeLocalArquivo::Erro
        );
        assert_eq!(provedor.chamadas.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn pasta_do_disco_e_inspecionada_sem_criar_e_sem_prometer_nuvem() {
        let base = tempfile::TempDir::new().unwrap();
        let sistema = ProvedorAtributosArquivoSistema;

        let (estado, detalhe) = inspecionar_pasta(base.path(), &sistema);
        assert_eq!(estado, DisponibilidadeLocalArquivo::DisponivelLocalmente);
        assert!(detalhe.contains("não prova"), "{detalhe}");

        let ausente = base.path().join("nao-existe");
        assert_eq!(
            inspecionar_pasta(&ausente, &sistema).0,
            DisponibilidadeLocalArquivo::Ausente
        );
        assert!(!ausente.exists());

        let arquivo = base.path().join("arquivo");
        std::fs::write(&arquivo, "x").unwrap();
        assert_eq!(
            inspecionar_pasta(&arquivo, &sistema).0,
            DisponibilidadeLocalArquivo::Erro
        );
    }

    #[test]
    fn confirmar_envio_exige_prova_da_vm() {
        let prova_com_hash = prova(true, Some("abc"), None);
        assert_eq!(
            EstadoDrive::confirmar_envio(true, false, Some(&prova_com_hash)),
            EstadoTransferenciaArquivo::RecebidoPelaVm
        );
        let prova_sem_hash = prova(true, None, None);
        assert_eq!(
            EstadoDrive::confirmar_envio(true, false, Some(&prova_sem_hash)),
            EstadoTransferenciaArquivo::Enviado
        );
        let prova_do_pc = prova(false, Some("abc"), None);
        assert_eq!(
            EstadoDrive::confirmar_envio(true, false, Some(&prova_do_pc)),
            EstadoTransferenciaArquivo::Desconhecido
        );
        assert_eq!(
            EstadoDrive::confirmar_envio(false, false, None),
            EstadoTransferenciaArquivo::Pendente
        );
        assert_eq!(
            EstadoDrive::confirmar_envio(true, true, None),
            EstadoTransferenciaArquivo::Erro
        );
    }

    struct ProvedorAtributosFalso {
        existe: bool,
        atributos: u32,
        chamadas: AtomicUsize,
    }

    impl IProvedorAtributosArquivo for ProvedorAtributosFalso {
        fn existe(&self, _caminho: &Path) -> bool {
            self.existe
        }

        fn obter_atributos(&self, _caminho: &Path) -> io::Result<u32> {
            self.chamadas.fetch_add(1, Ordering::SeqCst);
            Ok(self.atributos)
        }
    }
}
