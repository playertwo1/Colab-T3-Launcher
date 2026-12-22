//! Comandos do Google Drive (porte de `GoogleDriveViewModel.cs`): procurar a pasta Meu Drive,
//! escolher a pasta, sondar ponta a ponta e abrir atalhos.
//!
//! Regras de segurança:
//! - Nenhum comando recebe caminho ou URL da interface. A pasta vem de [`DestinoPastaDrive`]
//!   (resolvida e validada dentro da raiz pelo core) e o link vem de [`DestinoLinkDrive`].
//! - Abrir pasta ou link usa `explorer.exe` com um único argumento, sem shell nem `cmd /c`.
//! - A pasta escolhida vem do seletor do sistema, não da interface, e precisa existir.
//! - Operações do Drive são serializadas por uma trava (equivale ao `Ocupada` do WPF).
//! - A sonda ativa fica no estado do app: emitir apaga os arquivos da sonda anterior (só os
//!   próprios) e grava o pedido; verificar só lê.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use central_core::analisadores::sessoes::ValidadorUrlNotebook;
use central_core::drive::ambiente::ProvedorAmbienteDriveSistema;
use central_core::drive::cliente::{
    caminhos_instalacao_padrao, inspecionar_cliente, EstadoClienteDrive,
};
use central_core::drive::destinos::{resolver_destino, DestinoDrive, URL_MEU_DRIVE_WEB};
use central_core::drive::estado_drive::{
    inspecionar_pasta, DisponibilidadeLocalArquivo, EstadoExecucaoDrive, EstadoInstalacaoDrive,
    ProvedorAtributosArquivoSistema,
};
use central_core::drive::localizador::{
    sugerir_meu_drive, CandidataRaizDrive, LocalizadorDrive, ResultadoLocalizacaoDrive,
};
use central_core::drive::sonda::{
    reavaliar_sessao, EstadoSondaDrive, RegistroSondaAtiva, ResultadoSondaDrive, SondaDrive,
};
use central_core::drive::ultimo_sync::{self, EstadoLeituraUltimoSync, ResultadoUltimoSync};
use central_core::drive::RelogioSistema;
use central_core::processos::ExecutorProcesso;
use central_core::vm::{self, ModalidadeVm, SituacaoEstadoVm};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::MutexGuard as GuardaAssincrona;

use crate::comum::{AvisoDto, CodigoErro, ErroComando, NivelItem};
use crate::consumo::VERSAO_CONTRATO;
use crate::estado::{bloquear, EstadoApp};

/// Limite total para ler atributos ou reavaliar a sonda numa unidade lenta.
const LIMITE_LEITURA: Duration = Duration::from_secs(5);

/// Destinos com estado próprio na página: todos menos a raiz.
const PASTAS_COM_ESTADO: [DestinoPastaDrive; 7] = [
    DestinoPastaDrive::OpenCodeWorkspace,
    DestinoPastaDrive::OpenCodeOutputs,
    DestinoPastaDrive::OpenCodeLogs,
    DestinoPastaDrive::OpenCodeDiagnostico,
    DestinoPastaDrive::MidiaEntrada,
    DestinoPastaDrive::MidiaBiblioteca,
    DestinoPastaDrive::MidiaEstado,
];

/// Prazo da sonda, igual ao `PrazoPadraoSonda` do WPF (10 minutos).
pub const PRAZO_SONDA: Duration = Duration::from_secs(10 * 60);

const MENSAGEM_OCUPADO: &str =
    "Outra operação do Google Drive está em andamento. Aguarde ela terminar.";
const ORIGEM_SUGERIDA: &str = "Dentro da pasta salva";
const MENSAGEM_SALVAR_RAIZ: &str = "Não consegui salvar a pasta do Google Drive.";
const MENSAGEM_PASTA_INVALIDA: &str =
    "A pasta escolhida não existe ou não está acessível. Escolha outra pasta.";
const MENSAGEM_PASTA_NAO_CRIADA: &str =
    "A pasta não existe ou não está disponível. O aplicativo não cria pastas automaticamente.";
const MENSAGEM_SEM_RAIZ_ATALHOS: &str =
    "Configure ou procure a pasta Meu Drive antes de abrir os atalhos.";
const MENSAGEM_SEM_RAIZ_SONDA: &str = "Configure a pasta Meu Drive antes de emitir a sonda.";
const MENSAGEM_SONDA_AUSENTE: &str = "Emita uma sonda antes de verificar a resposta.";
const MENSAGEM_PAINEL: &str =
    "O painel só pode ser aberto com sinal recente e endereço HTTPS válido da rede Tailscale (.ts.net).";
const MENSAGEM_NOTEBOOK_PADRAO: &str = "O endereço do notebook é inválido.";
const MENSAGEM_FALHA_GERAL: &str = "Falha interna ao executar a operação do Google Drive.";

/// Sonda ativa guardada no estado do app. A raiz é a da emissão, para comparar com a raiz salva.
pub struct SondaAtiva {
    pub raiz: String,
    pub sonda: SondaDrive,
    pub registro: RegistroSondaAtiva,
}

// ---------------------------------------------------------------------------------------------
// Entradas vindas da interface: só valores de enum, nunca caminho ou URL.
// ---------------------------------------------------------------------------------------------

/// Pasta que a interface pode pedir para abrir. `Raiz` é a própria pasta Meu Drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DestinoPastaDrive {
    Raiz,
    OpenCodeWorkspace,
    OpenCodeOutputs,
    OpenCodeLogs,
    OpenCodeDiagnostico,
    MidiaEntrada,
    MidiaBiblioteca,
    MidiaEstado,
}

impl DestinoPastaDrive {
    fn para_core(self) -> DestinoDrive {
        match self {
            Self::Raiz => DestinoDrive::MeuDrive,
            Self::OpenCodeWorkspace => DestinoDrive::OpenCodeWorkspace,
            Self::OpenCodeOutputs => DestinoDrive::OpenCodeOutputs,
            Self::OpenCodeLogs => DestinoDrive::OpenCodeLogs,
            Self::OpenCodeDiagnostico => DestinoDrive::OpenCodeDiagnostico,
            Self::MidiaEntrada => DestinoDrive::MidiaEntrada,
            Self::MidiaBiblioteca => DestinoDrive::MidiaBiblioteca,
            Self::MidiaEstado => DestinoDrive::MidiaEstado,
        }
    }
}

/// Link que a interface pode pedir para abrir. A URL é montada aqui, nunca vem da interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DestinoLinkDrive {
    MeuDriveWeb,
    NotebookOpencode,
    NotebookMidia,
    PainelOpencode,
}

// ---------------------------------------------------------------------------------------------
// Respostas.
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClienteDriveDto {
    pub instalacao: EstadoInstalacaoDrive,
    pub execucao: EstadoExecucaoDrive,
    pub nivel: NivelItem,
    pub detalhe: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidataDriveDto {
    pub caminho: String,
    pub origem: String,
    pub acessivel: bool,
    pub tempo_esgotado: bool,
    pub detalhe: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaizDriveDto {
    pub raiz_efetiva: Option<String>,
    pub escolha_usuario_prevaleceu: bool,
    pub raiz_escolhida_ausente: bool,
    pub nivel: NivelItem,
    pub detalhe: String,
    /// Meu Drive que existe dentro da pasta salva (ex.: salvaram `G:\`).
    pub raiz_sugerida: Option<String>,
}

/// Estado do último sync, como o `AplicarUltimoSync` do WPF. `estado` vem do core sem alteração.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EstadoUltimoSyncDto {
    Ok,
    Ausente,
    Parcial,
    Erro,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UltimoSyncDto {
    pub estado: EstadoUltimoSyncDto,
    pub nivel: NivelItem,
    pub detalhe: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SondaAtivaDto {
    pub id: String,
    pub prazo_limite_utc: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EstadoSondaDto {
    Aguardando,
    Confirmada,
    SemRetorno,
    Rejeitada,
    SessaoAnterior,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoSondaDto {
    pub estado: EstadoSondaDto,
    pub id: String,
    pub mensagem: String,
    pub motivo_rejeicao: Option<String>,
    pub aviso: AvisoDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PastaDriveDto {
    pub destino: DestinoPastaDrive,
    pub disponibilidade: DisponibilidadeLocalArquivo,
    pub detalhe: String,
}

/// Situação completa da página: resultado de `drive_procurar`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SituacaoDriveDto {
    pub versao_contrato: u8,
    /// Pasta salva nos ajustes (a que o app usa). Pode diferir da efetiva encontrada.
    pub raiz_salva: Option<String>,
    pub cliente: ClienteDriveDto,
    pub raiz: RaizDriveDto,
    pub candidatas: Vec<CandidataDriveDto>,
    pub ultimo_sync: Option<UltimoSyncDto>,
    pub sonda: Option<SondaAtivaDto>,
    /// Sonda ativa relida agora. Nula sem sonda ou quando a leitura não terminou.
    pub resultado_sonda: Option<ResultadoSondaDto>,
    pub pastas: Vec<PastaDriveDto>,
    pub aviso: Option<AvisoDto>,
}

/// Resultado de `drive_escolher_pasta` quando a pessoa escolhe uma pasta.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EscolhaPastaDto {
    pub versao_contrato: u8,
    pub raiz_salva: String,
    pub ultimo_sync: Option<UltimoSyncDto>,
    /// Nula quando a raiz mudou e a sonda anterior foi descartada.
    pub sonda: Option<SondaAtivaDto>,
    pub aviso: AvisoDto,
}

// ---------------------------------------------------------------------------------------------
// Funções puras (testáveis sem Tauri).
// ---------------------------------------------------------------------------------------------

fn texto_do_caminho(caminho: &Path) -> String {
    caminho.to_string_lossy().into_owned()
}

/// Mapeia o estado do cliente para a apresentação (`EstadoItem` do WPF).
pub fn nivel_cliente(cliente: &EstadoClienteDrive) -> NivelItem {
    match (cliente.instalacao, cliente.execucao) {
        (EstadoInstalacaoDrive::Instalado, EstadoExecucaoDrive::EmExecucao) => NivelItem::Ok,
        (EstadoInstalacaoDrive::Instalado, EstadoExecucaoDrive::Parado) => NivelItem::Atencao,
        (EstadoInstalacaoDrive::NaoInstalado, _) => NivelItem::Erro,
        _ => NivelItem::Desconhecido,
    }
}

pub fn montar_cliente(cliente: &EstadoClienteDrive) -> ClienteDriveDto {
    ClienteDriveDto {
        instalacao: cliente.instalacao,
        execucao: cliente.execucao,
        nivel: nivel_cliente(cliente),
        detalhe: cliente.detalhe.clone(),
    }
}

pub fn montar_candidata(candidata: &CandidataRaizDrive) -> CandidataDriveDto {
    CandidataDriveDto {
        caminho: texto_do_caminho(&candidata.caminho),
        origem: candidata.origem.clone(),
        acessivel: candidata.acessivel,
        tempo_esgotado: candidata.tempo_esgotado,
        detalhe: candidata.detalhe.clone(),
    }
}

/// Se a pasta salva tem um Meu Drive dentro, marca a raiz, garante a sugerida nas candidatas e
/// devolve o aviso geral. Sem sugestão, não muda nada.
pub fn aplicar_sugestao(
    raiz: &mut RaizDriveDto,
    candidatas: &mut Vec<CandidataRaizDrive>,
    salva: &Path,
    sugerida: Option<PathBuf>,
) -> Option<AvisoDto> {
    let sugerida = sugerida?;
    let texto = texto_do_caminho(&sugerida);
    let frase = format!(
        "A pasta salva é {}, mas o Meu Drive fica em {texto}.",
        salva.display()
    );
    let acessivel = CandidataRaizDrive {
        caminho: sugerida,
        origem: ORIGEM_SUGERIDA.to_owned(),
        acessivel: true,
        tempo_esgotado: false,
        detalhe: None,
    };
    let chave = texto.to_lowercase();
    match candidatas
        .iter_mut()
        .find(|c| texto_do_caminho(&c.caminho).to_lowercase() == chave)
    {
        // A busca pode ter estourado o limite curto por unidade; a sugestão acabou de achar a pasta.
        Some(existente) if !existente.acessivel => *existente = acessivel,
        Some(_) => {}
        None => candidatas.push(acessivel),
    }
    let aviso = AvisoDto::new(
        NivelItem::Atencao,
        format!("{frase} Use a pasta certa na lista de candidatas ou escolha manualmente."),
    );
    raiz.nivel = NivelItem::Atencao;
    raiz.detalhe = frase;
    raiz.raiz_sugerida = Some(texto);
    Some(aviso)
}

/// Pasta a salvar e o aviso, conforme a escolha e a sugestão.
pub fn corrigir_escolha(escolhida: String, sugerida: Option<PathBuf>) -> (String, AvisoDto) {
    match sugerida {
        Some(sugerida) => {
            let sugerida = texto_do_caminho(&sugerida);
            let aviso = format!(
                "Você escolheu {escolhida}. Salvei {sugerida}, que é onde ficam as pastas do projeto."
            );
            (sugerida, AvisoDto::new(NivelItem::Ok, aviso))
        }
        None => (
            escolhida,
            AvisoDto::new(NivelItem::Ok, "Pasta do Google Drive salva nos ajustes."),
        ),
    }
}

/// Caminho da candidata mostrada na posição `indice`. A interface nunca envia caminho.
pub fn caminho_da_candidata(candidatas: &[PathBuf], indice: usize) -> Result<PathBuf, ErroComando> {
    candidatas
        .get(indice)
        .cloned()
        .ok_or_else(|| ErroComando::new(CodigoErro::PastaInvalida, MENSAGEM_PASTA_INVALIDA))
}

/// Mesmos textos e níveis de `AplicarLocalizacao` do WPF.
pub fn montar_raiz(localizacao: &ResultadoLocalizacaoDrive) -> RaizDriveDto {
    match &localizacao.raiz_efetiva {
        Some(efetiva) => RaizDriveDto {
            raiz_efetiva: Some(texto_do_caminho(efetiva)),
            escolha_usuario_prevaleceu: localizacao.escolha_usuario_prevaleceu,
            raiz_escolhida_ausente: false,
            nivel: NivelItem::Ok,
            detalhe: if localizacao.escolha_usuario_prevaleceu {
                format!("Pasta escolhida legível: {}", efetiva.display())
            } else {
                format!("Encontrada automaticamente (não salva): {}", efetiva.display())
            },
            raiz_sugerida: None,
        },
        None if localizacao.raiz_escolhida_ausente => RaizDriveDto {
            raiz_efetiva: None,
            escolha_usuario_prevaleceu: localizacao.escolha_usuario_prevaleceu,
            raiz_escolhida_ausente: true,
            nivel: NivelItem::Erro,
            detalhe: localizacao
                .aviso
                .clone()
                .unwrap_or_else(|| "A pasta configurada não está acessível.".to_owned()),
            raiz_sugerida: None,
        },
        None => RaizDriveDto {
            raiz_efetiva: None,
            escolha_usuario_prevaleceu: localizacao.escolha_usuario_prevaleceu,
            raiz_escolhida_ausente: false,
            nivel: NivelItem::Atencao,
            detalhe: localizacao
                .aviso
                .clone()
                .unwrap_or_else(|| "Nenhuma pasta Meu Drive acessível encontrada.".to_owned()),
            raiz_sugerida: None,
        },
    }
}

/// Mesmos textos e níveis de `AplicarUltimoSync` do WPF.
pub fn montar_ultimo_sync(resultado: &ResultadoUltimoSync) -> UltimoSyncDto {
    let aviso = resultado
        .aviso
        .as_deref()
        .filter(|texto| !texto.trim().is_empty());
    match resultado.estado {
        EstadoLeituraUltimoSync::Ok => {
            let resumo = match &resultado.registro {
                Some(registro) => format!(
                    "{} • {} ({})",
                    resultado.texto_idade,
                    registro.resultado.as_deref().unwrap_or("sem resultado"),
                    registro.motivo.as_deref().unwrap_or("sem motivo"),
                ),
                None => resultado.texto_idade.clone(),
            };
            let nivel = match resultado
                .registro
                .as_ref()
                .and_then(|registro| registro.resultado.as_deref())
            {
                Some("ok") if resultado.relogio_adiantado => NivelItem::Atencao,
                Some("ok") => NivelItem::Ok,
                None => NivelItem::Desconhecido,
                Some(_) => NivelItem::Erro,
            };
            UltimoSyncDto {
                estado: EstadoUltimoSyncDto::Ok,
                nivel,
                detalhe: match aviso {
                    Some(aviso) => format!("{resumo} — {aviso}"),
                    None => resumo,
                },
            }
        }
        EstadoLeituraUltimoSync::Ausente => UltimoSyncDto {
            estado: EstadoUltimoSyncDto::Ausente,
            nivel: NivelItem::Desconhecido,
            detalhe: aviso
                .map(str::to_owned)
                .unwrap_or_else(|| "Sem registro ultimo-sync.json ainda.".to_owned()),
        },
        EstadoLeituraUltimoSync::Parcial => UltimoSyncDto {
            estado: EstadoUltimoSyncDto::Parcial,
            nivel: NivelItem::Atencao,
            detalhe: aviso
                .map(str::to_owned)
                .unwrap_or_else(|| "Registro ultimo-sync.json parcial ou em gravação.".to_owned()),
        },
        EstadoLeituraUltimoSync::Erro => UltimoSyncDto {
            estado: EstadoUltimoSyncDto::Erro,
            nivel: NivelItem::Erro,
            detalhe: aviso
                .map(str::to_owned)
                .unwrap_or_else(|| "Não foi possível ler ultimo-sync.json.".to_owned()),
        },
    }
}

pub fn montar_sonda_ativa(sonda: &RegistroSondaAtiva) -> SondaAtivaDto {
    SondaAtivaDto {
        id: sonda.pedido.id.clone(),
        prazo_limite_utc: sonda.prazo_limite,
    }
}

/// Aviso e estado de `ResultadoSondaDto`, com os mesmos textos do `VerificarSondaAsync` do WPF.
pub fn montar_resultado_sonda(resultado: &ResultadoSondaDrive) -> ResultadoSondaDto {
    let (estado, aviso) = match resultado.estado {
        EstadoSondaDrive::Confirmada => (
            EstadoSondaDto::Confirmada,
            AvisoDto::new(
                NivelItem::Ok,
                "Sonda ponta a ponta confirmada com a resposta correta.",
            ),
        ),
        EstadoSondaDrive::Rejeitada => (
            EstadoSondaDto::Rejeitada,
            AvisoDto::new(
                NivelItem::Erro,
                format!("Resposta da sonda rejeitada: {}", resultado.mensagem),
            ),
        ),
        EstadoSondaDrive::SemRetorno => (
            EstadoSondaDto::SemRetorno,
            AvisoDto::new(
                NivelItem::Atencao,
                "Sonda sem resposta da VM. O estado permanece Desconhecido.",
            ),
        ),
        EstadoSondaDrive::Aguardando => (
            EstadoSondaDto::Aguardando,
            AvisoDto::new(
                NivelItem::Atencao,
                "Ainda não há resposta válida para a sonda. O estado permanece Desconhecido.",
            ),
        ),
        EstadoSondaDrive::SessaoAnterior => (
            EstadoSondaDto::SessaoAnterior,
            AvisoDto::new(NivelItem::Desconhecido, resultado.mensagem.clone()),
        ),
    };
    ResultadoSondaDto {
        estado,
        id: resultado.id.clone(),
        mensagem: resultado.mensagem.clone(),
        motivo_rejeicao: resultado.motivo_rejeicao.clone(),
        aviso,
    }
}

fn pastas_desconhecidas(motivo: &str) -> Vec<PastaDriveDto> {
    PASTAS_COM_ESTADO
        .into_iter()
        .map(|destino| PastaDriveDto {
            destino,
            disponibilidade: DisponibilidadeLocalArquivo::Desconhecida,
            detalhe: motivo.to_owned(),
        })
        .collect()
}

/// Raiz onde conferir as pastas de atalho, ou o motivo para não conferir. Com sugestão ativa, a
/// pasta salva é o lugar errado: olhar nela daria "Ausente" para pastas que existem.
fn raiz_das_pastas(efetiva: Option<PathBuf>, ha_sugestao: bool) -> Result<PathBuf, &'static str> {
    match efetiva {
        _ if ha_sugestao => Err("A pasta salva não é o Meu Drive."),
        Some(efetiva) => Ok(efetiva),
        None => Err("Sem pasta Meu Drive legível."),
    }
}

/// Estado de cada pasta de atalho dentro de `raiz`. Só lê atributos.
pub fn montar_pastas(raiz: &Path) -> Vec<PastaDriveDto> {
    PASTAS_COM_ESTADO
        .into_iter()
        .map(|destino| {
            let resolvido = resolver_destino(raiz, destino.para_core());
            let (disponibilidade, detalhe) = match resolvido.caminho_completo {
                Some(caminho) if resolvido.valido => {
                    inspecionar_pasta(&caminho, &ProvedorAtributosArquivoSistema)
                }
                _ => (
                    DisponibilidadeLocalArquivo::Erro,
                    resolvido
                        .mensagem_erro
                        .unwrap_or_else(|| "Caminho do destino inválido.".to_owned()),
                ),
            };
            PastaDriveDto { destino, disponibilidade, detalhe }
        })
        .collect()
}

/// Lê a resposta da sonda e confere, pelo último sync da mesma raiz, se ela ainda é desta sessão.
fn avaliar_sonda(
    raiz: &str,
    registro: &RegistroSondaAtiva,
) -> Result<ResultadoSondaDrive, ErroComando> {
    let sonda = SondaDrive::new(Path::new(raiz), Arc::new(RelogioSistema))
        .map_err(|erro| ErroComando::falha(format!("Não foi possível verificar a sonda: {erro}")))?;
    let ultimo = ultimo_sync::ler_da_raiz(Path::new(raiz), &RelogioSistema);
    Ok(reavaliar_sessao(sonda.verificar_resposta(registro), ultimo.registro.as_ref()))
}

/// Emite um pedido novo, apagando antes os arquivos da sonda anterior (falha nisso não impede).
fn emitir_nova_sonda(
    raiz: String,
    guarda: &std::sync::Mutex<Option<SondaAtiva>>,
) -> Result<SondaAtivaDto, ErroComando> {
    let mut sonda = SondaDrive::new(Path::new(&raiz), Arc::new(RelogioSistema))
        .map_err(erro_emitir_sonda)?;
    let anterior = bloquear(guarda).take();
    if let Some(mut anterior) = anterior {
        anterior.sonda.limpar_proprios_arquivos();
    }
    let registro = sonda
        .emitir_pedido(PRAZO_SONDA, None, None)
        .map_err(erro_emitir_sonda)?;
    let dto = montar_sonda_ativa(&registro);
    *bloquear(guarda) = Some(SondaAtiva { raiz, sonda, registro });
    Ok(dto)
}

/// Raiz e registro da sonda ativa, copiados para a trava não ficar presa durante a leitura.
fn copiar_sonda_ativa(estado: &EstadoApp) -> Option<(String, RegistroSondaAtiva)> {
    bloquear(&estado.sonda)
        .as_ref()
        .map(|ativa| (ativa.raiz.clone(), ativa.registro.clone()))
}

/// Trabalho de disco fora da thread async, com limite de tempo. `None` se estourar ou falhar.
async fn com_limite<T: Send + 'static>(trabalho: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tokio::time::timeout(LIMITE_LEITURA, tauri::async_runtime::spawn_blocking(trabalho))
        .await
        .ok()?
        .ok()
}

/// Subpasta Meu Drive da pasta dada. Sem resposta a tempo conta como sem sugestão.
async fn buscar_sugestao(pasta: PathBuf) -> Option<PathBuf> {
    com_limite(move || sugerir_meu_drive(&ProvedorAmbienteDriveSistema, &pasta))
        .await
        .flatten()
}

/// Miolo de escolher e usar candidata: corrige para o Meu Drive, salva, lê o sync e monta o DTO.
/// Quem chama já validou a pasta e segura a trava do Drive.
async fn aplicar_pasta(estado: &EstadoApp, escolhida: String) -> Result<EscolhaPastaDto, ErroComando> {
    let sugerida = buscar_sugestao(PathBuf::from(&escolhida)).await;
    let (caminho, aviso) = corrigir_escolha(escolhida, sugerida);
    let sonda_descartada = salvar_raiz_drive(estado, &caminho)?;
    let ultimo_sync = ler_ultimo_sync(PathBuf::from(&caminho)).await?;

    Ok(EscolhaPastaDto {
        versao_contrato: VERSAO_CONTRATO,
        raiz_salva: caminho,
        ultimo_sync: Some(ultimo_sync),
        sonda: if sonda_descartada { None } else { sonda_dto(estado) },
        aviso,
    })
}

/// Valida a pasta devolvida pelo seletor: absoluta e existente. Não grava nada.
pub fn validar_pasta_escolhida(caminho: &Path) -> Result<String, ErroComando> {
    if !caminho.is_absolute() || !caminho.is_dir() {
        return Err(ErroComando::new(CodigoErro::PastaInvalida, MENSAGEM_PASTA_INVALIDA));
    }
    Ok(texto_do_caminho(caminho))
}

/// Caminho de um atalho dentro da raiz salva. Recusa raiz vazia e destino fora da raiz.
pub fn caminho_da_pasta(raiz: Option<&str>, destino: DestinoPastaDrive) -> Result<PathBuf, ErroComando> {
    let raiz = raiz
        .filter(|texto| !texto.trim().is_empty())
        .ok_or_else(|| ErroComando::new(CodigoErro::RaizNaoConfigurada, MENSAGEM_SEM_RAIZ_ATALHOS))?;
    let resolvido = resolver_destino(Path::new(raiz), destino.para_core());
    match (resolvido.valido, resolvido.caminho_completo) {
        (true, Some(caminho)) => Ok(caminho),
        _ => Err(ErroComando::new(
            CodigoErro::DestinoInvalido,
            resolvido
                .mensagem_erro
                .unwrap_or_else(|| "Caminho do destino inválido.".to_owned()),
        )),
    }
}

/// URL do notebook validada pelo core (`ValidadorUrlNotebook`), a mesma regra do WPF.
pub fn url_do_notebook(entrada: Option<&str>) -> Result<String, ErroComando> {
    let resultado = ValidadorUrlNotebook::validar(entrada.unwrap_or(""));
    match (resultado.valido, resultado.url_abertura) {
        (true, Some(url)) => Ok(url),
        _ => Err(ErroComando::new(
            CodigoErro::UrlInvalida,
            resultado
                .mensagem_erro
                .unwrap_or_else(|| MENSAGEM_NOTEBOOK_PADRAO.to_owned()),
        )),
    }
}

/// Painel do OpenCode: só com leitura recente de `vm.json` e URL aprovada por `painel_validado`.
pub fn url_do_painel(
    raiz: Option<&str>,
    relogio: &dyn central_core::drive::Relogio,
) -> Result<String, ErroComando> {
    let indisponivel = || ErroComando::new(CodigoErro::PainelIndisponivel, MENSAGEM_PAINEL);
    let raiz = raiz.filter(|texto| !texto.trim().is_empty()).ok_or_else(indisponivel)?;
    let leitura = vm::ler(Path::new(raiz), ModalidadeVm::OpenCode, relogio);
    if leitura.situacao != SituacaoEstadoVm::Recente {
        return Err(indisponivel());
    }
    leitura
        .estado
        .as_ref()
        .and_then(|estado| estado.painel_validado())
        .map(str::to_owned)
        .ok_or_else(indisponivel)
}

/// Programa e argumento para abrir um caminho ou link no Explorador. Sem shell.
pub fn comando_de_abertura(alvo: &str) -> (&'static str, Vec<String>) {
    ("explorer.exe", vec![alvo.to_owned()])
}

pub(crate) fn abrir_no_explorador(alvo: &str) -> std::io::Result<()> {
    let (programa, argumentos) = comando_de_abertura(alvo);
    std::process::Command::new(programa)
        .args(argumentos)
        .spawn()
        .map(|_| ())
}

fn erro_emitir_sonda(erro: impl std::fmt::Display) -> ErroComando {
    ErroComando::falha(format!("Não foi possível emitir a sonda: {erro}"))
}

fn mensagem_falha_ao_abrir(destino: DestinoLinkDrive) -> &'static str {
    match destino {
        DestinoLinkDrive::MeuDriveWeb => "Não consegui abrir o Google Drive no navegador.",
        DestinoLinkDrive::NotebookOpencode | DestinoLinkDrive::NotebookMidia => {
            "Não consegui abrir o notebook no navegador."
        }
        DestinoLinkDrive::PainelOpencode => "Não consegui abrir o painel no navegador.",
    }
}

// ---------------------------------------------------------------------------------------------
// Acesso ao estado e à trava.
// ---------------------------------------------------------------------------------------------

/// Raiz salva nos ajustes, sem espaços em branco. É a única fonte de caminho do Drive.
pub fn raiz_salva(estado: &EstadoApp) -> Option<String> {
    bloquear(&estado.compartilhado.ajustes)
        .raiz_drive
        .clone()
        .filter(|texto| !texto.trim().is_empty())
}

fn trava_drive(estado: &EstadoApp) -> Result<GuardaAssincrona<'_, ()>, ErroComando> {
    estado
        .operacao_drive
        .try_lock()
        .map_err(|_| ErroComando::new(CodigoErro::OperacaoEmAndamento, MENSAGEM_OCUPADO))
}

fn sonda_dto(estado: &EstadoApp) -> Option<SondaAtivaDto> {
    bloquear(&estado.sonda).as_ref().map(|ativa| montar_sonda_ativa(&ativa.registro))
}

/// Grava `raiz_drive` nos ajustes compartilhados, como `ajustes_salvar`. Se a raiz mudou,
/// descarta a sonda anterior (regra do `DefinirRaizAsync` do WPF). Devolve se a sonda foi descartada.
fn salvar_raiz_drive(estado: &EstadoApp, caminho: &str) -> Result<bool, ErroComando> {
    let mut atual = bloquear(&estado.compartilhado.ajustes);
    let mut novo = atual.clone();
    novo.raiz_drive = Some(caminho.to_owned());
    estado
        .armazenamento
        .salvar(&novo)
        .map_err(|_| ErroComando::new(CodigoErro::Falha, MENSAGEM_SALVAR_RAIZ))?;
    *atual = novo;
    drop(atual);

    let mut sonda = bloquear(&estado.sonda);
    let descartar = sonda
        .as_ref()
        .is_some_and(|ativa| !ativa.raiz.eq_ignore_ascii_case(caminho));
    if descartar {
        *sonda = None;
    }
    Ok(descartar)
}

async fn ler_ultimo_sync(raiz: PathBuf) -> Result<UltimoSyncDto, ErroComando> {
    let resultado = tauri::async_runtime::spawn_blocking(move || {
        ultimo_sync::ler_da_raiz(&raiz, &RelogioSistema)
    })
    .await
    .map_err(|_| ErroComando::falha(MENSAGEM_FALHA_GERAL))?;
    Ok(montar_ultimo_sync(&resultado))
}

// ---------------------------------------------------------------------------------------------
// Comandos.
// ---------------------------------------------------------------------------------------------

/// Procura o cliente e a pasta Meu Drive, e lê o último sync da pasta efetiva.
/// Não altera os ajustes: uma pasta encontrada só vira a salva quando a pessoa escolhe.
#[tauri::command]
pub async fn drive_procurar(estado: State<'_, EstadoApp>) -> Result<SituacaoDriveDto, ErroComando> {
    let _trava = trava_drive(&estado)?;
    let token = estado.encerramento.child_token();
    let salva = raiz_salva(&estado);
    let escolha = salva.clone().map(PathBuf::from);

    let ambiente = ProvedorAmbienteDriveSistema;
    let localizador = LocalizadorDrive::new(Arc::new(ambiente), None);
    let caminhos = caminhos_instalacao_padrao(|nome| std::env::var(nome).ok());

    let (cliente, localizacao) = tokio::join!(
        inspecionar_cliente(&ExecutorProcesso, &ambiente, &caminhos, &token),
        localizador.localizar(escolha.as_deref(), &token),
    );
    let localizacao = localizacao.map_err(|_| ErroComando::cancelado())?;

    let ultimo_sync = match localizacao.raiz_efetiva.clone() {
        Some(efetiva) => Some(ler_ultimo_sync(efetiva).await?),
        None => None,
    };
    let mut raiz = montar_raiz(&localizacao);
    let mut candidatas = localizacao.candidatas.clone();
    // Só com a pasta salva acessível (aí ela é a efetiva). Os ajustes não mudam aqui.
    let aviso_sugestao = match (&escolha, &localizacao.raiz_efetiva) {
        (Some(salva), Some(_)) => {
            let sugerida = buscar_sugestao(salva.clone()).await;
            aplicar_sugestao(&mut raiz, &mut candidatas, salva, sugerida)
        }
        _ => None,
    };
    *bloquear(&estado.candidatas_drive) = candidatas.iter().map(|c| c.caminho.clone()).collect();

    let aviso = match &localizacao.raiz_efetiva {
        Some(_) => AvisoDto::new(
            NivelItem::Ok,
            "Verificação local concluída. Isso não confirma que todos os arquivos foram enviados para a nuvem.",
        ),
        None => AvisoDto::new(
            NivelItem::Atencao,
            localizacao.aviso.clone().unwrap_or_else(|| {
                "Nenhuma pasta Meu Drive encontrada. Escolha uma pasta manualmente.".to_owned()
            }),
        ),
    };

    let pastas = match raiz_das_pastas(localizacao.raiz_efetiva.clone(), raiz.raiz_sugerida.is_some()) {
        Ok(efetiva) => com_limite(move || montar_pastas(&efetiva))
            .await
            .unwrap_or_else(|| {
                pastas_desconhecidas("A leitura não terminou a tempo (unidade lenta).")
            }),
        Err(motivo) => pastas_desconhecidas(motivo),
    };
    let resultado_sonda = match copiar_sonda_ativa(&estado) {
        Some((raiz, registro)) => com_limite(move || avaliar_sonda(&raiz, &registro).ok())
            .await
            .flatten()
            .map(|resultado| montar_resultado_sonda(&resultado)),
        None => None,
    };

    Ok(SituacaoDriveDto {
        versao_contrato: VERSAO_CONTRATO,
        raiz_salva: salva,
        cliente: montar_cliente(&cliente),
        raiz,
        candidatas: candidatas.iter().map(montar_candidata).collect(),
        ultimo_sync,
        sonda: sonda_dto(&estado),
        resultado_sonda,
        pastas,
        aviso: Some(aviso_sugestao.unwrap_or(aviso)),
    })
}

/// Abre o seletor de pasta no Rust. Cancelar devolve `null` e não muda nada.
/// A pasta escolhida precisa existir antes de ser gravada nos ajustes.
#[tauri::command]
pub async fn drive_escolher_pasta(
    app: AppHandle,
    estado: State<'_, EstadoApp>,
) -> Result<Option<EscolhaPastaDto>, ErroComando> {
    let _trava = trava_drive(&estado)?;
    let inicial = raiz_salva(&estado)
        .map(PathBuf::from)
        .filter(|caminho| caminho.is_dir());

    let escolhida = tauri::async_runtime::spawn_blocking(move || {
        let mut dialogo = app.dialog().file().set_title("Escolha a pasta Meu Drive");
        if let Some(inicial) = inicial {
            dialogo = dialogo.set_directory(inicial);
        }
        dialogo.blocking_pick_folder()
    })
    .await
    .map_err(|_| ErroComando::falha(MENSAGEM_FALHA_GERAL))?;

    let Some(escolhida) = escolhida else {
        return Ok(None);
    };
    let caminho = escolhida
        .into_path()
        .map_err(|_| ErroComando::new(CodigoErro::PastaInvalida, MENSAGEM_PASTA_INVALIDA))?;
    let caminho = validar_pasta_escolhida(&caminho)?;

    aplicar_pasta(&estado, caminho).await.map(Some)
}

/// Salva a candidata da última `drive_procurar` na posição `indice` (a mesma ordem da tela).
#[tauri::command]
pub async fn drive_usar_candidata(
    indice: usize,
    estado: State<'_, EstadoApp>,
) -> Result<EscolhaPastaDto, ErroComando> {
    let _trava = trava_drive(&estado)?;
    let caminho = caminho_da_candidata(&bloquear(&estado.candidatas_drive), indice)?;
    let caminho = com_limite(move || validar_pasta_escolhida(&caminho))
        .await
        .ok_or_else(|| ErroComando::new(CodigoErro::PastaInvalida, MENSAGEM_PASTA_INVALIDA))??;

    aplicar_pasta(&estado, caminho).await
}

/// Grava o pedido da sonda na pasta de diagnóstico e guarda a sonda no estado do app.
#[tauri::command]
pub async fn drive_emitir_sonda(estado: State<'_, EstadoApp>) -> Result<SondaAtivaDto, ErroComando> {
    let _trava = trava_drive(&estado)?;
    let raiz = raiz_salva(&estado)
        .ok_or_else(|| ErroComando::new(CodigoErro::RaizNaoConfigurada, MENSAGEM_SEM_RAIZ_SONDA))?;
    let guarda = Arc::clone(&estado.sonda);

    tauri::async_runtime::spawn_blocking(move || emitir_nova_sonda(raiz, &guarda))
        .await
        .map_err(|_| ErroComando::falha(MENSAGEM_FALHA_GERAL))?
}

/// Lê a resposta da VM para a sonda ativa. Só lê; nunca apaga nem reescreve nada.
#[tauri::command]
pub async fn drive_verificar_sonda(
    estado: State<'_, EstadoApp>,
) -> Result<ResultadoSondaDto, ErroComando> {
    let _trava = trava_drive(&estado)?;
    let (raiz, registro) = copiar_sonda_ativa(&estado)
        .ok_or_else(|| ErroComando::new(CodigoErro::SondaAusente, MENSAGEM_SONDA_AUSENTE))?;

    let resultado = tauri::async_runtime::spawn_blocking(move || avaliar_sonda(&raiz, &registro))
        .await
        .map_err(|_| ErroComando::falha(MENSAGEM_FALHA_GERAL))??;

    Ok(montar_resultado_sonda(&resultado))
}

/// Abre uma pasta de atalho no Explorador. Só existente: nunca cria pasta.
#[tauri::command]
pub async fn drive_abrir_pasta(
    destino: DestinoPastaDrive,
    estado: State<'_, EstadoApp>,
) -> Result<(), ErroComando> {
    let caminho = caminho_da_pasta(raiz_salva(&estado).as_deref(), destino)?;

    tauri::async_runtime::spawn_blocking(move || -> Result<(), ErroComando> {
        if !caminho.is_dir() {
            return Err(ErroComando::new(CodigoErro::PastaIndisponivel, MENSAGEM_PASTA_NAO_CRIADA));
        }
        abrir_no_explorador(&texto_do_caminho(&caminho))
            .map_err(|_| ErroComando::new(CodigoErro::PastaIndisponivel, MENSAGEM_PASTA_NAO_CRIADA))
    })
    .await
    .map_err(|_| ErroComando::falha(MENSAGEM_FALHA_GERAL))?
}

/// Abre um link escolhido por enum no navegador padrão. A URL é montada no Rust.
#[tauri::command]
pub async fn drive_abrir_link(
    destino: DestinoLinkDrive,
    estado: State<'_, EstadoApp>,
) -> Result<(), ErroComando> {
    let url = match destino {
        DestinoLinkDrive::MeuDriveWeb => URL_MEU_DRIVE_WEB.to_owned(),
        DestinoLinkDrive::NotebookOpencode => {
            let ajustes = bloquear(&estado.compartilhado.ajustes);
            url_do_notebook(ajustes.notebook_opencode.as_deref())?
        }
        DestinoLinkDrive::NotebookMidia => {
            let ajustes = bloquear(&estado.compartilhado.ajustes);
            url_do_notebook(ajustes.notebook_midia.as_deref())?
        }
        DestinoLinkDrive::PainelOpencode => {
            let raiz = raiz_salva(&estado);
            tauri::async_runtime::spawn_blocking(move || url_do_painel(raiz.as_deref(), &RelogioSistema))
                .await
                .map_err(|_| ErroComando::falha(MENSAGEM_FALHA_GERAL))??
        }
    };

    tauri::async_runtime::spawn_blocking(move || {
        abrir_no_explorador(&url)
            .map_err(|_| ErroComando::falha(mensagem_falha_ao_abrir(destino)))
    })
    .await
    .map_err(|_| ErroComando::falha(MENSAGEM_FALHA_GERAL))?
}

#[cfg(test)]
mod testes {
    use super::*;
    use central_core::drive::Relogio;
    use chrono::{Duration as DuracaoChrono, TimeZone};
    use tempfile::TempDir;

    struct RelogioFixo(DateTime<Utc>);

    impl Relogio for RelogioFixo {
        fn agora_utc(&self) -> DateTime<Utc> {
            self.0
        }
    }

    fn relogio() -> RelogioFixo {
        RelogioFixo(Utc.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap())
    }

    // ----- destinos e raiz -----

    #[test]
    fn caminho_da_pasta_recusa_raiz_vazia_ou_ausente() {
        for raiz in [None, Some(""), Some("   ")] {
            let erro = caminho_da_pasta(raiz, DestinoPastaDrive::OpenCodeLogs).unwrap_err();
            assert_eq!(erro.codigo, CodigoErro::RaizNaoConfigurada);
        }
    }

    #[test]
    fn caminho_da_pasta_fica_dentro_da_raiz_para_cada_destino() {
        let pasta = TempDir::new().unwrap();
        let raiz = texto_do_caminho(pasta.path());
        let destinos = [
            DestinoPastaDrive::Raiz,
            DestinoPastaDrive::OpenCodeWorkspace,
            DestinoPastaDrive::OpenCodeOutputs,
            DestinoPastaDrive::OpenCodeLogs,
            DestinoPastaDrive::OpenCodeDiagnostico,
            DestinoPastaDrive::MidiaEntrada,
            DestinoPastaDrive::MidiaBiblioteca,
            DestinoPastaDrive::MidiaEstado,
        ];
        for destino in destinos {
            let caminho = caminho_da_pasta(Some(&raiz), destino).unwrap();
            assert!(
                caminho.starts_with(pasta.path()),
                "{destino:?} saiu da raiz: {}",
                caminho.display()
            );
            if destino != DestinoPastaDrive::Raiz {
                assert!(!caminho.exists(), "resolver não pode criar a pasta");
            }
        }
    }

    #[test]
    fn destino_pasta_so_aceita_valores_do_enum() {
        assert_eq!(
            serde_json::from_str::<DestinoPastaDrive>("\"raiz\"").unwrap(),
            DestinoPastaDrive::Raiz
        );
        assert_eq!(
            serde_json::from_str::<DestinoPastaDrive>("\"midiaEstado\"").unwrap(),
            DestinoPastaDrive::MidiaEstado
        );
        for recusado in ["\"..\\\\fora\"", "\"C:\\\\Windows\"", "\"\\\\rede\\\\x\"", "\"outro\""] {
            assert!(
                serde_json::from_str::<DestinoPastaDrive>(recusado).is_err(),
                "{recusado} deveria ser recusado"
            );
        }
    }

    #[test]
    fn destino_link_so_aceita_valores_do_enum() {
        assert_eq!(
            serde_json::from_str::<DestinoLinkDrive>("\"meuDriveWeb\"").unwrap(),
            DestinoLinkDrive::MeuDriveWeb
        );
        assert!(serde_json::from_str::<DestinoLinkDrive>("\"https://exemplo.com\"").is_err());
        assert!(serde_json::from_str::<DestinoLinkDrive>("\"file:///C:/x.exe\"").is_err());
    }

    #[test]
    fn validar_pasta_escolhida_exige_pasta_absoluta_e_existente() {
        let pasta = TempDir::new().unwrap();
        assert_eq!(
            validar_pasta_escolhida(pasta.path()).unwrap(),
            texto_do_caminho(pasta.path())
        );

        let ausente = pasta.path().join("nao-existe");
        assert_eq!(
            validar_pasta_escolhida(&ausente).unwrap_err().codigo,
            CodigoErro::PastaInvalida
        );

        let arquivo = pasta.path().join("arquivo.txt");
        std::fs::write(&arquivo, "x").unwrap();
        assert_eq!(
            validar_pasta_escolhida(&arquivo).unwrap_err().codigo,
            CodigoErro::PastaInvalida
        );

        assert_eq!(
            validar_pasta_escolhida(Path::new("relativa")).unwrap_err().codigo,
            CodigoErro::PastaInvalida
        );
    }

    // ----- links -----

    #[test]
    fn url_do_notebook_aceita_colab_e_recusa_o_resto() {
        let colab = "https://colab.research.google.com/drive/1AbCdEfGhIjKlMnOpQrStU";
        assert_eq!(url_do_notebook(Some(colab)).unwrap(), colab);

        for recusado in [
            None,
            Some(""),
            Some("http://colab.research.google.com/drive/1AbCdEfGhIjKlMnOpQrStU"),
            Some("https://exemplo.com/drive/1AbCdEfGhIjKlMnOpQrStU"),
            Some("https://usuario:senha@colab.research.google.com/drive/1AbCdEfGhIjKlMnOpQrStU"),
            Some("file:///C:/x.exe"),
        ] {
            let erro = url_do_notebook(recusado).unwrap_err();
            assert_eq!(erro.codigo, CodigoErro::UrlInvalida, "{recusado:?}");
        }
    }

    fn gravar_vm(raiz: &Path, modo: &str, idade: DuracaoChrono, extra: &str) {
        let caminho = vm::caminho_vm(raiz, ModalidadeVm::OpenCode);
        std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
        let atualizacao = relogio().agora_utc() - idade;
        let json = format!(
            r#"{{"modo":"{modo}","geracao_id":"g1","atualizacao_utc":"{}","fase":"pronto"{extra}}}"#,
            atualizacao.format("%Y-%m-%dT%H:%M:%SZ")
        );
        std::fs::write(caminho, json).unwrap();
    }

    #[test]
    fn url_do_painel_so_abre_com_sinal_recente_e_tailscale() {
        let pasta = TempDir::new().unwrap();
        let raiz = texto_do_caminho(pasta.path());
        let painel = "https://opencode-colab.exemplo.ts.net/";
        gravar_vm(
            pasta.path(),
            "opencode",
            DuracaoChrono::minutes(1),
            &format!(r#","painel_url":"{painel}""#),
        );
        assert_eq!(url_do_painel(Some(&raiz), &relogio()).unwrap(), painel);

        // Recusas: sem raiz, sinal antigo, painel HTTP e encerrada.
        assert_eq!(
            url_do_painel(None, &relogio()).unwrap_err().codigo,
            CodigoErro::PainelIndisponivel
        );

        gravar_vm(
            pasta.path(),
            "opencode",
            DuracaoChrono::minutes(20),
            &format!(r#","painel_url":"{painel}""#),
        );
        assert!(url_do_painel(Some(&raiz), &relogio()).is_err(), "sinal antigo");

        gravar_vm(
            pasta.path(),
            "opencode",
            DuracaoChrono::minutes(1),
            r#","painel_url":"http://opencode-colab.exemplo.ts.net/""#,
        );
        assert!(url_do_painel(Some(&raiz), &relogio()).is_err(), "http");

        gravar_vm(
            pasta.path(),
            "opencode",
            DuracaoChrono::minutes(1),
            r#","painel_url":"https://exemplo.com/.ts.net""#,
        );
        assert!(url_do_painel(Some(&raiz), &relogio()).is_err(), "domínio errado");
    }

    #[test]
    fn url_do_painel_sem_arquivo_fica_indisponivel() {
        let pasta = TempDir::new().unwrap();
        let raiz = texto_do_caminho(pasta.path());
        let erro = url_do_painel(Some(&raiz), &relogio()).unwrap_err();
        assert_eq!(erro.codigo, CodigoErro::PainelIndisponivel);
        assert_eq!(erro.mensagem, MENSAGEM_PAINEL);
    }

    #[test]
    fn comando_de_abertura_usa_explorer_com_um_unico_argumento() {
        let alvo = "https://opencode-colab.exemplo.ts.net/?a=1 & b";
        let (programa, argumentos) = comando_de_abertura(alvo);

        assert_eq!(programa, "explorer.exe");
        assert_eq!(argumentos, vec![alvo.to_owned()]);
        assert!(!programa.contains("cmd"));
    }

    // ----- apresentação -----

    #[test]
    fn nivel_do_cliente_segue_o_wpf() {
        let cliente = |instalacao, execucao| EstadoClienteDrive {
            instalacao,
            execucao,
            detalhe: String::new(),
        };
        use EstadoExecucaoDrive as E;
        use EstadoInstalacaoDrive as I;

        assert_eq!(nivel_cliente(&cliente(I::Instalado, E::EmExecucao)), NivelItem::Ok);
        assert_eq!(nivel_cliente(&cliente(I::Instalado, E::Parado)), NivelItem::Atencao);
        assert_eq!(nivel_cliente(&cliente(I::NaoInstalado, E::Parado)), NivelItem::Erro);
        assert_eq!(nivel_cliente(&cliente(I::Instalado, E::Desconhecido)), NivelItem::Desconhecido);
    }

    #[test]
    fn ultimo_sync_ausente_e_parcial_nao_inventam_estado() {
        let ausente = montar_ultimo_sync(&ResultadoUltimoSync {
            estado: EstadoLeituraUltimoSync::Ausente,
            registro: None,
            idade: None,
            relogio_adiantado: false,
            texto_idade: "sem registro".to_owned(),
            aviso: None,
        });
        assert_eq!(ausente.estado, EstadoUltimoSyncDto::Ausente);
        assert_eq!(ausente.nivel, NivelItem::Desconhecido);
        assert_eq!(ausente.detalhe, "Sem registro ultimo-sync.json ainda.");

        let parcial = montar_ultimo_sync(&ResultadoUltimoSync {
            estado: EstadoLeituraUltimoSync::Parcial,
            registro: None,
            idade: None,
            relogio_adiantado: false,
            texto_idade: String::new(),
            aviso: Some("Em gravação.".to_owned()),
        });
        assert_eq!(parcial.nivel, NivelItem::Atencao);
        assert_eq!(parcial.detalhe, "Em gravação.");
    }

    #[test]
    fn ultimo_sync_ok_com_registro_de_erro_fica_vermelho() {
        let registro = central_core::drive::ultimo_sync::RegistroUltimoSync {
            quando: None,
            motivo: Some("falha".to_owned()),
            resultado: Some("erro".to_owned()),
            geracao: None,
            detalhe: None,
        };
        let resultado = ResultadoUltimoSync {
            estado: EstadoLeituraUltimoSync::Ok,
            registro: Some(registro),
            idade: None,
            relogio_adiantado: false,
            texto_idade: "há 2 min".to_owned(),
            aviso: None,
        };

        let dto = montar_ultimo_sync(&resultado);

        assert_eq!(dto.nivel, NivelItem::Erro);
        assert_eq!(dto.detalhe, "há 2 min • erro (falha)");
    }

    #[test]
    fn resultado_da_sonda_traduz_cada_estado_com_o_aviso_do_wpf() {
        let base = |estado, mensagem: &str| ResultadoSondaDrive {
            estado,
            id: "sonda-1".to_owned(),
            motivo_rejeicao: None,
            resposta: None,
            mensagem: mensagem.to_owned(),
        };

        let confirmada = montar_resultado_sonda(&base(EstadoSondaDrive::Confirmada, "ok"));
        assert_eq!(confirmada.estado, EstadoSondaDto::Confirmada);
        assert_eq!(confirmada.aviso.nivel, NivelItem::Ok);

        let rejeitada = montar_resultado_sonda(&base(EstadoSondaDrive::Rejeitada, "hash errado"));
        assert_eq!(rejeitada.estado, EstadoSondaDto::Rejeitada);
        assert_eq!(rejeitada.aviso.nivel, NivelItem::Erro);
        assert_eq!(rejeitada.aviso.texto, "Resposta da sonda rejeitada: hash errado");

        let sem_retorno = montar_resultado_sonda(&base(EstadoSondaDrive::SemRetorno, "x"));
        assert_eq!(sem_retorno.estado, EstadoSondaDto::SemRetorno);
        assert!(sem_retorno.aviso.texto.contains("permanece Desconhecido"));

        let aguardando = montar_resultado_sonda(&base(EstadoSondaDrive::Aguardando, "x"));
        assert_eq!(aguardando.estado, EstadoSondaDto::Aguardando);
    }

    #[test]
    fn raiz_sem_pasta_efetiva_mostra_aviso_do_localizador() {
        let localizacao = ResultadoLocalizacaoDrive {
            raiz_efetiva: None,
            escolha_usuario_prevaleceu: true,
            raiz_escolhida_ausente: true,
            candidatas: Vec::new(),
            aviso: Some("Sumiu. O aplicativo não trocará de pasta automaticamente.".to_owned()),
        };

        let raiz = montar_raiz(&localizacao);

        assert_eq!(raiz.nivel, NivelItem::Erro);
        assert!(raiz.raiz_escolhida_ausente);
        assert_eq!(raiz.raiz_efetiva, None);
    }

    #[test]
    fn dto_da_situacao_serializa_em_camel_case() {
        let situacao = SituacaoDriveDto {
            versao_contrato: 1,
            raiz_salva: None,
            cliente: ClienteDriveDto {
                instalacao: EstadoInstalacaoDrive::NaoInstalado,
                execucao: EstadoExecucaoDrive::Parado,
                nivel: NivelItem::Erro,
                detalhe: "x".to_owned(),
            },
            raiz: RaizDriveDto {
                raiz_efetiva: None,
                escolha_usuario_prevaleceu: false,
                raiz_escolhida_ausente: false,
                nivel: NivelItem::Atencao,
                detalhe: "y".to_owned(),
                raiz_sugerida: None,
            },
            candidatas: Vec::new(),
            ultimo_sync: None,
            sonda: None,
            resultado_sonda: None,
            pastas: pastas_desconhecidas("z"),
            aviso: None,
        };

        let json = serde_json::to_value(&situacao).unwrap();

        assert_eq!(json["versaoContrato"], 1);
        assert!(json["raizSalva"].is_null());
        assert_eq!(json["cliente"]["instalacao"], "naoInstalado");
        assert_eq!(json["cliente"]["execucao"], "parado");
        assert_eq!(json["raiz"]["raizEscolhidaAusente"], false);
        assert!(json["raiz"]["raizSugerida"].is_null());
        assert_eq!(json["candidatas"], serde_json::json!([]));
        assert_eq!(json["pastas"][0]["destino"], "openCodeWorkspace");
        assert_eq!(json["pastas"][0]["disponibilidade"], "desconhecida");
        assert!(json["resultadoSonda"].is_null());
    }

    #[test]
    fn dto_da_sonda_e_do_estado_usam_nomes_camel_case() {
        let dto = ResultadoSondaDto {
            estado: EstadoSondaDto::SemRetorno,
            id: "sonda-1".to_owned(),
            mensagem: "m".to_owned(),
            motivo_rejeicao: None,
            aviso: AvisoDto::new(NivelItem::Atencao, "a"),
        };

        let json = serde_json::to_value(&dto).unwrap();

        assert_eq!(json["estado"], "semRetorno");
        assert_eq!(json["motivoRejeicao"], serde_json::Value::Null);
        assert_eq!(json["aviso"]["nivel"], "atencao");
    }

    #[test]
    fn pastas_tem_uma_entrada_por_destino_sem_a_raiz_e_nada_e_criado() {
        let pasta = TempDir::new().unwrap();
        let logs = pasta.path().join("opencode-glimmer-colab").join("logs");
        std::fs::create_dir_all(&logs).unwrap();

        let pastas = montar_pastas(pasta.path());

        assert_eq!(pastas.len(), 7);
        for item in pastas {
            let esperado = if item.destino == DestinoPastaDrive::OpenCodeLogs {
                DisponibilidadeLocalArquivo::DisponivelLocalmente
            } else {
                DisponibilidadeLocalArquivo::Ausente
            };
            assert_eq!(item.disponibilidade, esperado, "{:?}", item.destino);
        }
        assert!(!pasta.path().join("midia-av1").exists());
    }

    #[test]
    fn nova_sonda_apaga_a_anterior_e_reinicio_da_vm_derruba_a_confirmacao() {
        let pasta = TempDir::new().unwrap();
        let raiz = texto_do_caminho(pasta.path());
        let guarda = std::sync::Mutex::new(None);

        let primeira = emitir_nova_sonda(raiz.clone(), &guarda).unwrap();
        let antigo = bloquear(&guarda).as_ref().unwrap().registro.clone();
        std::fs::write(&antigo.caminho_resposta, "{}").unwrap();
        let segunda = emitir_nova_sonda(raiz.clone(), &guarda).unwrap();

        assert_ne!(primeira.id, segunda.id);
        assert!(!antigo.caminho_pedido.exists());
        assert!(!antigo.caminho_resposta.exists());

        let registro = bloquear(&guarda).as_ref().unwrap().registro.clone();
        let resposta = format!(
            r#"{{"id":"{}","geracao":"g1","sha256":"{}","respondido_em":"2026-12-20T12:00:00Z"}}"#,
            registro.pedido.id, registro.sha256_pedido
        );
        std::fs::write(&registro.caminho_resposta, resposta).unwrap();
        let avaliar = || avaliar_sonda(&raiz, &registro).unwrap().estado;
        assert_eq!(avaliar(), EstadoSondaDrive::Confirmada);

        let logs = pasta.path().join("opencode-glimmer-colab").join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(
            logs.join(ultimo_sync::NOME_ARQUIVO),
            r#"{"quando":"2026-12-20T13:00:00Z","resultado":"ok","geracao":"g2"}"#,
        )
        .unwrap();
        assert_eq!(avaliar(), EstadoSondaDrive::SessaoAnterior);
    }

    // ----- Meu Drive dentro da pasta salva -----

    fn candidata(caminho: &str, acessivel: bool) -> CandidataRaizDrive {
        CandidataRaizDrive {
            caminho: PathBuf::from(caminho),
            origem: "Unidade G:\\".to_owned(),
            acessivel,
            tempo_esgotado: !acessivel,
            detalhe: None,
        }
    }

    fn raiz_ok() -> RaizDriveDto {
        montar_raiz(&ResultadoLocalizacaoDrive {
            raiz_efetiva: Some(PathBuf::from("G:\\")),
            escolha_usuario_prevaleceu: true,
            raiz_escolhida_ausente: false,
            candidatas: Vec::new(),
            aviso: None,
        })
    }

    #[test]
    fn sugestao_marca_a_raiz_e_entra_nas_candidatas_sem_duplicar() {
        let casos = [
            vec![candidata("G:\\", true)],
            vec![candidata("G:\\", true), candidata("g:\\meu drive", true)],
            vec![candidata("G:\\", true), candidata("G:\\Meu Drive", false)],
        ];
        for mut candidatas in casos {
            let mut raiz = raiz_ok();
            let aviso = aplicar_sugestao(
                &mut raiz,
                &mut candidatas,
                Path::new("G:\\"),
                Some(PathBuf::from("G:\\Meu Drive")),
            )
            .unwrap();

            assert_eq!(candidatas.len(), 2);
            assert!(candidatas[1].acessivel);
            assert_eq!(raiz.nivel, NivelItem::Atencao);
            assert_eq!(raiz.detalhe, "A pasta salva é G:\\, mas o Meu Drive fica em G:\\Meu Drive.");
            assert_eq!(raiz.raiz_sugerida.as_deref(), Some("G:\\Meu Drive"));
            assert_eq!(aviso.nivel, NivelItem::Atencao);
            assert_eq!(
                aviso.texto,
                format!(
                    "{} Use a pasta certa na lista de candidatas ou escolha manualmente.",
                    raiz.detalhe
                )
            );
        }

        let mut raiz = raiz_ok();
        let mut candidatas = Vec::new();
        assert!(aplicar_sugestao(&mut raiz, &mut candidatas, Path::new("G:\\"), None).is_none());
        assert_eq!(raiz, raiz_ok());
        assert!(candidatas.is_empty());
    }

    #[test]
    fn pastas_nao_sao_conferidas_no_lugar_errado() {
        let efetiva = Some(PathBuf::from("G:\\"));
        assert_eq!(raiz_das_pastas(efetiva.clone(), false), Ok(PathBuf::from("G:\\")));
        assert_eq!(raiz_das_pastas(efetiva, true), Err("A pasta salva não é o Meu Drive."));
        assert_eq!(raiz_das_pastas(None, false), Err("Sem pasta Meu Drive legível."));
    }

    #[test]
    fn indice_de_candidata_invalido_e_recusado() {
        let lista = [PathBuf::from("G:\\Meu Drive")];
        assert_eq!(caminho_da_candidata(&lista, 0).unwrap(), lista[0]);
        for (candidatas, indice) in [(&lista[..], 1), (&lista[..0], 0)] {
            assert_eq!(
                caminho_da_candidata(candidatas, indice).unwrap_err().codigo,
                CodigoErro::PastaInvalida
            );
        }
    }

    #[tokio::test]
    async fn aplicar_pasta_salva_o_meu_drive_e_avisa_a_correcao() {
        let pasta = TempDir::new().unwrap();
        let unidade = pasta.path().join("unidade");
        let meu_drive = unidade.join("Meu Drive");
        std::fs::create_dir_all(&meu_drive).unwrap();
        let estado = EstadoApp::carregar(pasta.path().join("dados")).unwrap();

        let escolha = aplicar_pasta(&estado, texto_do_caminho(&unidade)).await.unwrap();

        assert_eq!(escolha.raiz_salva, texto_do_caminho(&meu_drive));
        assert_eq!(raiz_salva(&estado), Some(texto_do_caminho(&meu_drive)));
        assert_eq!(escolha.aviso.nivel, NivelItem::Ok);
        assert_eq!(
            escolha.aviso.texto,
            format!(
                "Você escolheu {}. Salvei {}, que é onde ficam as pastas do projeto.",
                unidade.display(),
                meu_drive.display()
            )
        );

        let de_novo = aplicar_pasta(&estado, texto_do_caminho(&meu_drive)).await.unwrap();
        assert_eq!(de_novo.aviso.texto, "Pasta do Google Drive salva nos ajustes.");
    }

    #[test]
    fn sem_sonda_emitida_o_dto_fica_vazio() {
        let pasta = TempDir::new().unwrap();
        let estado = EstadoApp::carregar(pasta.path().to_path_buf()).unwrap();
        assert!(sonda_dto(&estado).is_none());
    }
}
