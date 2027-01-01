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

/// Os links de `text`, na ordem em que aparecem.
pub fn find(text: &str) -> Vec<Link> {
    let mut links = Vec::new();
    let mut from = 0;
    while let Some(start) = next_start(text, from) {
        let run = &text[start..];
        let run = &run[..run.find(ends_link).unwrap_or(run.len())];
        from = start + run.len();
        let written = trim_end(run);
        links.extend(parse(written).map(|(url, real_site)| Link {
            range: start..start + written.len(),
            url,
            real_site,
        }));
    }
    links
}

/// O próximo lugar, a partir de `from`, em que um link pode começar.
fn next_start(text: &str, from: usize) -> Option<usize> {
    let mut before = text[..from].chars().next_back();
    for (i, c) in text[from..].char_indices() {
        let rest = &text[from + i..];
        // No meio de uma palavra ou de outro endereço (`ftp://www.`, `eu@www.`), não começa nada.
        let apart = before.is_none_or(|b| !b.is_alphanumeric());
        let site = before.is_none_or(|b| !matches!(b, '/' | '\\' | '.' | '@' | '-' | '_'));
        if apart && (scheme_len(rest).is_some() || site && starts_with(rest, "www.")) {
            return Some(from + i);
        }
        before = Some(c);
    }
    None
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
fn trim_end(mut link: &str) -> &str {
    let count = |c| link.matches(c).count();
    let mut round = (count('('), count(')'));
    let mut square = (count('['), count(']'));
    let mut curly = (count('{'), count('}'));
    while let Some(last) = link.chars().next_back() {
        let pair = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '’' | '…' | '*' => None,
            ')' => Some(&mut round),
            ']' => Some(&mut square),
            '}' => Some(&mut curly),
            _ => break,
        };
        if let Some((open, close)) = pair {
            if close <= open {
                break;
            }
            *close -= 1;
        }
        link = &link[..link.len() - last.len_utf8()];
    }
    link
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
    // Sem o protocolo, "www." só é um site com mais dois pedaços depois dele.
    if scheme.is_none() && !matches!(url.host()?, Host::Domain(d) if d.split('.').count() > 2) {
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
    }
}
