//! Sessão e troca de VM (porte de `src/CentralColab.Core/Sessao`).
//!
//! O analisador de `colab sessions` e o validador de URL do notebook já estão em
//! [`crate::analisadores::sessoes`]; este módulo reutiliza ambos.
//!
//! - [`controle`]: `colab sessions` e `colab stop -s <endpoint>`, sempre com argumentos separados.
//! - [`correlacao`]: decide se a sessão listada é a vinculada. Parada remota só com `Vinculada`.
//! - [`vinculo`]: `vinculo-sessao.json`. No WPF só os testes usavam; aqui também não é ligado.
//! - [`trava`]: mutex nomeado `Local\CentralColab.InicioSessao` e coordenação do início.
//! - [`troca`]: máquina de troca de VM e `troca.json`.
//! - [`passos`]: passos da troca assistida, que conferem o que o notebook gravou no Drive.
//!
//! Formato em disco: enums pelo nome (`"OpenCode"`, `"EncerrandoSessao"`), datas no formato do
//! `DateTimeOffset` do `System.Text.Json`, escrita atômica. Leitura corrompida vira "sem dado",
//! nunca erro que derrube o app.

use std::io;
use std::sync::{Mutex, MutexGuard, PoisonError};

pub mod controle;
pub mod correlacao;
pub mod passos;
pub mod trava;
pub mod troca;
pub mod vinculo;

mod serial;

pub use controle::{ControleSessaoColab, IControleSessao};
pub use correlacao::{correlacionar, montar_argumentos_parar, EstadoCorrelacaoSessao, ResultadoCorrelacaoSessao};
pub use passos::PassosTrocaAssistida;
pub use trava::{CoordenadorInicioSessao, RelatorioInicioSessao, ResultadoCoordenacaoInicio, TravaInicioSessao};
pub use troca::{
    ArmazenamentoEstadoTrocaArquivo, ArmazenamentoEstadoTrocaEmMemoria, EstadoPassoTroca, EstadoTrocaVmPersistido,
    IArmazenamentoEstadoTroca, IPassosTrocaVm, MaquinaTrocaVm, ResultadoPassoTroca, StatusExecucaoPasso,
};
pub use vinculo::{ArmazenamentoVinculoSessao, OrigemVinculoSessao, VinculoSessao};

/// Erros do módulo de sessão. As mensagens são as mesmas do C#.
#[derive(Debug, thiserror::Error)]
pub enum ErroSessao {
    #[error("operação cancelada")]
    Cancelado,
    #[error("O endereço da sessão tem caracteres inesperados. Parada remota bloqueada.")]
    EnderecoInvalido,
    #[error("Só é permitido parar uma sessão com correlação Vinculada e endpoint conhecido.")]
    CorrelacaoNaoPermiteParar,
    #[error("A modalidade de destino deve ser diferente da origem.")]
    ModalidadesIguais,
    #[error("Já existe uma troca pendente. Retome ou cancele antes de iniciar outra.")]
    TrocaPendente,
    #[error("Não há troca de VM pendente para retomar.")]
    SemTrocaPendente,
    #[error("Não há troca de VM em andamento para cancelar.")]
    SemTrocaEmAndamento,
    #[error("Não é possível cancelar com segurança porque o encerramento da sessão já foi iniciado.")]
    EncerramentoJaIniciado,
    #[error("Outra operação de troca de VM está em andamento.")]
    OperacaoEmAndamento,
    #[error("distro inválida: {0}")]
    DistroInvalida(String),
    #[error(transparent)]
    Armazenamento(#[from] crate::arquivo::ErroEscrita),
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Trava de um `Mutex` que não para por causa de pânico em outra thread (como no C#).
pub(crate) fn bloquear<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
