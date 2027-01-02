//! Clickable links in chat: URL detection, plain text -> `StyledText` (everything escaped except
//! the detected links), and opening a clicked link.

use std::rc::Rc;

use slint::StyledText;

use crate::app::MainPresenter;

/// Marks Slint's markdown interpolation slots; never let user text contain it.
const SLINT_PLACEHOLDER: char = '\u{e541}';
const NBSP: char = '\u{a0}';

/// A link found in plain text: byte range in the text and the address it opens.
#[derive(Debug, PartialEq, Eq)]
pub struct Link {
    pub start: usize,
    pub end: usize,
    pub href: String,
}

/// Find `http(s)://`, `www.` and `mumina://` links in `text`.
pub fn find_links(text: &str) -> Vec<Link> {
    const PREFIXES: [&str; 4] = ["https://", "http://", "mumina://", "www."];
    let mut links = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        let boundary = text[..i]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric() && c != '/' && c != '.' && c != '@');
        let prefix = PREFIXES.iter().find(|p| {
            rest.len() >= p.len()
                && rest.is_char_boundary(p.len())
                && rest[..p.len()].eq_ignore_ascii_case(p)
        });
        if let (true, Some(prefix)) = (boundary, prefix) {
            let len = link_len(rest);
            if len > prefix.len() {
                let raw = &rest[..len];
                let href = if prefix.eq_ignore_ascii_case("www.") {
                    format!("https://{raw}")
                } else {
                    raw.to_string()
                };
                links.push(Link {
                    start: i,
                    end: i + len,
                    href,
                });
                i += len;
                continue;
            }
        }
        i += rest.chars().next().map_or(1, char::len_utf8);
    }
    links
}

/// Length of the link starting at `s`: up to whitespace, minus trailing punctuation and closing
/// brackets that the link itself did not open.
fn link_len(s: &str) -> usize {
    let mut end = s
        .find(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"' | '`'))
        .unwrap_or(s.len());
    loop {
        let Some(last) = s[..end].chars().next_back() else {
            return 0;
        };
        let unbalanced =
            |open: char| s[..end].matches(open).count() < s[..end].matches(last).count();
        let trim = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '*' => true,
            ')' => unbalanced('('),
            ']' => unbalanced('['),
            '}' => unbalanced('{'),
            _ => false,
        };
        if !trim {
            return end;
        }
        end -= last.len_utf8();
    }
}

/// Backslash-escape every ASCII punctuation character, so markdown sees literal text.
fn push_escaped(out: &mut String, text: &str) {
    for c in text.chars() {
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        if c != SLINT_PLACEHOLDER {
            out.push(c);
        }
    }
}

/// Emphasize tags only in plain text, leaving email addresses and URL targets intact.
fn push_chat_text(out: &mut String, text: &str) {
    let mut pos = 0;
    for (i, _) in text.match_indices('@') {
        if text[..i]
            .chars()
            .next_back()
            .is_some_and(|c| !c.is_whitespace() && !"([{<".contains(c))
        {
            continue;
        }
        let name = &text[i + 1..];
        let len = name
            .find(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '-'))
            .unwrap_or(name.len());
        if len == 0 {
            continue;
        }
        push_escaped(out, &text[pos..i]);
        out.push_str("**");
        pos = i + 1 + len;
        push_escaped(out, &text[i..pos]);
        out.push_str("**");
    }
    push_escaped(out, &text[pos..]);
}

/// CommonMark for `text` that renders it verbatim (line breaks and indentation included) with
/// every detected link clickable.
pub fn to_markdown(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            out.push('\n');
        }
        let line = line.strip_suffix('\r').unwrap_or(line);
        // Leading blanks would start a code block or be dropped: keep them as no-break spaces.
        let body = line.trim_start_matches([' ', '\t']);
        for _ in 0..line.len() - body.len() {
            out.push(NBSP);
        }
        if body.is_empty() && line.is_empty() {
            // An empty line would end the paragraph and vanish.
            out.push(NBSP);
            continue;
        }
        let mut pos = 0;
        for link in find_links(body) {
            push_chat_text(&mut out, &body[pos..link.start]);
            out.push('[');
            push_escaped(&mut out, &body[link.start..link.end]);
            out.push_str("](<");
            push_escaped(&mut out, &link.href);
            out.push_str(">)");
            pos = link.end;
        }
        push_chat_text(&mut out, &body[pos..]);
    }
    out
}

/// A chat body as styled text with clickable links (plain text if anything goes wrong).
pub fn styled(text: &str) -> StyledText {
    if !text.contains(['@', '.', '/', '\n']) {
        return StyledText::from_plain_text(text);
    }
    StyledText::from_markdown(&to_markdown(text)).unwrap_or_else(|e| {
        tracing::debug!("chat text kept plain: {e}");
        StyledText::from_plain_text(text)
    })
}

/// Open a clicked chat link: web links in the browser, `mumina://` invites in the Connect dialog.
pub fn open(app: &Rc<MainPresenter>, href: &str) {
    if href.chars().any(|c| c.is_ascii_control()) {
        tracing::warn!("ignoring a link with control characters");
        return;
    }
    let lower = href.to_ascii_lowercase();
    if lower.starts_with("mumina://") {
        crate::connect::open_with_address(app, href);
    } else if lower.starts_with("https://") || lower.starts_with("http://") {
        if let Err(e) = open_in_browser(href) {
            app.store()
                .set_error_text(format!("Could not open the link: {e}").into());
        }
    } else {
        tracing::warn!("ignoring a link with an unsupported scheme");
    }
}

#[cfg(target_os = "android")]
fn open_in_browser(url: &str) -> std::io::Result<()> {
    crate::android::open_url(url)
}

#[cfg(not(target_os = "android"))]
fn open_in_browser(url: &str) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    let mut cmd = {
        // ShellExecute through url.dll: no `cmd /c start`, so `&` in the URL stays literal.
        let mut c = std::process::Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler").arg(url);
        c
    };
    #[cfg(not(target_os = "windows"))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    };
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hrefs(text: &str) -> Vec<String> {
        find_links(text).into_iter().map(|l| l.href).collect()
    }

    #[test]
    fn finds_links_and_trims_trailing_punctuation() {
        assert_eq!(
            hrefs("see https://example.com/a?b=1&c=2, then (www.rust-lang.org)."),
            ["https://example.com/a?b=1&c=2", "https://www.rust-lang.org"]
        );
        assert_eq!(
            hrefs("wiki: https://en.wikipedia.org/wiki/Rust_(language)!"),
            ["https://en.wikipedia.org/wiki/Rust_(language)"]
        );
        assert_eq!(
            hrefs("join mumina://voice.example:7777?fp=ab"),
            ["mumina://voice.example:7777?fp=ab"]
        );
        assert!(hrefs("no links here, just https:// and foo.www.bar").is_empty());
        assert_eq!(hrefs("HTTPS://X.Y"), ["HTTPS://X.Y"]);
    }

    #[test]
    fn tags_preserve_addresses_and_link_targets() {
        let md = to_markdown("@Nina_2 mail@host https://example.com/@user");
        assert!(md.starts_with(r"**\@Nina\_2** mail\@host"));
        assert_eq!(md.matches("**").count(), 2);
        assert!(StyledText::from_markdown(&md).is_ok());
    }

    #[test]
    fn markdown_keeps_text_literal() {
        let md = to_markdown("# not a heading\n\n  *x* <b>&amp;</b> 1. [a](b)");
        assert_eq!(
            md,
            "\\# not a heading\n\u{a0}\n\u{a0}\u{a0}\\*x\\* \\<b\\>\\&amp\\;\\<\\/b\\> 1\\. \\[a\\]\\(b\\)"
        );
        assert!(StyledText::from_markdown(&md).is_ok());
    }

    #[test]
    fn links_become_markdown_links() {
        assert_eq!(
            to_markdown("go https://a.b/c_d"),
            "go [https\\:\\/\\/a\\.b\\/c\\_d](<https\\:\\/\\/a\\.b\\/c\\_d>)"
        );
    }

    #[test]
    fn hostile_text_still_parses() {
        for text in [
            "```\ncode\n```",
            "> quote\n---\n===",
            "| a | b |\n|---|---|",
            "\u{e541} placeholder",
            "    indented\n\ttab",
            "trailing \\",
            "www.x.y)](<evil>)",
            "\r\nwindows\r\n",
        ] {
            assert!(
                StyledText::from_markdown(&to_markdown(text)).is_ok(),
                "{text:?}"
            );
        }
    }

    #[test]
    fn escaped_lines_render_exactly_as_typed() {
        for text in [
            "hello",
            r"# *x* _y_ ~~z~~ `c` <b>&amp;</b> 1. [a](b) \\ {} | --- ===",
            "a.b/c? 50% \u{1F3A8} \u{fc}n\u{ef}c\u{f6}d\u{e9}",
        ] {
            assert_eq!(styled(text), StyledText::from_plain_text(text), "{text:?}");
        }
    }
}
