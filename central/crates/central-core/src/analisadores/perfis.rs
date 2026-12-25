//! Porte de `CatalogoPerfis` (`src/CentralColab.Core/Perfis/CatalogoPerfis.cs`).
//!
//! Fonte de verdade: `profile()` em `colab-t3.sh`. O teste de paridade lê esse arquivo
//! em tempo de compilação (`include_str!`), o que substitui a leitura em tempo de execução do teste C#.
//!
//! Divergência documentada (`docs/migracao/INVENTARIO-WPF.md`, seção 2.3): o rótulo do
//! perfil 6 difere em `Colab-T3-GUI.ps1` (legado, "2.51 bpw / G4 (Maya experimental)") e em
//! `configurar-opencode.ps1`. Aqui se mantém o rótulo do `colab-t3.sh` e do C#, que são iguais entre si.

use serde::Serialize;

/// Um perfil de VM/modelo do Colab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfilColab {
    pub indice: u32,
    pub nome: &'static str,
    pub gpu: &'static str,
    pub modelo: &'static str,
    pub vram_minima_mib: u32,
    pub contexto: u32,
}

/// Catálogo com os perfis 1 a 7.
pub struct CatalogoPerfis;

impl CatalogoPerfis {
    /// Os sete perfis, na mesma ordem de `colab-t3.sh`.
    pub const TODOS: &'static [PerfilColab] = &[
        PerfilColab {
            indice: 1,
            nome: "Gemma 4 26B Q4 / L4 (32K)",
            gpu: "L4",
            modelo: "gemma4:26b-a4b-it-q4_K_M",
            vram_minima_mib: 21500,
            contexto: 32768,
        },
        PerfilColab {
            indice: 2,
            nome: "Gemma 4 26B Q8 / A100",
            gpu: "A100",
            modelo: "gemma4:26b-a4b-it-q8_0",
            vram_minima_mib: 35000,
            contexto: 4096,
        },
        PerfilColab {
            indice: 3,
            nome: "Qwen3-Coder-Next 80B Q4 / H100",
            gpu: "H100",
            modelo: "qwen3-coder-next:q4_K_M",
            vram_minima_mib: 70000,
            contexto: 8192,
        },
        PerfilColab {
            indice: 4,
            nome: "Gemma 4 12B Q4 / G4",
            gpu: "G4",
            modelo: "gemma4:12b-it-q4_K_M",
            vram_minima_mib: 13000,
            contexto: 4096,
        },
        PerfilColab {
            indice: 5,
            nome: "Qwen3-Coder 30B Q4 / L4",
            gpu: "L4",
            modelo: "qwen3-coder:30b-a3b-q4_K_M",
            vram_minima_mib: 21500,
            contexto: 4096,
        },
        PerfilColab {
            indice: 6,
            nome: "GLM-5.3-Flash Uncensored EXL3 2.51 bpw / G4 96 GB (Maya experimental)",
            gpu: "G4",
            modelo: "glm-5.3-flash-uncensored-2.51bpw",
            vram_minima_mib: 94000,
            contexto: 131072,
        },
        PerfilColab {
            indice: 7,
            nome: "Muse Glimmer 1.5 30B Q4 / L4 (256K experimental)",
            gpu: "L4",
            modelo: "muse-glimmer-1.5:30b-q4_K",
            vram_minima_mib: 21500,
            contexto: 262144,
        },
    ];

    /// Perfil pelo índice (1 a 7); `None` para qualquer outro valor.
    pub fn obter_por_indice(indice: u32) -> Option<&'static PerfilColab> {
        Self::TODOS.iter().find(|perfil| perfil.indice == indice)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Texto de `colab-t3.sh` embutido em tempo de compilação (fonte de verdade dos perfis).
    const COLAB_T3_SH: &str = include_str!("../../../../../colab-t3.sh");

    /// C#: `CatalogoPerfisTests.Todos_CorrespondeExatamenteAoProfileDoColabT3Sh`.
    #[test]
    fn todos_corresponde_exatamente_ao_profile_do_colab_t3_sh() {
        let bloco = regex::Regex::new(r"(?s)profile\(\)\s*\{(?P<body>.*?)\n\}")
            .expect("regex do bloco profile")
            .captures(COLAB_T3_SH)
            .expect("função profile() não encontrada em colab-t3.sh");

        let linha_perfil = regex::Regex::new(
            r"(?m)^\s*(?P<idx>\d+)\)\s*label='(?P<label>[^']+)';\s*gpu=(?P<gpu>[^;]+);\s*model=(?P<model>[^;]+);\s*minimum=(?P<min>\d+);\s*ctx=(?P<ctx>\d+)\s*;;",
        )
        .expect("regex da linha de perfil");

        let encontrados: Vec<(u32, String, String, String, u32, u32)> = linha_perfil
            .captures_iter(&bloco["body"])
            .map(|m| {
                (
                    m["idx"].parse().expect("índice numérico"),
                    m["label"].to_string(),
                    m["gpu"].to_string(),
                    m["model"].to_string(),
                    m["min"].parse().expect("VRAM numérica"),
                    m["ctx"].parse().expect("contexto numérico"),
                )
            })
            .collect();

        assert_eq!(encontrados.len(), 7, "colab-t3.sh deve ter 7 perfis");
        assert_eq!(encontrados.len(), CatalogoPerfis::TODOS.len());

        for (esperado, obtido) in encontrados.iter().zip(CatalogoPerfis::TODOS) {
            assert_eq!(esperado.0, obtido.indice);
            assert_eq!(esperado.1, obtido.nome);
            assert_eq!(esperado.2, obtido.gpu);
            assert_eq!(esperado.3, obtido.modelo);
            assert_eq!(esperado.4, obtido.vram_minima_mib);
            assert_eq!(esperado.5, obtido.contexto);
        }
    }

    /// C#: `CatalogoPerfisTests.ObterPorIndice_InexistenteRetornaNulo`.
    #[test]
    fn obter_por_indice_inexistente_retorna_nulo() {
        assert!(CatalogoPerfis::obter_por_indice(0).is_none());
        assert!(CatalogoPerfis::obter_por_indice(8).is_none());
        assert!(CatalogoPerfis::obter_por_indice(1).is_some());
    }

    /// Complemento (sem análogo C#): o perfil 7 (Muse Glimmer, 256K) está íntegro.
    #[test]
    fn perfil_7_muse_glimmer_256k() {
        let perfil = CatalogoPerfis::obter_por_indice(7).expect("perfil 7");
        assert_eq!(perfil.gpu, "L4");
        assert_eq!(perfil.modelo, "muse-glimmer-1.5:30b-q4_K");
        assert_eq!(perfil.contexto, 262144);
    }
}
