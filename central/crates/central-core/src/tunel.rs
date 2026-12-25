//! Sondagem TCP/HTTP em loopback para a porta SSH local do túnel (ex.: `127.0.0.1:18100`)
//! e teste rápido de resposta do modelo OpenAI-compatible exposto pelo Ollama.
//!
//! Regras de segurança:
//! - Conecta estritamente em `127.0.0.1:<porta>` (nunca aceita host/URL arbitrário).
//! - Sem dependências externas: apenas `std::net::TcpStream` e `serde_json`.
//! - Textos livres vindos do servidor passam por [`sanitizar`] e são truncados.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

use crate::analisadores::sanitizador::sanitizar;

/// Porta local padrão do túnel SSH para a API do Ollama.
pub const PORTA_LOCAL_PADRAO: u16 = 18100;
/// Porta remota padrão onde o Ollama escuta na VM do Colab.
pub const PORTA_REMOTA_PADRAO: u16 = 11435;

const LIMITE_CORPO_HTTP: u64 = 512 * 1024;
const LIMITE_CARACTERES_RESPOSTA: usize = 240;

/// Endpoint OpenAI-compatible fixado em loopback para a porta local.
pub fn endpoint_loopback(porta: u16) -> String {
    format!("http://127.0.0.1:{porta}/v1")
}

/// Resultado da verificação TCP e `GET /v1/models` na porta local do túnel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoSondaPorta {
    pub porta: u16,
    pub endpoint_url: String,
    pub porta_aberta: bool,
    pub api_respondendo: bool,
    pub modelos: Vec<String>,
    pub latencia_ms: Option<u64>,
    pub detalhe: String,
}

/// Resultado do teste rápido `POST /v1/chat/completions` no modelo exposto localmente.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoTesteModelo {
    pub sucesso: bool,
    pub modelo: String,
    pub resposta: Option<String>,
    pub latencia_ms: Option<u64>,
    pub detalhe: String,
}

fn ler_resposta_http(stream: &mut TcpStream) -> Result<(Option<u16>, String), String> {
    let mut bruto = Vec::new();
    stream
        .take(LIMITE_CORPO_HTTP)
        .read_to_end(&mut bruto)
        .map_err(|_| "Tempo esgotado ou falha ao ler a resposta HTTP local.".to_owned())?;

    let texto = String::from_utf8_lossy(&bruto);
    let (cabecalho, corpo) = if let Some(pos) = texto.find("\r\n\r\n") {
        (&texto[..pos], &texto[pos + 4..])
    } else if let Some(pos) = texto.find("\n\n") {
        (&texto[..pos], &texto[pos + 2..])
    } else {
        (texto.as_ref(), "")
    };

    let primeira_linha = cabecalho.lines().next().unwrap_or_default();
    let status = primeira_linha
        .split_whitespace()
        .nth(1)
        .and_then(|codigo| codigo.parse::<u16>().ok());

    Ok((status, corpo.to_owned()))
}

fn truncar(texto: &str, limite: usize) -> String {
    let mut saida = String::new();
    for (idx, ch) in texto.chars().enumerate() {
        if idx >= limite {
            saida.push('…');
            break;
        }
        saida.push(ch);
    }
    saida
}

/// Verifica se a porta local do túnel SSH está aberta e se `GET /v1/models` responde HTTP 200.
pub fn sondar_porta_local(porta: u16, timeout: Duration) -> ResultadoSondaPorta {
    let endpoint_url = endpoint_loopback(porta);
    let endereco = SocketAddr::from((Ipv4Addr::LOCALHOST, porta));
    let inicio = Instant::now();

    let mut stream = match TcpStream::connect_timeout(&endereco, timeout) {
        Ok(stream) => stream,
        Err(_) => {
            return ResultadoSondaPorta {
                porta,
                endpoint_url,
                porta_aberta: false,
                api_respondendo: false,
                modelos: Vec::new(),
                latencia_ms: None,
                detalhe: format!("Porta {porta} fechada (túnel SSH inativo ou não encaminhado)."),
            };
        }
    };

    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let requisicao = "GET /v1/models HTTP/1.0\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n";
    if stream.write_all(requisicao.as_bytes()).is_err() {
        return ResultadoSondaPorta {
            porta,
            endpoint_url,
            porta_aberta: true,
            api_respondendo: false,
            modelos: Vec::new(),
            latencia_ms: None,
            detalhe: format!("Porta {porta} aberta, mas falhou ao enviar requisição para /v1/models."),
        };
    }

    let (status, corpo) = match ler_resposta_http(&mut stream) {
        Ok(par) => par,
        Err(erro) => {
            return ResultadoSondaPorta {
                porta,
                endpoint_url,
                porta_aberta: true,
                api_respondendo: false,
                modelos: Vec::new(),
                latencia_ms: None,
                detalhe: format!("Porta {porta} aberta, mas a API não respondeu: {erro}"),
            };
        }
    };

    let latencia_ms = Some(inicio.elapsed().as_millis().min(u64::MAX as u128) as u64);
    if status != Some(200) {
        let codigo_texto = status.map_or_else(|| "desconhecido".to_owned(), |c| c.to_string());
        return ResultadoSondaPorta {
            porta,
            endpoint_url,
            porta_aberta: true,
            api_respondendo: false,
            modelos: Vec::new(),
            latencia_ms,
            detalhe: format!("Porta {porta} aberta, mas /v1/models retornou HTTP {codigo_texto}."),
        };
    }

    let modelos = match serde_json::from_str::<Value>(&corpo) {
        Ok(valor) => valor
            .get("data")
            .and_then(Value::as_array)
            .map(|itens| {
                itens
                    .iter()
                    .filter_map(|item| item.get("id").and_then(Value::as_str))
                    .map(|id| sanitizar(id.trim()))
                    .filter(|id| !id.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default(),
        Err(_) => {
            return ResultadoSondaPorta {
                porta,
                endpoint_url,
                porta_aberta: true,
                api_respondendo: false,
                modelos: Vec::new(),
                latencia_ms,
                detalhe: format!("Porta {porta} aberta, mas /v1/models retornou JSON inválido."),
            };
        }
    };

    let detalhe = if modelos.is_empty() {
        format!("Porta {porta} aberta e API respondendo, mas nenhum modelo foi listado ainda.")
    } else {
        format!(
            "Porta {porta} aberta e API respondendo ({} modelo(s) disponível(is)).",
            modelos.len()
        )
    };

    ResultadoSondaPorta {
        porta,
        endpoint_url,
        porta_aberta: true,
        api_respondendo: true,
        modelos,
        latencia_ms,
        detalhe,
    }
}

/// Envia uma pergunta curta em `POST /v1/chat/completions` na porta local e valida a resposta.
pub fn testar_modelo_local(porta: u16, modelo: &str, timeout: Duration) -> ResultadoTesteModelo {
    let modelo_limpo = modelo.trim();
    if modelo_limpo.is_empty() || modelo_limpo.chars().any(char::is_control) {
        return ResultadoTesteModelo {
            sucesso: false,
            modelo: sanitizar(modelo_limpo),
            resposta: None,
            latencia_ms: None,
            detalhe: "Nome do modelo inválido para o teste.".to_owned(),
        };
    }

    let endereco = SocketAddr::from((Ipv4Addr::LOCALHOST, porta));
    let inicio = Instant::now();
    let mut stream = match TcpStream::connect_timeout(&endereco, timeout) {
        Ok(stream) => stream,
        Err(_) => {
            return ResultadoTesteModelo {
                sucesso: false,
                modelo: modelo_limpo.to_owned(),
                resposta: None,
                latencia_ms: None,
                detalhe: format!("Porta {porta} fechada. Abra ou reabra o túnel SSH antes de testar o modelo."),
            };
        }
    };

    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let corpo = serde_json::json!({
        "model": modelo_limpo,
        "messages": [{"role": "user", "content": "Responda apenas: OK."}],
        "stream": false,
        "max_tokens": 32
    })
    .to_string();

    let requisicao = format!(
        "POST /v1/chat/completions HTTP/1.0\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        corpo.len(),
        corpo
    );

    if stream.write_all(requisicao.as_bytes()).is_err() {
        return ResultadoTesteModelo {
            sucesso: false,
            modelo: modelo_limpo.to_owned(),
            resposta: None,
            latencia_ms: None,
            detalhe: "Falha ao enviar o prompt de teste para a API local.".to_owned(),
        };
    }

    let (status, resposta_corpo) = match ler_resposta_http(&mut stream) {
        Ok(par) => par,
        Err(erro) => {
            return ResultadoTesteModelo {
                sucesso: false,
                modelo: modelo_limpo.to_owned(),
                resposta: None,
                latencia_ms: None,
                detalhe: erro,
            };
        }
    };

    let latencia_ms = Some(inicio.elapsed().as_millis().min(u64::MAX as u128) as u64);
    if status != Some(200) {
        let codigo_texto = status.map_or_else(|| "desconhecido".to_owned(), |c| c.to_string());
        return ResultadoTesteModelo {
            sucesso: false,
            modelo: modelo_limpo.to_owned(),
            resposta: None,
            latencia_ms,
            detalhe: format!("A API local retornou HTTP {codigo_texto} ao testar o modelo."),
        };
    }

    let conteudo = serde_json::from_str::<Value>(&resposta_corpo)
        .ok()
        .and_then(|v| {
            v.get("choices")?
                .get(0)?
                .get("message")?
                .get("content")?
                .as_str()
                .map(str::to_owned)
        });

    match conteudo.map(|c| truncar(sanitizar(c.trim()).trim(), LIMITE_CARACTERES_RESPOSTA)) {
        Some(texto) if !texto.is_empty() => ResultadoTesteModelo {
            sucesso: true,
            modelo: modelo_limpo.to_owned(),
            resposta: Some(texto),
            latencia_ms,
            detalhe: "Modelo respondeu normalmente pelo túnel SSH local.".to_owned(),
        },
        _ => ResultadoTesteModelo {
            sucesso: false,
            modelo: modelo_limpo.to_owned(),
            resposta: None,
            latencia_ms,
            detalhe: "A API respondeu HTTP 200, mas sem conteúdo de texto útil.".to_owned(),
        },
    }
}

#[cfg(test)]
mod testes {
    use std::net::TcpListener;
    use std::thread;

    use super::*;

    fn servidor_http_unico(resposta: String) -> (u16, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let porta = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buf = [0u8; 4096];
            let lido = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..lido]).to_string();
            let _ = stream.write_all(resposta.as_bytes());
            let _ = stream.flush();
            req
        });
        (porta, handle)
    }

    #[test]
    fn porta_fechada_retorna_porta_aberta_false() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = listener.local_addr().unwrap().port();
        drop(listener);

        let resultado = sondar_porta_local(porta, Duration::from_millis(300));

        assert!(!resultado.porta_aberta);
        assert!(!resultado.api_respondendo);
        assert_eq!(resultado.endpoint_url, format!("http://127.0.0.1:{porta}/v1"));
        assert!(resultado.modelos.is_empty());
        assert!(resultado.latencia_ms.is_none());
        assert!(resultado.detalhe.contains(&porta.to_string()));
    }

    #[test]
    fn sonda_models_http_200_lista_modelos_e_mede_latencia() {
        let corpo = r#"{"data":[{"id":"gemma4:26b-a4b-it-q4_K_M"},{"id":"qwen3-coder:30b-a3b-q4_K_M"}]}"#;
        let resposta = format!(
            "HTTP/1.0 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            corpo.len(),
            corpo
        );
        let (porta, handle) = servidor_http_unico(resposta);

        let resultado = sondar_porta_local(porta, Duration::from_secs(2));
        let req = handle.join().unwrap();

        assert!(req.starts_with("GET /v1/models HTTP/1.0"));
        assert!(resultado.porta_aberta);
        assert!(resultado.api_respondendo);
        assert_eq!(
            resultado.modelos,
            vec!["gemma4:26b-a4b-it-q4_K_M", "qwen3-coder:30b-a3b-q4_K_M"]
        );
        assert!(resultado.latencia_ms.is_some());
    }

    #[test]
    fn sonda_models_http_500_marca_porta_aberta_sem_api() {
        let (porta, handle) =
            servidor_http_unico("HTTP/1.0 500 Internal Server Error\r\nContent-Length: 0\r\n\r\n".to_owned());

        let resultado = sondar_porta_local(porta, Duration::from_secs(2));
        let _ = handle.join().unwrap();

        assert!(resultado.porta_aberta);
        assert!(!resultado.api_respondendo);
        assert!(resultado.detalhe.contains("HTTP 500"));
    }

    #[test]
    fn testar_modelo_local_valida_resposta_200_e_envia_payload() {
        let corpo = r#"{"choices":[{"message":{"content":"OK."}}]}"#;
        let resposta = format!(
            "HTTP/1.0 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            corpo.len(),
            corpo
        );
        let (porta, handle) = servidor_http_unico(resposta);

        let resultado = testar_modelo_local(porta, "gemma4:26b-a4b-it-q4_K_M", Duration::from_secs(2));
        let req = handle.join().unwrap();

        assert!(req.starts_with("POST /v1/chat/completions HTTP/1.0"));
        assert!(req.contains("gemma4:26b-a4b-it-q4_K_M"));
        assert!(resultado.sucesso);
        assert_eq!(resultado.resposta.as_deref(), Some("OK."));
        assert!(resultado.latencia_ms.is_some());
    }

    #[test]
    fn testar_modelo_local_recusa_modelo_invalido_e_trata_http_erro() {
        let invalido = testar_modelo_local(18100, "bad\nmodel", Duration::from_secs(1));
        assert!(!invalido.sucesso);

        let (porta, handle) =
            servidor_http_unico("HTTP/1.0 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_owned());
        let erro = testar_modelo_local(porta, "gemma4:26b-a4b-it-q4_K_M", Duration::from_secs(2));
        let _ = handle.join().unwrap();
        assert!(!erro.sucesso);
        assert!(erro.detalhe.contains("HTTP 404"));
    }
}
