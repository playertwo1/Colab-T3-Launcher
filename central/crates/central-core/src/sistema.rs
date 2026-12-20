use std::path::Path;
use std::time::Duration;

/// Pedido de execução de um programa fixo. Nunca passa por shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequisicaoProcesso {
    pub executavel: String,
    pub argumentos: Vec<String>,
    pub tempo_limite: Duration,
    /// `true` quando a saída do programa é UTF-16LE (caso de `wsl.exe`).
    pub saida_utf16: bool,
}

/// Como a execução terminou, do ponto de vista da sonda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoProcesso {
    /// O programa rodou e terminou; o código de saída está em `codigo_saida`.
    Concluido,
    /// O executável não existe no sistema.
    ExecutavelAusente,
    /// O programa não terminou dentro do tempo limite (foi encerrado).
    TempoEsgotado,
    /// O programa existe, mas não foi possível iniciá-lo ou acompanhá-lo.
    FalhaAoIniciar,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoProcesso {
    pub estado: EstadoProcesso,
    pub codigo_saida: Option<i32>,
    pub linhas_stdout: Vec<String>,
}

impl ResultadoProcesso {
    pub fn concluido(codigo_saida: i32, linhas_stdout: Vec<String>) -> Self {
        Self {
            estado: EstadoProcesso::Concluido,
            codigo_saida: Some(codigo_saida),
            linhas_stdout,
        }
    }

    pub fn executavel_ausente() -> Self {
        Self {
            estado: EstadoProcesso::ExecutavelAusente,
            codigo_saida: None,
            linhas_stdout: Vec::new(),
        }
    }

    pub fn tempo_esgotado() -> Self {
        Self {
            estado: EstadoProcesso::TempoEsgotado,
            codigo_saida: None,
            linhas_stdout: Vec::new(),
        }
    }

    pub fn falha_ao_iniciar() -> Self {
        Self {
            estado: EstadoProcesso::FalhaAoIniciar,
            codigo_saida: None,
            linhas_stdout: Vec::new(),
        }
    }
}

/// Porta para o sistema operacional. Implementações reais ficam fora do domínio.
pub trait Sistema: Sync {
    /// Executa um programa com argumentos separados, respeitando `tempo_limite`.
    fn executar(&self, requisicao: &RequisicaoProcesso) -> ResultadoProcesso;

    /// Indica se um arquivo ou pasta existe. Reservado às próximas fases
    /// (caminhos do Google Drive e ajustes da Central).
    fn caminho_existe(&self, caminho: &Path) -> bool;

    /// Valor de uma variável de ambiente, quando definida.
    fn variavel_ambiente(&self, nome: &str) -> Option<String>;
}
