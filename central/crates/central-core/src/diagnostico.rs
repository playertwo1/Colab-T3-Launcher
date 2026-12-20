//! Diagnóstico de dependências locais, portado de
//! `src/CentralColab.Core/Diagnostico/VerificadorDiagnostico.cs`.
//!
//! Cada sonda devolve um [`Verificacao`] com `medido`: `true` quando o sistema
//! respondeu de fato (inclusive "ausente"); `false` quando a sonda não obteve
//! resposta (tempo esgotado, falha ao iniciar, erro interno). Nunca inventa valores.

use std::time::Duration;

use serde::Serialize;

use crate::estado::EstadoItem;
use crate::sistema::{EstadoProcesso, RequisicaoProcesso, ResultadoProcesso, Sistema};

/// Versão do contrato JSON entregue ao frontend. Incremente ao mudar o formato.
pub const VERSAO_CONTRATO: u8 = 1;
/// Distro WSL verificada quando o usuário não informa outra.
pub const DISTRO_PADRAO: &str = "Ubuntu";
/// Tempo limite de cada sonda, igual ao padrão do WPF.
pub const TEMPO_LIMITE_SONDA: Duration = Duration::from_secs(10);
const TAMANHO_MAXIMO_DISTRO: usize = 64;

/// Resultado de uma verificação, pronto para o frontend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Verificacao {
    pub id: String,
    pub titulo: String,
    pub estado: EstadoItem,
    pub detalhe: String,
    /// `false` quando o item ficou indisponível nesta consulta (não medido).
    pub medido: bool,
    pub opcional: bool,
    pub como_resolver: Option<String>,
}

/// Resposta completa de `diagnostico_consultar`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsultaDiagnostico {
    pub versao_contrato: u8,
    pub itens: Vec<Verificacao>,
}

/// Estado interno da sonda, igual ao `EstadoDiagnostico` do WPF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Achado {
    Ok,
    Ausente,
    ComProblema,
    Desconhecido,
}

#[derive(Debug, Clone)]
struct Resposta {
    achado: Achado,
    detalhe: String,
    como_resolver: Option<String>,
    medido: bool,
}

impl Resposta {
    fn nova(achado: Achado, detalhe: impl Into<String>, como_resolver: Option<&str>, medido: bool) -> Self {
        Self {
            achado,
            detalhe: detalhe.into(),
            como_resolver: como_resolver.map(str::to_string),
            medido,
        }
    }
}

/// Valida o nome da distro WSL vindo do frontend. Vazio ou ausente usa a padrão.
pub fn validar_distro(entrada: Option<&str>) -> Result<String, String> {
    let limpa = entrada.map(str::trim).unwrap_or("");
    if limpa.is_empty() {
        return Ok(DISTRO_PADRAO.to_string());
    }
    if limpa.chars().count() > TAMANHO_MAXIMO_DISTRO {
        return Err(format!(
            "O nome da distro pode ter no máximo {TAMANHO_MAXIMO_DISTRO} caracteres."
        ));
    }
    if limpa.starts_with('-') {
        return Err("O nome da distro não pode começar com hífen.".to_string());
    }
    let valido = limpa
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '.' | '-' | '_'));
    if !valido {
        return Err(
            "O nome da distro aceita apenas letras, números, espaço, ponto, hífen e sublinhado."
                .to_string(),
        );
    }
    Ok(limpa.to_string())
}

/// Executa todas as sondas e devolve os itens na ordem do WPF.
/// As sondas rodam em paralelo; uma sonda que falhe não derruba as outras.
pub fn consultar_diagnostico(sistema: &dyn Sistema, distro: &str) -> ConsultaDiagnostico {
    type Sonda = fn(&dyn Sistema, &str) -> Verificacao;
    const SONDAS: [Sonda; 7] = [
        sonda_wsl,
        sonda_ubuntu,
        sonda_colab,
        sonda_google_drive,
        sonda_tailscale,
        sonda_opencode,
        sonda_powershell7,
    ];

    let itens = std::thread::scope(|escopo| {
        let tarefas: Vec<_> = SONDAS
            .into_iter()
            .map(|sonda| escopo.spawn(move || sonda(sistema, distro)))
            .collect();
        tarefas
            .into_iter()
            .map(|tarefa| {
                tarefa.join().unwrap_or_else(|_| Verificacao {
                    id: "desconhecido".to_string(),
                    titulo: "Verificação".to_string(),
                    estado: EstadoItem::Desconhecido,
                    detalhe: "Erro inesperado na sonda.".to_string(),
                    medido: false,
                    opcional: false,
                    como_resolver: Some("Tente verificar novamente.".to_string()),
                })
            })
            .collect::<Vec<_>>()
    });

    ConsultaDiagnostico {
        versao_contrato: VERSAO_CONTRATO,
        itens,
    }
}

fn montar(
    id: &str,
    titulo: &str,
    opcional: bool,
    resposta: Resposta,
) -> Verificacao {
    // Mesma regra de `MapearEstado` no WPF: ausente só é "Atenção" se for opcional.
    let estado = match resposta.achado {
        Achado::Ok => EstadoItem::Ok,
        Achado::Ausente if opcional => EstadoItem::Atencao,
        Achado::Ausente | Achado::ComProblema => EstadoItem::Erro,
        Achado::Desconhecido => EstadoItem::Desconhecido,
    };
    Verificacao {
        id: id.to_string(),
        titulo: titulo.to_string(),
        estado,
        detalhe: resposta.detalhe,
        medido: resposta.medido,
        opcional,
        como_resolver: resposta.como_resolver,
    }
}

fn requisicao(
    executavel: &str,
    argumentos: &[&str],
    saida_utf16: bool,
) -> RequisicaoProcesso {
    RequisicaoProcesso {
        executavel: executavel.to_string(),
        argumentos: argumentos.iter().map(|a| a.to_string()).collect(),
        tempo_limite: TEMPO_LIMITE_SONDA,
        saida_utf16,
    }
}

/// Mapeamento genérico do WPF (`MapearResultadoBasico`).
fn mapear_basico(
    res: &ResultadoProcesso,
    detalhe_ok: String,
    como_ausente: &str,
    como_problema: &str,
) -> Resposta {
    match res.estado {
        EstadoProcesso::Concluido if res.codigo_saida == Some(0) => {
            Resposta::nova(Achado::Ok, detalhe_ok, None, true)
        }
        EstadoProcesso::ExecutavelAusente => Resposta::nova(
            Achado::Ausente,
            "Executável não encontrado.",
            Some(como_ausente),
            true,
        ),
        EstadoProcesso::TempoEsgotado => Resposta::nova(
            Achado::Desconhecido,
            "Tempo esgotado durante a verificação.",
            Some("Tente novamente."),
            false,
        ),
        EstadoProcesso::FalhaAoIniciar => Resposta::nova(
            Achado::ComProblema,
            "Não foi possível iniciar a verificação.",
            Some(como_problema),
            false,
        ),
        EstadoProcesso::Concluido => Resposta::nova(
            Achado::ComProblema,
            format!(
                "Saiu com código {}.",
                res.codigo_saida
                    .map_or_else(|| "?".to_string(), |c| c.to_string())
            ),
            Some(como_problema),
            true,
        ),
    }
}

fn limpar_linha(linha: &str) -> String {
    linha.replace('\0', "").trim().to_string()
}

fn sonda_wsl(sistema: &dyn Sistema, _distro: &str) -> Verificacao {
    let res = sistema.executar(&requisicao("wsl.exe", &["--status"], true));
    let resposta = mapear_basico(
        &res,
        "WSL disponível.".to_string(),
        "Instale o WSL com 'wsl --install' em um terminal administrador.",
        "Execute 'wsl --status' para diagnosticar o WSL.",
    );
    montar("wsl", "WSL", false, resposta)
}

fn sonda_ubuntu(sistema: &dyn Sistema, distro: &str) -> Verificacao {
    let res = sistema.executar(&requisicao("wsl.exe", &["-l", "-q"], true));
    let resposta = match res.estado {
        EstadoProcesso::ExecutavelAusente => Resposta::nova(
            Achado::Ausente,
            "wsl.exe não encontrado.",
            Some("Instale o WSL com 'wsl --install'."),
            true,
        ),
        EstadoProcesso::TempoEsgotado => Resposta::nova(
            Achado::Desconhecido,
            "Tempo esgotado ao listar distros WSL.",
            Some("Tente reiniciar o serviço WSL."),
            false,
        ),
        EstadoProcesso::FalhaAoIniciar => Resposta::nova(
            Achado::ComProblema,
            "Falha ao listar distros WSL.",
            Some("Execute 'wsl -l -v' para conferir."),
            false,
        ),
        EstadoProcesso::Concluido if res.codigo_saida != Some(0) => Resposta::nova(
            Achado::ComProblema,
            "Falha ao listar distros WSL.",
            Some("Execute 'wsl -l -v' para conferir."),
            true,
        ),
        EstadoProcesso::Concluido => {
            let encontrou = res
                .linhas_stdout
                .iter()
                .map(|l| limpar_linha(l))
                .any(|l| l.eq_ignore_ascii_case(distro));
            if encontrou {
                Resposta::nova(Achado::Ok, format!("Distro '{distro}' encontrada."), None, true)
            } else {
                let como = format!("Instale com 'wsl --install -d {distro}'.");
                Resposta::nova(
                    Achado::Ausente,
                    format!("Distro '{distro}' não está instalada."),
                    Some(como.as_str()),
                    true,
                )
            }
        }
    };
    montar("ubuntu", "Ubuntu (WSL)", false, resposta)
}

fn sonda_colab(sistema: &dyn Sistema, distro: &str) -> Verificacao {
    let res = sistema.executar(&requisicao(
        "wsl.exe",
        &["-d", distro, "--", "bash", "-lc", "command -v colab"],
        false,
    ));
    let detalhe_ok = res
        .linhas_stdout
        .first()
        .map(|l| limpar_linha(l))
        .filter(|l| !l.is_empty())
        .map_or_else(
            || "colab encontrado no Ubuntu.".to_string(),
            |caminho| format!("Encontrado em {caminho}."),
        );
    let resposta = mapear_basico(
        &res,
        detalhe_ok,
        "Instale o google-colab-cli no Ubuntu via uv/pip.",
        "Instale ou adicione 'colab' ao PATH (~/.local/bin) no Ubuntu.",
    );
    montar("colab-ubuntu", "colab (Ubuntu)", false, resposta)
}

fn sonda_google_drive(sistema: &dyn Sistema, _distro: &str) -> Verificacao {
    let res = sistema.executar(&requisicao(
        "tasklist.exe",
        &["/FI", "IMAGENAME eq GoogleDriveFS.exe", "/NH"],
        false,
    ));
    let resposta = if res.estado != EstadoProcesso::Concluido {
        Resposta::nova(
            Achado::Desconhecido,
            "Não foi possível verificar o processo GoogleDriveFS.",
            Some("Verifique manualmente se o Google Drive está aberto."),
            false,
        )
    } else if res
        .linhas_stdout
        .iter()
        .any(|l| l.to_ascii_lowercase().contains("googledrivefs"))
    {
        Resposta::nova(Achado::Ok, "GoogleDriveFS em execução.", None, true)
    } else {
        Resposta::nova(
            Achado::Ausente,
            "GoogleDriveFS não está em execução.",
            Some("Abra o Google Drive para Desktop."),
            true,
        )
    };
    montar("google-drive", "Google Drive", false, resposta)
}

fn sonda_tailscale(sistema: &dyn Sistema, _distro: &str) -> Verificacao {
    let res = sistema.executar(&requisicao("tailscale", &["version"], false));
    let resposta = mapear_basico(
        &res,
        "Tailscale disponível.".to_string(),
        "Instale o Tailscale se precisar de acesso remoto.",
        "Verifique o serviço do Tailscale.",
    );
    montar("tailscale", "Tailscale", false, resposta)
}

fn sonda_opencode(sistema: &dyn Sistema, _distro: &str) -> Verificacao {
    // Instalado pelo npm: o comando é um .cmd, que só o cmd.exe localiza pelo PATH.
    let res = sistema.executar(&requisicao(
        "cmd.exe",
        &["/d", "/c", "opencode", "--version"],
        false,
    ));
    let resposta = mapear_basico(
        &res,
        "OpenCode disponível.".to_string(),
        "Instale o OpenCode ou adicione ao PATH.",
        "Reinstale ou verifique o OpenCode no PATH.",
    );
    montar("opencode", "OpenCode", false, resposta)
}

fn sonda_powershell7(sistema: &dyn Sistema, _distro: &str) -> Verificacao {
    // Há cópias embutidas sem a pasta Modules: respondem à versão, mas não rodam scripts.
    let res = sistema.executar(&requisicao(
        "pwsh.exe",
        &[
            "-NoProfile",
            "-Command",
            "try { $null = Join-Path a b -ErrorAction Stop } catch { exit 1 }",
        ],
        false,
    ));
    let resposta = mapear_basico(
        &res,
        "PowerShell 7 disponível.".to_string(),
        "Opcional: instale o PowerShell 7 com 'winget install Microsoft.PowerShell'.",
        "Verifique a instalação do PowerShell 7.",
    );
    montar("powershell-7", "PowerShell 7", true, resposta)
}

#[cfg(test)]
mod testes {
    use std::collections::HashMap;
    use std::path::Path;

    use serde_json::json;

    use super::*;

    /// Sistema falso: respostas por "executável + argumentos". Chave ausente = executável ausente.
    #[derive(Default)]
    struct SistemaFalso {
        respostas: HashMap<String, ResultadoProcesso>,
    }

    impl SistemaFalso {
        fn responder(mut self, chave: &str, resultado: ResultadoProcesso) -> Self {
            self.respostas.insert(chave.to_string(), resultado);
            self
        }
    }

    impl Sistema for SistemaFalso {
        fn executar(&self, req: &RequisicaoProcesso) -> ResultadoProcesso {
            let chave = format!("{} {}", req.executavel, req.argumentos.join(" "));
            self.respostas
                .get(&chave)
                .cloned()
                .unwrap_or_else(ResultadoProcesso::executavel_ausente)
        }

        fn caminho_existe(&self, _caminho: &Path) -> bool {
            false
        }

        fn variavel_ambiente(&self, _nome: &str) -> Option<String> {
            None
        }
    }

    const CHAVE_WSL_STATUS: &str = "wsl.exe --status";
    const CHAVE_WSL_LISTA: &str = "wsl.exe -l -q";
    const CHAVE_COLAB: &str = "wsl.exe -d Ubuntu -- bash -lc command -v colab";
    const CHAVE_DRIVE: &str = "tasklist.exe /FI IMAGENAME eq GoogleDriveFS.exe /NH";
    const CHAVE_TAILSCALE: &str = "tailscale version";
    const CHAVE_OPENCODE: &str = "cmd.exe /d /c opencode --version";
    const CHAVE_PS7: &str = "pwsh.exe -NoProfile -Command try { $null = Join-Path a b -ErrorAction Stop } catch { exit 1 }";

    fn ambiente_completo() -> SistemaFalso {
        SistemaFalso::default()
            .responder(CHAVE_WSL_STATUS, ResultadoProcesso::concluido(0, vec![]))
            .responder(
                CHAVE_WSL_LISTA,
                ResultadoProcesso::concluido(0, vec!["Ubuntu\0".into(), "Debian".into()]),
            )
            .responder(
                CHAVE_COLAB,
                ResultadoProcesso::concluido(0, vec!["/home/u/.local/bin/colab".into()]),
            )
            .responder(
                CHAVE_DRIVE,
                ResultadoProcesso::concluido(0, vec!["GoogleDriveFS.exe  1234 Services".into()]),
            )
            .responder(CHAVE_TAILSCALE, ResultadoProcesso::concluido(0, vec![]))
            .responder(CHAVE_OPENCODE, ResultadoProcesso::concluido(0, vec![]))
            .responder(CHAVE_PS7, ResultadoProcesso::concluido(0, vec![]))
    }

    fn item<'a>(consulta: &'a ConsultaDiagnostico, id: &str) -> &'a Verificacao {
        consulta.itens.iter().find(|i| i.id == id).expect("item presente")
    }

    #[test]
    fn sucesso_marca_todos_os_itens_como_ok_e_medidos() {
        let consulta = consultar_diagnostico(&ambiente_completo(), "Ubuntu");

        assert_eq!(consulta.versao_contrato, VERSAO_CONTRATO);
        assert_eq!(consulta.itens.len(), 7);
        assert!(consulta.itens.iter().all(|i| i.estado == EstadoItem::Ok && i.medido));
        assert_eq!(item(&consulta, "ubuntu").detalhe, "Distro 'Ubuntu' encontrada.");
        assert_eq!(
            item(&consulta, "colab-ubuntu").detalhe,
            "Encontrado em /home/u/.local/bin/colab."
        );
        assert!(item(&consulta, "powershell-7").opcional);
        assert_eq!(item(&consulta, "powershell-7").titulo, "PowerShell 7");
    }

    #[test]
    fn dependencia_obrigatoria_ausente_vira_erro_com_orientacao() {
        // WSL inexistente: nenhum comando responde, então tudo que depende dele fica ausente.
        let consulta = consultar_diagnostico(&SistemaFalso::default(), "Ubuntu");

        let wsl = item(&consulta, "wsl");
        assert_eq!(wsl.estado, EstadoItem::Erro);
        assert!(wsl.medido, "ausência confirmada é medida, não indisponível");
        assert_eq!(wsl.detalhe, "Executável não encontrado.");
        assert!(wsl.como_resolver.as_deref().unwrap().contains("wsl --install"));
    }

    #[test]
    fn dependencia_opcional_ausente_vira_atencao_nao_erro() {
        let consulta = consultar_diagnostico(&ambiente_completo_sem_ps7(), "Ubuntu");

        let ps7 = item(&consulta, "powershell-7");
        assert_eq!(ps7.estado, EstadoItem::Atencao);
        assert!(ps7.opcional);
        assert!(ps7.medido);
    }

    #[test]
    fn distro_ausente_na_lista_do_wsl_vira_erro() {
        let sistema = SistemaFalso::default()
            .responder(CHAVE_WSL_STATUS, ResultadoProcesso::concluido(0, vec![]))
            .responder(CHAVE_WSL_LISTA, ResultadoProcesso::concluido(0, vec!["Debian".into()]));

        let consulta = consultar_diagnostico(&sistema, "Ubuntu");

        let ubuntu = item(&consulta, "ubuntu");
        assert_eq!(ubuntu.estado, EstadoItem::Erro);
        assert_eq!(ubuntu.detalhe, "Distro 'Ubuntu' não está instalada.");
        assert_eq!(
            ubuntu.como_resolver.as_deref(),
            Some("Instale com 'wsl --install -d Ubuntu'.")
        );
    }

    #[test]
    fn tempo_esgotado_fica_indisponivel_e_nao_medido() {
        let sistema = ambiente_completo().responder(
            CHAVE_TAILSCALE,
            ResultadoProcesso::tempo_esgotado(),
        );

        let consulta = consultar_diagnostico(&sistema, "Ubuntu");

        let tailscale = item(&consulta, "tailscale");
        assert_eq!(tailscale.estado, EstadoItem::Desconhecido);
        assert!(!tailscale.medido, "não inventar valor quando a sonda não respondeu");
    }

    #[test]
    fn falha_ao_iniciar_e_erro_nao_medido() {
        let sistema = ambiente_completo().responder(
            CHAVE_OPENCODE,
            ResultadoProcesso::falha_ao_iniciar(),
        );

        let consulta = consultar_diagnostico(&sistema, "Ubuntu");

        let opencode = item(&consulta, "opencode");
        assert_eq!(opencode.estado, EstadoItem::Erro);
        assert!(!opencode.medido);
    }

    #[test]
    fn codigo_de_saida_diferente_de_zero_e_erro_medido() {
        let sistema = ambiente_completo().responder(
            CHAVE_TAILSCALE,
            ResultadoProcesso::concluido(2, vec![]),
        );

        let consulta = consultar_diagnostico(&sistema, "Ubuntu");

        let tailscale = item(&consulta, "tailscale");
        assert_eq!(tailscale.estado, EstadoItem::Erro);
        assert_eq!(tailscale.detalhe, "Saiu com código 2.");
        assert!(tailscale.medido);
    }

    #[test]
    fn drive_com_consulta_que_falha_fica_desconhecido() {
        let sistema = ambiente_completo().responder(
            CHAVE_DRIVE,
            ResultadoProcesso::tempo_esgotado(),
        );

        let consulta = consultar_diagnostico(&sistema, "Ubuntu");

        let drive = item(&consulta, "google-drive");
        assert_eq!(drive.estado, EstadoItem::Desconhecido);
        assert!(!drive.medido);
    }

    #[test]
    fn json_usa_camel_case_e_estados_minusculos() {
        let consulta = consultar_diagnostico(&ambiente_completo_sem_ps7(), "Ubuntu");

        let json = serde_json::to_value(&consulta).expect("serializa");
        let wsl = json["itens"][0].clone();

        assert_eq!(json["versaoContrato"], json!(1));
        assert_eq!(wsl["id"], json!("wsl"));
        assert_eq!(wsl["estado"], json!("ok"));
        assert_eq!(wsl["medido"], json!(true));
        assert!(wsl.get("comoResolver").is_some());
        assert!(json["itens"][6].get("opcional").is_some());
    }

    fn ambiente_completo_sem_ps7() -> SistemaFalso {
        // Sem a chave do PowerShell 7: o fake devolve "executável ausente".
        let mut sistema = ambiente_completo();
        sistema.respostas.remove(CHAVE_PS7);
        sistema
    }

    #[test]
    fn validar_distro_aceita_vazio_e_usa_padrao() {
        assert_eq!(validar_distro(None).unwrap(), "Ubuntu");
        assert_eq!(validar_distro(Some("   ")).unwrap(), "Ubuntu");
    }

    #[test]
    fn validar_distro_aceita_nomes_comuns() {
        assert_eq!(validar_distro(Some(" Ubuntu-22.04 ")).unwrap(), "Ubuntu-22.04");
    }

    #[test]
    fn validar_distro_rejeita_caracteres_de_shell_e_opcoes() {
        assert!(validar_distro(Some("Ubuntu; rm -rf /")).is_err());
        assert!(validar_distro(Some("-d")).is_err());
        assert!(validar_distro(Some("Ubuntu\"")).is_err());
    }

    #[test]
    fn validar_distro_rejeita_nome_longo() {
        let longo = "a".repeat(TAMANHO_MAXIMO_DISTRO + 1);
        assert!(validar_distro(Some(&longo)).is_err());
    }
}
