use std::path::Path;

/// Porta para o sistema operacional que não é execução de processo.
///
/// Execução de programas fica só em [`crate::processos`] (`ExecutorAssincrono`).
/// Implementações reais ficam fora do domínio; os testes usam falsificações.
/// Reservado às próximas fases (caminhos do Google Drive e ajustes da Central).
pub trait Sistema: Sync {
    /// Indica se um arquivo ou pasta existe.
    fn caminho_existe(&self, caminho: &Path) -> bool;

    /// Valor de uma variável de ambiente, quando definida.
    fn variavel_ambiente(&self, nome: &str) -> Option<String>;
}
