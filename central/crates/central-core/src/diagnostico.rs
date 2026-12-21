//! Diagnóstico de dependências locais, portado de
//! `src/CentralColab.Core/Diagnostico/VerificadorDiagnostico.cs`.
//!
//! Cada sonda devolve um [`Verificacao`] com `medido`: `true` quando o sistema
//! respondeu de fato (inclusive "ausente"); `false` quando a sonda não obteve
//! resposta (tempo esgotado, cancelado, falha ao iniciar, erro interno). Nunca inventa valores.
//! As execuções passam por [`ExecutorAssincrono`], o mesmo caminho dos demais módulos.

use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;
use tokio_util::sync::CancellationToken;

use crate::estado::EstadoItem;
use crate::processos::{
    Codificacao, EstadoExecucaoProcesso, ExecutorAssincrono, RequisicaoProcesso, ResultadoProcesso,
};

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

/// Contexto comum das sondas: o executor, a distro e o cancelamento da consulta.
struct Contexto<'a, E> {
    executor: &'a E,
    distro: &'a str,
    cancelamento: CancellationToken,
}

impl<E: ExecutorAssincrono> Contexto<'_, E> {
    async fn executar(&self, requisicao: RequisicaoProcesso) -> ResultadoProcesso {
        self.executor.executar(&requisicao, &self.cancelamento).await
    }
}

/// Executa todas as sondas e devolve os itens na ordem do WPF.
/// As sondas rodam juntas; uma sonda que falhe não derruba as outras.
///
/// `powershell7` é o `pwsh.exe` completo achado pela busca (`powershell::encontrar_powershell7`);
/// é ele que a sonda executa. Sem ele, `pwsh_incompleto` diz se existe algum `pwsh.exe`
/// (cópia sem `Modules`): aí o item é erro; se nenhum existe, é só ausência opcional.
pub async fn consultar_diagnostico<E: ExecutorAssincrono>(
    executor: &E,
    distro: &str,
    powershell7: Option<PathBuf>,
    pwsh_incompleto: bool,
) -> ConsultaDiagnostico {
    let ctx = Contexto {
        executor,
        distro,
        cancelamento: CancellationToken::new(),
    };

    // `tokio::join!` faz o primeiro `poll` das sondas em ordem fixa, então a ordem dos
    // pedidos ao executor (e das respostas programadas nos testes) é previsível.
    let (wsl, ubuntu, colab, drive, tailscale, opencode, powershell) = tokio::join!(
        sonda_wsl(&ctx),
        sonda_ubuntu(&ctx),
        sonda_colab(&ctx),
        sonda_google_drive(&ctx),
        sonda_tailscale(&ctx),
        sonda_opencode(&ctx),
        sonda_powershell7(&ctx, powershell7.as_deref(), pwsh_incompleto),
    );

    ConsultaDiagnostico {
        versao_contrato: VERSAO_CONTRATO,
        itens: vec![wsl, ubuntu, colab, drive, tailscale, opencode, powershell],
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

/// Pedido de programa fixo, sem shell, com o tempo limite padrão das sondas.
fn requisicao(executavel: &str, argumentos: &[&str], codificacao_saida: Codificacao) -> RequisicaoProcesso {
    RequisicaoProcesso {
        argumentos: argumentos.iter().map(|a| a.to_string()).collect(),
        tempo_limite: Some(TEMPO_LIMITE_SONDA),
        codificacao_saida,
        ..RequisicaoProcesso::novo(executavel)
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
        EstadoExecucaoProcesso::Concluido if res.codigo_saida == Some(0) => {
            Resposta::nova(Achado::Ok, detalhe_ok, None, true)
        }
        EstadoExecucaoProcesso::ExecutavelAusente => Resposta::nova(
            Achado::Ausente,
            "Executável não encontrado.",
            Some(como_ausente),
            true,
        ),
        EstadoExecucaoProcesso::TempoEsgotado => Resposta::nova(
            Achado::Desconhecido,
            "Tempo esgotado durante a verificação.",
            Some("Tente novamente."),
            false,
        ),
        EstadoExecucaoProcesso::Cancelado => Resposta::nova(
            Achado::Desconhecido,
            "Verificação cancelada.",
            Some("Tente novamente."),
            false,
        ),
        EstadoExecucaoProcesso::FalhaAoIniciar => Resposta::nova(
            Achado::ComProblema,
            "Não foi possível iniciar a verificação.",
            Some(como_problema),
            false,
        ),
        EstadoExecucaoProcesso::Concluido => Resposta::nova(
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

async fn sonda_wsl<E: ExecutorAssincrono>(ctx: &Contexto<'_, E>) -> Verificacao {
    let res = ctx
        .executar(requisicao("wsl.exe", &["--status"], Codificacao::Utf16Le))
        .await;
    let resposta = mapear_basico(
        &res,
        "WSL disponível.".to_string(),
        "Instale o WSL com 'wsl --install' em um terminal administrador.",
        "Execute 'wsl --status' para diagnosticar o WSL.",
    );
    montar("wsl", "WSL", false, resposta)
}

async fn sonda_ubuntu<E: ExecutorAssincrono>(ctx: &Contexto<'_, E>) -> Verificacao {
    let distro = ctx.distro;
    let res = ctx
        .executar(requisicao("wsl.exe", &["-l", "-q"], Codificacao::Utf16Le))
        .await;
    let resposta = match res.estado {
        EstadoExecucaoProcesso::ExecutavelAusente => Resposta::nova(
            Achado::Ausente,
            "wsl.exe não encontrado.",
            Some("Instale o WSL com 'wsl --install'."),
            true,
        ),
        EstadoExecucaoProcesso::TempoEsgotado => Resposta::nova(
            Achado::Desconhecido,
            "Tempo esgotado ao listar distros WSL.",
            Some("Tente reiniciar o serviço WSL."),
            false,
        ),
        EstadoExecucaoProcesso::Cancelado => Resposta::nova(
            Achado::Desconhecido,
            "Verificação cancelada.",
            Some("Tente novamente."),
            false,
        ),
        EstadoExecucaoProcesso::FalhaAoIniciar => Resposta::nova(
            Achado::ComProblema,
            "Falha ao listar distros WSL.",
            Some("Execute 'wsl -l -v' para conferir."),
            false,
        ),
        EstadoExecucaoProcesso::Concluido if res.codigo_saida != Some(0) => Resposta::nova(
            Achado::ComProblema,
            "Falha ao listar distros WSL.",
            Some("Execute 'wsl -l -v' para conferir."),
            true,
        ),
        EstadoExecucaoProcesso::Concluido => {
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

async fn sonda_colab<E: ExecutorAssincrono>(ctx: &Contexto<'_, E>) -> Verificacao {
    let res = ctx
        .executar(requisicao(
            "wsl.exe",
            &["-d", ctx.distro, "--", "bash", "-lc", "command -v colab"],
            Codificacao::Utf8,
        ))
        .await;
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

async fn sonda_google_drive<E: ExecutorAssincrono>(ctx: &Contexto<'_, E>) -> Verificacao {
    let res = ctx
        .executar(requisicao(
            "tasklist.exe",
            &["/FI", "IMAGENAME eq GoogleDriveFS.exe", "/NH"],
            Codificacao::Utf8,
        ))
        .await;
    let resposta = if res.estado != EstadoExecucaoProcesso::Concluido {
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

async fn sonda_tailscale<E: ExecutorAssincrono>(ctx: &Contexto<'_, E>) -> Verificacao {
    let res = ctx
        .executar(requisicao("tailscale", &["version"], Codificacao::Utf8))
        .await;
    let resposta = mapear_basico(
        &res,
        "Tailscale disponível.".to_string(),
        "Instale o Tailscale se precisar de acesso remoto.",
        "Verifique o serviço do Tailscale.",
    );
    montar("tailscale", "Tailscale", false, resposta)
}

/// `cmd.exe /c` sem o programa no PATH sai com 9009 (ou 1) e escreve "não é reconhecido"
/// (pt-BR) ou "is not recognized" (en). A codificação pode corromper "não", então a
/// comparação usa só palavras ASCII.
fn cmd_nao_reconheceu_comando(res: &ResultadoProcesso) -> bool {
    if res.estado != EstadoExecucaoProcesso::Concluido {
        return false;
    }
    if res.codigo_saida == Some(9009) {
        return true;
    }
    if res.codigo_saida == Some(0) {
        return false;
    }
    res.linhas_stderr
        .iter()
        .chain(res.linhas_stdout.iter())
        .map(|l| l.to_lowercase())
        .any(|l| l.contains("reconhecido como um comando") || l.contains("recognized as an internal"))
}

async fn sonda_opencode<E: ExecutorAssincrono>(ctx: &Contexto<'_, E>) -> Verificacao {
    // Instalado pelo npm: o comando é um .cmd, que só o cmd.exe localiza pelo PATH.
    let res = ctx
        .executar(requisicao(
            "cmd.exe",
            &["/d", "/c", "opencode", "--version"],
            Codificacao::Utf8,
        ))
        .await;
    // Comando fora do PATH é o mesmo caso de executável ausente.
    let res = if cmd_nao_reconheceu_comando(&res) {
        ResultadoProcesso {
            estado: EstadoExecucaoProcesso::ExecutavelAusente,
            ..res
        }
    } else {
        res
    };
    let resposta = mapear_basico(
        &res,
        "OpenCode disponível.".to_string(),
        "Instale o OpenCode ou adicione ao PATH.",
        "Reinstale ou verifique o OpenCode no PATH.",
    );
    montar("opencode", "OpenCode", false, resposta)
}

async fn sonda_powershell7<E: ExecutorAssincrono>(
    ctx: &Contexto<'_, E>,
    powershell7: Option<&std::path::Path>,
    pwsh_incompleto: bool,
) -> Verificacao {
    let Some(pwsh) = powershell7 else {
        // Sem PowerShell 7 completo não há o que executar. Uma cópia incompleta é problema;
        // a ausência total é só recomendação, porque o item é opcional.
        let resposta = if pwsh_incompleto {
            Resposta::nova(
                Achado::ComProblema,
                "O pwsh.exe encontrado não carrega os módulos básicos do PowerShell (cópia incompleta, por exemplo a embutida em outro programa).",
                Some("Instale o PowerShell 7 com 'winget install Microsoft.PowerShell' e abra a Central de novo."),
                true,
            )
        } else {
            Resposta::nova(
                Achado::Ausente,
                "PowerShell 7 não encontrado.",
                Some("Opcional: instale o PowerShell 7 com 'winget install Microsoft.PowerShell'."),
                true,
            )
        };
        return montar("powershell-7", "PowerShell 7", true, resposta);
    };
    // Executa o mesmo pwsh.exe que o atalho "Configurar OpenCode" abre, não o do PATH.
    let res = ctx
        .executar(requisicao(
            &pwsh.to_string_lossy(),
            &[
                "-NoProfile",
                "-Command",
                "try { $null = Join-Path a b -ErrorAction Stop } catch { exit 1 }",
            ],
            Codificacao::Utf8,
        ))
        .await;
    // Saída 1 vem do `exit 1` do script: o Join-Path falhou, ou seja, faltam os módulos básicos.
    let resposta = if res.estado == EstadoExecucaoProcesso::Concluido && res.codigo_saida == Some(1) {
        Resposta::nova(
            Achado::ComProblema,
            "O pwsh.exe encontrado não carrega os módulos básicos do PowerShell (cópia incompleta, por exemplo a embutida em outro programa).",
            Some("Instale o PowerShell 7 com 'winget install Microsoft.PowerShell' e abra a Central de novo."),
            true,
        )
    } else {
        mapear_basico(
            &res,
            "PowerShell 7 disponível.".to_string(),
            "Opcional: instale o PowerShell 7 com 'winget install Microsoft.PowerShell'.",
            "Verifique a instalação do PowerShell 7.",
        )
    };
    montar("powershell-7", "PowerShell 7", true, resposta)
}

#[cfg(test)]
mod testes {
    use serde_json::json;

    use super::*;
    use crate::processos::falso::ExecutorFalso;

    // Posição de cada sonda na ordem de disparo (a mesma ordem dos itens).
    const WSL_STATUS: usize = 0;
    const UBUNTU: usize = 1;
    const COLAB: usize = 2;
    const DRIVE: usize = 3;
    const TAILSCALE: usize = 4;
    const OPENCODE: usize = 5;
    const POWERSHELL: usize = 6;

    fn ausente() -> ResultadoProcesso {
        ResultadoProcesso::falha(EstadoExecucaoProcesso::ExecutavelAusente, "Executável não encontrado.")
    }

    fn tempo_esgotado() -> ResultadoProcesso {
        ResultadoProcesso::falha(EstadoExecucaoProcesso::TempoEsgotado, "Tempo limite excedido (10s).")
    }

    /// Ambiente saudável com as 7 respostas na ordem das sondas.
    /// `trocas` substitui a resposta de uma sonda pelo índice dela.
    fn ambiente(trocas: Vec<(usize, ResultadoProcesso)>) -> ExecutorFalso {
        let mut respostas = vec![
            ResultadoProcesso::concluido(0, vec![]),
            ResultadoProcesso::concluido(0, vec!["Ubuntu\0".into(), "Debian".into()]),
            ResultadoProcesso::concluido(0, vec!["/home/u/.local/bin/colab".into()]),
            ResultadoProcesso::concluido(0, vec!["GoogleDriveFS.exe  1234 Services".into()]),
            ResultadoProcesso::concluido(0, vec![]),
            ResultadoProcesso::concluido(0, vec![]),
            ResultadoProcesso::concluido(0, vec![]),
        ];
        for (indice, resposta) in trocas {
            respostas[indice] = resposta;
        }
        let falso = ExecutorFalso::new();
        for resposta in respostas {
            falso.responder(resposta);
        }
        falso
    }

    /// PowerShell 7 completo que a busca teria achado.
    const CAMINHO_PS7: &str = r"C:\Program Files\PowerShell\7\pwsh.exe";

    async fn consultar(falso: &ExecutorFalso) -> ConsultaDiagnostico {
        consultar_diagnostico(falso, "Ubuntu", Some(PathBuf::from(CAMINHO_PS7)), false).await
    }

    fn item<'a>(consulta: &'a ConsultaDiagnostico, id: &str) -> &'a Verificacao {
        consulta.itens.iter().find(|i| i.id == id).expect("item presente")
    }

    #[tokio::test]
    async fn sucesso_marca_todos_os_itens_como_ok_e_medidos() {
        let consulta = consultar(&ambiente(vec![])).await;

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
        assert_eq!(item(&consulta, "powershell-7").detalhe, "PowerShell 7 disponível.");
    }

    #[tokio::test]
    async fn pedidos_sao_programas_fixos_sem_shell_e_usam_a_distro() {
        let falso = ExecutorFalso::new();
        for _ in 0..7 {
            falso.responder(ResultadoProcesso::concluido(0, vec![]));
        }

        consultar_diagnostico(&falso, "Debian", Some(PathBuf::from(CAMINHO_PS7)), false).await;

        let pedidos = falso.chamadas();
        assert_eq!(pedidos.len(), 7);
        assert!(pedidos.iter().all(|p| p.tempo_limite == Some(TEMPO_LIMITE_SONDA)));
        assert_eq!(pedidos[WSL_STATUS].executavel, "wsl.exe");
        assert_eq!(pedidos[WSL_STATUS].argumentos, ["--status"]);
        assert_eq!(pedidos[WSL_STATUS].codificacao_saida, Codificacao::Utf16Le);
        assert_eq!(pedidos[UBUNTU].argumentos, ["-l", "-q"]);
        assert_eq!(pedidos[COLAB].executavel, "wsl.exe");
        assert_eq!(
            pedidos[COLAB].argumentos,
            ["-d", "Debian", "--", "bash", "-lc", "command -v colab"]
        );
        assert_eq!(pedidos[COLAB].codificacao_saida, Codificacao::Utf8);
        assert_eq!(pedidos[DRIVE].executavel, "tasklist.exe");
        assert_eq!(pedidos[TAILSCALE].executavel, "tailscale");
        assert_eq!(pedidos[OPENCODE].executavel, "cmd.exe");
        // Executa o caminho encontrado pela busca, não o nome "pwsh.exe" do PATH.
        assert_eq!(pedidos[POWERSHELL].executavel, CAMINHO_PS7);
    }

    #[tokio::test]
    async fn dependencia_obrigatoria_ausente_vira_erro_com_orientacao() {
        // WSL inexistente: a sonda recebe "executável ausente".
        let consulta = consultar(&ambiente(vec![(WSL_STATUS, ausente())])).await;

        let wsl = item(&consulta, "wsl");
        assert_eq!(wsl.estado, EstadoItem::Erro);
        assert!(wsl.medido, "ausência confirmada é medida, não indisponível");
        assert_eq!(wsl.detalhe, "Executável não encontrado.");
        assert!(wsl.como_resolver.as_deref().unwrap().contains("wsl --install"));
    }

    #[tokio::test]
    async fn dependencia_opcional_ausente_vira_atencao_nao_erro() {
        let consulta = consultar(&ambiente(vec![(POWERSHELL, ausente())])).await;

        let ps7 = item(&consulta, "powershell-7");
        assert_eq!(ps7.estado, EstadoItem::Atencao);
        assert!(ps7.opcional);
        assert!(ps7.medido);
    }

    #[tokio::test]
    async fn opcional_com_codigo_diferente_de_zero_continua_erro_como_no_wpf() {
        // WPF: só ausência é "Atenção" em item opcional; código de saída ≠ 0 é Erro.
        let consulta = consultar(&ambiente(vec![(POWERSHELL, ResultadoProcesso::concluido(1, vec![]))])).await;

        let ps7 = item(&consulta, "powershell-7");
        assert_eq!(ps7.estado, EstadoItem::Erro);
        assert!(ps7.opcional);
        assert_eq!(
            ps7.detalhe,
            "O pwsh.exe encontrado não carrega os módulos básicos do PowerShell (cópia incompleta, por exemplo a embutida em outro programa)."
        );
        assert_eq!(
            ps7.como_resolver.as_deref(),
            Some("Instale o PowerShell 7 com 'winget install Microsoft.PowerShell' e abra a Central de novo.")
        );
    }

    #[tokio::test]
    async fn powershell_com_codigo_2_mantem_mensagem_generica() {
        let consulta = consultar(&ambiente(vec![(POWERSHELL, ResultadoProcesso::concluido(2, vec![]))])).await;

        let ps7 = item(&consulta, "powershell-7");
        assert_eq!(ps7.estado, EstadoItem::Erro);
        assert_eq!(ps7.detalhe, "Saiu com código 2.");
        assert_eq!(ps7.como_resolver.as_deref(), Some("Verifique a instalação do PowerShell 7."));
    }

    #[tokio::test]
    async fn sem_powershell7_mas_com_copia_incompleta_nao_executa_e_vira_erro() {
        let falso = ExecutorFalso::new();
        for _ in 0..6 {
            falso.responder(ResultadoProcesso::concluido(0, vec![]));
        }

        let consulta = consultar_diagnostico(&falso, "Ubuntu", None, true).await;

        let ps7 = item(&consulta, "powershell-7");
        assert_eq!(ps7.estado, EstadoItem::Erro);
        assert!(ps7.opcional);
        assert!(ps7.medido);
        assert_eq!(
            ps7.detalhe,
            "O pwsh.exe encontrado não carrega os módulos básicos do PowerShell (cópia incompleta, por exemplo a embutida em outro programa)."
        );
        assert_eq!(
            ps7.como_resolver.as_deref(),
            Some("Instale o PowerShell 7 com 'winget install Microsoft.PowerShell' e abra a Central de novo.")
        );
        // Só as seis outras sondas rodam: a cópia incompleta não é executada.
        assert_eq!(falso.chamadas().len(), 6);
    }

    #[tokio::test]
    async fn sem_nenhum_powershell7_vira_atencao_opcional_sem_executar() {
        let falso = ExecutorFalso::new();
        for _ in 0..6 {
            falso.responder(ResultadoProcesso::concluido(0, vec![]));
        }

        let consulta = consultar_diagnostico(&falso, "Ubuntu", None, false).await;

        let ps7 = item(&consulta, "powershell-7");
        assert_eq!(ps7.estado, EstadoItem::Atencao);
        assert!(ps7.opcional);
        assert!(ps7.medido);
        assert_eq!(ps7.detalhe, "PowerShell 7 não encontrado.");
        assert_eq!(
            ps7.como_resolver.as_deref(),
            Some("Opcional: instale o PowerShell 7 com 'winget install Microsoft.PowerShell'.")
        );
        assert_eq!(falso.chamadas().len(), 6);
    }

    #[tokio::test]
    async fn distro_ausente_na_lista_do_wsl_vira_erro() {
        let consulta = consultar(&ambiente(vec![(
            UBUNTU,
            ResultadoProcesso::concluido(0, vec!["Debian".into()]),
        )]))
        .await;

        let ubuntu = item(&consulta, "ubuntu");
        assert_eq!(ubuntu.estado, EstadoItem::Erro);
        assert_eq!(ubuntu.detalhe, "Distro 'Ubuntu' não está instalada.");
        assert_eq!(
            ubuntu.como_resolver.as_deref(),
            Some("Instale com 'wsl --install -d Ubuntu'.")
        );
    }

    #[tokio::test]
    async fn tempo_esgotado_fica_indisponivel_e_nao_medido() {
        let consulta = consultar(&ambiente(vec![(TAILSCALE, tempo_esgotado())])).await;

        let tailscale = item(&consulta, "tailscale");
        assert_eq!(tailscale.estado, EstadoItem::Desconhecido);
        assert!(!tailscale.medido, "não inventar valor quando a sonda não respondeu");
    }

    #[tokio::test]
    async fn cancelado_fica_indisponivel_e_nao_medido() {
        let cancelado = ResultadoProcesso::falha(EstadoExecucaoProcesso::Cancelado, "Execução cancelada.");
        let consulta = consultar(&ambiente(vec![(TAILSCALE, cancelado)])).await;

        let tailscale = item(&consulta, "tailscale");
        assert_eq!(tailscale.estado, EstadoItem::Desconhecido);
        assert!(!tailscale.medido);
    }

    #[tokio::test]
    async fn falha_ao_iniciar_e_erro_nao_medido() {
        let falha = ResultadoProcesso::falha(EstadoExecucaoProcesso::FalhaAoIniciar, "Falha ao iniciar.");
        let consulta = consultar(&ambiente(vec![(OPENCODE, falha)])).await;

        let opencode = item(&consulta, "opencode");
        assert_eq!(opencode.estado, EstadoItem::Erro);
        assert!(!opencode.medido);
    }

    /// Resposta do cmd.exe quando o `opencode` não está no PATH.
    fn cmd_sem_comando(codigo: i32, stderr: &str) -> ResultadoProcesso {
        ResultadoProcesso {
            linhas_stderr: vec![stderr.to_string()],
            ..ResultadoProcesso::concluido(codigo, vec![])
        }
    }

    fn verificar_opencode_ausente(consulta: &ConsultaDiagnostico) {
        let opencode = item(consulta, "opencode");
        assert_eq!(opencode.detalhe, "Executável não encontrado.");
        assert_eq!(opencode.estado, EstadoItem::Erro);
        assert!(opencode.medido);
        assert_eq!(
            opencode.como_resolver.as_deref(),
            Some("Instale o OpenCode ou adicione ao PATH.")
        );
    }

    #[tokio::test]
    async fn opencode_fora_do_path_com_mensagem_em_portugues_vira_ausente() {
        let res = cmd_sem_comando(
            1,
            "'opencode' não é reconhecido como um comando interno ou externo,",
        );
        let consulta = consultar(&ambiente(vec![(OPENCODE, res)])).await;
        verificar_opencode_ausente(&consulta);
    }

    #[tokio::test]
    async fn opencode_fora_do_path_com_mensagem_em_ingles_vira_ausente() {
        let res = cmd_sem_comando(
            1,
            "'opencode' is not recognized as an internal or external command,",
        );
        let consulta = consultar(&ambiente(vec![(OPENCODE, res)])).await;
        verificar_opencode_ausente(&consulta);
    }

    #[tokio::test]
    async fn opencode_codigo_9009_vira_ausente() {
        let consulta = consultar(&ambiente(vec![(OPENCODE, ResultadoProcesso::concluido(9009, vec![]))])).await;
        verificar_opencode_ausente(&consulta);
    }

    #[tokio::test]
    async fn opencode_com_codigo_1_e_outro_stderr_continua_problema() {
        let res = cmd_sem_comando(1, "erro qualquer ao executar");
        let consulta = consultar(&ambiente(vec![(OPENCODE, res)])).await;

        let opencode = item(&consulta, "opencode");
        assert_eq!(opencode.estado, EstadoItem::Erro);
        assert_eq!(opencode.detalhe, "Saiu com código 1.");
        assert!(opencode.medido);
    }

    #[tokio::test]
    async fn opencode_instalado_com_opcao_nao_reconhecida_nao_vira_ausente() {
        // O próprio OpenCode pode recusar uma opção: isso não é "fora do PATH".
        let res = cmd_sem_comando(1, "error: option '--version' not recognized");
        let consulta = consultar(&ambiente(vec![(OPENCODE, res)])).await;

        let opencode = item(&consulta, "opencode");
        assert_eq!(opencode.detalhe, "Saiu com código 1.");
    }

    #[tokio::test]
    async fn codigo_de_saida_diferente_de_zero_e_erro_medido() {
        let consulta = consultar(&ambiente(vec![(TAILSCALE, ResultadoProcesso::concluido(2, vec![]))])).await;

        let tailscale = item(&consulta, "tailscale");
        assert_eq!(tailscale.estado, EstadoItem::Erro);
        assert_eq!(tailscale.detalhe, "Saiu com código 2.");
        assert!(tailscale.medido);
    }

    #[tokio::test]
    async fn drive_com_consulta_que_falha_fica_desconhecido() {
        let consulta = consultar(&ambiente(vec![(DRIVE, tempo_esgotado())])).await;

        let drive = item(&consulta, "google-drive");
        assert_eq!(drive.estado, EstadoItem::Desconhecido);
        assert!(!drive.medido);
    }

    #[tokio::test]
    async fn json_usa_camel_case_e_estados_minusculos() {
        let consulta = consultar(&ambiente(vec![(POWERSHELL, ausente())])).await;

        let json = serde_json::to_value(&consulta).expect("serializa");
        let wsl = json["itens"][0].clone();

        assert_eq!(json["versaoContrato"], json!(1));
        assert_eq!(wsl["id"], json!("wsl"));
        assert_eq!(wsl["estado"], json!("ok"));
        assert_eq!(wsl["medido"], json!(true));
        assert!(wsl.get("comoResolver").is_some());
        assert!(json["itens"][6].get("opcional").is_some());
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
