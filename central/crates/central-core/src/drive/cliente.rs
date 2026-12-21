//! Cliente Google Drive para desktop: instalado? aberto? (porte de `InspecionarClientePadrao`
//! em `GoogleDriveViewModel.cs`).
//!
//! A detecção de execução usa o mesmo `tasklist` do diagnóstico (`sonda_google_drive` em
//! `diagnostico.rs`). A instalação é conferida pelas pastas padrão, pelo trait de ambiente,
//! para que os testes não toquem no disco real.

use std::path::PathBuf;
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use super::ambiente::IProvedorAmbienteDrive;
use super::estado_drive::{EstadoExecucaoDrive, EstadoInstalacaoDrive};
use crate::processos::{Codificacao, EstadoExecucaoProcesso, ExecutorAssincrono, RequisicaoProcesso};

/// Imagem do processo do cliente (`GoogleDriveFS.exe`).
pub const NOME_PROCESSO: &str = "GoogleDriveFS";
const TEMPO_LIMITE_TASKLIST: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EstadoClienteDrive {
    pub instalacao: EstadoInstalacaoDrive,
    pub execucao: EstadoExecucaoDrive,
    pub detalhe: String,
}

/// Pastas onde o cliente costuma ser instalado. Recebe a leitura de variáveis de ambiente
/// para ficar testável (`ProgramFiles`, `ProgramFiles(x86)` e `LOCALAPPDATA`).
pub fn caminhos_instalacao_padrao(variavel: impl Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let mut caminhos = Vec::new();
    for nome in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(base) = variavel(nome).filter(|valor| !valor.trim().is_empty()) {
            caminhos.push(PathBuf::from(base).join("Google").join("Drive File Stream"));
        }
    }
    if let Some(local) = variavel("LOCALAPPDATA").filter(|valor| !valor.trim().is_empty()) {
        caminhos.push(PathBuf::from(local).join("Google").join("Drive"));
    }
    caminhos
}

/// Confere se o cliente está aberto e se está instalado. Nunca falha: quando não consegue
/// ver, devolve `Desconhecido` e explica no `detalhe`.
pub async fn inspecionar_cliente<E: ExecutorAssincrono>(
    executor: &E,
    ambiente: &dyn IProvedorAmbienteDrive,
    caminhos_instalacao: &[PathBuf],
    cancelamento: &CancellationToken,
) -> EstadoClienteDrive {
    let instalado = caminhos_instalacao
        .iter()
        .any(|caminho| ambiente.diretorio_existe(caminho).unwrap_or(false));

    let mut pedido = RequisicaoProcesso::novo("tasklist.exe");
    pedido.argumentos = vec![
        "/FI".to_owned(),
        format!("IMAGENAME eq {NOME_PROCESSO}.exe"),
        "/NH".to_owned(),
    ];
    pedido.codificacao_saida = Codificacao::Utf8;
    pedido.tempo_limite = Some(TEMPO_LIMITE_TASKLIST);
    let resposta = executor.executar(&pedido, cancelamento).await;

    if resposta.estado != EstadoExecucaoProcesso::Concluido {
        return if instalado {
            EstadoClienteDrive {
                instalacao: EstadoInstalacaoDrive::Instalado,
                execucao: EstadoExecucaoDrive::Desconhecido,
                detalhe: "Instalado. Não foi possível verificar se está aberto agora.".to_owned(),
            }
        } else {
            EstadoClienteDrive {
                instalacao: EstadoInstalacaoDrive::NaoInstalado,
                execucao: EstadoExecucaoDrive::Desconhecido,
                detalhe: "Cliente Google Drive para desktop não encontrado nos caminhos padrão."
                    .to_owned(),
            }
        };
    }

    let em_execucao = resposta
        .linhas_stdout
        .iter()
        .any(|linha| linha.to_ascii_lowercase().contains(&NOME_PROCESSO.to_ascii_lowercase()));

    match (em_execucao, instalado) {
        (true, _) => EstadoClienteDrive {
            instalacao: EstadoInstalacaoDrive::Instalado,
            execucao: EstadoExecucaoDrive::EmExecucao,
            detalhe: "Instalado e aberto neste PC. (Isso não confirma que arquivos foram enviados à nuvem.)"
                .to_owned(),
        },
        (false, true) => EstadoClienteDrive {
            instalacao: EstadoInstalacaoDrive::Instalado,
            execucao: EstadoExecucaoDrive::Parado,
            detalhe: "Instalado, mas não está aberto no momento.".to_owned(),
        },
        (false, false) => EstadoClienteDrive {
            instalacao: EstadoInstalacaoDrive::NaoInstalado,
            execucao: EstadoExecucaoDrive::Parado,
            detalhe: "Cliente Google Drive para desktop não encontrado nos caminhos padrão."
                .to_owned(),
        },
    }
}

#[cfg(test)]
mod testes {
    use std::collections::HashSet;
    use std::io;
    use std::path::Path;

    use super::*;
    use crate::processos::falso::ExecutorFalso;
    use crate::processos::ResultadoProcesso;

    /// Ambiente falso: só existem as pastas informadas.
    struct AmbienteComPastas(HashSet<PathBuf>);

    impl IProvedorAmbienteDrive for AmbienteComPastas {
        fn listar_raizes_unidades(&self) -> Vec<String> {
            Vec::new()
        }

        fn obter_pasta_perfil_usuario(&self) -> Option<String> {
            None
        }

        fn diretorio_existe(&self, caminho: &Path) -> io::Result<bool> {
            Ok(self.0.contains(caminho))
        }
    }

    fn ambiente(pastas: &[PathBuf]) -> AmbienteComPastas {
        AmbienteComPastas(pastas.iter().cloned().collect())
    }

    fn saida_tasklist(linhas: &[&str]) -> ResultadoProcesso {
        ResultadoProcesso::concluido(0, linhas.iter().map(|l| (*l).to_owned()).collect())
    }

    #[test]
    fn caminhos_padrao_usam_as_variaveis_do_windows() {
        let caminhos = caminhos_instalacao_padrao(|nome| match nome {
            "ProgramFiles" => Some("C:\\Program Files".to_owned()),
            "LOCALAPPDATA" => Some("C:\\Users\\t\\AppData\\Local".to_owned()),
            _ => None,
        });

        assert_eq!(
            caminhos,
            vec![
                PathBuf::from("C:\\Program Files").join("Google").join("Drive File Stream"),
                PathBuf::from("C:\\Users\\t\\AppData\\Local").join("Google").join("Drive"),
            ]
        );
    }

    #[tokio::test]
    async fn processo_aberto_marca_instalado_e_em_execucao() {
        let executor = ExecutorFalso::new();
        executor.responder(saida_tasklist(&["GoogleDriveFS.exe  1234 Services  0  10 K"]));
        let pastas = vec![PathBuf::from("C:\\GD")];
        let estado = inspecionar_cliente(
            &executor,
            &ambiente(&pastas),
            &pastas,
            &CancellationToken::new(),
        )
        .await;

        assert_eq!(estado.instalacao, EstadoInstalacaoDrive::Instalado);
        assert_eq!(estado.execucao, EstadoExecucaoDrive::EmExecucao);
        assert!(estado.detalhe.contains("não confirma"));
    }

    #[tokio::test]
    async fn instalado_sem_processo_fica_parado() {
        let executor = ExecutorFalso::new();
        executor.responder(saida_tasklist(&["INFO: Nenhuma tarefa corresponde aos critérios."]));
        let pastas = vec![PathBuf::from("C:\\GD")];
        let estado = inspecionar_cliente(
            &executor,
            &ambiente(&pastas),
            &pastas,
            &CancellationToken::new(),
        )
        .await;

        assert_eq!(estado.instalacao, EstadoInstalacaoDrive::Instalado);
        assert_eq!(estado.execucao, EstadoExecucaoDrive::Parado);
    }

    #[tokio::test]
    async fn sem_pasta_nem_processo_marca_nao_instalado() {
        let executor = ExecutorFalso::new();
        executor.responder(saida_tasklist(&[]));
        let estado = inspecionar_cliente(
            &executor,
            &ambiente(&[]),
            &[PathBuf::from("C:\\GD")],
            &CancellationToken::new(),
        )
        .await;

        assert_eq!(estado.instalacao, EstadoInstalacaoDrive::NaoInstalado);
        assert_eq!(estado.execucao, EstadoExecucaoDrive::Parado);
    }

    #[tokio::test]
    async fn falha_do_tasklist_nao_inventa_execucao() {
        let executor = ExecutorFalso::new();
        executor.responder(ResultadoProcesso::falha(
            EstadoExecucaoProcesso::FalhaAoIniciar,
            "sem tasklist",
        ));
        let pastas = vec![PathBuf::from("C:\\GD")];
        let estado = inspecionar_cliente(
            &executor,
            &ambiente(&pastas),
            &pastas,
            &CancellationToken::new(),
        )
        .await;

        assert_eq!(estado.instalacao, EstadoInstalacaoDrive::Instalado);
        assert_eq!(estado.execucao, EstadoExecucaoDrive::Desconhecido);
    }

    #[tokio::test]
    async fn pedido_ao_tasklist_filtra_pelo_nome_do_processo() {
        let executor = ExecutorFalso::new();
        executor.responder(saida_tasklist(&[]));
        inspecionar_cliente(&executor, &ambiente(&[]), &[], &CancellationToken::new()).await;

        let chamadas = executor.chamadas();
        assert_eq!(chamadas[0].executavel, "tasklist.exe");
        assert_eq!(chamadas[0].argumentos[1], "IMAGENAME eq GoogleDriveFS.exe");
    }
}
