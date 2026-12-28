//! The JiraBot's alerts (21/12): a credential Ferlo saw, here and with no
//! AI, in a card, a comment or a page that passed through it, the panel's
//! and what the bot read while answering. Only where and what kind, never
//! the value. They live in memory, as the rest of your Jira. The panel shows
//! every card and page with each value masked, whether you changed it or not.

use serde::Serialize;

use super::doc::{Block, Doc, Edit};
use super::words::{Line, Piece};
use crate::notes::secrets::{self, Kind, Secret, MASK};
use crate::requests::cap;

/// Alerts kept, the oldest you said you changed forgotten first.
pub const MAX_ALERTS: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Alert {
    /// One per place and kind: its address and the kind.
    pub id: String,
    pub title: String,
    pub url: String,
    /// A card's key; none for a page.
    pub key: Option<String>,
    pub page: bool,
    /// Who wrote the comment it is in; else the card's project or the
    /// page's space, empty when unknown. The island words it.
    #[serde(rename = "where")]
    pub place: String,
    pub kind: Kind,
    pub critical: bool,
    /// Its line in the description or page, from 0, as Edição shows it: the
    /// blocks' Markdown one after the other. None in a comment.
    pub line: Option<usize>,
    /// You said you changed it where it came from.
    pub done: bool,
    /// The version of the card or page it was found in: another one may
    /// hold a new value.
    #[serde(skip)]
    stamp: Option<String>,
}

/// A line's words, as drawn.
fn words(line: &Line) -> String {
    line.pieces.iter().map(|p| p.text.as_str()).collect()
}

/// Each kind of credential in `doc` once: in its description or text, by
/// line; else in anything else it shows, its title and details first, then
/// a comment, by who wrote it. Nothing for one without a title.
pub fn found(doc: &Doc) -> Vec<Alert> {
    if doc.title.is_empty() {
        return Vec::new();
    }
    let page = doc.kind == super::doc::DocKind::Page;
    let title = secrets::mask(&doc.title);
    let alert = |secret: &Secret, place: &str, line: Option<usize>| Alert {
        id: format!("{} {:?}", doc.url, secret.kind),
        title: title.clone(),
        url: doc.url.clone(),
        key: (!page).then(|| doc.key.clone()),
        page,
        place: secrets::mask(place),
        kind: secret.kind,
        critical: secret.critical,
        line,
        done: false,
        stamp: doc.stamp.as_deref().map(|s| cap(s, 60)),
    };
    let body: Vec<&str> = doc.blocks.iter().map(|b| b.text.as_str()).collect();
    let place = doc.place.as_deref().unwrap_or_default();
    let mut out: Vec<Alert> = secrets::every(&body.join("\n"))
        .iter()
        .map(|s| alert(s, place, Some(s.line)))
        .collect();
    let pieces = doc
        .blocks
        .iter()
        .flat_map(|b| &b.lines)
        .chain(doc.comments.iter().flat_map(|n| &n.lines))
        .flat_map(|l| &l.pieces);
    let others = std::iter::once(&doc.title)
        .chain(doc.fields.iter().flat_map(|(name, value)| [name, value]))
        .chain(&doc.status)
        .chain(&doc.place)
        .chain(doc.blocks.iter().filter_map(|b| b.label.as_ref()))
        .chain(pieces.filter_map(|p| p.url.as_ref()))
        .chain(doc.comments.iter().flat_map(|n| [&n.who, &n.at]));
    let said = super::doc::all_said(doc);
    for text in others.chain(&said) {
        for secret in secrets::every(text) {
            if !out.iter().any(|a| a.kind == secret.kind) {
                out.push(alert(&secret, place, None));
            }
        }
    }
    for note in &doc.comments {
        let text: Vec<String> = note.lines.iter().map(words).collect();
        for secret in secrets::every(&text.join("\n")) {
            if !out.iter().any(|a| a.kind == secret.kind) {
                out.push(alert(&secret, &note.who, None));
            }
        }
    }
    out
}

/// `found` taken into `all`: one per place and kind, one seen again with
/// whether you changed it kept. True when the list changed.
pub fn merge(all: &mut Vec<Alert>, found: Vec<Alert>) -> bool {
    let mut changed = false;
    for alert in found {
        match all.iter_mut().find(|a| a.id == alert.id) {
            Some(was) => {
                // Another version, or somewhere else than the one you
                // changed: a new value may be there.
                let again = alert.stamp.is_some() && alert.stamp != was.stamp;
                let now = Alert {
                    done: was.done && !again && was.line == alert.line && was.place == alert.place,
                    stamp: alert.stamp.clone().or_else(|| was.stamp.clone()),
                    ..alert
                };
                if *was != now {
                    *was = now;
                    changed = true;
                }
            }
            None => {
                all.push(alert);
                changed = true;
            }
        }
    }
    while all.len() > MAX_ALERTS {
        let at = all.iter().position(|a| a.done).unwrap_or(0);
        all.remove(at);
    }
    changed
}

/// You said you changed it (`done`), or put it back on the list. True when it changed.
pub fn set_done(all: &mut [Alert], id: &str, done: bool) -> bool {
    match all.iter_mut().find(|a| a.id == id) {
        Some(alert) if alert.done != done => {
            alert.done = done;
            true
        }
        _ => false,
    }
}

/// The card or page at `url` has a credential not changed yet.
pub fn is_open(all: &[Alert], url: &str) -> bool {
    all.iter().any(|a| !a.done && a.url == url)
}

/// `doc` as the panel shows it, always: each value as [`MASK`], what names
/// it kept, in every text it has. A private key's lines are followed from
/// one block to the next.
pub fn masked(doc: &Doc) -> Doc {
    let mut out = doc.clone();
    out.title = secrets::mask(&doc.title);
    out.status = doc.status.as_deref().map(secrets::mask);
    out.place = doc.place.as_deref().map(secrets::mask);
    for (name, value) in &mut out.fields {
        *name = secrets::mask(name);
        *value = secrets::mask(value);
    }
    mask_blocks(&mut out.blocks);
    for note in &mut out.comments {
        note.who = secrets::mask(&note.who);
        note.at = secrets::mask(&note.at);
        mask_lines(&mut note.lines.iter_mut().collect::<Vec<_>>());
    }
    out
}

/// A change of the JiraBot's as its card shows it: what it reads of the
/// card and what it writes, masked; what goes to Jira stays as it is.
pub fn masked_change(mut change: super::Change) -> super::Change {
    change.key = secrets::mask(&change.key);
    change.title = secrets::mask(&change.title);
    change.text = change.text.as_deref().map(secrets::mask);
    for row in &mut change.rows {
        row.before = row.before.as_deref().map(|v| mask_value(&row.name, v));
        row.after = mask_value(&row.name, &row.after);
        row.name = secrets::mask(&row.name);
    }
    change
}

/// A row's value masked as it reads after its label: a value under
/// `password` or `token` is one too.
fn mask_value(name: &str, value: &str) -> String {
    let label = format!("{name}: ");
    secrets::mask(&format!("{label}{value}"))
        .strip_prefix(&label)
        .map_or_else(|| secrets::mask(value), str::to_owned)
}

/// An edit as the panel shows it: the same, in its title, its lines and
/// the text it would make.
pub fn masked_edit(mut edit: Edit) -> Edit {
    edit.title = edit.title.as_deref().map(secrets::mask);
    mask_blocks(&mut edit.blocks);
    mask_together(edit.diff.iter_mut().map(|l| &mut l.text));
    edit
}

/// Whether the panel may change `doc` into what it sent back: never while
/// its title or text holds a credential, "Já troquei" or not (the panel
/// showed them masked, and a mask cannot say which value it stood for), nor
/// with a mask in what came back. Its comments are not what an edit changes.
pub fn editable(doc: &Doc, title: &str, texts: &[String]) -> bool {
    let shown = masked(doc);
    !title.contains(MASK)
        && !texts.iter().any(|t| t.contains(MASK))
        && shown.title == doc.title
        && shown.blocks == doc.blocks
        && super::doc::all_said(doc)
            .iter()
            .all(|t| secrets::every(t).is_empty())
}

fn mask_blocks(blocks: &mut [Block]) {
    let mut lines: Vec<&mut Line> = blocks.iter_mut().flat_map(|b| &mut b.lines).collect();
    mask_lines(&mut lines);
    // The Markdown too, line for line: it is what the panel compares.
    mask_together(blocks.iter_mut().map(|b| &mut b.text));
    for block in blocks.iter_mut() {
        block.label = block.label.as_deref().map(secrets::mask);
    }
    // A table's cells as one, as its Markdown: a key across rows is followed.
    mask_together(blocks.iter_mut().flat_map(|b| b.rows.iter_mut().flatten()));
}

/// Texts masked as one, line for line: a private key's lines are followed
/// from one to the next.
pub fn mask_together<'a>(texts: impl IntoIterator<Item = &'a mut String>) {
    let mut texts: Vec<&mut String> = texts.into_iter().collect();
    let all: Vec<&str> = texts.iter().map(|t| t.as_str()).collect();
    let all = secrets::mask(&all.join("\n"));
    let mut lines = all.split('\n');
    for text in &mut texts {
        let n = text.split('\n').count();
        **text = lines.by_ref().take(n).collect::<Vec<_>>().join("\n");
    }
}

fn mask_lines(lines: &mut [&mut Line]) {
    let texts: Vec<String> = lines.iter().map(|l| words(l)).collect();
    let hidden = secrets::hidden(texts.iter().map(String::as_str));
    for (line, ranges) in lines.iter_mut().zip(hidden) {
        if !ranges.is_empty() {
            line.pieces = mask_pieces(&line.pieces, &ranges);
        }
        // A link to a credential: no link.
        for piece in &mut line.pieces {
            piece.url = piece.url.take().filter(|u| secrets::mask(u) == *u);
        }
    }
}

/// The pieces with each range, in the bytes of their words together, as one
/// piece of [`MASK`] where it starts: a value split across pieces (`password:`
/// then the value as code) is hidden whole.
fn mask_pieces(pieces: &[Piece], ranges: &[(usize, usize)]) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut at = 0;
    for piece in pieces {
        let (from, to) = (at, at + piece.text.len());
        at = to;
        let mut kept = from;
        for &(start, end) in ranges {
            if end <= kept || start >= to {
                continue;
            }
            if start > kept {
                out.push(Piece {
                    text: piece.text[kept - from..start - from].to_owned(),
                    ..piece.clone()
                });
            }
            if start >= from {
                out.push(Piece {
                    text: MASK.into(),
                    ..Piece::default()
                });
            }
            kept = end.min(to);
        }
        if kept < to {
            out.push(Piece {
                text: piece.text[kept - from..].to_owned(),
                ..piece.clone()
            });
        }
    }
    out
}

#[cfg(test)]
mod tests;
