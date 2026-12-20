//! Porte de `SanitizadorSaidaColab` (`src/CentralColab.Core/Consumo/SanitizadorSaidaColab.cs`).
//!
//! Remove URLs (inclusive links OAuth) e e-mails de saídas da CLI antes de
//! qualquer exibição ou gravação.


/// Substituto para URLs removidas.
pub const URL_REMOVIDA: &str = "[URL-REMOVIDA]";
/// Substituto para e-mails removidos.
pub const EMAIL_REMOVIDO: &str = "[EMAIL-REMOVIDO]";

regex_estatica!(regex_url_oauth, r"(?i)https?://\S+");
regex_estatica!(
    regex_email,
    r"[a-zA-Z0-9._%+\-]+@[a-zA-Z0-9.\-]+\.[a-zA-Z]{2,}"
);

/// Sanitiza um texto: troca URLs por `[URL-REMOVIDA]` e e-mails por `[EMAIL-REMOVIDO]`.
pub fn sanitizar(texto: &str) -> String {
    if texto.is_empty() {
        return String::new();
    }

    let sem_urls = regex_url_oauth().replace_all(texto, URL_REMOVIDA);
    regex_email()
        .replace_all(&sem_urls, EMAIL_REMOVIDO)
        .into_owned()
}

#[cfg(test)]
mod testes {
    use super::*;

    /// C#: `ConsumoTests.Sanitizador_RemoveUrlOAuthEEmail`.
    #[test]
    fn sanitizador_remove_url_oauth_e_email() {
        let bruto = "Abra https://accounts.google.com/o/oauth2/v2/auth?client_id=123 para usuario@dominio.com.br";
        let limpo = sanitizar(bruto);

        assert!(!limpo.to_lowercase().contains("https://"), "{limpo}");
        assert!(!limpo.contains("usuario@dominio.com.br"), "{limpo}");
        assert_eq!(
            limpo,
            "Abra [URL-REMOVIDA] para [EMAIL-REMOVIDO]"
        );
    }

    /// Complemento (sem análogo C#): texto vazio volta vazio e texto sem dados fica igual.
    #[test]
    fn sanitizador_preserva_texto_sem_dados_sensiveis() {
        assert_eq!(sanitizar(""), "");
        assert_eq!(sanitizar("Current balance: 1.0 compute units"), "Current balance: 1.0 compute units");
    }
}
