use serde::Serialize;

/// Estado apresentado para um item. Espelha `EstadoItem` do WPF
/// (`src/CentralColab.App/Paginas/Pagina.cs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EstadoItem {
    Ok,
    Atencao,
    Erro,
    Andamento,
    Desconhecido,
}
