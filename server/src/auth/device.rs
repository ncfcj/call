//! O nome do aparelho, que o app manda ao abrir ou renovar a sessão.

use std::convert::Infallible;

use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, request::Parts},
};
use proto::auth::DEVICE_HEADER;

const MAX_CHARS: usize = 64;

/// `None` nos apps antigos, ou se o nome não serve para mostrar.
pub struct Device(pub Option<String>);

impl<S: Sync> FromRequestParts<S> for Device {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        Ok(Self(read(&parts.headers)))
    }
}

fn read(headers: &HeaderMap) -> Option<String> {
    let name = std::str::from_utf8(headers.get(DEVICE_HEADER)?.as_bytes()).ok()?;
    let name: String = name.trim().chars().filter(|c| !c.is_control()).take(MAX_CHARS).collect();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn named(bytes: &[u8]) -> Option<String> {
        let mut headers = HeaderMap::new();
        headers.insert(DEVICE_HEADER, HeaderValue::from_bytes(bytes).unwrap());
        read(&headers)
    }

    #[test]
    fn the_name_is_trimmed_and_cut() {
        assert_eq!(named(" PC-JOÃO ".as_bytes()).as_deref(), Some("PC-JOÃO"));
        assert_eq!(named("ã".repeat(65).as_bytes()), Some("ã".repeat(64)));
        assert_eq!(named(b"PC\tSALA").as_deref(), Some("PCSALA"));
        assert_eq!(named(b" "), None);
        assert_eq!(named(b"\xff"), None, "não é UTF-8");
        assert_eq!(read(&HeaderMap::new()), None);
    }
}
