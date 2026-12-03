//! Atualização automática: o app confere se há uma release nova no GitHub ao abrir e a cada 6 h.
//! Achando, baixa o instalador em segundo plano e confere a assinatura (minisign) com a chave
//! pública abaixo. Na abertura (fora de uma chamada) instala sozinho; com o app em uso, quando a
//! pessoa pede ou quando fecha o app. O instalador roda sem janela (spec `atualizacao-silenciosa`).
//!
//! A release publica um `latest.json` (ver `.github/workflows/release.yml`) com a versão, o link
//! do instalador e a assinatura dele.

use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use cargo_packager_updater::{
    Config, Update, WindowsConfig, WindowsUpdateInstallMode, check_update, semver::Version,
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
            // O modo do instalador é escolhido na hora de instalar (`install`).
            windows: None,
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

/// Como o instalador roda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// Sem janela, e o Call reabre na versão nova (`/S /R`).
    Quiet,
    /// Sem janela e sem reabrir: a pessoa fechou o app (`/S`).
    OnClose,
    /// Com a janela de progresso, para a pessoa ver um erro do instalador (`/P /R`).
    Manual,
}

/// O progresso do download, em bytes; o total fica 0 enquanto o servidor não diz.
#[derive(Debug, Default)]
pub struct Progress {
    done: AtomicU64,
    total: AtomicU64,
}

impl Progress {
    pub fn percent(&self) -> Option<u64> {
        let total = self.total.load(Ordering::Relaxed);
        (total > 0).then(|| (self.done.load(Ordering::Relaxed) * 100 / total).min(100))
    }
}

/// Baixa o instalador e confere a assinatura, sem instalar.
pub async fn download(update: Update, progress: Arc<Progress>) -> Result<Arc<Vec<u8>>, String> {
    tokio::task::spawn_blocking(move || {
        update.download_extended(
            |chunk, total| {
                progress.done.fetch_add(chunk as u64, Ordering::Relaxed);
                progress.total.store(total.unwrap_or(0), Ordering::Relaxed);
            },
            || {},
        )
    })
    .await
    .map_err(|err| err.to_string())?
    .map(Arc::new)
    .map_err(|err| err.to_string())
}

/// Roda o instalador já baixado. Se ele abrir, o processo termina aqui dentro.
pub fn install(update: &Update, bytes: Vec<u8>, how: How) -> Result<(), String> {
    let mut update = update.clone();
    update.config.windows = Some(WindowsConfig {
        installer_args: (how == How::OnClose).then(|| vec!["/S".to_owned()]),
        install_mode: Some(match how {
            How::Quiet => WindowsUpdateInstallMode::Quiet,
            How::Manual => WindowsUpdateInstallMode::Passive,
            // Para o NSIS esse modo não passa argumento nenhum: fica só o `/S`, sem o `/R`
            // que reabriria o app que a pessoa acabou de fechar.
            How::OnClose => WindowsUpdateInstallMode::BasicUi,
        }),
    });
    update.install(bytes).map_err(|err| err.to_string())
}

/// O que a abertura conclui do `updating=` gravado antes de rodar o instalador.
#[derive(Debug, PartialEq, Eq)]
pub enum AfterUpdate {
    /// Não havia atualização em andamento.
    Nothing,
    /// A versão em uso já é a nova (ou mais nova): o registro sai.
    Done,
    /// O instalador rodou e a versão continua a antiga: avisa.
    Failed(String),
}

pub fn after_update(pending: Option<&str>, current: &str) -> AfterUpdate {
    let Some(pending) = pending else { return AfterUpdate::Nothing };
    match (pending.trim_start_matches('v').parse::<Version>(), current.parse::<Version>()) {
        (Ok(wanted), Ok(running)) if running < wanted => AfterUpdate::Failed(pending.to_owned()),
        _ => AfterUpdate::Done,
    }
}

/// As novidades da release, uma por item: o `notes` do `latest.json` é a lista "- item" do
/// `CHANGELOG.md` (ver `scripts/notas-da-versao.ps1`). Release sem `notes`, lista vazia.
pub fn notes(update: &Update) -> Vec<&str> {
    parse_notes(update.body.as_deref().unwrap_or_default())
}

fn parse_notes(body: &str) -> Vec<&str> {
    items(body.lines())
}

/// As novidades desta versão, da seção dela no `CHANGELOG.md` embutido no build: o mesmo texto
/// da release, sem precisar de rede.
pub fn current_notes() -> Vec<&'static str> {
    section(include_str!("../../CHANGELOG.md"), env!("CARGO_PKG_VERSION"))
}

fn section<'a>(changelog: &'a str, version: &str) -> Vec<&'a str> {
    let header = format!("## {version}");
    items(
        changelog
            .lines()
            .skip_while(|line| line.trim_end() != header)
            .skip(1)
            .take_while(|line| !line.starts_with("## ")),
    )
}

fn items<'a>(lines: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    lines
        .map(|line| line.trim().trim_start_matches("- ").trim())
        .filter(|line| !line.is_empty())
        .collect()
}

/// A página da release, com o changelog completo.
pub fn release_url(version: &str) -> String {
    format!("https://github.com/ncfcj/call/releases/tag/v{version}")
}

/// Mostra as novidades na abertura? Só na primeira desta versão, e só para quem já usava o
/// Call: `seen` é a versão da abertura anterior, e `used_before` diz se havia sessão salva (a
/// 0.1.6 e anteriores não gravavam `seen`). Instalação nova não vê o modal.
pub fn news_at_open(seen: Option<&str>, current: &str, used_before: bool) -> bool {
    match seen {
        Some(seen) => seen != current,
        None => used_before,
    }
}

#[cfg(test)]
mod tests {
    use super::{AfterUpdate, Progress, after_update, news_at_open, parse_notes, section};

    #[test]
    fn notes_are_the_list_items() {
        let body = "- O microfone abre de cara.\r\n\n- Aviso quando o áudio não sai.\n";
        assert_eq!(
            parse_notes(body),
            ["O microfone abre de cara.", "Aviso quando o áudio não sai."]
        );
        assert!(parse_notes("").is_empty());
    }

    #[test]
    fn section_is_the_items_of_that_version_only() {
        let changelog = "# Novidades

Texto.

## 0.1.7

- Nova.

## 0.1.6

- A.
- B.
";
        assert_eq!(section(changelog, "0.1.7"), ["Nova."]);
        assert_eq!(section(changelog, "0.1.6"), ["A.", "B."]);
        assert!(section(changelog, "0.1.70").is_empty());
        assert!(section(changelog, "9.9.9").is_empty());
    }

    #[test]
    fn this_version_has_notes_in_the_changelog() {
        assert!(!super::current_notes().is_empty(), "falta a seção desta versão no CHANGELOG.md");
    }

    #[test]
    fn the_open_after_an_install_sees_if_it_worked() {
        assert_eq!(after_update(None, "0.11.0"), AfterUpdate::Nothing);
        assert_eq!(after_update(Some("0.11.0"), "0.11.0"), AfterUpdate::Done);
        assert_eq!(after_update(Some("0.11.0"), "0.12.0"), AfterUpdate::Done);
        assert_eq!(after_update(Some("0.11.0"), "0.10.0"), AfterUpdate::Failed("0.11.0".into()));
        assert_eq!(after_update(Some("v9.9.9"), "0.10.0"), AfterUpdate::Failed("v9.9.9".into()));
        assert_eq!(
            after_update(Some("lixo"), "0.10.0"),
            AfterUpdate::Done,
            "registro ilegível sai"
        );
    }

    #[test]
    fn progress_is_unknown_until_the_size_arrives() {
        let progress = Progress::default();
        assert_eq!(progress.percent(), None);
        progress.total.store(200, std::sync::atomic::Ordering::Relaxed);
        progress.done.store(50, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(progress.percent(), Some(25));
    }

    #[test]
    fn news_shows_once_per_version_and_not_on_a_fresh_install() {
        assert!(news_at_open(Some("0.1.6"), "0.1.7", false));
        assert!(!news_at_open(Some("0.1.7"), "0.1.7", true));
        assert!(news_at_open(None, "0.1.7", true), "vindo da 0.1.6, que não gravava a versão");
        assert!(!news_at_open(None, "0.1.7", false), "instalação nova");
    }
}
