//! Localiza a pasta "Meu Drive" (porte de `LocalizadorDrive` em `LocalizadorDrive.cs`).
//!
//! Regras:
//! - Uma escolha explícita do usuário prevalece; se ela sumiu, o localizador NÃO troca de pasta sozinho.
//! - Cada unidade é sondada com limite de tempo: uma unidade lenta não trava a busca.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use super::ambiente::IProvedorAmbienteDrive;
use super::OperacaoCancelada;

const NOMES_PASTAS_RAIZ: [&str; 2] = ["Meu Drive", "My Drive"];
const SUBPASTAS_ESPELHADAS_PERFIL: [&str; 3] = ["Google Drive", "My Drive", "Meu Drive"];

/// Limite por unidade quando não se informa outro (750 ms no C#).
pub const TEMPO_LIMITE_PADRAO_POR_UNIDADE: Duration = Duration::from_millis(750);

const ORIGEM_ESCOLHA_USUARIO: &str = "Escolha do usuário";
const ORIGEM_PERFIL: &str = "Pasta espelhada do perfil";

/// Quando a pessoa escolhe a unidade (`G:\`) em vez do Meu Drive, devolve a subpasta certa.
/// `None` se a escolhida já é o Meu Drive ou não tem essa subpasta. Só lê.
pub fn sugerir_meu_drive(
    ambiente: &dyn IProvedorAmbienteDrive,
    escolhida: &Path,
) -> Option<PathBuf> {
    // `G:\` não tem `file_name`: segue para a procura da subpasta.
    let nome = escolhida.file_name().map(|n| n.to_string_lossy().to_lowercase());
    if nome.is_some_and(|nome| NOMES_PASTAS_RAIZ.iter().any(|raiz| raiz.to_lowercase() == nome)) {
        return None;
    }
    NOMES_PASTAS_RAIZ
        .iter()
        .map(|raiz| escolhida.join(raiz))
        .find(|candidata| matches!(ambiente.diretorio_existe(candidata), Ok(true)))
}

/// Uma pasta candidata avaliada. `tempo_esgotado` distingue "não existe" de "não respondeu".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidataRaizDrive {
    pub caminho: PathBuf,
    pub origem: String,
    pub acessivel: bool,
    pub tempo_esgotado: bool,
    pub detalhe: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoLocalizacaoDrive {
    pub raiz_efetiva: Option<PathBuf>,
    pub escolha_usuario_prevaleceu: bool,
    pub raiz_escolhida_ausente: bool,
    pub candidatas: Vec<CandidataRaizDrive>,
    pub aviso: Option<String>,
}

pub struct LocalizadorDrive {
    ambiente: Arc<dyn IProvedorAmbienteDrive>,
    tempo_limite_por_unidade: Duration,
}

impl LocalizadorDrive {
    /// `tempo_limite_por_unidade` nulo ou zero usa o padrão (750 ms), como no C#.
    pub fn new(
        ambiente: Arc<dyn IProvedorAmbienteDrive>,
        tempo_limite_por_unidade: Option<Duration>,
    ) -> Self {
        Self {
            ambiente,
            tempo_limite_por_unidade: tempo_limite_por_unidade
                .filter(|tempo| !tempo.is_zero())
                .unwrap_or(TEMPO_LIMITE_PADRAO_POR_UNIDADE),
        }
    }

    pub async fn localizar(
        &self,
        raiz_escolhida_usuario: Option<&Path>,
        cancelamento: &CancellationToken,
    ) -> Result<ResultadoLocalizacaoDrive, OperacaoCancelada> {
        let mut candidatas: Vec<CandidataRaizDrive> = Vec::new();
        // Chaves em minúsculas: a comparação do C# é `OrdinalIgnoreCase`.
        let mut vistas: HashSet<String> = HashSet::new();

        for unidade in self.ambiente.listar_raizes_unidades() {
            verificar_cancelamento(cancelamento)?;
            for nome in NOMES_PASTAS_RAIZ {
                let candidato = Path::new(&unidade).join(nome);
                if !vistas.insert(chave(&candidato)) {
                    continue;
                }
                let origem = format!("Unidade {unidade}");
                let avaliacao = self.sondar(candidato, &origem, cancelamento).await?;
                if avaliacao.acessivel || avaliacao.tempo_esgotado {
                    candidatas.push(avaliacao);
                }
            }
        }

        if let Some(perfil) = self.ambiente.obter_pasta_perfil_usuario() {
            let perfil = PathBuf::from(perfil);
            for pasta in SUBPASTAS_ESPELHADAS_PERFIL {
                verificar_cancelamento(cancelamento)?;
                let base_perfil = perfil.join(pasta);
                if vistas.insert(chave(&base_perfil)) {
                    let avaliacao = self
                        .sondar(base_perfil.clone(), ORIGEM_PERFIL, cancelamento)
                        .await?;
                    if avaliacao.acessivel || avaliacao.tempo_esgotado {
                        candidatas.push(avaliacao);
                    }
                }

                for nome in NOMES_PASTAS_RAIZ {
                    let aninhado = base_perfil.join(nome);
                    if !vistas.insert(chave(&aninhado)) {
                        continue;
                    }
                    let avaliacao = self.sondar(aninhado, ORIGEM_PERFIL, cancelamento).await?;
                    if avaliacao.acessivel || avaliacao.tempo_esgotado {
                        candidatas.push(avaliacao);
                    }
                }
            }
        }

        if let Some(escolha) = raiz_escolhida_usuario
            .filter(|raiz| !raiz.as_os_str().to_string_lossy().trim().is_empty())
        {
            let sondagem = self
                .sondar(escolha.to_path_buf(), ORIGEM_ESCOLHA_USUARIO, cancelamento)
                .await?;

            if sondagem.acessivel {
                if vistas.insert(chave(escolha)) {
                    candidatas.insert(0, sondagem);
                }
                return Ok(ResultadoLocalizacaoDrive {
                    raiz_efetiva: Some(escolha.to_path_buf()),
                    escolha_usuario_prevaleceu: true,
                    raiz_escolhida_ausente: false,
                    candidatas,
                    aviso: None,
                });
            }

            let motivo = if sondagem.tempo_esgotado {
                format!(
                    "A raiz escolhida pelo usuário ('{}') não respondeu dentro do limite de {} ms.",
                    escolha.display(),
                    self.tempo_limite_por_unidade.as_millis()
                )
            } else {
                format!(
                    "A raiz escolhida pelo usuário ('{}') não está acessível ou foi removida.",
                    escolha.display()
                )
            };

            return Ok(ResultadoLocalizacaoDrive {
                raiz_efetiva: None,
                escolha_usuario_prevaleceu: true,
                raiz_escolhida_ausente: true,
                candidatas,
                aviso: Some(format!(
                    "{motivo} O aplicativo não trocará de pasta automaticamente."
                )),
            });
        }

        let primeira_acessivel = candidatas
            .iter()
            .find(|c| c.acessivel)
            .map(|c| c.caminho.clone());
        let aviso = match primeira_acessivel {
            Some(_) => None,
            None => Some("Nenhuma pasta Meu Drive acessível foi encontrada.".to_owned()),
        };
        Ok(ResultadoLocalizacaoDrive {
            raiz_efetiva: primeira_acessivel,
            escolha_usuario_prevaleceu: false,
            raiz_escolhida_ausente: false,
            candidatas,
            aviso,
        })
    }

    /// Sonda um diretório em thread de bloqueio com limite de tempo. Quando o limite
    /// vence, a thread continua até o fim (como o `Task.Run` do C#), mas o resultado já é "tempo esgotado".
    async fn sondar(
        &self,
        caminho: PathBuf,
        origem: &str,
        cancelamento: &CancellationToken,
    ) -> Result<CandidataRaizDrive, OperacaoCancelada> {
        let ambiente = Arc::clone(&self.ambiente);
        let alvo = caminho.clone();
        let tarefa = tokio::task::spawn_blocking(move || ambiente.diretorio_existe(&alvo));
        let limite = tokio::time::timeout(self.tempo_limite_por_unidade, tarefa);

        let resultado = tokio::select! {
            biased;
            () = cancelamento.cancelled() => return Err(OperacaoCancelada),
            resultado = limite => resultado,
        };

        let (acessivel, tempo_esgotado, detalhe) = match resultado {
            Err(_elapsed) => (
                false,
                true,
                Some(format!("Tempo esgotado ao sondar '{}'.", caminho.display())),
            ),
            Ok(Ok(Ok(existe))) => (existe, false, None),
            Ok(Ok(Err(erro))) => (false, false, Some(erro.to_string())),
            Ok(Err(erro_tarefa)) => (false, false, Some(erro_tarefa.to_string())),
        };

        Ok(CandidataRaizDrive {
            caminho,
            origem: origem.to_owned(),
            acessivel,
            tempo_esgotado,
            detalhe,
        })
    }
}

fn verificar_cancelamento(cancelamento: &CancellationToken) -> Result<(), OperacaoCancelada> {
    if cancelamento.is_cancelled() {
        Err(OperacaoCancelada)
    } else {
        Ok(())
    }
}

fn chave(caminho: &Path) -> String {
    caminho.to_string_lossy().to_lowercase()
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::collections::HashSet;
    use std::io;
    use std::time::Duration as DuracaoStd;

    /// Ambiente falso: unidades, perfil e pastas existentes são informados pelo teste.
    /// `lentos` dorme antes de responder, para simular unidade de rede travada.
    struct AmbienteFalso {
        unidades: Vec<String>,
        perfil: Option<String>,
        existentes: HashSet<String>,
        lentos: HashSet<String>,
    }

    impl AmbienteFalso {
        fn novo(
            unidades: &[&str],
            perfil: Option<&str>,
            existentes: &[&str],
            lentos: &[&str],
        ) -> Self {
            Self {
                unidades: unidades.iter().map(|u| (*u).to_owned()).collect(),
                perfil: perfil.map(str::to_owned),
                existentes: existentes.iter().map(|e| e.to_lowercase()).collect(),
                lentos: lentos.iter().map(|e| e.to_lowercase()).collect(),
            }
        }
    }

    impl IProvedorAmbienteDrive for AmbienteFalso {
        fn listar_raizes_unidades(&self) -> Vec<String> {
            self.unidades.clone()
        }

        fn obter_pasta_perfil_usuario(&self) -> Option<String> {
            self.perfil.clone()
        }

        fn diretorio_existe(&self, caminho: &Path) -> io::Result<bool> {
            let chave = caminho.to_string_lossy().to_lowercase();
            if self.lentos.contains(&chave) {
                // Seis vezes o limite do teste: a unidade lenta sempre estoura o limite.
                std::thread::sleep(DuracaoStd::from_millis(1500));
            }
            Ok(self.existentes.contains(&chave))
        }
    }

    fn cancelamento() -> CancellationToken {
        CancellationToken::new()
    }

    fn localizador(ambiente: AmbienteFalso, limite_ms: u64) -> LocalizadorDrive {
        LocalizadorDrive::new(Arc::new(ambiente), Some(Duration::from_millis(limite_ms)))
    }

    #[test]
    fn sugere_a_subpasta_meu_drive_da_unidade() {
        for filho in ["G:\\Meu Drive", "G:\\My Drive"] {
            let ambiente = AmbienteFalso::novo(&[], None, &[filho], &[]);
            assert_eq!(
                sugerir_meu_drive(&ambiente, Path::new("G:\\")),
                Some(PathBuf::from(filho))
            );
        }
    }

    #[test]
    fn nao_sugere_quando_ja_e_o_meu_drive_ou_nao_ha_subpasta() {
        let ambiente = AmbienteFalso::novo(
            &[],
            None,
            &["G:\\Meu Drive\\Meu Drive", "G:\\my drive\\My Drive"],
            &[],
        );
        for escolhida in ["G:\\Meu Drive", "G:\\my drive", "G:\\MEU DRIVE\\", "G:\\"] {
            assert_eq!(sugerir_meu_drive(&ambiente, Path::new(escolhida)), None, "{escolhida}");
        }
    }

    /// C#: DriveTestes.LocalizadorDrive_DriveAusenteEEscolhaUsuarioSumiu_NaoTrocaSozinho (linha 74)
    #[tokio::test]
    async fn localizador_drive_ausente_e_escolha_do_usuario_sumiu_nao_troca_sozinho() {
        let ambiente =
            AmbienteFalso::novo(&["D:\\"], Some("C:\\Users\\teste"), &["D:\\My Drive"], &[]);
        let loc = localizador(ambiente, 200);

        let resultado = loc
            .localizar(Some(Path::new("G:\\Meu Drive")), &cancelamento())
            .await
            .unwrap();

        assert!(resultado.escolha_usuario_prevaleceu);
        assert!(resultado.raiz_escolhida_ausente);
        assert_eq!(resultado.raiz_efetiva, None);
        assert!(!resultado.candidatas.is_empty());
        let aviso = resultado.aviso.unwrap_or_default();
        assert!(
            aviso.to_lowercase().contains("não trocará"),
            "aviso: {aviso}"
        );
    }

    /// C#: DriveTestes.LocalizadorDrive_UnidadeLenta_NaoTravaERetornaOutraCandidata (linha 93)
    #[tokio::test]
    async fn localizador_unidade_lenta_nao_trava_e_retorna_outra_candidata() {
        let ambiente = AmbienteFalso::novo(
            &["Z:\\", "H:\\"],
            None,
            &["H:\\Meu Drive"],
            &["Z:\\Meu Drive", "Z:\\My Drive"],
        );
        // Limite de 250 ms: a sonda rápida de H:\ leva ~0 ms no falso, mas roda em thread de
        // bloqueio; com 60 ms ela estourava sob carga do host (falha intermitente observada
        // com 8 execuções paralelas: H:\Meu Drive vinha como tempo_esgotado).
        let loc = localizador(ambiente, 250);

        let resultado = loc.localizar(None, &cancelamento()).await.unwrap();

        assert_eq!(resultado.raiz_efetiva, Some(PathBuf::from("H:\\Meu Drive")));
        assert!(resultado
            .candidatas
            .iter()
            .any(|c| c.tempo_esgotado && c.caminho.to_string_lossy().starts_with("Z:\\")));
    }

    #[tokio::test]
    async fn escolha_do_usuario_acessivel_prevalece_e_fica_em_primeiro() {
        let ambiente =
            AmbienteFalso::novo(&["H:\\"], None, &["H:\\Meu Drive", "E:\\Meu Drive"], &[]);
        let loc = localizador(ambiente, 200);

        let resultado = loc
            .localizar(Some(Path::new("E:\\Meu Drive")), &cancelamento())
            .await
            .unwrap();

        assert!(resultado.escolha_usuario_prevaleceu);
        assert!(!resultado.raiz_escolhida_ausente);
        assert_eq!(resultado.raiz_efetiva, Some(PathBuf::from("E:\\Meu Drive")));
        assert_eq!(resultado.candidatas[0].origem, "Escolha do usuário");
        assert_eq!(resultado.aviso, None);
    }

    #[tokio::test]
    async fn sem_candidata_acessivel_informa_aviso() {
        let ambiente = AmbienteFalso::novo(&["D:\\"], None, &[], &[]);
        let loc = localizador(ambiente, 200);

        let resultado = loc.localizar(None, &cancelamento()).await.unwrap();

        assert_eq!(resultado.raiz_efetiva, None);
        assert!(resultado.candidatas.is_empty());
        assert_eq!(
            resultado.aviso.as_deref(),
            Some("Nenhuma pasta Meu Drive acessível foi encontrada.")
        );
    }

    #[tokio::test]
    async fn busca_com_perfil_encontra_pasta_espelhada() {
        let ambiente = AmbienteFalso::novo(
            &[],
            Some("C:\\Users\\teste"),
            &["C:\\Users\\teste\\Google Drive\\My Drive"],
            &[],
        );
        let loc = localizador(ambiente, 200);

        let resultado = loc.localizar(None, &cancelamento()).await.unwrap();

        assert_eq!(
            resultado.raiz_efetiva,
            Some(PathBuf::from("C:\\Users\\teste\\Google Drive\\My Drive"))
        );
        assert_eq!(resultado.candidatas[0].origem, "Pasta espelhada do perfil");
    }

    #[tokio::test]
    async fn cancelamento_interrompe_a_busca() {
        let ambiente = AmbienteFalso::novo(&["H:\\"], None, &["H:\\Meu Drive"], &[]);
        let loc = localizador(ambiente, 200);
        let token = cancelamento();
        token.cancel();

        let erro = loc.localizar(None, &token).await.unwrap_err();
        assert_eq!(erro, OperacaoCancelada);
    }
}
