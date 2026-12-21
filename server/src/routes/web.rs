//! O servidor entregando o client compilado, na mesma origem da API.

use std::path::Path;

use anyhow::Context;
use axum::{
    Router,
    http::{HeaderName, HeaderValue, header},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use tower_http::{services::ServeDir, set_header::SetResponseHeaderLayer};

fn set(name: HeaderName, value: HeaderValue) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::overriding(name, value)
}

/// Serve o client compilado em `dir` no que não é rota da API, com os cabeçalhos de segurança em
/// todas as respostas. O navegador sempre confere se mudou (304), porque o `index.html` não leva
/// hash no nome.
pub fn serve_web(router: Router, dir: &str) -> anyhow::Result<Router> {
    let index = std::fs::read_to_string(Path::new(dir).join("index.html"))
        .with_context(|| format!("WEB_DIR sem index.html: {dir}"))?;
    let csp = csp(&index).parse().context("CSP inválida")?;

    let files = Router::new()
        .fallback_service(ServeDir::new(dir).precompressed_gzip())
        .layer(set(header::CACHE_CONTROL, HeaderValue::from_static("no-cache")));
    Ok(router
        .fallback_service(files)
        .layer(set(header::CONTENT_SECURITY_POLICY, csp))
        .layer(set(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")))
        .layer(set(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"))))
}

/// Só roda script do próprio site e o inline que o Trunk gera (pelo hash, que muda a cada build).
fn csp(index: &str) -> String {
    let mut scripts = String::new();
    // O navegador normaliza as quebras de linha antes de calcular o hash.
    for script in index.replace("\r\n", "\n").split("<script").skip(1) {
        if let Some((attrs, rest)) = script.split_once('>')
            && !attrs.contains("src=")
            && let Some((code, _)) = rest.split_once("</script>")
        {
            scripts += &format!(" 'sha256-{}'", STANDARD.encode(Sha256::digest(code)));
        }
    }
    // O web fica sem voz até a vez dele (decisão de 12/12/2026): só fala com a própria API.
    format!(
        "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'{scripts}; \
         connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; \
         frame-ancestors 'none'"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csp_allows_only_the_inline_scripts_of_the_page() {
        let csp = csp("<script src=\"/a.js\"></script><script type=\"module\">\r\nabc</script>");
        // printf '\nabc' | openssl dgst -sha256 -binary | base64
        let hash = "'sha256-8505v8mSh7hIeA1BEOtmPw58NErkH0ajkMQTW4ncJ1Y='";
        assert_eq!(
            csp,
            format!(
                "default-src 'self'; script-src 'self' 'wasm-unsafe-eval' {hash}; \
                 connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"
            )
        );
    }
}
