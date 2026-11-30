//! Atualização automática: o app confere se há uma release nova no GitHub ao abrir e a cada 6 h.
//! Na abertura (fora de uma chamada) instala sozinho; depois, mostra um aviso com "Atualizar".
//! Instalar baixa o instalador, confere a assinatura (minisign) com a chave pública abaixo e o
//! roda em modo passivo, que fecha o app, instala e abre a versão nova.
//!
//! A release publica um `latest.json` (ver `.github/workflows/release.yml`) com a versão, o link
//! do instalador e a assinatura dele.

use cargo_packager_updater::{
    Config, Update, WindowsConfig, WindowsUpdateInstallMode, check_update,
};

/// Chave pública das releases, gerada por `cargo packager signer generate`. A chave privada
/// fica só nos segredos do GitHub Actions. É o arquivo `.pub` inteiro, em base64.
const PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEIxMjQ5RTlFNjg3OTBEMUIKUldRYkRYbG9ucDRrc1lzRllrekdmM0lHN3VoaUxUL3dDOHJVZVdZbURXYXNRWWtCeTh4UVdHT1oK";
const ENDPOINT: &str = "https://github.com/ncfcj/call/releases/latest/download/latest.json";

/// A release nova, se houver. Sem rede ou sem release, `None` (só fica no log).
pub async fn check() -> Option<Update> {
    // `CALL_UPDATE_URL` troca o `latest.json` (o teste aponta para um local) e liga a procura
    // também no build de desenvolvimento, que sem ela não se atualiza.
    let endpoint = std::env::var("CALL_UPDATE_URL").ok();
    if cfg!(debug_assertions) && endpoint.is_none() {
        return None;
    }
    tokio::task::spawn_blocking(move || {
        let config = Config {
            endpoints: vec![endpoint.as_deref().unwrap_or(ENDPOINT).parse().ok()?],
            pubkey: PUBKEY.to_owned(),
            windows: Some(WindowsConfig {
                installer_args: None,
                install_mode: Some(WindowsUpdateInstallMode::Passive),
            }),
        };
        let current = env!("CARGO_PKG_VERSION").parse().ok()?;
        check_update(current, config)
            .inspect_err(|err| log::warn!("atualização: não consegui conferir ({err})"))
            .ok()
            .flatten()
    })
    .await
    .ok()
    .flatten()
}

/// Baixa, confere a assinatura e roda o instalador. Se der certo, o processo termina aqui
/// dentro e o instalador abre a versão nova.
pub async fn install(update: Update) -> Result<(), String> {
    tokio::task::spawn_blocking(move || update.download_and_install())
        .await
        .map_err(|err| err.to_string())?
        .map_err(|err| err.to_string())
}

/// As novidades da release, uma por item: o `notes` do `latest.json` é a lista "- item" do
/// `CHANGELOG.md` (ver `scripts/notas-da-versao.ps1`). Release sem `notes`, lista vazia.
pub fn notes(update: &Update) -> Vec<&str> {
    parse_notes(update.body.as_deref().unwrap_or_default())
}

fn parse_notes(body: &str) -> Vec<&str> {
    body.lines()
        .map(|line| line.trim().trim_start_matches("- ").trim())
        .filter(|line| !line.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::parse_notes;

    #[test]
    fn notes_are_the_list_items() {
        let body = "- O microfone abre de cara.\r\n\n- Aviso quando o áudio não sai.\n";
        assert_eq!(
            parse_notes(body),
            ["O microfone abre de cara.", "Aviso quando o áudio não sai."]
        );
        assert!(parse_notes("").is_empty());
    }
}
