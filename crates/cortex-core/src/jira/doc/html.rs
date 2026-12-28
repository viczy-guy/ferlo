//! A card's or a page's text as the newer connector gives it whole: HTML
//! (22/12). Read block by block; what you did not touch goes back byte for
//! byte, a block you changed goes from its Markdown, and inside it only the
//! paragraphs whose words changed. A block Markdown cannot say whole (a
//! picture, a macro, a mention, a date) is shown and never changed.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{json, Value};

use super::{
    block, children, clean, common, content, md_nodes, Block, BlockKind, Refused, Span, Words,
    BREAK, MAX_BLOCK,
};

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

/// One the editor's Markdown makes, as new HTML.
fn fresh(node: &Value, cards: &Cards) -> String {
    let kids = || -> String { children(node).iter().map(|n| fresh(n, cards)).collect() };
    match node["type"].as_str().unwrap_or_default() {
        "paragraph" => format!("<p>{}</p>", line_html(children(node), cards)),
        "heading" => {
            let level = node["attrs"]["level"].as_u64().unwrap_or(1).clamp(1, 6);
            format!("<h{level}>{}</h{level}>", line_html(children(node), cards))
        }
        "bulletList" => format!("<ul>{}</ul>", kids()),
        "orderedList" => format!("<ol>{}</ol>", kids()),
        "listItem" => format!("<li>{}</li>", kids()),
        "blockquote" => format!("<blockquote>{}</blockquote>", kids()),
        "rule" => "<hr>".into(),
        "codeBlock" => {
            let class = node["attrs"]["language"]
                .as_str()
                .map(|l| format!(" class=\"language-{}\"", escape(l)))
                .unwrap_or_default();
            format!("<pre><code{class}>{}</code></pre>", escape(&code_of(node)))
        }
        "table" => format!("<table><tbody>{}</tbody></table>", kids()),
        "tableRow" => format!("<tr>{}</tr>", kids()),
        "tableHeader" => format!("<th>{}</th>", kids()),
        "tableCell" => format!("<td>{}</td>", kids()),
        "panel" => {
            let kind = node["attrs"]["panelType"].as_str().unwrap_or("info");
            format!("<div data-type=\"panel-{}\">{}</div>", escape(kind), kids())
        }
        _ => escape(&super::words(node, 0)),
    }
}

fn code_of(node: &Value) -> String {
    children(node)
        .iter()
        .filter_map(|t| t["text"].as_str())
        .collect()
}

/// A block's skeleton, part by part, and the words of each line in it: two
/// that say the same are equal. `new`: that line back in HTML.
#[derive(Debug)]
struct Flat {
    kind: String,
    line: Option<Vec<Span>>,
    new: String,
}

impl PartialEq for Flat {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind && self.line == other.line
    }
}

/// `None` for what Markdown has no way to say.
fn flat(node: &Value, cards: &Cards) -> Option<Vec<Flat>> {
    fn walk(node: &Value, cards: &Cards, words: &mut Words, out: &mut Vec<Flat>) -> Option<()> {
        let kind = node["type"].as_str()?;
        let wall = |kind: &str| Flat {
            kind: kind.to_owned(),
            line: None,
            new: String::new(),
        };
        match kind {
            "paragraph" | "heading" => {
                words.adf(content(node))?;
                let mut line = words.part()?;
                // A line break at either end shows nothing.
                while line.last().is_some_and(|s| s.marks == BREAK) {
                    line.pop();
                }
                while line.first().is_some_and(|s| s.marks == BREAK) {
                    line.remove(0);
                }
                out.push(Flat {
                    kind: format!("{kind} {}", node["attrs"]["level"]),
                    line: Some(line),
                    new: line_html(children(node), cards),
                });
            }
            "codeBlock" => {
                let code = code_of(node);
                if children(node).iter().any(|t| t.get("marks").is_some()) {
                    return None;
                }
                out.push(Flat {
                    kind: format!("code {}", node["attrs"]["language"]),
                    new: escape(&code),
                    line: Some(vec![Span {
                        text: code,
                        marks: 0,
                        href: None,
                    }]),
                });
            }
            "rule" => out.push(wall("rule")),
            "bulletList" | "orderedList" | "listItem" | "blockquote" | "table" | "tableRow"
            | "tableHeader" | "tableCell" | "panel" => {
                out.push(wall(&format!("{kind} {}", node["attrs"]["panelType"])));
                for kid in children(node) {
                    walk(kid, cards, words, out)?;
                }
                out.push(wall("end"));
            }
            _ => return None,
        }
        Some(())
    }
    let mut out = Vec::new();
    walk(node, cards, &mut Words::default(), &mut out)?;
    Some(out)
}

/// A block as the panel shows it, and whether it can be changed there: only
/// when its Markdown says all of it.
fn shown(node: &Value, sites: &BTreeSet<String>) -> Block {
    let mut out = block(node, sites);
    let none = Cards::new();
    let back = md_nodes(&out.text);
    let whole = out.text.chars().count() < MAX_BLOCK
        && match &back[..] {
            // An empty line.
            [] => node["type"] == "paragraph" && flat(node, &none).is_some(),
            [one] => {
                let said = flat(node, &none);
                said.is_some() && said == flat(one, &none)
            }
            _ => false,
        };
    // A rule has no words to change.
    out.editable = whole && out.kind != BlockKind::Rule;
    if whole {
        out.text = back
            .first()
            .map(|one| block(one, &BTreeSet::new()).text)
            .unwrap_or_default();
    }
    out
}

/// The text's blocks, as the panel shows them; `None` when it is not read here.
pub(super) fn blocks(html: &str, sites: &BTreeSet<String>) -> Option<Vec<Block>> {
    let (parts, _) = parts(html)?;
    Some(parts.iter().map(|p| shown(&node(&p.tag), sites)).collect())
}

/// `html` with its blocks (`was`, their Markdown) as `texts`: the ones in
/// `kept` byte for byte, the others from their Markdown.
pub(super) fn edit(
    html: &str,
    was: &[String],
    texts: &[String],
    kept: &[(usize, usize)],
) -> Result<String, Refused> {
    let (parts, tail) = parts(html)
        .filter(|(parts, _)| parts.len() == was.len())
        .ok_or(Refused::NotEditable)?;
    if unclear(&parts, was, texts, kept) {
        return Err(Refused::NotEditable);
    }
    let mut cards = Cards::new();
    for part in &parts {
        cards_in(&part.tag.kids, &mut cards);
    }
    let none = BTreeSet::new();
    let make = |text: &str, old: Option<&Tag>| -> Result<String, Refused> {
        let made = md_nodes(text);
        // Read back cut, what you were shown would not be all that goes.
        if made
            .iter()
            .any(|n| block(n, &none).text.chars().count() >= MAX_BLOCK)
        {
            return Err(Refused::TooLong);
        }
        Ok(match (&made[..], old) {
            ([one], Some(old)) => changed(old, one, &cards),
            _ => made.iter().map(|n| fresh(n, &cards)).collect(),
        })
    };
    let mut out = String::new();
    let (mut i, mut j) = (0, 0);
    // From one kept block to the next: each changed one in its own place.
    for &(a, b) in kept.iter().chain([&(parts.len(), texts.len())]) {
        while i < a {
            out.push_str(&parts[i].before);
            if j < b {
                out.push_str(&make(&texts[j], Some(&parts[i].tag))?);
                j += 1;
            }
            i += 1;
        }
        // New ones: after the last block there was, or before the first.
        let first = i == 0 && a < parts.len();
        if first {
            out.push_str(&parts[0].before);
        }
        while j < b {
            out.push_str(&make(&texts[j], None)?);
            j += 1;
        }
        if a < parts.len() {
            if !first {
                out.push_str(&parts[a].before);
            }
            parts[a].tag.raw(&mut out);
        }
        (i, j) = (a + 1, b + 1);
    }
    out.push_str(&tail);
    Ok(out)
}

/// `old` as `new` says: the same skeleton, only the lines whose words
/// changed; another one, made again with what `old` had around it.
fn changed(old: &Tag, new: &Value, cards: &Cards) -> String {
    let was = node(old);
    if let (Some(before), Some(after)) = (flat(&was, cards), flat(new, cards)) {
        if before.len() == after.len() && before.iter().zip(&after).all(|(a, b)| a.kind == b.kind) {
            let mut lines = before
                .iter()
                .zip(&after)
                .filter(|(a, _)| a.line.is_some())
                .map(|(a, b)| (a.line != b.line).then_some(b.new.as_str()));
            let mut out = String::new();
            patch(old, &mut lines, &mut out);
            return out;
        }
    }
    if was["type"] == new["type"] && was["attrs"]["level"] == new["attrs"]["level"] {
        let again = match new["type"].as_str() {
            Some("table") => table_again(old, new, cards),
            Some("codeBlock") => None,
            _ => again(old, new, cards),
        };
        if let Some(out) = again {
            return out;
        }
        let made = fresh(new, cards);
        if let Some(end) = made.find('>').filter(|_| !old.close.is_empty()) {
            return format!("{}{}", old.open, &made[end + 1..]);
        }
    }
    fresh(new, cards)
}

/// For each of `new`, the one of `old` it is, and whether it says the same;
/// `None` for one more.
fn pairs(old: &[&Tag], new: &[Value], cards: &Cards) -> Vec<Option<(usize, bool)>> {
    let key = |node: &Value| format!("{:?}", flat(node, cards));
    let was: Vec<String> = old.iter().map(|t| key(&node(t))).collect();
    let now: Vec<String> = new.iter().map(key).collect();
    let mut out = Vec::new();
    let mut i = 0;
    for &(a, b) in common(&was, &now).iter().chain([&(old.len(), new.len())]) {
        while out.len() < b {
            out.push((i < a).then_some((i, false)));
            i += 1;
        }
        if b < new.len() {
            out.push(Some((a, true)));
        }
        i = a + 1;
    }
    out
}

/// A list, a quote or a cell with parts more or less: the ones that say the
/// same go back as they came.
fn again(old: &Tag, new: &Value, cards: &Cards) -> Option<String> {
    let mut was = Vec::new();
    for run in runs(&old.kids) {
        match run {
            Run::Space(_) => {}
            Run::Block(tag) => was.push(tag),
            Run::Line(_) => return None,
        }
    }
    let new = children(new);
    let mut out = old.open.clone();
    for (one, pair) in new.iter().zip(pairs(&was, new, cards)) {
        match pair {
            Some((at, true)) => was[at].raw(&mut out),
            Some((at, false)) => out.push_str(&changed(was[at], one, cards)),
            None => out.push_str(&fresh(one, cards)),
        }
    }
    out.push_str(&old.close);
    Some(out)
}

/// `tag` with each of its lines as `lines` says, `None` as it was.
fn patch<'a>(tag: &Tag, lines: &mut impl Iterator<Item = Option<&'a str>>, out: &mut String) {
    let raw = |kids: &[El], out: &mut String| kids.iter().for_each(|k| k.raw(out));
    out.push_str(&tag.open);
    match tag.name.as_str() {
        "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => match lines.next().flatten() {
            Some(new) => out.push_str(new),
            None => raw(&tag.kids, out),
        },
        "pre" => match (lines.next().flatten(), &tag.kids[..]) {
            (Some(new), [El::Tag(code)]) => {
                out.push_str(&code.open);
                out.push_str(new);
                out.push_str(&code.close);
            }
            (Some(new), _) => out.push_str(new),
            (None, kids) => raw(kids, out),
        },
        _ => {
            for run in runs(&tag.kids) {
                match run {
                    Run::Space(kids) => raw(kids, out),
                    Run::Line(kids) => match lines.next().flatten() {
                        Some(new) => out.push_str(new),
                        None => raw(kids, out),
                    },
                    Run::Block(tag) => patch(tag, lines, out),
                }
            }
        }
    }
    out.push_str(&tag.close);
}

/// A table with rows more or less: a new one's cells have the width and the
/// color of the row before it.
fn table_again(old: &Tag, new: &Value, cards: &Cards) -> Option<String> {
    // Each row, and the part of the table it is in.
    let mut was: Vec<&Tag> = Vec::new();
    let mut within: Vec<Option<&Tag>> = Vec::new();
    for part in old.tags() {
        if part.name == "tr" {
            was.push(part);
        } else {
            was.extend(part.tags());
        }
        within.resize(was.len(), (part.name != "tr").then_some(part));
    }
    let new = children(new);
    let pairs = pairs(&was, new, cards);
    let mut out = old.open.clone();
    let mut before = 0;
    let mut open: Option<&Tag> = None;
    was.first()?;
    for (n, row) in new.iter().enumerate() {
        // A new one goes with the row after it, else with the last.
        let near = pairs[n..].iter().flatten().next().map_or(before, |p| p.0);
        let part = within[near];
        if open.map(std::ptr::from_ref) != part.map(std::ptr::from_ref) {
            out.push_str(open.map_or("", |p| &p.close));
            out.push_str(part.map_or("", |p| &p.open));
            open = part;
        }
        match pairs[n] {
            Some((at, true)) => was[at].raw(&mut out),
            Some((at, false)) => out.push_str(&changed(was[at], row, cards)),
            None => {
                let cells: Vec<&Tag> = was[before].tags().collect();
                out.push_str("<tr>");
                for (at, cell) in children(row).iter().enumerate() {
                    let made = fresh(cell, cards);
                    match cells.get(at).filter(|c| c.name == made[1..3]) {
                        Some(like) => {
                            out.push_str(&without_ids(&like.open));
                            out.push_str(&made[4..]);
                        }
                        None => out.push_str(&made),
                    }
                }
                out.push_str("</tr>");
            }
        }
        if let Some((at, _)) = pairs[n] {
            before = at;
        }
    }
    out.push_str(open.map_or("", |p| &p.close));
    out.push_str(&old.close);
    Some(out)
}

/// Without the names Atlassian gives each node, which say nothing to who
/// reads and are never given twice.
pub(super) fn without_ids(html: &str) -> String {
    const NAME: &str = " data-local-id=\"";
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    // Only in a tag: the same words in the text are the person's.
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let Some(end) = tag_end(rest) else { break };
        let tag = &rest[..=end];
        rest = &rest[end + 1..];
        let (mut quote, mut from, mut at) = (None, 0, 0);
        while at < tag.len() {
            let b = tag.as_bytes()[at];
            if quote.is_none() && tag.as_bytes()[at..].starts_with(NAME.as_bytes()) {
                let value = at + NAME.len();
                let Some(end) = tag[value..].find('"') else {
                    break;
                };
                out.push_str(&tag[from..at]);
                at = value + end + 1;
                from = at;
                continue;
            }
            match quote {
                Some(q) if q == b => quote = None,
                None if matches!(b, b'"' | b'\'') => quote = Some(b),
                _ => {}
            }
            at += 1;
        }
        out.push_str(&tag[from..]);
    }
    out.push_str(rest);
    out
}

/// All it says, drawn by the panel or not (a picture's name and caption, a
/// macro's settings), where a credential may be.
pub(super) fn all_said(html: &str) -> Vec<String> {
    fn walk(kids: &[El], said: bool, out: &mut Vec<String>) {
        // A line as one, whatever marks it has.
        let line = !said && kids.iter().any(|k| k.inline() && !k.blank());
        if line {
            out.push(words_in(kids));
        }
        for kid in kids {
            if let El::Tag(tag) = kid {
                let attrs = tag.attrs.iter().filter(|(n, _)| n != "data-local-id");
                out.extend(attrs.map(|(_, v)| v.clone()).filter(|v| !v.is_empty()));
                walk(&tag.kids, said || line, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(&parse(html).unwrap_or_default(), false, &mut out);
    out
}

/// Whether fewer of some same text are left, and which ones cannot be told:
/// each is another in its HTML (its alignment), or in another column.
fn unclear(parts: &[Part], was: &[String], texts: &[String], kept: &[(usize, usize)]) -> bool {
    // Changed in the panel, each stays in its place.
    if texts.len() >= was.len() && kept.iter().all(|(a, b)| a == b) {
        return false;
    }
    let count = |all: &[String], text: &String| all.iter().filter(|t| *t == text).count();
    let mut first: BTreeMap<&String, (String, usize)> = BTreeMap::new();
    was.iter().zip(parts).enumerate().any(|(at, (text, part))| {
        let mut raw = String::new();
        part.tag.raw(&mut raw);
        let raw = without_ids(&raw);
        let Some((like, from)) = first.get(text) else {
            first.insert(text, (raw, at));
            return false;
        };
        let apart = parts[from + 1..=at].iter().any(|p| p.before.contains('<'));
        let left = count(texts, text);
        (*like != raw || apart) && left > 0 && left < count(was, text)
    })
}

/// The JiraBot's rewrite (`texts`), read by it as Markdown, over what is
/// there: what that Markdown leaves out or says less of (a picture, a date,
/// a panel, an empty line, a step with its command) stays as it is where the
/// rewrite has the same words, or none of them: some it never read. One
/// locked whose words it changed is left to be refused.
pub(super) fn fit(html: &str, was: &[Block], texts: Vec<String>) -> Vec<String> {
    let Some((parts, _)) = parts(html).filter(|(parts, _)| parts.len() == was.len()) else {
        return texts;
    };
    let before: Vec<String> = was.iter().map(|b| b.text.clone()).collect();
    let kept = common(&before, &texts);
    let said: Vec<Vec<String>> = texts
        .iter()
        .map(|t| md_nodes(t).iter().flat_map(tokens).collect())
        .collect();
    let words: Vec<Vec<String>> = parts.iter().map(|p| tokens(&node(&p.tag))).collect();
    // Markdown keeps them only as words, or not at all.
    let silent =
        |at: usize| !was[at].editable || was[at].kind == BlockKind::Panel || before[at].is_empty();
    // Where in `texts[j..b]` the words of `at` start, and how many texts have them.
    let find = |at: usize, j: usize, b: usize| {
        (j..b)
            .filter(|from| !words[at].is_empty() && !said[*from].is_empty())
            .find_map(|from| Some((from, run_of(&words[at], &said[from..b])?)))
    };
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    for &(a, b) in kept.iter().chain([&(parts.len(), texts.len())]) {
        for at in i..a {
            if silent(at) {
                // Its words further on: what the rewrite has before them is new.
                if let Some((from, run)) = find(at, j, b) {
                    out.extend(texts[j..from].iter().cloned());
                    out.push(before[at].clone());
                    j = from + run;
                    continue;
                }
                if !was[at].editable || before[at].is_empty() {
                    let mut words = words[at].clone();
                    // "de", "com": in any text.
                    if words.iter().any(|w| w.chars().count() > 3) {
                        words.retain(|w| w.chars().count() > 3);
                    }
                    let new: BTreeSet<&String> = said[j..b].iter().flatten().collect();
                    let there = words.iter().filter(|w| new.contains(w)).count();
                    // Half of its words there, in other ways: changed.
                    if words.is_empty() || there * 2 < words.len() {
                        out.push(before[at].clone());
                    }
                    continue;
                }
            }
            // Its place taken by the next of the rewrite, unless what is
            // silent after it starts there.
            let next = (at + 1..a).find(|n| silent(*n) && find(*n, j, b).is_some());
            if j < b && next.is_none_or(|n| find(n, j, b).is_some_and(|(from, _)| from > j)) {
                out.push(alike(&was[at], &texts[j]));
                j += 1;
            }
        }
        out.extend(texts[j.min(b)..b].iter().cloned());
        if a < parts.len() {
            out.push(before[a].clone());
        }
        (i, j) = (a + 1, b + 1);
    }
    out
}

/// `text` in the place of `was`: still with its emojis, a panel where there
/// was one, and code in the language Confluence calls by another name.
fn alike(was: &Block, text: &str) -> String {
    let language = |l: &str| match l {
        "" | "plaintext" | "none" => "text".to_owned(),
        "shell" | "sh" => "bash".to_owned(),
        l => l.to_owned(),
    };
    // Its emojis, which the connector's Markdown leaves out.
    let bare = |t: &str| {
        let words = t.replace(|c: char| c >= '\u{2190}' && !c.is_alphanumeric(), " ");
        words.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let words = bare(text);
    if words == bare(&was.text) && words == text.split_whitespace().collect::<Vec<_>>().join(" ") {
        return was.text.clone();
    }
    let label = was.label.as_deref().unwrap_or_default();
    match (was.kind, &md_nodes(text)[..]) {
        (BlockKind::Panel, [one]) if one["type"] == "paragraph" => format!("[{label}] {text}"),
        (BlockKind::Code, [one]) if one["type"] == "codeBlock" => {
            let said = one["attrs"]["language"].as_str().unwrap_or_default();
            match text.split_once('\n') {
                Some((_, code)) if language(said) == language(label) => {
                    format!("```{label}\n{code}")
                }
                _ => text.to_owned(),
            }
        }
        _ => text.to_owned(),
    }
}

/// How many of `said`, from its start, have exactly `words` together.
fn run_of(words: &[String], said: &[Vec<String>]) -> Option<usize> {
    let mut rest = words;
    for (at, one) in said.iter().enumerate() {
        rest = rest.strip_prefix(&one[..])?;
        if rest.is_empty() {
            return Some(at + 1);
        }
    }
    None
}

/// Its words alone, none of a date's, which Markdown leaves out.
fn tokens(node: &Value) -> Vec<String> {
    fn walk(node: &Value, out: &mut String) {
        match node["type"].as_str() {
            Some("date" | "mediaSingle") => {}
            Some("text") => out.push_str(&clean(node["text"].as_str().unwrap_or_default())),
            Some("hardBreak") => out.push(' '),
            Some("extension" | "bodied-extension" | "inline-extension") => {}
            _ => {
                out.push_str(node["attrs"]["text"].as_str().unwrap_or_default());
                children(node).iter().for_each(|n| walk(n, out));
                if node["type"] != "mention" {
                    out.push(' ');
                }
            }
        }
    }
    let mut out = String::new();
    walk(node, &mut out);
    out.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests;
