//! Os links dentro do texto de uma mensagem: onde estão e qual endereço abrem.
//!
//! O texto vem de outras pessoas: só vira link um endereço `http` ou `https` que o parser de URL
//! aceita. O app abre o [`Link::url`], nunca o trecho da mensagem.

use std::ops::Range;

use url::{Host, Url};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// O trecho no texto, em bytes.
    pub range: Range<usize>,
    /// O endereço validado, com o protocolo e o site como o navegador o lê.
    pub url: String,
    /// O site de destino, quando não é o que se lê na mensagem, como num nome com uma letra
    /// parecida de outro alfabeto: o app o mostra antes de abrir.
    pub real_site: Option<String>,
}

/// Os links de `text`, na ordem em que aparecem. Cada trecho sem espaço tem no máximo um.
pub fn find(text: &str) -> Vec<Link> {
    let mut links = Vec::new();
    let mut at = 0;
    for piece in text.split_inclusive(ends_link) {
        let run = piece.strip_suffix(ends_link).unwrap_or(piece);
        if let Some((from, len)) = link_start(run) {
            let written = trim_end(&run[from..from + len]);
            let start = at + from;
            links.extend(parse(written).map(|(url, real_site)| Link {
                range: start..start + written.len(),
                url,
                real_site,
            }));
        }
        at += piece.len();
    }
    links
}

/// Terminações que bastam para reconhecer um site sem o protocolo, como `google.com`.
///
/// Não é a lista de todas as que existem: muitas são palavras ou arquivos (`.de`, `.me`, `.rs`,
/// `.zip`), e uma frase sem espaço depois do ponto viraria link.
const SITE_ENDINGS: &[&str] = &[
    "com", "net", "org", "edu", "gov", "info", "biz", "app", "dev", "io", "ai", "tv", "gg", "xyz",
    "site", "online", "store", "shop", "tech", "cloud", "blog", "wiki", "br", "pt", "us", "uk",
    "ca", "fr", "it", "es", "nl", "be", "ch", "ru", "jp", "kr", "cn", "in", "au", "co", "ly", "fm",
    "ee",
];

/// As que são também palavra ou arquivo, ou pouco usadas: só contam com um caminho depois, como em
/// `wa.me/55` e `kick.link/x`.
const ENDINGS_WITH_PATH: &[&str] = &[
    "ac", "ag", "am", "at", "cc", "cl", "cx", "cz", "de", "dk", "do", "eu", "fi", "gd", "gl", "gr",
    "id", "ie", "im", "is", "la", "lt", "me", "mx", "no", "nu", "nz", "pe", "pl", "pw", "ro", "rs",
    "se", "sh", "so", "st", "to", "uy", "vc", "ws", "art", "chat", "club", "design", "fun",
    "games", "life", "link", "live", "media", "news", "page", "pro", "social", "space", "top",
    "video", "world", "zone",
];

/// Onde o link de `run` começa, e até onde ele pode ir.
fn link_start(run: &str) -> Option<(usize, usize)> {
    let mut before = None;
    for (i, c) in run.char_indices() {
        let rest = &run[i..];
        // No meio de uma palavra ou de outro endereço (`ftp://www.`, `eu@www.`), não começa nada.
        let apart = before.is_none_or(|b: char| !b.is_alphanumeric());
        let site = before.is_none_or(|b| !matches!(b, '/' | '\\' | '.' | '@' | '-' | '_'));
        if apart && (scheme_len(rest).is_some() || site && starts_with(rest, "www.")) {
            return Some((i, rest.len()));
        }
        // Depois de `:`, pode ser o resto de outro protocolo (`mailto:`).
        if apart
            && site
            && before != Some(':')
            && let Some(len) = bare_site_len(rest)
        {
            return Some((i, len));
        }
        before = Some(c);
    }
    None
}

/// Até onde vai o link, se `text` começa com um site sem o protocolo.
fn bare_site_len(text: &str) -> Option<usize> {
    let site = text.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '.').next()?;
    let site = site.trim_end_matches(['.', '-']);
    let after = &text[site.len()..];
    // Um e-mail, um nome de arquivo ou um trecho de código.
    if after.starts_with(['@', '_', '\\', '(', '=']) {
        return None;
    }
    let (name, ending) = site.rsplit_once('.')?;
    if name.split('.').any(str::is_empty) {
        return None;
    }
    let is_in = |list: &[&str], ending: &str| list.iter().any(|e| e.eq_ignore_ascii_case(ending));
    // `loja.com.ar`, `loja.co.za`: o país depois de uma destas não deixa dúvida.
    let second = name.rsplit_once('.').is_some_and(|(_, second)| {
        ending.len() == 2 && is_in(&["com", "co", "net", "org", "gov", "edu"], second)
    });
    let path = after.strip_prefix('/').is_some_and(|p| p.starts_with(char::is_alphanumeric));
    let known = is_in(SITE_ENDINGS, ending) || second || path && is_in(ENDINGS_WITH_PATH, ending);
    if !known {
        return None;
    }
    let port = after.strip_prefix(':').is_some_and(|p| p.starts_with(|c: char| c.is_ascii_digit()));
    Some(if port || after.starts_with(['/', '?', '#']) { text.len() } else { site.len() })
}

fn starts_with(text: &str, prefix: &str) -> bool {
    text.as_bytes().get(..prefix.len()).is_some_and(|t| t.eq_ignore_ascii_case(prefix.as_bytes()))
}

fn scheme_len(text: &str) -> Option<usize> {
    ["https://", "http://"].into_iter().find(|s| starts_with(text, s)).map(str::len)
}

/// O que nunca faz parte de um link. Os caracteres invisíveis e os que invertem a ordem do texto
/// entram aqui: dentro do endereço, só serviriam para disfarçá-lo.
fn ends_link(c: char) -> bool {
    c.is_whitespace()
        || c.is_control()
        || matches!(c, '<' | '>' | '"' | '`' | '“' | '”' | '«' | '»')
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}')
        || matches!(c, '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// Tira do fim a pontuação da frase. Um `)` só fica se abriu dentro do link, como nos da Wikipédia.
fn trim_end(link: &str) -> &str {
    let count = |c| link.matches(c).count();
    let mut round = (count('('), count(')'));
    let mut square = (count('['), count(']'));
    let mut curly = (count('{'), count('}'));
    for (i, last) in link.char_indices().rev() {
        let pair = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '’' | '…' | '*' => continue,
            ')' => &mut round,
            ']' => &mut square,
            '}' => &mut curly,
            _ => return &link[..i + last.len_utf8()],
        };
        let (open, close) = pair;
        if close <= open {
            return &link[..i + last.len_utf8()];
        }
        *close -= 1;
    }
    ""
}

/// O endereço que `written` abre e, se não for o que está escrito, o site dele.
fn parse(written: &str) -> Option<(String, Option<String>)> {
    let scheme = scheme_len(written);
    let url = match scheme {
        Some(_) => Url::parse(written),
        None => Url::parse(&format!("https://{written}")),
    }
    .ok()?;
    // `https://banco.com@outro.com` abre o outro.com: nunca vira link.
    if !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    // "www." só é um site com mais dois pedaços depois dele.
    let least = if starts_with(written, "www.") { 3 } else { 2 };
    if scheme.is_none() && !matches!(url.host()?, Host::Domain(d) if d.split('.').count() >= least)
    {
        return None;
    }
    let rest = &written[scheme.unwrap_or(0)..];
    let site = &rest[..rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len())];
    let port = url.port().map(|port| format!(":{port}")).unwrap_or_default();
    let real = format!("{}{port}", url.host_str()?);
    let default_port = [":80", ":443"].into_iter().find_map(|port| site.strip_suffix(port));
    let same =
        [Some(site), default_port].into_iter().flatten().any(|s| s.eq_ignore_ascii_case(&real));
    Some((url.into(), (!same).then_some(real)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O trecho de cada link de `text`, com o endereço que ele abre.
    fn found(text: &str) -> Vec<(&str, String)> {
        find(text).into_iter().map(|l| (&text[l.range], l.url)).collect()
    }

    fn written(text: &str) -> Vec<&str> {
        find(text).into_iter().map(|l| &text[l.range]).collect()
    }

    #[test]
    fn finds_links_anywhere_in_the_text() {
        assert_eq!(written("https://a.com/x é bom"), ["https://a.com/x"]);
        assert_eq!(
            written("olha só: http://a.com/x?y=1&z=2#fim agora"),
            ["http://a.com/x?y=1&z=2#fim"]
        );
        assert_eq!(
            written("é https://a.com\nhttps://b.com/ç e HTTPS://C.com"),
            ["https://a.com", "https://b.com/ç", "HTTPS://C.com"]
        );
        assert_eq!(
            written("http://192.168.0.1:3000/ e http://casa/"),
            ["http://192.168.0.1:3000/", "http://casa/"]
        );
        assert!(find("nada aqui, nem em http:// ou https://").is_empty());
    }

    #[test]
    fn www_without_the_protocol_opens_as_https() {
        assert_eq!(
            found("veja www.exemplo.com.br/x."),
            [("www.exemplo.com.br/x", "https://www.exemplo.com.br/x".to_owned())]
        );
        assert_eq!(written("(www.a.com)"), ["www.a.com"]);
        for text in ["www.", "www...", "www.exemplo", "www.com", "awww.que.fofo", "eu@www.a.com"] {
            assert!(find(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn a_site_without_the_protocol_opens_as_https() {
        assert_eq!(found("google.com"), [("google.com", "https://google.com/".to_owned())]);
        for site in [
            "Google.com",
            "globo.com.br",
            "x.com",
            "twitch.tv/alguem",
            "youtu.be/abc?t=1",
            "meu-site.dev:8080/x",
            "google.com?q=oi",
            "a.com#fim",
            "loja.com.ar",
            "loja.co.za",
            "wa.me/5511",
            "amzn.to/x",
            "docs.rs/url",
            "app.link/x",
        ] {
            assert_eq!(written(&format!("veja {site} agora")), [site]);
            assert_eq!(written(&format!("({site}).")), [site]);
            assert!(find(site)[0].real_site.is_none(), "{site}");
        }
        assert_eq!(written("google.com,youtube.com"), ["google.com"]);
        assert_eq!(written("google.com:entra lá"), ["google.com"]);
        assert_eq!(written("**google.com** e google.com..."), ["google.com", "google.com"]);
        // O segundo "о" é cirílico.
        assert!(find("go\u{43e}gle.com")[0].real_site.is_some());
    }

    #[test]
    fn a_dot_in_the_sentence_is_not_a_site() {
        for text in [
            "cheguei.vem logo",
            "ok.de boa",
            "fala.me",
            "entra no google.com.vou ver",
            "a.b.vi",
            "main.rs",
            "leia.me/",
            "foto.zip foto.zip/x",
            "app.link",
            "node.js/x",
            "versão 1.2.3 de 10.50",
            ".com",
            "a..com",
            "olha...google.com",
            "com",
            "eu@gmail.com",
            "joao.silva@gmail.com",
            "joao.com@gmail.com",
            "@google.com",
            "pasta/site.com",
            "C:\\site.com",
            "site.com\\pasta",
            "site.com_velho",
            "socket.io(x)",
            "site.com=1",
            "google.com:1@outro.com",
        ] {
            assert!(find(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn the_punctuation_of_the_sentence_stays_out() {
        for end in
            [".", ",", ";", ":", "!", "?", "...", "…", ")", "]", "}", "'", "’", "**", ").", "?!"]
        {
            assert_eq!(written(&format!("https://a.com/x{end}")), ["https://a.com/x"], "{end}");
        }
        for around in
            ["<https://a.com/x>", "\"https://a.com/x\"", "“https://a.com/x”", "`https://a.com/x`"]
        {
            assert_eq!(written(around), ["https://a.com/x"]);
        }
        // Aberto dentro do link, o parêntese é dele.
        assert_eq!(
            written("(https://pt.wikipedia.org/wiki/Rust_(linguagem))"),
            ["https://pt.wikipedia.org/wiki/Rust_(linguagem)"]
        );
        assert_eq!(
            written("https://a.com/[x] e https://a.com/{y}"),
            ["https://a.com/[x]", "https://a.com/{y}"]
        );
        assert_eq!(
            written("https://a.com/?q=oi. https://a.com/-"),
            ["https://a.com/?q=oi", "https://a.com/-"]
        );
    }

    #[test]
    fn other_protocols_are_plain_text() {
        for text in [
            "javascript:alert(1)",
            "file:///C:/Windows/System32/calc.exe",
            "file://www.a.com/x",
            "ftp://a.com ftp://www.a.com",
            "mailto:eu@a.com",
            "\\\\www.a.com\\pasta",
            "ms-settings:privacy",
            "xhttp://a.com",
            "http:/a.com https:a.com",
            "http://[a] http://a.com:99999",
        ] {
            assert!(find(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn an_address_that_hides_the_site_is_not_a_link() {
        for text in
            ["https://banco.com@outro.com", "https://banco.com:x@outro.com", "https://:x@a.com"]
        {
            assert!(find(text).is_empty(), "{text}");
        }
        // Os invisíveis e os que invertem o texto encerram o link.
        assert_eq!(written("https://a.com/x\u{202e}moc.b"), ["https://a.com/x"]);
        assert_eq!(written("https://a.com/x\u{200b}y"), ["https://a.com/x"]);
        assert_eq!(written("https://a.com/x\u{2066}y"), ["https://a.com/x"]);
    }

    #[test]
    fn says_when_the_site_is_not_the_one_written() {
        let disguised =
            |text: &str| find(text).into_iter().map(|l| l.real_site.is_some()).collect::<Vec<_>>();
        // O primeiro "а" é cirílico.
        let fake = find("https://\u{430}pple.com/x").remove(0);
        assert_eq!(fake.url, "https://xn--pple-43d.com/x");
        assert_eq!(fake.real_site.as_deref(), Some("xn--pple-43d.com"));
        assert_eq!(disguised("http://2130706433/ http://%61.com"), [true, true]);
        assert_eq!(disguised("https://a.com\\@b.com https:///a.com"), [false, true]);
        assert_eq!(
            disguised("https://A.com http://a.com:80 https://a.com:443/ https://a.com:81?x"),
            [false, false, false, false]
        );
        assert_eq!(
            disguised("www.a.com/ação https://a.com#x http://[::1]/"),
            [false, false, false]
        );
    }

    #[test]
    fn text_without_space_stops_neither_the_search_nor_the_app() {
        let long = format!("https://a.com/{}", ")".repeat(100_000));
        assert_eq!(written(&long), ["https://a.com/"]);
        assert_eq!(find(&"https://a@".repeat(20_000)).len(), 0);
        assert_eq!(find(&"www.a.com ".repeat(1_000)).len(), 1_000);
        assert_eq!(find(&"a.b".repeat(5_000)).len(), 0);
        assert_eq!(find(&"a,".repeat(5_000)).len(), 0);
    }
}
