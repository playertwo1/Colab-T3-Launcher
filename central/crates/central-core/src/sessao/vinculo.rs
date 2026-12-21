//! Vínculo com a sessão remota, em `vinculo-sessao.json` (porte de `VinculoSessao.cs`).
//!
//! No WPF só os testes usavam este arquivo (inventário, seção 2.4). Aqui ele é portado, mas
//! nada em produção o liga: a correlação continua `NaoVinculada` até alguém decidir o contrário.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chrono::{DateTime, FixedOffset};
use serde::{Deserialize, Serialize};

use super::serial::{self, EnumSerial};
use crate::arquivo::{gravar_texto, ErroEscrita};
use crate::drive::{desserializar_sem_caixa, hex_aleatorio, texto_sem_bom};
use crate::vm::ModalidadeVm;

/// Quem criou o vínculo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrigemVinculoSessao {
    Cli,
    NotebookAssistido,
}

impl EnumSerial for OrigemVinculoSessao {
    const VARIANTES: &'static [Self] = &[OrigemVinculoSessao::Cli, OrigemVinculoSessao::NotebookAssistido];

    fn nome(self) -> &'static str {
        match self {
            OrigemVinculoSessao::Cli => "Cli",
            OrigemVinculoSessao::NotebookAssistido => "NotebookAssistido",
        }
    }
}

/// Conteúdo de `vinculo-sessao.json`. Campos opcionais gravam `null`, como no C#.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VinculoSessao {
    #[serde(with = "serial::enumerado")]
    pub modalidade: ModalidadeVm,
    pub marcador: String,
    pub id_remoto: Option<String>,
    pub endpoint_remoto: Option<String>,
    pub nome_sessao: Option<String>,
    #[serde(serialize_with = "serial::datetime_fixo")]
    pub criado_em: DateTime<FixedOffset>,
    #[serde(with = "serial::enumerado")]
    pub origem: OrigemVinculoSessao,
}

/// Texto preenchido depois de aparar; vazio ou só espaços vira `None`.
fn preenchido(valor: Option<&str>) -> Option<String> {
    valor
        .map(str::trim)
        .filter(|texto| !texto.is_empty())
        .map(str::to_owned)
}

impl VinculoSessao {
    /// Cria um vínculo novo. Marcador: 16 bytes aleatórios em hexadecimal minúsculo.
    /// Falha só se o gerador aleatório do sistema falhar.
    pub fn criar(
        modalidade: ModalidadeVm,
        origem: OrigemVinculoSessao,
        criado_em: DateTime<FixedOffset>,
        endpoint_remoto: Option<&str>,
        id_remoto: Option<&str>,
        nome_sessao: Option<&str>,
    ) -> io::Result<Self> {
        Ok(Self {
            modalidade,
            marcador: hex_aleatorio(16)?,
            id_remoto: preenchido(id_remoto),
            endpoint_remoto: preenchido(endpoint_remoto),
            nome_sessao: preenchido(nome_sessao),
            criado_em,
            origem,
        })
    }
}

/// Lê e grava `vinculo-sessao.json`. Arquivo ausente ou corrompido vira `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmazenamentoVinculoSessao {
    caminho: PathBuf,
}

impl ArmazenamentoVinculoSessao {
    pub fn new(caminho: impl Into<PathBuf>) -> Self {
        Self { caminho: caminho.into() }
    }

    pub fn caminho(&self) -> &Path {
        &self.caminho
    }

    /// Caminho padrão, sob `%LOCALAPPDATA%\CentralColab` (quem chama informa a pasta).
    pub fn caminho_padrao(local_app_data: &Path) -> PathBuf {
        local_app_data.join("CentralColab").join("vinculo-sessao.json")
    }

    /// `None` quando não há arquivo, quando não dá para ler ou quando o JSON não confere.
    pub fn carregar(&self) -> Option<VinculoSessao> {
        let bytes = fs::read(&self.caminho).ok()?;
        desserializar_sem_caixa::<VinculoSessao>(&texto_sem_bom(&bytes))
            .ok()
            .flatten()
    }

    pub fn salvar(&self, vinculo: &VinculoSessao) -> Result<(), ErroEscrita> {
        let texto = serde_json::to_string_pretty(vinculo).map_err(|erro| ErroEscrita {
            caminho: self.caminho.clone(),
            origem: io::Error::other(erro),
        })?;
        gravar_texto(&self.caminho, &texto)
    }

    /// Remove o arquivo. Se ele não existir, não é erro (como o `File.Exists` do C#).
    pub fn limpar(&self) -> io::Result<()> {
        match fs::remove_file(&self.caminho) {
            Ok(()) => Ok(()),
            Err(erro) if erro.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(erro) => Err(erro),
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use chrono::TimeZone;

    /// C#: `SessaoTestes.VinculoSessao_SalvaCarregaELimpa` (linha 26).
    #[test]
    fn vinculo_sessao_salva_carrega_e_limpa() {
        let pasta = tempfile::tempdir().expect("pasta temporária");
        let arm = ArmazenamentoVinculoSessao::new(pasta.path().join("vinculo.json"));
        let criado = FixedOffset::east_opt(0)
            .unwrap()
            .with_ymd_and_hms(2026, 12, 20, 14, 0, 0)
            .unwrap();
        let vinculo = VinculoSessao::criar(
            ModalidadeVm::OpenCode,
            OrigemVinculoSessao::Cli,
            criado,
            Some("m-s-abc123"),
            Some("id-1"),
            Some("opencode"),
        )
        .expect("marcador");

        arm.salvar(&vinculo).expect("gravação");
        let lido = arm.carregar().expect("leitura");

        assert_eq!(lido.marcador, vinculo.marcador);
        assert_eq!(lido.modalidade, ModalidadeVm::OpenCode);
        assert_eq!(lido.endpoint_remoto.as_deref(), Some("m-s-abc123"));

        arm.limpar().expect("limpeza");
        assert!(arm.carregar().is_none());
    }

    /// Complemento: o arquivo usa nomes snake_case, enums como índice (0 = primeira variante do C#)
    /// e data no formato STJ. Equivale ao `JsonSerializer.Serialize` sem conversor de enum.
    #[test]
    fn vinculo_sessao_grava_formato_do_wpf() {
        let criado = FixedOffset::west_opt(3 * 3600)
            .unwrap()
            .with_ymd_and_hms(2026, 5, 10, 14, 0, 0)
            .unwrap();
        let vinculo = VinculoSessao {
            modalidade: ModalidadeVm::OpenCode,
            marcador: "0f3a9c12e4b87d65a1c2e3f4a5b6c7d8".into(),
            id_remoto: Some("EXEMPLO-ID".into()),
            endpoint_remoto: Some("rgl-t3-gpu".into()),
            nome_sessao: None,
            criado_em: criado,
            origem: OrigemVinculoSessao::Cli,
        };
        let json = serde_json::to_string(&vinculo).unwrap();
        assert_eq!(
            json,
            r#"{"modalidade":0,"marcador":"0f3a9c12e4b87d65a1c2e3f4a5b6c7d8","id_remoto":"EXEMPLO-ID","endpoint_remoto":"rgl-t3-gpu","nome_sessao":null,"criado_em":"2026-05-10T14:00:00-03:00","origem":0}"#
        );
    }

    /// Complemento: JSON literal no formato que o WPF grava (`WriteIndented`, enums por índice,
    /// data com offset) é lido sem mudança. Este é o caminho de recuperação: WPF grava, Rust lê.
    #[test]
    fn vinculo_sessao_le_arquivo_gravado_pelo_wpf() {
        let pasta = tempfile::tempdir().expect("pasta temporária");
        let caminho = pasta.path().join("vinculo-sessao.json");
        let do_wpf = "{\n  \"modalidade\": 1,\n  \"marcador\": \"0f3a9c12e4b87d65a1c2e3f4a5b6c7d8\",\n  \"id_remoto\": null,\n  \"endpoint_remoto\": \"rgl-t3-gpu\",\n  \"nome_sessao\": \"rgl-t3-gpu\",\n  \"criado_em\": \"2026-05-10T14:00:00-03:00\",\n  \"origem\": 1\n}";
        fs::write(&caminho, do_wpf).unwrap();

        let lido = ArmazenamentoVinculoSessao::new(&caminho).carregar().expect("deve ler o arquivo do WPF");
        assert_eq!(lido.modalidade, ModalidadeVm::Midia);
        assert_eq!(lido.origem, OrigemVinculoSessao::NotebookAssistido);
        assert_eq!(lido.id_remoto, None);
        assert_eq!(lido.endpoint_remoto.as_deref(), Some("rgl-t3-gpu"));
        assert_eq!(lido.criado_em.offset().local_minus_utc(), -3 * 3600);
        assert_eq!(lido.criado_em.to_rfc3339(), "2026-05-10T14:00:00-03:00");
    }

    /// Complemento: arquivo corrompido não derruba a leitura; devolve `None`.
    #[test]
    fn vinculo_sessao_corrompido_vira_none() {
        let pasta = tempfile::tempdir().expect("pasta temporária");
        let caminho = pasta.path().join("vinculo.json");
        fs::write(&caminho, "{ isto não é json").unwrap();
        assert!(ArmazenamentoVinculoSessao::new(&caminho).carregar().is_none());
    }
}
