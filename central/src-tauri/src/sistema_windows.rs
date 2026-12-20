//! Implementação real do trait `Sistema` para Windows.
//!
//! Executa só programas fixos (sem shell), drena stdout e stderr em threads,
//! respeita o tempo limite e não abre janela de console.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use central_core::{RequisicaoProcesso, ResultadoProcesso, Sistema};

const INTERVALO_VERIFICACAO: Duration = Duration::from_millis(25);

#[derive(Debug, Default, Clone, Copy)]
pub struct SistemaWindows;

impl Sistema for SistemaWindows {
    fn executar(&self, requisicao: &RequisicaoProcesso) -> ResultadoProcesso {
        let mut comando = Command::new(&requisicao.executavel);
        comando
            .args(&requisicao.argumentos)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            comando.creation_flags(CREATE_NO_WINDOW);
        }

        let mut filho = match comando.spawn() {
            Ok(filho) => filho,
            Err(erro) if erro.kind() == std::io::ErrorKind::NotFound => {
                return ResultadoProcesso::executavel_ausente();
            }
            Err(_) => return ResultadoProcesso::falha_ao_iniciar(),
        };

        let leitor_saida = filho.stdout.take().map(drenar);
        let leitor_erro = filho.stderr.take().map(drenar);

        let limite = Instant::now() + requisicao.tempo_limite;
        let status = loop {
            match filho.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => {
                    if Instant::now() >= limite {
                        let _ = filho.kill();
                        let _ = filho.wait();
                        return ResultadoProcesso::tempo_esgotado();
                    }
                    thread::sleep(INTERVALO_VERIFICACAO);
                }
                Err(_) => {
                    let _ = filho.kill();
                    return ResultadoProcesso::falha_ao_iniciar();
                }
            }
        };

        // Espera os leitores para não perder a saída final; erros de leitura viram saída vazia.
        let bytes_saida = leitor_saida.and_then(|h| h.join().ok()).unwrap_or_default();
        if let Some(h) = leitor_erro {
            let _ = h.join();
        }

        let texto = if requisicao.saida_utf16 {
            decodificar_utf16le(&bytes_saida)
        } else {
            String::from_utf8_lossy(&bytes_saida).into_owned()
        };
        let linhas = texto
            .lines()
            .map(|linha| linha.trim_end_matches('\r').to_string())
            .collect();

        ResultadoProcesso::concluido(status.code().unwrap_or(-1), linhas)
    }

    fn caminho_existe(&self, caminho: &Path) -> bool {
        caminho.exists()
    }

    fn variavel_ambiente(&self, nome: &str) -> Option<String> {
        std::env::var(nome).ok()
    }
}

fn drenar<R: Read + Send + 'static>(mut leitor: R) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = leitor.read_to_end(&mut bytes);
        bytes
    })
}

fn decodificar_utf16le(bytes: &[u8]) -> String {
    // Um byte solto no fim (saída truncada) é descartado.
    let (pares, _resto) = bytes.as_chunks::<2>();
    let unidades: Vec<u16> = pares.iter().map(|par| u16::from_le_bytes(*par)).collect();
    String::from_utf16_lossy(&unidades)
}

#[cfg(test)]
mod testes {
    use super::decodificar_utf16le;

    #[test]
    fn decodifica_utf16le_com_acentos() {
        // "Ubuntu\nção" em UTF-16LE, como o wsl.exe imprime.
        let bytes: Vec<u8> = "Ubuntu\nção"
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        assert_eq!(decodificar_utf16le(&bytes), "Ubuntu\nção");
    }
}
