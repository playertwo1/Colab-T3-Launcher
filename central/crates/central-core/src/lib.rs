//! Domínio puro da Central Colab.
//!
//! Não depende de Tauri nem de WebView: os testes rodam com `cargo test`.
//! Processos passam por [`processos::ExecutorAssincrono`] (falso em `processos::falso`);
//! arquivos e variáveis de ambiente, pelo trait [`Sistema`].

pub mod adaptador;
pub mod ajustes;
pub mod analisadores;
pub mod arquivo;
pub mod consumo;
pub mod diagnostico;
pub mod drive;
pub mod estado;
pub mod midia;
pub mod powershell;
pub mod processos;
pub mod registro_falhas;
pub mod sessao;
pub mod sistema;
pub mod tunel;
pub mod vm;

pub use diagnostico::{
    consultar_diagnostico, validar_distro, ConsultaDiagnostico, Verificacao, DISTRO_PADRAO,
    VERSAO_CONTRATO,
};
pub use estado::EstadoItem;
pub use sistema::Sistema;
