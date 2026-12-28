//! A note's Markdown as Obsidian draws it (20/12): its properties, its
//! blocks line by line (so a click on one edits those lines), and what is
//! inside a line (bold, `[[links]]`, URLs, tags). The island draws them
//! piece by piece with `el()`: nothing written in a note becomes markup.
//! Also what ↵ does in a list, and what a click on a checkbox writes.

use serde::{Deserialize, Serialize};

/// Blocks drawn, at most: the rest of a longer note shows as text.
const MAX_BLOCKS: usize = 4000;
/// How deep a list is drawn.
const MAX_DEPTH: u8 = 6;
/// A callout's kind, in characters.
const MAX_KIND: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    Text,
    Bold,
    Italic,
    Code,
    Mark,
    Strike,
    /// A `[[link]]`: `to` is the note it opens, none when it does not exist.
    Link,
    /// An `http(s)` address: `to` is where it goes.
    Url,
    Tag,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub style: Style,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

impl Span {
    fn new(style: Style, text: &str) -> Self {
        Self {
            style,
            text: text.to_owned(),
            to: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Block {
    Heading {
        level: u8,
        spans: Vec<Span>,
    },
    Text {
        spans: Vec<Span>,
    },
    /// A list's line: its depth, its number ("2.") when it has one, and,
    /// for a checkbox, whether it is checked.
    Item {
        depth: u8,
        number: Option<String>,
        task: Option<bool>,
        spans: Vec<Span>,
    },
    /// `> text`, or a callout (`> [!warning] Title`) with its kind;
    /// `folded`, written `[!warning]-`: it starts closed, as in Obsidian.
    Quote {
        callout: Option<String>,
        folded: bool,
        title: Vec<Span>,
        lines: Vec<Vec<Span>>,
    },
    Code {
        lang: String,
        text: String,
    },
    Table {
        rows: Vec<Vec<Vec<Span>>>,
    },
    Rule,
    /// `![[Other note]]`: shown as a way to it.
    Embed {
        target: String,
        to: Option<String>,
    },
    /// `![[Pasted image 1.png]]`: the picture, at its path in the vault.
    Image {
        target: String,
        to: Option<String>,
    },
}

/// A block and the lines of the note it comes from, first and last.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown {
    pub from: usize,
    pub to: usize,
    pub block: Block,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prop {
    pub name: String,
    pub values: Vec<String>,
}

/// A note drawn: its properties (lines 0 to `props_to`), its blocks, and
/// what Obsidian's status bar counts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Doc {
    pub props: Vec<Prop>,
    pub props_to: Option<usize>,
    pub blocks: Vec<Shown>,
    pub words: usize,
    pub chars: usize,
}

/// The line without the `\r` of a file written on Windows.
pub(super) fn bare(line: &str) -> &str {
    line.strip_suffix('\r').unwrap_or(line)
}

/// The note's properties, when it starts with them: where they end.
pub(crate) fn front_matter(lines: &[&str]) -> Option<usize> {
    if lines.first().map(|l| bare(l)) != Some("---") {
        return None;
    }
    (1..lines.len().min(500)).find(|&i| matches!(bare(lines[i]), "---" | "..."))
}

pub(crate) fn props(lines: &[&str]) -> Vec<Prop> {
    let mut out: Vec<Prop> = Vec::new();
    for line in lines.iter().map(|l| bare(l)) {
        if let Some(value) = line.trim_start().strip_prefix("- ") {
            if let Some(last) = out.last_mut() {
                last.values.push(unquote(value));
            }
            continue;
        }
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        if name.is_empty() || name.starts_with(char::is_whitespace) {
            continue;
        }
        let value = value.trim();
        let values = match value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            Some(list) => list
                .split(',')
                .map(unquote)
                .filter(|v| !v.is_empty())
                .collect(),
            None if value.is_empty() => Vec::new(),
            None => vec![unquote(value)],
        };
        out.push(Prop {
            name: name.trim().to_owned(),
            values,
        });
    }
    out
}

fn unquote(value: &str) -> String {
    let value = value.trim();
    value
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(value)
        .to_owned()
}

/// The note drawn, its links found by `resolve` (a target to the note's path).
pub fn render(text: &str, resolve: &dyn Fn(&str) -> Option<String>) -> Doc {
    let lines: Vec<&str> = text.split('\n').collect();
    let props_to = front_matter(&lines);
    let start = props_to.map_or(0, |end| end + 1);
    let body = lines.get(start..).unwrap_or_default().join("\n");
    let mut doc = Doc {
        props: props_to.map_or_else(Vec::new, |end| props(&lines[1..end])),
        props_to,
        blocks: Vec::new(),
        words: body.split_whitespace().count(),
        chars: body.chars().count(),
    };
    let mut i = start;
    while i < lines.len() {
        if doc.blocks.len() == MAX_BLOCKS {
            let rest = lines[i..].join("\n");
            let spans = vec![Span::new(Style::Text, &rest)];
            doc.blocks.push(Shown {
                from: i,
                to: lines.len() - 1,
                block: Block::Text { spans },
            });
            break;
        }
        let line = bare(lines[i]);
        let trimmed = line.trim_start();
        let run = |test: &dyn Fn(&str) -> bool| {
            let mut j = i;
            while j < lines.len() && test(bare(lines[j])) {
                j += 1;
            }
            j
        };
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        let (block, to) = if let Some(fence) = fence(trimmed) {
            let close =
                (i + 1..lines.len()).find(|&j| bare(lines[j]).trim_start().starts_with(fence));
            let end = close.unwrap_or(lines.len() - 1);
            let inner = lines[i + 1..close.unwrap_or(lines.len())]
                .iter()
                .map(|l| bare(l))
                .collect::<Vec<_>>()
                .join("\n");
            let lang = trimmed[fence.len()..]
                .split_whitespace()
                .next()
                .unwrap_or("");
            (
                Block::Code {
                    lang: lang.chars().take(MAX_KIND).collect(),
                    text: inner,
                },
                end,
            )
        } else if trimmed.starts_with('>') {
            let j = run(&|l| l.trim_start().starts_with('>'));
            (quote(&lines[i..j], resolve), j - 1)
        } else if trimmed.starts_with('|') {
            let j = run(&|l| l.trim_start().starts_with('|'));
            (table(&lines[i..j], resolve), j - 1)
        } else if let Some(embed) = embed(trimmed, resolve) {
            (embed, i)
        } else if is_rule(trimmed) {
            (Block::Rule, i)
        } else if let Some(heading) = heading(trimmed, resolve) {
            (heading, i)
        } else if let Some(item) = item(line, resolve) {
            (item, i)
        } else {
            (
                Block::Text {
                    spans: inline(line, resolve),
                },
                i,
            )
        };
        doc.blocks.push(Shown { from: i, to, block });
        i = to + 1;
    }
    doc
}

pub(super) fn fence(trimmed: &str) -> Option<&'static str> {
    ["```", "~~~"].into_iter().find(|f| trimmed.starts_with(f))
}

fn is_rule(trimmed: &str) -> bool {
    let t = trimmed.trim_end();
    t.len() >= 3 && ['-', '*', '_'].iter().any(|&c| t.chars().all(|x| x == c))
}

fn heading(trimmed: &str, resolve: &dyn Fn(&str) -> Option<String>) -> Option<Block> {
    let level = trimmed.bytes().take_while(|&b| b == b'#').count();
    let rest = &trimmed[level..];
    if !(1..=6).contains(&level) || !(rest.is_empty() || rest.starts_with(' ')) {
        return None;
    }
    let text = rest.trim().trim_end_matches('#').trim_end();
    Some(Block::Heading {
        level: level as u8,
        spans: inline(text, resolve),
    })
}

/// A list's marker: the indent, the bullet or number, and the rest.
struct Marker<'a> {
    indent: &'a str,
    number: Option<&'a str>,
    bullet: &'a str,
    task: Option<char>,
    rest: &'a str,
}

fn marker(line: &str) -> Option<Marker<'_>> {
    let indent_len = line.len() - line.trim_start_matches([' ', '\t']).len();
    let (indent, after) = line.split_at(indent_len);
    let digits = after.bytes().take_while(u8::is_ascii_digit).count();
    let (bullet, rest, number) =
        if (1..=9).contains(&digits) && matches!(after.as_bytes().get(digits), Some(b'.' | b')')) {
            (
                &after[..digits + 1],
                &after[digits + 1..],
                Some(&after[..digits]),
            )
        } else if digits == 0 && after.starts_with(['-', '*', '+']) {
            (&after[..1], &after[1..], None)
        } else {
            return None;
        };
    let rest = match rest.strip_prefix(' ') {
        Some(rest) => rest,
        None if rest.is_empty() => rest,
        None => return None,
    };
    let mut chars = rest.chars();
    let (task, rest) = match (chars.next(), chars.next(), chars.next(), chars.next()) {
        (Some('['), Some(c), Some(']'), after @ (None | Some(' '))) => {
            let used = 2 + c.len_utf8() + usize::from(after.is_some());
            (Some(c), &rest[used..])
        }
        _ => (None, rest),
    };
    Some(Marker {
        indent,
        number,
        bullet,
        task,
        rest,
    })
}

/// A list's marker, or a checkbox, with nothing after it (21/12, an empty note).
pub(crate) fn is_empty_item(line: &str) -> bool {
    marker(bare(line)).is_some_and(|m| m.rest.trim().is_empty())
}

/// Tabs are a level each; spaces, two or four a level.
fn depth(indent: &str) -> u8 {
    let tabs = indent.matches('\t').count();
    let spaces = indent.matches(' ').count();
    let levels = tabs
        + if spaces >= 4 && spaces.is_multiple_of(4) {
            spaces / 4
        } else {
            spaces / 2
        };
    levels.min(usize::from(MAX_DEPTH)) as u8
}

fn item(line: &str, resolve: &dyn Fn(&str) -> Option<String>) -> Option<Block> {
    let m = marker(line)?;
    Some(Block::Item {
        depth: depth(m.indent),
        number: m.number.map(|n| format!("{n}{}", &m.bullet[n.len()..])),
        task: m.task.map(|c| c != ' '),
        spans: inline(m.rest, resolve),
    })
}

fn quote(lines: &[&str], resolve: &dyn Fn(&str) -> Option<String>) -> Block {
    let mut inner: Vec<&str> = lines
        .iter()
        .map(|l| {
            let t = bare(l).trim_start().trim_start_matches('>');
            t.strip_prefix(' ').unwrap_or(t)
        })
        .collect();
    let mut callout = None;
    let mut folded = false;
    let mut title = Vec::new();
    if let Some(rest) = inner.first().and_then(|l| l.strip_prefix("[!")) {
        if let Some((kind, after)) = rest.split_once(']') {
            if !kind.is_empty()
                && kind.len() <= MAX_KIND
                && kind.chars().all(|c| c.is_alphanumeric() || c == '-')
            {
                callout = Some(kind.to_lowercase());
                folded = after.starts_with('-');
                let after = after.trim_start_matches(['+', '-']).trim();
                title = inline(after, resolve);
                inner.remove(0);
            }
        }
    }
    Block::Quote {
        callout,
        folded,
        title,
        lines: inner.into_iter().map(|l| inline(l, resolve)).collect(),
    }
}

fn table(lines: &[&str], resolve: &dyn Fn(&str) -> Option<String>) -> Block {
    let rows = lines
        .iter()
        .map(|l| {
            let t = bare(l).trim();
            let t = t.strip_prefix('|').unwrap_or(t);
            let t = t.strip_suffix('|').unwrap_or(t);
            t.split('|').map(str::trim).collect::<Vec<_>>()
        })
        .filter(|cells| {
            !cells.iter().all(|c| {
                let c = c.trim_matches(':');
                !c.is_empty() && c.chars().all(|x| x == '-')
            })
        })
        .map(|cells| cells.into_iter().map(|c| inline(c, resolve)).collect())
        .collect();
    Block::Table { rows }
}

fn embed(trimmed: &str, resolve: &dyn Fn(&str) -> Option<String>) -> Option<Block> {
    let inner = trimmed.trim_end().strip_prefix("![[")?.strip_suffix("]]")?;
    if inner.contains("]]") || inner.is_empty() {
        return None;
    }
    let target = inner.split('|').next().unwrap_or("").trim().to_owned();
    let name = target.split(['#', '^']).next().unwrap_or("");
    if super::is_image_name(name) {
        let to = resolve(name).filter(|to| super::is_image_path(to));
        return Some(Block::Image { target, to });
    }
    // A PDF, a sound: not a note, never read.
    let is_note = name.ends_with(".md") || !name.rsplit('/').next().unwrap_or("").contains('.');
    let to = if is_note {
        note(resolve(&target))
    } else {
        None
    };
    Some(Block::Embed { target, to })
}

/// A link leads to a note only: `resolve` finds pictures too.
fn note(to: Option<String>) -> Option<String> {
    to.filter(|to| super::is_note_path(to))
}

/// What is inside a line: one style at a time, no nesting.
pub fn inline(line: &str, resolve: &dyn Fn(&str) -> Option<String>) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let mut plain = String::new();
    let mut rest = line;
    let mut before: Option<char> = None;
    while let Some(c) = rest.chars().next() {
        if let Some((span, used)) = token(rest, before, resolve) {
            if !plain.is_empty() {
                out.push(Span::new(Style::Text, &plain));
                plain.clear();
            }
            before = rest[..used].chars().last();
            out.push(span);
            rest = &rest[used..];
            continue;
        }
        plain.push(c);
        before = Some(c);
        rest = &rest[c.len_utf8()..];
    }
    if !plain.is_empty() {
        out.push(Span::new(Style::Text, &plain));
    }
    out
}

/// `**x**`, `==x==`…: the text between, when it is some and does not start
/// or end with a space; and how much of `rest` it took.
fn between<'a>(rest: &'a str, mark: &str) -> Option<(&'a str, usize)> {
    let after = rest.strip_prefix(mark)?;
    let end = after.find(mark)?;
    let inner = &after[..end];
    let spaced = inner.starts_with(char::is_whitespace) || inner.ends_with(char::is_whitespace);
    (!inner.is_empty() && !spaced).then_some((inner, end + 2 * mark.len()))
}

fn token(
    rest: &str,
    before: Option<char>,
    resolve: &dyn Fn(&str) -> Option<String>,
) -> Option<(Span, usize)> {
    let at_word = before.is_none_or(|c| !c.is_alphanumeric());
    if let Some(after) = rest.strip_prefix('`') {
        let end = after.find('`')?;
        return (end > 0).then(|| (Span::new(Style::Code, &after[..end]), end + 2));
    }
    if let Some(after) = rest.strip_prefix("[[") {
        let end = after.find("]]")?;
        let inner = &after[..end];
        if inner.trim().is_empty() || inner.contains('[') {
            return None;
        }
        let (target, alias) = inner.split_once('|').unwrap_or((inner, ""));
        let shown = if alias.trim().is_empty() {
            target.trim()
        } else {
            alias.trim()
        };
        let mut span = Span::new(Style::Link, shown);
        span.to = note(resolve(target));
        return Some((span, end + 4));
    }
    for (mark, style) in [
        ("**", Style::Bold),
        ("__", Style::Bold),
        ("==", Style::Mark),
        ("~~", Style::Strike),
    ] {
        if mark == "__" && !at_word {
            continue;
        }
        if let Some((inner, used)) = between(rest, mark) {
            return Some((Span::new(style, inner), used));
        }
    }
    if rest.starts_with('*') || (rest.starts_with('_') && at_word) {
        let mark = &rest[..1];
        let (inner, used) = between(rest, mark)?;
        let after = rest[used..].chars().next();
        if mark == "_" && after.is_some_and(char::is_alphanumeric) {
            return None;
        }
        return Some((Span::new(Style::Italic, inner), used));
    }
    if at_word && (rest.starts_with("https://") || rest.starts_with("http://")) {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let url = rest[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '"', '\'', '>']);
        let mut span = Span::new(Style::Url, url);
        span.to = Some(url.to_owned());
        return Some((span, url.len()));
    }
    if rest.starts_with('[') {
        let close = rest.find("](")?;
        let text = &rest[1..close];
        let after = &rest[close + 2..];
        let end = after.find(')')?;
        let url = &after[..end];
        if text.is_empty()
            || text.contains('[')
            || !(url.starts_with("https://") || url.starts_with("http://"))
            || url.contains(char::is_whitespace)
        {
            return None;
        }
        let mut span = Span::new(Style::Url, text);
        span.to = Some(url.to_owned());
        return Some((span, close + 3 + end));
    }
    if rest.starts_with('#') && before.is_none_or(char::is_whitespace) {
        let name: &str = &rest[1..];
        let end = name
            .find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '/')))
            .unwrap_or(name.len());
        let tag = &name[..end];
        return (!tag.is_empty() && !tag.chars().all(|c| c.is_ascii_digit()))
            .then(|| (Span::new(Style::Tag, &rest[..end + 1]), end + 1));
    }
    None
}

/// A text and where its caret is, both as a text field counts (UTF-16).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entered {
    pub text: String,
    pub caret: usize,
}

fn byte_at(text: &str, utf16: usize) -> usize {
    let mut units = 0;
    for (at, c) in text.char_indices() {
        if units >= utf16 {
            return at;
        }
        units += c.len_utf16();
    }
    text.len()
}

fn utf16_at(text: &str, byte: usize) -> usize {
    text[..byte].encode_utf16().count()
}

/// ↵ at `caret`, as in Obsidian: in a list, the next line starts with the
/// same marker (the next number, an empty checkbox), in a quote with `>`;
/// on a marker with nothing after it, the list ends there.
pub fn enter(text: &str, caret: usize) -> Entered {
    let at = byte_at(text, caret);
    let start = text[..at].rfind('\n').map_or(0, |n| n + 1);
    let end = text[at..].find('\n').map_or(text.len(), |n| at + n);
    let head = &text[start..at];
    let next = if let Some(m) = marker(head) {
        if m.rest.trim().is_empty() && text[at..end].trim().is_empty() {
            // A marker alone ends its list: the line is left empty.
            let mut out = text.to_owned();
            out.replace_range(start..end, "");
            return Entered {
                caret: utf16_at(&out, start),
                text: out,
            };
        }
        let bullet = match m.number.and_then(|n| n.parse::<u32>().ok()) {
            Some(n) => format!("{}{}", n + 1, &m.bullet[m.number.map_or(0, str::len)..]),
            None => m.bullet.to_owned(),
        };
        let task = if m.task.is_some() { "[ ] " } else { "" };
        format!("\n{}{bullet} {task}", m.indent)
    } else if let Some(quoted) = head.trim_start().strip_prefix('>') {
        if quoted.trim().is_empty() && text[at..end].trim().is_empty() {
            let mut out = text.to_owned();
            out.replace_range(start..end, "");
            return Entered {
                caret: utf16_at(&out, start),
                text: out,
            };
        }
        let indent = &head[..head.len() - head.trim_start().len()];
        format!("\n{indent}> ")
    } else {
        "\n".to_owned()
    };
    let mut out = text.to_owned();
    out.insert_str(at, &next);
    Entered {
        caret: utf16_at(&out, at + next.len()),
        text: out,
    }
}

/// A click on the checkbox at `line`: checked becomes `[ ]`, unchecked
/// `[x]`; `None` when that line has none.
pub fn toggle_task(text: &str, line: usize) -> Option<String> {
    let mut lines: Vec<&str> = text.split('\n').collect();
    let current = *lines.get(line)?;
    let m = marker(bare(current))?;
    let checked = m.task? != ' ';
    // The `[` of the checkbox: after the indent, the bullet and its space.
    let open = m.indent.len() + m.bullet.len() + 1;
    if current.get(open..open + 1) != Some("[") {
        return None;
    }
    let close = current[open + 1..].find(']')? + open + 1;
    let changed = format!(
        "{}{}{}",
        &current[..open + 1],
        if checked { " " } else { "x" },
        &current[close..]
    );
    lines[line] = &changed;
    Some(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &str) -> Option<String> {
        None
    }

    fn known(target: &str) -> Option<String> {
        (target.trim() == "Runbook EKS").then(|| "Infra/Runbook EKS.md".to_owned())
    }

    fn kinds(doc: &Doc) -> Vec<(usize, usize, &'static str)> {
        doc.blocks
            .iter()
            .map(|s| {
                let kind = match s.block {
                    Block::Heading { .. } => "heading",
                    Block::Text { .. } => "text",
                    Block::Item { .. } => "item",
                    Block::Quote { .. } => "quote",
                    Block::Code { .. } => "code",
                    Block::Table { .. } => "table",
                    Block::Rule => "rule",
                    Block::Embed { .. } => "embed",
                    Block::Image { .. } => "image",
                };
                (s.from, s.to, kind)
            })
            .collect()
    }

    #[test]
    fn a_note_becomes_its_properties_and_blocks_with_their_lines() {
        let text = "---\ntags:\n  - infra\n  - aws\ncriada: 2026-12-12\naliases: [eks, \"k8s\"]\n---\n# Runbook\n\nTexto\n- um\n  - [ ] dois\n1. três\n> [!warning]- Cuidado\n> com **isto**\n```bash\nkubectl get nodes\n\n```\n| a | b |\n|---|:-:|\n| 1 | 2 |\n---\n![[Runbook EKS]]\n> só citação\r\n";
        let doc = render(text, &known);
        assert_eq!(doc.props_to, Some(6));
        assert_eq!(
            doc.props[0],
            Prop {
                name: "tags".into(),
                values: vec!["infra".into(), "aws".into()]
            }
        );
        assert_eq!(doc.props[1].values, ["2026-12-12"]);
        assert_eq!(doc.props[2].values, ["eks", "k8s"]);
        assert_eq!(
            kinds(&doc),
            [
                (7, 7, "heading"),
                (9, 9, "text"),
                (10, 10, "item"),
                (11, 11, "item"),
                (12, 12, "item"),
                (13, 14, "quote"),
                (15, 18, "code"),
                (19, 21, "table"),
                (22, 22, "rule"),
                (23, 23, "embed"),
                (24, 24, "quote"),
            ]
        );
        assert_eq!(
            doc.blocks[3].block,
            Block::Item {
                depth: 1,
                number: None,
                task: Some(false),
                spans: vec![Span::new(Style::Text, "dois")]
            }
        );
        assert!(matches!(&doc.blocks[4].block, Block::Item { number: Some(n), .. } if n == "1."));
        let Block::Quote {
            callout,
            folded,
            title,
            lines,
        } = &doc.blocks[5].block
        else {
            panic!()
        };
        assert_eq!(
            (callout.as_deref(), *folded, title.len(), lines[0].len()),
            (Some("warning"), true, 1, 2)
        );
        assert_eq!(
            doc.blocks[6].block,
            Block::Code {
                lang: "bash".into(),
                text: "kubectl get nodes\n".into()
            }
        );
        let Block::Table { rows } = &doc.blocks[7].block else {
            panic!()
        };
        assert_eq!(rows.len(), 2, "the line under the head is no row");
        assert_eq!(
            doc.blocks[9].block,
            Block::Embed {
                target: "Runbook EKS".into(),
                to: Some("Infra/Runbook EKS.md".into())
            }
        );
        assert!(doc.words > 10 && doc.chars > doc.words);
    }

    #[test]
    fn a_picture_shows_where_the_vault_has_it_and_a_link_to_it_leads_nowhere() {
        // The app's resolver finds notes and pictures alike.
        let found = |target: &str| match target {
            "Pasted image 1.png" | "Pasted image 1.png|300" => {
                Some("Anexos/Pasted image 1.png".to_owned())
            }
            "Runbook EKS" => Some("Infra/Runbook EKS.md".to_owned()),
            _ => None,
        };
        let doc = render(
            "![[Pasted image 1.png|300]]\n![[Falta.JPG]]\n[[Pasted image 1.png]]\n![[Runbook EKS]]",
            &found,
        );
        assert_eq!(
            doc.blocks[0].block,
            Block::Image {
                target: "Pasted image 1.png".into(),
                to: Some("Anexos/Pasted image 1.png".into())
            }
        );
        assert_eq!(
            doc.blocks[1].block,
            Block::Image {
                target: "Falta.JPG".into(),
                to: None
            }
        );
        let Block::Text { spans } = &doc.blocks[2].block else {
            panic!()
        };
        assert_eq!(spans[0].to, None, "a picture is not a note to open");
        assert!(matches!(
            &doc.blocks[3].block,
            Block::Embed { to: Some(_), .. }
        ));
        // A path out of the vault, or hidden, is never shown.
        let out = |_: &str| Some("../fora.png".to_owned());
        assert!(matches!(
            render("![[fora.png]]", &out).blocks[0].block,
            Block::Image { to: None, .. }
        ));
        assert!(
            super::super::is_image_path("A/b.jpeg")
                && !super::super::is_image_path(".anexos/b.png")
        );
        assert!(!super::super::is_image_name(".png") && !super::super::is_image_name("x.svg"));
    }

    #[test]
    fn a_code_block_never_closed_runs_to_the_end_and_an_unclosed_head_is_text() {
        let doc = render("---\nsem fim\n```\n# não é título", &none);
        assert_eq!(doc.props_to, None);
        assert_eq!(
            kinds(&doc),
            [(0, 0, "rule"), (1, 1, "text"), (2, 3, "code")]
        );
        assert_eq!(kinds(&render("#tag e #2", &none)), [(0, 0, "text")]);
    }

    #[test]
    fn inside_a_line_each_style_is_found_once_and_nothing_else() {
        let spans = inline("Ver **o plan**, *antes* e ==isto==: `kubectl` em [[Runbook EKS|o runbook]] ou [[Nada]] https://example.com/a?b=1. #infra/aws [site](https://x.dev) ~~não~~", &known);
        let styles: Vec<(Style, &str)> = spans
            .iter()
            .filter(|s| s.style != Style::Text)
            .map(|s| (s.style, s.text.as_str()))
            .collect();
        assert_eq!(
            styles,
            [
                (Style::Bold, "o plan"),
                (Style::Italic, "antes"),
                (Style::Mark, "isto"),
                (Style::Code, "kubectl"),
                (Style::Link, "o runbook"),
                (Style::Link, "Nada"),
                (Style::Url, "https://example.com/a?b=1"),
                (Style::Tag, "#infra/aws"),
                (Style::Url, "site"),
                (Style::Strike, "não"),
            ]
        );
        let links: Vec<Option<&str>> = spans
            .iter()
            .filter(|s| s.style == Style::Link)
            .map(|s| s.to.as_deref())
            .collect();
        assert_eq!(links, [Some("Infra/Runbook EKS.md"), None]);
        let plain = |s: &str| inline(s, &none).iter().all(|x| x.style == Style::Text);
        for text in [
            "2 * 3 * 4",
            "snake_case_name",
            "a ** b",
            "[link](javascript:alert(1))",
            "issue#12",
            "<b>x</b>",
        ] {
            assert!(plain(text), "{text}");
        }
        assert_eq!(
            inline("<b>x</b>", &none)[0].text,
            "<b>x</b>",
            "markup is only text"
        );
    }

    #[test]
    fn enter_continues_a_list_and_ends_it_on_an_empty_marker() {
        let at = |text: &str| text.encode_utf16().count();
        let go = |text: &str| enter(text, at(text));
        assert_eq!(
            go("- um"),
            Entered {
                text: "- um\n- ".into(),
                caret: 7
            }
        );
        assert_eq!(go("\t- [x] feito").text, "\t- [x] feito\n\t- [ ] ");
        assert_eq!(go("9. nove").text, "9. nove\n10. ");
        assert_eq!(go("> citação").text, "> citação\n> ");
        assert_eq!(
            go("texto"),
            Entered {
                text: "texto\n".into(),
                caret: 6
            }
        );
        assert_eq!(
            go("- um\n- "),
            Entered {
                text: "- um\n".into(),
                caret: 5
            }
        );
        assert_eq!(go("- um\n  - [ ] ").text, "- um\n");
        assert_eq!(go("> a\n> ").text, "> a\n");
        // In the middle of a line, what follows goes to the next one.
        let text = "- ação aqui";
        assert_eq!(
            enter(text, 6),
            Entered {
                text: "- ação\n-  aqui".into(),
                caret: 9
            }
        );
    }

    #[test]
    fn a_checkbox_click_writes_only_its_mark() {
        let text = "# T\n- [ ] um\r\n\t- [x] dois\n- três";
        assert_eq!(
            toggle_task(text, 1).as_deref(),
            Some("# T\n- [x] um\r\n\t- [x] dois\n- três")
        );
        assert_eq!(
            toggle_task(text, 2).as_deref(),
            Some("# T\n- [ ] um\r\n\t- [ ] dois\n- três")
        );
        assert_eq!(toggle_task(text, 3), None);
        assert_eq!(toggle_task(text, 0), None);
        assert_eq!(toggle_task(text, 9), None);
        assert_eq!(
            toggle_task("1. [/] meio", 0).as_deref(),
            Some("1. [ ] meio")
        );
    }
}
