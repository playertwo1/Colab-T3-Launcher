//! Analisadores puros das saídas da CLI (porte de Status, Consumo, Sessão e Perfis).
//!
//! Nenhum módulo daqui faz I/O: recebem texto/estruturas já lidos e devolvem
//! valores. Cada teste nomeia o teste C# equivalente em `tests/CentralColab.Core.Tests`.

/// Cria uma função privada que devolve um `Regex` compilado uma única vez.
macro_rules! regex_estatica {
    ($nome:ident, $padrao:expr) => {
        fn $nome() -> &'static ::regex::Regex {
            static REGEX: ::std::sync::OnceLock<::regex::Regex> = ::std::sync::OnceLock::new();
            REGEX.get_or_init(|| {
                ::regex::Regex::new($padrao)
                    .unwrap_or_else(|_| panic!("regex inválida: {}", stringify!($nome)))
            })
        }
    };
}

/// Verifica se `texto` contém `agulha` ignorando maiúsculas/minúsculas
/// (equivalente ao `StringComparison.OrdinalIgnoreCase` do C#).
pub(crate) fn contem_sem_caixa(texto: &str, agulha: &str) -> bool {
    texto.to_lowercase().contains(&agulha.to_lowercase())
}

pub mod consumo;
pub mod perfis;
pub mod sanitizador;
pub mod sessoes;
pub mod status;
