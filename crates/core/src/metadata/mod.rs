//! What the stores say about a game: description, pictures, trailers and
//! reviews. This module only turns their answers into our own types; the
//! launcher does the downloading.

pub mod epic;
pub mod steam;
pub mod steamgriddb;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Details {
    /// The game's id in Steam's store, when it has one there.
    pub steam_appid: Option<String>,
    pub description: String,
    pub developers: Vec<String>,
    pub genres: Vec<String>,
    /// As the store writes it, for example "18 Apr, 2011".
    pub released: Option<String>,
    pub trailers: Vec<Trailer>,
    pub photos: Vec<Photo>,
    /// What the store says the game needs, as plain text (for Phase 6).
    pub minimum: Option<String>,
    pub recommended: Option<String>,
    /// Only software genres, like OBS Studio: not a game.
    pub software: bool,
    pub art: ArtLinks,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Trailer {
    pub name: String,
    pub thumbnail: String,
    /// An HLS stream, which WebView2 plays by itself.
    pub stream: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Photo {
    pub thumbnail: String,
    pub full: String,
}

/// Where artwork can be downloaded, best first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ArtLinks {
    pub cover: Vec<String>,
    pub wide: Vec<String>,
    pub hero: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Reviews {
    /// Steam's own words, like "Very Positive".
    pub summary: String,
    pub positive: u32,
    pub total: u32,
    pub items: Vec<Review>,
}

/// One review. Who wrote it is left out on purpose.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Review {
    pub recommended: bool,
    pub text: String,
    pub hours: u32,
}

/// Turns a store's HTML into plain text. The interface never shows HTML from
/// the internet.
pub fn plain_text(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        text.push_str(&rest[..start]);
        let tag = &rest[start..];
        let Some(end) = tag.find('>') else {
            rest = "";
            break;
        };
        let name = tag[1..end].trim_start_matches('/').to_ascii_lowercase();
        if ["br", "li", "p", "ul", "h1", "h2"]
            .iter()
            .any(|block| name == *block || name.starts_with(&format!("{block} ")))
        {
            text.push('\n');
        }
        rest = &tag[end + 1..];
    }
    text.push_str(rest);
    tidy(&entities(&text))
}

/// Removes Steam's review markup, like `[b]` and `[url=…]`.
pub fn without_markup(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('[') {
        plain.push_str(&rest[..start]);
        let tag = &rest[start..];
        match tag.find(']') {
            Some(end) if is_markup(&tag[1..end]) => rest = &tag[end + 1..],
            _ => {
                plain.push('[');
                rest = &tag[1..];
            }
        }
    }
    plain.push_str(rest);
    tidy(&plain)
}

fn is_markup(tag: &str) -> bool {
    let name = tag
        .trim_start_matches('/')
        .split(['=', ' '])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    matches!(
        name.as_str(),
        "b" | "i"
            | "u"
            | "s"
            | "h1"
            | "h2"
            | "h3"
            | "hr"
            | "url"
            | "list"
            | "olist"
            | "*"
            | "quote"
            | "code"
            | "table"
            | "tr"
            | "td"
            | "th"
            | "spoiler"
            | "strike"
            | "noparse"
    )
}

/// At most one empty line in a row, and no spaces at the ends of lines.
fn tidy(text: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    for line in text.lines().map(str::trim) {
        if !(line.is_empty() && lines.last().is_none_or(|last| last.is_empty())) {
            lines.push(line);
        }
    }
    lines.join("\n").trim().to_owned()
}

fn entities(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        plain.push_str(&rest[..start]);
        let tail = &rest[start..];
        let decoded = tail
            .char_indices()
            .take(12)
            .find(|&(_, c)| c == ';')
            .and_then(|(end, _)| Some((entity(&tail[1..end])?, end)));
        match decoded {
            Some((c, end)) => {
                plain.push(c);
                rest = &tail[end + 1..];
            }
            None => {
                plain.push('&');
                rest = &tail[1..];
            }
        }
    }
    plain.push_str(rest);
    plain
}

fn entity(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => number.parse().ok()?,
        };
        return char::from_u32(code);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "reg" => '®',
        "trade" => '™',
        "copy" => '©',
        "ndash" => '–',
        "mdash" => '—',
        "hellip" => '…',
        "rsquo" => '’',
        "lsquo" => '‘',
        "rdquo" => '”',
        "ldquo" => '“',
        _ => return None,
    })
}

/// Cuts text at a word, for reviews that go on for pages.
pub fn shorten(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    let cut: String = text.chars().take(limit).collect();
    let end = cut.rfind(char::is_whitespace).unwrap_or(cut.len());
    format!("{}…", cut[..end].trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_becomes_plain_text() {
        assert_eq!(
            plain_text(
                "<strong>Minimum:</strong><br><ul class=\"bb_ul\"><li><strong>OS:</strong> Windows 7<br></li><li>Memory: 2&nbsp;GB &amp; more</li></ul>"
            ),
            "Minimum:\n\nOS: Windows 7\n\nMemory: 2 GB & more"
        );
        assert_eq!(
            plain_text("Rock &#39;n&#x27; roll & more <b"),
            "Rock 'n' roll & more"
        );
        assert_eq!(plain_text("<script>alert(1)</script>"), "alert(1)");
    }

    #[test]
    fn review_markup_is_removed_but_brackets_stay() {
        assert_eq!(
            without_markup("[h1]Great[/h1]\n\n\n\n[b]10[/b]/10 [sic] [url=http://x.y]link[/url] ["),
            "Great\n\n10/10 [sic] link ["
        );
    }

    #[test]
    fn long_text_is_cut_at_a_word() {
        assert_eq!(shorten("one two three", 9), "one two…");
        assert_eq!(shorten("ゲーム", 9), "ゲーム");
    }
}
