//! Trava de início de sessão entre processos do mesmo usuário (porte de `TravaInicioSessao.cs`
//! e `CoordenadorInicioSessao`).
//!
//! No Windows é um mutex nomeado `Local\CentralColab.InicioSessao`. Mutex pertence à thread que
//! o criou: por isso a aquisição acontece numa thread dedicada, que segura a trava até o
//! `ResultadoAquisicaoTrava` ser largado. Se o processo morrer segurando, o Windows devolve
//! `WAIT_ABANDONED`, e a trava é retomada e marcada como `recuperada_de_abandono`.
//!
//! Fora do Windows a trava não existe: `tentar_adquirir` sempre devolve "não adquirida".
//! A chamada FFI usa só `kernel32` (sem a crate `windows-sys`).

use std::future::Future;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use super::ErroSessao;
use crate::analisadores::sessoes::{EstadoConsultaSessoes, ResultadoConsultaSessoes};

/// Nome do mutex do início de sessão (`TravaInicioSessao.NomePadrao`).
pub const NOME_PADRAO: &str = r"Local\CentralColab.InicioSessao";

/// Resultado da tentativa de adquirir a trava. Largar o valor libera a trava.
pub struct ResultadoAquisicaoTrava {
    adquirida: bool,
    recuperada_de_abandono: bool,
    mensagem: Option<String>,
    liberacao: Option<Liberacao>,
}

struct Liberacao {
    sinal: Sender<()>,
    thread: JoinHandle<()>,
}

impl ResultadoAquisicaoTrava {
    fn recusada(mensagem: String) -> Self {
        Self {
            adquirida: false,
            recuperada_de_abandono: false,
            mensagem: Some(mensagem),
            liberacao: None,
        }
    }

    pub fn adquirida(&self) -> bool {
        self.adquirida
    }

    pub fn recuperada_de_abandono(&self) -> bool {
        self.recuperada_de_abandono
    }

    pub fn mensagem(&self) -> Option<&str> {
        self.mensagem.as_deref()
    }
}

impl Drop for ResultadoAquisicaoTrava {
    fn drop(&mut self) {
        if let Some(liberacao) = self.liberacao.take() {
            // Um sinal só: a thread libera o mutex e termina. Espera pela thread para que a
            // próxima instância já encontre a trava livre.
            let _ = liberacao.sinal.send(());
            let _ = liberacao.thread.join();
        }
    }
}

/// Resposta da thread dedicada: adquiriu (e se a trava era abandonada) ou não adquiriu.
enum Pronto {
    Adquirida { abandonada: bool },
    NaoAdquirida(Option<String>),
}

/// Porte de `TravaInicioSessao`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TravaInicioSessao {
    nome: String,
}

impl TravaInicioSessao {
    /// `None` usa [`NOME_PADRAO`].
    pub fn new(nome: Option<&str>) -> Self {
        Self {
            nome: nome.filter(|n| !n.trim().is_empty()).unwrap_or(NOME_PADRAO).to_owned(),
        }
    }

    pub fn nome(&self) -> &str {
        &self.nome
    }

    /// Tenta adquirir a trava esperando no máximo `espera` (`Duration::ZERO` não espera).
    pub fn tentar_adquirir(&self, espera: Duration) -> ResultadoAquisicaoTrava {
        let (tx_pronto, rx_pronto) = mpsc::channel::<Pronto>();
        let (tx_liberar, rx_liberar) = mpsc::channel::<()>();
        let nome = self.nome.clone();

        let spawn = thread::Builder::new()
            .name(format!("TravaInicioSessao:{nome}"))
            .spawn(move || plataforma::executar(nome, espera, tx_pronto, rx_liberar));
        let thread = match spawn {
            Ok(thread) => thread,
            Err(erro) => return ResultadoAquisicaoTrava::recusada(format!("Falha ao criar a trava: {erro}")),
        };

        let motivo = match rx_pronto.recv() {
            Ok(Pronto::Adquirida { abandonada }) => {
                return ResultadoAquisicaoTrava {
                    adquirida: true,
                    recuperada_de_abandono: abandonada,
                    mensagem: abandonada.then(|| "Trava anterior foi abandonada e recuperada com segurança.".to_owned()),
                    liberacao: Some(Liberacao {
                        sinal: tx_liberar,
                        thread,
                    }),
                };
            }
            Ok(Pronto::NaoAdquirida(mensagem)) => mensagem,
            Err(_) => None,
        };

        // A thread já não segura nada: só termina.
        let _ = thread.join();
        ResultadoAquisicaoTrava::recusada(
            motivo.unwrap_or_else(|| "Outra instância está iniciando uma sessão neste momento.".to_owned()),
        )
    }
}

#[cfg(windows)]
mod plataforma {
    use std::ffi::c_void;
    use std::iter::once;
    use std::ptr;
    use std::sync::mpsc::{Receiver, Sender};
    use std::time::Duration;

    use super::Pronto;

    type Alca = *mut c_void;
    const WAIT_OBJECT_0: u32 = 0x0000_0000;
    const WAIT_ABANDONED: u32 = 0x0000_0080;

    #[allow(non_snake_case)]
    #[link(name = "kernel32")]
    extern "system" {
        pub(super) fn CreateMutexW(atributos: *const c_void, dono_inicial: i32, nome: *const u16) -> Alca;
        pub(super) fn WaitForSingleObject(alca: Alca, milissegundos: u32) -> u32;
        pub(super) fn ReleaseMutex(alca: Alca) -> i32;
        pub(super) fn CloseHandle(alca: Alca) -> i32;
    }

    /// Roda na thread dedicada. Informa o resultado por `pronto` e, se adquiriu, segura o mutex
    /// até receber o sinal de `liberar` (ou até o remetente cair).
    pub(super) fn executar(nome: String, espera: Duration, pronto: Sender<Pronto>, liberar: Receiver<()>) {
        let nome_wide: Vec<u16> = nome.encode_utf16().chain(once(0)).collect();
        // SAFETY: `nome_wide` termina em nulo e fica vivo durante a chamada; atributos nulos = padrão.
        let alca = unsafe { CreateMutexW(ptr::null(), 0, nome_wide.as_ptr()) };
        if alca.is_null() {
            let _ = pronto.send(Pronto::NaoAdquirida(Some(format!("Não foi possível criar a trava '{nome}'."))));
            return;
        }

        // Limite de u32 menos um: `u32::MAX` significaria INFINITE.
        let milissegundos = u32::try_from(espera.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: `alca` foi criada acima por esta thread e ainda não foi fechada.
        let resultado = unsafe { WaitForSingleObject(alca, milissegundos) };
        let abandonada = resultado == WAIT_ABANDONED;
        if resultado != WAIT_OBJECT_0 && !abandonada {
            // SAFETY: alça válida, e esta thread não adquiriu o mutex (nada a liberar).
            unsafe { CloseHandle(alca) };
            let _ = pronto.send(Pronto::NaoAdquirida(None));
            return;
        }

        let _ = pronto.send(Pronto::Adquirida { abandonada });
        let _ = liberar.recv();
        // SAFETY: esta thread detém o mutex (adquirido acima), então a liberação é válida.
        unsafe {
            ReleaseMutex(alca);
            CloseHandle(alca);
        }
    }
}

#[cfg(not(windows))]
mod plataforma {
    use std::sync::mpsc::{Receiver, Sender};
    use std::time::Duration;

    use super::Pronto;

    pub(super) fn executar(_nome: String, _espera: Duration, pronto: Sender<Pronto>, _liberar: Receiver<()>) {
        let _ = pronto.send(Pronto::NaoAdquirida(Some(
            "A trava de início só existe no Windows.".to_owned(),
        )));
    }
}

/// Motivo pelo qual o início foi (ou não) permitido (`ResultadoCoordenacaoInicio`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultadoCoordenacaoInicio {
    Iniciada,
    BloqueadaPorOutraInstancia,
    BloqueadaPorSessaoExistente,
    BloqueadaPorConsultaDesconhecida,
    FalhaAoIniciar,
}

/// Relatório de uma tentativa de iniciar sessão (`RelatorioInicioSessao`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatorioInicioSessao {
    pub resultado: ResultadoCoordenacaoInicio,
    pub recuperou_trava_abandonada: bool,
    pub consulta_previa: Option<ResultadoConsultaSessoes>,
    pub mensagem: String,
}

/// Porte de `CoordenadorInicioSessao`: sob a trava, consulta sessões e só então inicia, uma vez.
pub struct CoordenadorInicioSessao {
    trava: TravaInicioSessao,
}

impl CoordenadorInicioSessao {
    pub fn new(trava: TravaInicioSessao) -> Self {
        Self { trava }
    }

    /// `consultar` devolve `Err` se a consulta falhar. `iniciar` roda no máximo uma vez.
    /// Cancelamento durante a consulta vira `ErroSessao::Cancelado` (como a exceção do C#).
    pub async fn tentar_iniciar<C, FC, I, FI>(
        &self,
        consultar: C,
        iniciar: I,
        cancelamento: &CancellationToken,
    ) -> Result<RelatorioInicioSessao, ErroSessao>
    where
        C: FnOnce(CancellationToken) -> FC,
        FC: Future<Output = Result<ResultadoConsultaSessoes, String>> + Send,
        I: FnOnce(CancellationToken) -> FI,
        FI: Future<Output = (bool, String)> + Send,
    {
        let trava = self.trava.tentar_adquirir(Duration::ZERO);
        if !trava.adquirida() {
            return Ok(RelatorioInicioSessao {
                resultado: ResultadoCoordenacaoInicio::BloqueadaPorOutraInstancia,
                recuperou_trava_abandonada: false,
                consulta_previa: None,
                mensagem: trava
                    .mensagem()
                    .unwrap_or("Outra instância já detém a trava de início de sessão.")
                    .to_owned(),
            });
        }
        let recuperou = trava.recuperada_de_abandono();

        let consulta = match consultar(cancelamento.clone()).await {
            Ok(consulta) => consulta,
            Err(_) if cancelamento.is_cancelled() => return Err(ErroSessao::Cancelado),
            Err(erro) => {
                return Ok(RelatorioInicioSessao {
                    resultado: ResultadoCoordenacaoInicio::BloqueadaPorConsultaDesconhecida,
                    recuperou_trava_abandonada: recuperou,
                    consulta_previa: None,
                    mensagem: format!("Não foi possível consultar sessões antes de iniciar ({erro}). Início bloqueado."),
                });
            }
        };

        if consulta.estado == EstadoConsultaSessoes::Desconhecido {
            return Ok(RelatorioInicioSessao {
                resultado: ResultadoCoordenacaoInicio::BloqueadaPorConsultaDesconhecida,
                recuperou_trava_abandonada: recuperou,
                mensagem: "Estado das sessões desconhecido antes de iniciar. Início bloqueado para evitar segunda reserva."
                    .to_owned(),
                consulta_previa: Some(consulta),
            });
        }

        if !consulta.sessoes.is_empty() {
            let quantidade = consulta.sessoes.len();
            return Ok(RelatorioInicioSessao {
                resultado: ResultadoCoordenacaoInicio::BloqueadaPorSessaoExistente,
                recuperou_trava_abandonada: recuperou,
                mensagem: format!(
                    "Já existe(m) {quantidade} sessão(ões) ativa(s). Início bloqueado para evitar segunda reserva."
                ),
                consulta_previa: Some(consulta),
            });
        }

        let (sucesso, mensagem) = iniciar(cancelamento.clone()).await;
        Ok(RelatorioInicioSessao {
            resultado: if sucesso {
                ResultadoCoordenacaoInicio::Iniciada
            } else {
                ResultadoCoordenacaoInicio::FalhaAoIniciar
            },
            recuperou_trava_abandonada: recuperou,
            consulta_previa: Some(consulta),
            mensagem,
        })
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::analisadores::sessoes::AnalisadorSessoesColab;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[cfg(windows)]
    fn nome_unico(sufixo: &str) -> String {
        static CONTADOR: AtomicUsize = AtomicUsize::new(0);
        format!(
            r"Local\CentralColab.Teste.{sufixo}.{}.{}",
            std::process::id(),
            CONTADOR.fetch_add(1, Ordering::Relaxed)
        )
    }

    /// C#: `SessaoTestes.TravaInicioSessao_DuasInstancias_SegundaBloqueada` (linha 111).
    #[cfg(windows)]
    #[test]
    fn trava_duas_instancias_segunda_bloqueada() {
        let trava = TravaInicioSessao::new(Some(&nome_unico("Duas")));

        let primeira = trava.tentar_adquirir(Duration::ZERO);
        assert!(primeira.adquirida());
        assert!(!primeira.recuperada_de_abandono());

        let segunda = trava.tentar_adquirir(Duration::ZERO);
        assert!(!segunda.adquirida());
    }

    /// C#: `SessaoTestes.TravaInicioSessao_TravaAbandonada_RecuperadaComSeguranca` (linha 125).
    #[cfg(windows)]
    #[test]
    fn trava_abandonada_recuperada_com_seguranca() {
        let nome = nome_unico("Abandonada");
        let nome_thread = nome.clone();
        let (tx, rx) = mpsc::channel::<()>();

        // Thread que adquire o mutex e termina sem liberar, simulando um crash.
        let thread = thread::spawn(move || {
            let wide: Vec<u16> = nome_thread.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: nome terminado em nulo, vivo durante a chamada; a alça não é liberada de propósito.
            unsafe {
                let alca = plataforma::CreateMutexW(std::ptr::null(), 0, wide.as_ptr());
                plataforma::WaitForSingleObject(alca, u32::MAX - 1);
            }
            let _ = tx.send(());
        });
        rx.recv().unwrap();
        thread.join().unwrap();

        let trava = TravaInicioSessao::new(Some(&nome));
        let recuperada = trava.tentar_adquirir(Duration::from_secs(1));

        assert!(recuperada.adquirida());
        assert!(recuperada.recuperada_de_abandono());
    }

    /// C#: `SessaoTestes.CoordenadorInicio_L4IndisponivelNaoDisparaSegundaReserva` (linha 149).
    #[cfg(windows)]
    #[tokio::test]
    async fn coordenador_inicio_l4_indisponivel_nao_dispara_segunda_reserva() {
        let coordenador = CoordenadorInicioSessao::new(TravaInicioSessao::new(Some(&nome_unico("Coord"))));
        let tentativas = Arc::new(AtomicUsize::new(0));
        let cancelamento = CancellationToken::new();

        let t1 = Arc::clone(&tentativas);
        let relatorio = coordenador
            .tentar_iniciar(
                |_| async { Ok(AnalisadorSessoesColab::analisar_linhas(["[colab] No active sessions."])) },
                move |_| {
                    t1.fetch_add(1, Ordering::SeqCst);
                    async { (false, "L4 indisponível no momento.".to_owned()) }
                },
                &cancelamento,
            )
            .await
            .unwrap();
        assert_eq!(relatorio.resultado, ResultadoCoordenacaoInicio::FalhaAoIniciar);
        assert_eq!(tentativas.load(Ordering::SeqCst), 1);

        // Consulta desconhecida também bloqueia o início.
        let t2 = Arc::clone(&tentativas);
        let bloqueado = coordenador
            .tentar_iniciar(
                |_| async {
                    Ok(ResultadoConsultaSessoes {
                        estado: EstadoConsultaSessoes::Desconhecido,
                        sessoes: vec![],
                        linhas_nao_reconhecidas: vec![],
                        mensagem: "rede caiu".into(),
                    })
                },
                move |_| {
                    t2.fetch_add(1, Ordering::SeqCst);
                    async { (true, "não deveria executar".to_owned()) }
                },
                &cancelamento,
            )
            .await
            .unwrap();
        assert_eq!(bloqueado.resultado, ResultadoCoordenacaoInicio::BloqueadaPorConsultaDesconhecida);
        assert_eq!(tentativas.load(Ordering::SeqCst), 1);
    }

    /// Complemento: sessão já listada bloqueia o início sem chamar `iniciar`.
    #[cfg(windows)]
    #[tokio::test]
    async fn coordenador_sessao_existente_bloqueia_sem_iniciar() {
        let coordenador = CoordenadorInicioSessao::new(TravaInicioSessao::new(Some(&nome_unico("Existente"))));
        let relatorio = coordenador
            .tentar_iniciar(
                |_| async {
                    Ok(AnalisadorSessoesColab::analisar_linhas([
                        "[opencode] m-s-111 | Hardware: L4 | Shape: STANDARD | Variant: GPU",
                    ]))
                },
                |_| async { panic!("não deve iniciar") },
                &CancellationToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(relatorio.resultado, ResultadoCoordenacaoInicio::BloqueadaPorSessaoExistente);
    }

    /// Complemento: sem Windows a trava nunca é adquirida (não há mutex nomeado).
    #[cfg(not(windows))]
    #[test]
    fn trava_fora_do_windows_nao_e_adquirida() {
        let r = TravaInicioSessao::new(None).tentar_adquirir(Duration::ZERO);
        assert!(!r.adquirida());
        assert_eq!(TravaInicioSessao::new(None).nome(), NOME_PADRAO);
    }
}
