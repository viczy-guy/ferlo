//! A card's or a page's text as the newer connector gives it whole: HTML
//! (22/12). Read block by block; what you did not touch goes back byte for
//! byte, a block you changed goes from its Markdown, and inside it only the
//! paragraphs whose words changed. A block Markdown cannot say whole (a
//! picture, a macro, a mention, a date) is shown and never changed.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{json, Value};

use super::{
    block, children, clean, common, content, md_nodes, words, Block, BlockKind, Refused, Span,
    Words, BREAK, MAX_BLOCK,
};

mod patch;

pub(super) use patch::{all_said, blocks, edit, fit, without_ids};

/// HTML longer than this is not read.
const MAX_HTML: usize = 4 << 20;
/// Deeper than this it is not read: it is never walked.
const MAX_HTML_DEPTH: usize = 64;
/// Each run of text carries its marks, a link's address with them: with
/// more than this in all, it is not read.
const MAX_MARKS: usize = 64 << 20;

/// A piece of HTML, able to give back what it was read from, byte for byte.
enum El {
    /// As it came, and as it reads; `false`: with an entity not known here.
    Text(String, String, bool),
    Tag(Tag),
}

struct Tag {
    name: String,
    attrs: Vec<(String, String)>,
    /// `<p data-local-id="…">` and `</p>` as they came; the last empty for one alone.
    open: String,
    close: String,
    kids: Vec<El>,
}

impl El {
    fn raw(&self, out: &mut String) {
        match self {
            Self::Text(raw, ..) => out.push_str(raw),
            Self::Tag(tag) => tag.raw(out),
        }
    }

    fn blank(&self) -> bool {
        matches!(self, Self::Text(_, text, true) if text.chars().all(|c| c.is_ascii_whitespace()))
    }

    /// Part of a line, not a block of its own.
    fn inline(&self) -> bool {
        const INLINE: [&str; 20] = [
            "strong", "b", "em", "i", "u", "s", "del", "ins", "code", "a", "br", "span", "time",
            "sub", "sup", "mark", "small", "input", "label", "font",
        ];
        match self {
            Self::Text(..) => true,
            Self::Tag(tag) => INLINE.contains(&tag.name.as_str()),
        }
    }
}

impl Tag {
    fn attr(&self, name: &str) -> &str {
        self.attrs
            .iter()
            .find(|(n, _)| n == name)
            .map_or("", |(_, v)| v)
    }

    fn raw(&self, out: &mut String) {
        out.push_str(&self.open);
        for kid in &self.kids {
            kid.raw(out);
        }
        out.push_str(&self.close);
    }

    fn tags(&self) -> impl Iterator<Item = &Tag> {
        self.kids.iter().filter_map(|k| match k {
            El::Tag(tag) => Some(tag),
            El::Text(..) => None,
        })
    }
}

/// Where the tag that starts `text` ends, past any `>` in quotes.
fn tag_end(text: &str) -> Option<usize> {
    let mut quote = None;
    for (at, b) in text.bytes().enumerate() {
        match (quote, b) {
            (Some(q), _) if q == b => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') => quote = Some(b),
            (None, b'>') => return Some(at),
            _ => {}
        }
    }
    None
}

fn read_attrs(text: &str) -> Option<Vec<(String, String)>> {
    let mut out = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let end = rest
            .find(|c: char| c == '=' || c.is_ascii_whitespace())
            .unwrap_or(rest.len());
        let name = rest[..end].to_ascii_lowercase();
        rest = rest[end..].trim_start();
        let mut value = String::new();
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            let (inner, after) = after[1..].split_once(quote)?;
            value = unescape(inner).0;
            rest = after.trim_start();
        }
        if name.is_empty() {
            return None;
        }
        out.push((name, value));
    }
    Some(out)
}

/// The whole of it, or `None` when it is not balanced or not read here.
fn parse(html: &str) -> Option<Vec<El>> {
    if html.len() > MAX_HTML {
        return None;
    }
    let mut open: Vec<Tag> = Vec::new();
    let mut top = Vec::new();
    let mut rest = html;
    while !rest.is_empty() {
        let done = if rest.starts_with('<') {
            let end = tag_end(rest)?;
            let raw = &rest[..=end];
            let inner = &raw[1..end];
            rest = &rest[end + 1..];
            if let Some(name) = inner.strip_prefix('/') {
                let mut tag = open.pop()?;
                if tag.name != name.trim().to_ascii_lowercase() {
                    return None;
                }
                tag.close = raw.to_owned();
                tag
            } else {
                let (inner, alone) = inner
                    .strip_suffix('/')
                    .map_or((inner, false), |i| (i, true));
                let (name, attrs) = inner
                    .split_once(|c: char| c.is_ascii_whitespace())
                    .unwrap_or((inner, ""));
                let name = name.to_ascii_lowercase();
                // A comment, a declaration: not read here.
                if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
                    return None;
                }
                let alone = alone || matches!(name.as_str(), "br" | "hr" | "img" | "input");
                let tag = Tag {
                    name,
                    attrs: read_attrs(attrs)?,
                    open: raw.to_owned(),
                    close: String::new(),
                    kids: Vec::new(),
                };
                if !alone {
                    if open.len() >= MAX_HTML_DEPTH {
                        return None;
                    }
                    open.push(tag);
                    continue;
                }
                tag
            }
        } else {
            let end = rest.find('<').unwrap_or(rest.len());
            let raw = &rest[..end];
            rest = &rest[end..];
            let (text, known) = unescape(raw);
            let text = El::Text(raw.to_owned(), text, known);
            open.last_mut().map_or(&mut top, |t| &mut t.kids).push(text);
            continue;
        };
        open.last_mut()
            .map_or(&mut top, |t| &mut t.kids)
            .push(El::Tag(done));
    }
    open.is_empty().then_some(top)
}

/// Text as it reads; `false` with an entity not known here, left as it is.
fn unescape(text: &str) -> (String, bool) {
    let mut out = String::new();
    let (mut rest, mut known) = (text, true);
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        // The longest known here is "#x10ffff;".
        let end = rest.bytes().take(12).position(|b| b == b';');
        let found = end.and_then(|end| {
            let (name, after) = (&rest[..end], &rest[end + 1..]);
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => '\u{a0}',
                _ => {
                    let code = name.strip_prefix('#')?;
                    let n = match code.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => code.parse().ok()?,
                    };
                    char::from_u32(n)?
                }
            };
            Some((c, after))
        });
        match found {
            Some((c, after)) => {
                out.push(c);
                rest = after;
            }
            None => {
                out.push('&');
                known = false;
            }
        }
    }
    out.push_str(rest);
    (out, known)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// What the marks of all its runs of text weigh, about.
fn marks_in(kids: &[El], around: usize) -> usize {
    kids.iter().fold(0, |all, kid| {
        all.saturating_add(match kid {
            El::Text(_, text, _) => around.saturating_mul(1 + text.matches('\n').count()),
            El::Tag(tag) if kid.inline() => {
                marks_in(&tag.kids, around + 64 + tag.attr("href").len())
            }
            El::Tag(tag) => marks_in(&tag.kids, around),
        })
    })
}

/// A block, and what stands before it that is none: the walls of a layout's
/// columns, spaces.
struct Part {
    before: String,
    tag: Tag,
}

/// The blocks of `html`, a layout's columns walked into, and what is after
/// the last; `None` when they would not give it back byte for byte.
fn parts(html: &str) -> Option<(Vec<Part>, String)> {
    fn walk(all: Vec<El>, out: &mut Vec<Part>, before: &mut String) -> Option<()> {
        for el in all {
            match el {
                El::Text(raw, ..) if raw.trim_ascii().is_empty() => before.push_str(&raw),
                El::Tag(tag)
                    if (tag.name == "section" && tag.attr("data-type").starts_with("layout"))
                        || (tag.name == "div" && tag.attr("data-type") == "column") =>
                {
                    before.push_str(&tag.open);
                    walk(tag.kids, out, before)?;
                    before.push_str(&tag.close);
                }
                el if el.inline() => return None,
                El::Tag(tag) => out.push(Part {
                    before: std::mem::take(before),
                    tag,
                }),
                El::Text(..) => return None,
            }
        }
        Some(())
    }
    let (mut out, mut tail) = (Vec::new(), String::new());
    let all = parse(html)?;
    if marks_in(&all, 0) > MAX_MARKS {
        return None;
    }
    walk(all, &mut out, &mut tail)?;
    let mut back = String::with_capacity(html.len());
    for part in &out {
        back.push_str(&part.before);
        part.tag.raw(&mut back);
    }
    back.push_str(&tail);
    (back == html).then_some((out, tail))
}

/// A tag's content: lines of text, blocks, and the spaces between them.
enum Run<'a> {
    Space(&'a [El]),
    Line(&'a [El]),
    Block(&'a Tag),
}

fn runs(kids: &[El]) -> Vec<Run<'_>> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < kids.len() {
        let end = kids[at..]
            .iter()
            .position(|k| !k.inline())
            .map_or(kids.len(), |p| at + p);
        if end > at {
            let line = &kids[at..end];
            out.push(if line.iter().all(El::blank) {
                Run::Space(line)
            } else {
                Run::Line(line)
            });
        }
        if let Some(El::Tag(tag)) = kids.get(end) {
            out.push(Run::Block(tag));
        }
        at = end + 1;
    }
    out
}

/// A block as an ADF node, which the panel draws and compares; what
/// Markdown cannot say keeps a type or a mark of its own.
fn node(tag: &Tag) -> Value {
    let said = tag.attr("data-type");
    let blocks = || -> Vec<Value> {
        runs(&tag.kids)
            .into_iter()
            .filter_map(|run| match run {
                Run::Space(_) => None,
                Run::Line(line) => {
                    Some(json!({ "type": "paragraph", "content": inline_nodes(line) }))
                }
                Run::Block(tag) => Some(node(tag)),
            })
            .collect()
    };
    let of = |kind: &str| json!({ "type": kind, "content": blocks() });
    match (tag.name.as_str(), said) {
        ("p", "") => json!({ "type": "paragraph", "content": inline_nodes(&tag.kids) }),
        ("h1" | "h2" | "h3" | "h4" | "h5" | "h6", "") => json!({
            "type": "heading",
            "attrs": { "level": tag.name[1..].parse::<u64>().unwrap_or(1) },
            "content": inline_nodes(&tag.kids),
        }),
        ("ul", "") => of("bulletList"),
        ("ol", "") => of("orderedList"),
        ("li", "") => of("listItem"),
        ("blockquote", "") => of("blockquote"),
        ("hr", _) => json!({ "type": "rule" }),
        ("pre", "") => {
            let code = match &tag.kids[..] {
                [El::Tag(code)] if code.name == "code" => code,
                _ => tag,
            };
            let mut out = json!({ "type": "codeBlock" });
            if let Some(language) = code.attr("class").strip_prefix("language-") {
                out["attrs"] = json!({ "language": language });
            }
            let mut text = String::new();
            let mut plain = true;
            for kid in &code.kids {
                match kid {
                    El::Text(_, words, known) => {
                        text.push_str(words);
                        plain &= known;
                    }
                    El::Tag(tag) => {
                        text.push_str(&words_in(&tag.kids));
                        plain = false;
                    }
                }
            }
            if !text.is_empty() || !plain {
                out["content"] = json!([{ "type": "text", "text": text }]);
            }
            if !plain {
                out["content"][0]["marks"] = json!([{ "type": "html" }]);
            }
            out
        }
        ("table", "") => {
            // Anything but rows, straight in it or in its parts: not a table Markdown has.
            let row = |run: Run| match run {
                Run::Space(_) => None,
                Run::Block(row) if row.name == "tr" => Some(node(row)),
                _ => Some(json!({ "type": "html" })),
            };
            let mut rows = Vec::new();
            for run in runs(&tag.kids) {
                match run {
                    Run::Block(part)
                        if matches!(part.name.as_str(), "thead" | "tbody" | "tfoot") =>
                    {
                        rows.extend(runs(&part.kids).into_iter().filter_map(row));
                    }
                    run => rows.extend(row(run)),
                }
            }
            json!({ "type": "table", "content": rows })
        }
        ("tr", "") => of("tableRow"),
        // A merged cell is not one Markdown has.
        ("th" | "td", "")
            if [tag.attr("colspan"), tag.attr("rowspan")]
                .iter()
                .all(|n| matches!(*n, "" | "1")) =>
        {
            of(if tag.name == "th" {
                "tableHeader"
            } else {
                "tableCell"
            })
        }
        ("figure" | "img", _) | ("div", "media-single" | "media-group" | "media") => {
            json!({ "type": "mediaSingle" })
        }
        ("div", panel) if panel.starts_with("panel-") => {
            let mut out = of("panel");
            let kind = &panel["panel-".len()..];
            out["attrs"] = json!({ "panelType": if kind == "tip" { "info" } else { kind } });
            out
        }
        ("details", _) => {
            let mut out = of("expand");
            let title = tag.tags().find(|t| t.name == "summary");
            out["attrs"] = json!({ "title": title.map(|t| words_in(&t.kids)) });
            if let Some(content) = out["content"].as_array_mut() {
                content.retain(|n| n["type"] != "summary");
            }
            out
        }
        (name, _) => of(if said.is_empty() { name } else { said }),
    }
}

fn words_in(kids: &[El]) -> String {
    kids.iter()
        .map(|k| match k {
            El::Text(_, text, _) => text.clone(),
            El::Tag(tag) if tag.name == "br" => "\n".into(),
            El::Tag(tag) => words_in(&tag.kids),
        })
        .collect()
}

fn inline_nodes(kids: &[El]) -> Vec<Value> {
    let mut out = Vec::new();
    inline_into(kids, &[], &mut out);
    out
}

fn inline_into(kids: &[El], marks: &[Value], out: &mut Vec<Value>) {
    let push = |out: &mut Vec<Value>, text: &str, marks: &[Value]| {
        if text.is_empty() {
            return;
        }
        let marks = Value::from(marks.to_vec());
        // The same marks twice in a row are one.
        if let Some(last) = out
            .last_mut()
            .filter(|n| n["type"] == "text" && n["marks"] == marks)
        {
            if let Value::String(all) = &mut last["text"] {
                all.push_str(text);
            }
            return;
        }
        out.push(json!({ "type": "text", "text": text, "marks": marks }));
    };
    // Shown, and never said in Markdown.
    let odd = |marks: &[Value]| [marks, &[json!({ "type": "html" })]].concat();
    for kid in kids {
        let tag = match kid {
            El::Text(_, text, known) => {
                // Jira shows a line's end in its text as one.
                for (at, line) in text.split('\n').enumerate() {
                    if at > 0 {
                        out.push(json!({ "type": "hardBreak" }));
                    }
                    if *known {
                        push(out, line, marks);
                    } else {
                        push(out, line, &odd(marks));
                    }
                }
                continue;
            }
            El::Tag(tag) => tag,
        };
        let plain = tag.attrs.iter().all(|(n, _)| n == "data-local-id");
        let mark = match tag.name.as_str() {
            "br" => {
                out.push(json!({ "type": "hardBreak" }));
                continue;
            }
            "time" => {
                out.push(json!({ "type": "date", "attrs": { "text": tag.attr("datetime") } }));
                continue;
            }
            "input" => {
                let done = tag.attrs.iter().any(|(n, _)| n == "checked");
                push(out, if done { "☑" } else { "☐" }, &odd(marks));
                continue;
            }
            // An emoji of everyone's, not one of the site's own: a letter as any.
            "span"
                if tag.attr("data-type") == "emoji"
                    && !tag.attr("data-emoji-text").starts_with(':')
                    && !tag.attr("data-emoji-text").is_empty() =>
            {
                push(out, tag.attr("data-emoji-text"), marks);
                continue;
            }
            "span" if !tag.attr("data-type").is_empty() => {
                let kind = tag.attr("data-type");
                let words = words_in(&tag.kids);
                let words = if words.is_empty() {
                    ["data-alt", "data-emoji-text", "data-shortname"]
                        .iter()
                        .map(|a| tag.attr(a))
                        .find(|a| !a.is_empty())
                        .unwrap_or_default()
                        .to_owned()
                } else {
                    words
                };
                out.push(json!({ "type": kind, "attrs": { "text": words } }));
                continue;
            }
            "a" if is_card(tag) => {
                // A smart link shows the page's name: its address stands for it here.
                let href = tag.attr("href");
                let link = json!({ "type": "link", "attrs": { "href": href } });
                push(out, href, &[marks, &[link]].concat());
                continue;
            }
            "a" if tag
                .attrs
                .iter()
                .all(|(n, _)| n == "data-local-id" || n == "href") =>
            {
                json!({ "type": "link", "attrs": { "href": tag.attr("href") } })
            }
            "strong" | "b" if plain => json!({ "type": "strong" }),
            "em" | "i" if plain => json!({ "type": "em" }),
            "code" if plain => json!({ "type": "code" }),
            "s" | "del" if plain => json!({ "type": "strike" }),
            // Nothing in it to show, and there all the same: a picture.
            name if tag.kids.is_empty() => {
                out.push(json!({ "type": name, "attrs": { "text": tag.attr("alt") } }));
                continue;
            }
            _ => json!({ "type": "html" }),
        };
        inline_into(&tag.kids, &[marks, &[mark]].concat(), out);
    }
}

fn is_card(tag: &Tag) -> bool {
    tag.attr("data-card-appearance") == "inline"
        && tag.attrs.iter().all(|(n, _)| {
            matches!(
                n.as_str(),
                "data-local-id" | "href" | "data-card-appearance"
            )
        })
}

/// The smart links in it: each address, and its tag as it came.
fn cards_in(kids: &[El], out: &mut BTreeMap<String, String>) {
    for kid in kids {
        if let El::Tag(tag) = kid {
            if tag.name == "a" && is_card(tag) {
                out.insert(tag.attr("href").to_owned(), without_ids(&tag.open));
            }
            cards_in(&tag.kids, out);
        }
    }
}

type Cards = BTreeMap<String, String>;

/// Lines of text back in HTML.
fn line_html(nodes: &[Value], cards: &Cards) -> String {
    let mut out = String::new();
    for node in nodes {
        if node["type"] == "hardBreak" {
            out.push_str("<br>");
            continue;
        }
        let text = node["text"].as_str().unwrap_or_default();
        let marks = node["marks"].as_array().map_or(&[][..], Vec::as_slice);
        let has = |kind: &str| marks.iter().any(|m| m["type"] == kind);
        let mut html = escape(text);
        for (kind, name) in [("code", "code"), ("em", "em"), ("strong", "strong")] {
            if has(kind) {
                html = format!("<{name}>{html}</{name}>");
            }
        }
        if let Some(href) = marks.iter().find_map(|m| m["attrs"]["href"].as_str()) {
            html = match cards.get(href).filter(|_| text == href) {
                Some(open) => format!("{open}{html}</a>"),
                None => format!("<a href=\"{}\">{html}</a>", escape(href)),
            };
        }
        out.push_str(&html);
    }
    out
}

#[cfg(test)]
mod tests;
