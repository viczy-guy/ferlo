//! The bot's answer, from its Markdown to lines the island draws as text: a
//! link only to a site that is yours, whatever a card's text had it write.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::seen::host_of;

const MAX_LINES: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// An item of a list.
    pub item: bool,
    pub pieces: Vec<Piece>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    pub text: String,
    pub strong: bool,
    pub code: bool,
    pub url: Option<String>,
}

/// The card or page you asked it to open (21/12): the line `OPEN: <address>`
/// it ends with, an address of one of `sites`; and its text without that line.
pub fn take_open(text: &str, sites: &BTreeSet<String>) -> (String, Option<String>) {
    let mut open = None;
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            let Some(rest) = line.trim().strip_prefix("OPEN:") else {
                return true;
            };
            // As it may write it: bare, <in brackets>, or a [Markdown](link).
            let rest = rest.trim();
            let url = rest
                .split_once("](")
                .map_or(rest, |(_, link)| link.strip_suffix(')').unwrap_or(link))
                .trim_start_matches('<')
                .trim_end_matches('>');
            // The last one is what it settled on.
            if is_page(url, sites) {
                open = Some(url.to_owned());
            }
            false
        })
        .collect();
    (kept.join("\n"), open)
}

/// An https page of one of `sites`, with nothing odd in it.
pub fn is_page(url: &str, sites: &BTreeSet<String>) -> bool {
    url.starts_with("https://")
        && url.len() <= 2_000
        && url.bytes().all(|b| {
            b.is_ascii_graphic() && !matches!(b, b'"' | b'\'' | b'\\' | b'<' | b'>' | b'`')
        })
        && host_of(url).is_some_and(|host| sites.contains(host))
}

/// Its lines: a heading in bold, a list's items, a code block's lines as
/// code (its fences gone), a table's rows with their cells side by side
/// (its rule gone, its first row in bold).
pub fn read_answer(text: &str, sites: &BTreeSet<String>) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    let mut fence: Option<usize> = None;
    // A table's rows so far: its rule is only the line after its first.
    let mut rows = 0;
    for raw in text.lines() {
        if out.len() >= MAX_LINES {
            break;
        }
        let line = raw.trim();
        if line.starts_with("```") {
            fence = match fence {
                Some(_) => None,
                None => Some(raw.len() - raw.trim_start().len()),
            };
            continue;
        }
        if let Some(indent) = fence {
            // The block's own indent off, as in a list item; the rest kept.
            let code = raw
                .char_indices()
                .find(|&(at, c)| at >= indent || !c.is_whitespace())
                .map_or("", |(at, _)| &raw[at..])
                .trim_end();
            if !code.is_empty() {
                out.push(Line {
                    item: false,
                    pieces: vec![Piece {
                        text: code.to_owned(),
                        code: true,
                        ..Piece::default()
                    }],
                });
            }
            continue;
        }
        let before = std::mem::take(&mut rows);
        if line.is_empty() {
            continue;
        }
        if let Some(cells) = row(line) {
            rows = before + 1;
            let rule = cells.iter().all(|cell| {
                cell.contains('-') && cell.chars().all(|c| matches!(c, '-' | ':' | ' '))
            });
            if rule && before == 1 {
                continue;
            }
            let mut said: Vec<Piece> = Vec::new();
            for cell in cells.iter().filter(|cell| !cell.is_empty()) {
                if !said.is_empty() {
                    said.push(Piece {
                        text: " · ".into(),
                        ..Piece::default()
                    });
                }
                said.extend(pieces(cell, sites));
            }
            push(&mut out, false, said, before == 0);
            continue;
        }
        let heading = line.starts_with('#');
        let line = line.trim_start_matches('#').trim_start();
        let (item, rest) = match ["- ", "* ", "• "].iter().find_map(|m| line.strip_prefix(m)) {
            Some(rest) => (true, rest),
            None => (false, line),
        };
        push(&mut out, item, pieces(rest.trim(), sites), heading);
    }
    out
}

fn push(out: &mut Vec<Line>, item: bool, mut pieces: Vec<Piece>, strong: bool) {
    if pieces.is_empty() {
        return;
    }
    if strong {
        pieces.iter_mut().for_each(|piece| piece.strong = true);
    }
    out.push(Line { item, pieces });
}

/// A table's row, `| a | b |`: its cells, trimmed.
fn row(line: &str) -> Option<Vec<&str>> {
    let inner = line.strip_prefix('|')?.strip_suffix('|')?;
    Some(inner.split('|').map(str::trim).collect())
}

fn pieces(line: &str, sites: &BTreeSet<String>) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    let mut plain = String::new();
    let mut strong = false;
    let mut rest = line;
    let flush = |out: &mut Vec<Piece>, plain: &mut String, strong: bool| {
        if !plain.is_empty() {
            out.push(Piece {
                text: std::mem::take(plain),
                strong,
                ..Piece::default()
            });
        }
    };
    while let Some(next) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("**") {
            // A pair only: a lone one is text.
            if strong || near(after, 2_000).contains("**") {
                flush(&mut out, &mut plain, strong);
                strong = !strong;
                rest = after;
                continue;
            }
        }
        if let Some((code, after)) = rest
            .strip_prefix('`')
            .and_then(|r| near(r, 2_000).find('`').map(|at| (&r[..at], &r[at + 1..])))
        {
            if !code.is_empty() {
                flush(&mut out, &mut plain, strong);
                out.push(Piece {
                    text: code.to_owned(),
                    strong,
                    code: true,
                    url: None,
                });
                rest = after;
                continue;
            }
        }
        if let Some((label, url, after)) = link(rest) {
            flush(&mut out, &mut plain, strong);
            let label = label.replace("**", "").replace('`', "");
            let yours = is_page(url, sites);
            out.push(Piece {
                text: if label.is_empty() {
                    url.to_owned()
                } else {
                    label
                },
                strong,
                code: false,
                url: yours.then(|| url.to_owned()),
            });
            rest = after;
            continue;
        }
        plain.push(next);
        rest = &rest[next.len_utf8()..];
    }
    flush(&mut out, &mut plain, strong);
    out
}

/// About the first `max` bytes of `text`: a search never reads past them,
/// so a run of marks never reads the rest again for each one.
fn near(text: &str, max: usize) -> &str {
    let mut at = max.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    &text[..at]
}

/// `[label](url)` at the start of `text`, and what comes after it. The
/// label is looked for nearby only: a run of `[` never reads the rest again
/// for each one.
fn link(text: &str) -> Option<(&str, &str, &str)> {
    let text = text.strip_prefix('[')?;
    let at = near(text, 500).find("](")?;
    let (label, rest) = (&text[..at], &text[at + 2..]);
    let (url, after) = rest.split_at(link_end(rest)?);
    (!label.contains('[') && !url.contains(char::is_whitespace)).then_some((
        label,
        url,
        &after[1..],
    ))
}

/// The `)` that ends a link: a search's address has pairs of its own, as in
/// `currentUser()`. With one left open, the first there is. It reads only so
/// far: a hostile comment is thousands of these, each left open.
pub(crate) fn link_end(rest: &str) -> Option<usize> {
    let mut open = 0;
    for (at, c) in rest.char_indices().take(8_000) {
        match c {
            ')' if open == 0 => return Some(at),
            ')' => open -= 1,
            '(' => open += 1,
            _ if c.is_whitespace() => break,
            _ => {}
        }
    }
    near(rest, 8_000).find(')')
}
