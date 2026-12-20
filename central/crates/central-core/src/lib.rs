//! Domínio puro da Central Colab.
//!
//! Não depende de Tauri nem de WebView: os testes rodam com `cargo test`.
//! O acesso ao sistema (processos, arquivos, variáveis de ambiente) passa pelo
//! trait [`Sistema`], que a camada Tauri implementa de verdade e os testes falsificam.

pub mod ajustes;
pub mod analisadores;
pub mod arquivo;
pub mod diagnostico;
pub mod estado;
pub mod processos;
pub mod sistema;

pub use diagnostico::{
    consultar_diagnostico, validar_distro, ConsultaDiagnostico, Verificacao, DISTRO_PADRAO,
    VERSAO_CONTRATO,
};
pub use estado::EstadoItem;
pub use sistema::{EstadoProcesso, RequisicaoProcesso, ResultadoProcesso, Sistema};
