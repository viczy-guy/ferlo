use super::*;

/// An ADF document, also when it came as its JSON text.
pub(super) fn adf(value: &Value) -> Option<Value> {
    if value["type"] == "doc" && value["content"].is_array() {
        return Some(value.clone());
    }
    let text = value.as_str()?.trim_start();
    if !text.starts_with('{') || text.len() > MAX_BODY * 4 {
        return None;
    }
    serde_json::from_str::<Value>(text)
        .ok()
        .filter(|v| v["type"] == "doc" && v["content"].is_array())
}

/// Its blocks, the document as read, and whether it can go back whole;
/// `newer`, read with the newer connector, whose edits take no ADF.
pub(super) fn body_of(
    value: &Value,
    sites: &BTreeSet<String>,
    newer: bool,
) -> (Vec<Block>, Value, bool) {
    if let Some(doc) = adf(value) {
        let nodes = doc["content"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let blocks: Vec<Block> = nodes
            .iter()
            .take(MAX_BLOCKS)
            .map(|n| block(n, sites))
            .collect();
        let editable = nodes.len() <= MAX_BLOCKS && !newer;
        return (blocks, doc, editable);
    }
    if let Some(md) = value
        .as_str()
        .filter(|text| newer && !text.trim_start().starts_with('<'))
    {
        // As the JiraBot asks for it, to read: it leaves out what it cannot say.
        let blocks = md_nodes(&cap(&clean(md), MAX_BODY))
            .iter()
            .take(MAX_BLOCKS)
            .map(|n| block(n, sites))
            .collect();
        return (blocks, Value::Null, false);
    }
    // Markdown or HTML, as the other connector sends it: read only.
    let text = value.as_str().map(strip_tags).unwrap_or_default();
    let blocks = read_answer(&cap(&text, MAX_BODY), sites)
        .into_iter()
        .map(|line| Block {
            kind: if line.item {
                BlockKind::Bullets
            } else {
                BlockKind::Paragraph
            },
            level: 0,
            text: line.pieces.iter().map(|p| p.text.as_str()).collect(),
            lines: vec![line],
            rows: Vec::new(),
            label: None,
            editable: false,
        })
        .collect();
    (blocks, Value::Null, false)
}

/// HTML's text, a line per block: what the other connector sends for rich text.
fn strip_tags(text: &str) -> String {
    if !text.trim_start().starts_with('<') {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut tag = false;
    for c in text.chars() {
        match c {
            '<' => {
                tag = true;
                out.push('\n');
            }
            '>' => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

/// A comment's lines, whatever its format.
pub(super) fn plain_lines(value: &Value, sites: &BTreeSet<String>, max: usize) -> Vec<Line> {
    let text = match adf(value) {
        Some(doc) => doc["content"]
            .as_array()
            .into_iter()
            .flatten()
            .take(MAX_BLOCKS)
            .map(|n| block(n, sites).text)
            .collect::<Vec<_>>()
            .join("\n"),
        None => value.as_str().map(strip_tags).unwrap_or_default(),
    };
    read_answer(&cap(&clean(&text), max), sites)
}

pub(super) fn children(node: &Value) -> &[Value] {
    node["content"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
}

/// One top-level node as a block.
pub(super) fn block(node: &Value, sites: &BTreeSet<String>) -> Block {
    block_at(node, sites, 0)
}

fn block_at(node: &Value, sites: &BTreeSet<String>, depth: usize) -> Block {
    let mut out = Block {
        kind: BlockKind::Other,
        level: 0,
        lines: Vec::new(),
        rows: Vec::new(),
        label: None,
        text: String::new(),
        editable: false,
    };
    let kind = node["type"].as_str().unwrap_or_default();
    match kind {
        "paragraph" | "heading" => {
            let (lines, text, simple) = inline(children(node), sites);
            out.lines = lines;
            out.editable = simple;
            if kind == "heading" {
                let level = node["attrs"]["level"].as_u64().unwrap_or(1).clamp(1, 6) as u8;
                out.kind = BlockKind::Heading;
                out.level = level;
                out.text = format!("{} {}", "#".repeat(level.into()), text.replace('\n', " "));
            } else {
                out.kind = BlockKind::Paragraph;
                out.text = text.split('\n').map(guarded).collect::<Vec<_>>().join("\n");
            }
        }
        "bulletList" | "orderedList" => {
            out.kind = if kind == "bulletList" {
                BlockKind::Bullets
            } else {
                BlockKind::Numbers
            };
            out.editable = true;
            let mut texts = Vec::new();
            list(node, 0, sites, &mut out, &mut texts);
            out.text = texts.join("\n");
        }
        "codeBlock" => {
            out.kind = BlockKind::Code;
            out.label = node["attrs"]["language"].as_str().map(|l| cap(l, 30));
            let code: String = children(node)
                .iter()
                .filter_map(|t| t["text"].as_str())
                .collect();
            out.lines = code
                .lines()
                .map(|l| Line {
                    item: false,
                    pieces: vec![Piece {
                        text: l.to_owned(),
                        code: true,
                        ..Piece::default()
                    }],
                })
                .collect();
            out.text = format!(
                "```{}\n{code}\n```",
                out.label.as_deref().unwrap_or_default()
            );
            out.editable = true;
        }
        "blockquote" => {
            out.kind = BlockKind::Quote;
            out.editable = children(node).iter().all(|c| c["type"] == "paragraph");
            let mut texts = Vec::new();
            for child in children(node) {
                let (lines, text, simple) = inline(children(child), sites);
                out.editable &= simple;
                out.lines.extend(lines);
                texts.push(
                    text.lines()
                        .map(|l| format!("> {l}"))
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
            }
            out.text = texts.join("\n>\n");
        }
        "rule" => {
            out.kind = BlockKind::Rule;
            out.text = "---".into();
        }
        "table" => {
            out.kind = BlockKind::Table;
            for row in children(node).iter().take(MAX_ROWS) {
                let cells: Vec<String> = children(row)
                    .iter()
                    .take(MAX_CELLS)
                    .map(|cell| cap(&words(cell, 0).replace('|', "/"), MAX_CELL))
                    .collect();
                out.text.push_str(&format!("| {} |\n", cells.join(" | ")));
                if out.rows.is_empty() {
                    out.text
                        .push_str(&format!("|{}\n", " --- |".repeat(cells.len())));
                }
                out.rows.push(cells);
            }
            out.text = table_text(node).unwrap_or_else(|| out.text.trim_end().to_owned());
        }
        "mediaSingle" | "mediaGroup" | "media" => {
            out.kind = BlockKind::Media;
            out.text = "[media]".into();
        }
        _ => {
            out.kind = match kind {
                "panel" => BlockKind::Panel,
                "expand" | "nestedExpand" => BlockKind::Expand,
                _ => BlockKind::Other,
            };
            out.label = node["attrs"]["panelType"]
                .as_str()
                .or(node["attrs"]["title"].as_str())
                .map(|l| cap(l, 120));
            for child in children(node).iter().filter(|_| depth < MAX_DEPTH) {
                let shown = block_at(child, sites, depth + 1);
                out.lines.extend(shown.lines);
            }
            let inner = words(node, 0);
            out.text = match &out.label {
                Some(label) => format!("[{label}] {inner}"),
                None => inner,
            };
        }
    }
    // Cut to fit: its Markdown would lose the rest.
    out.editable &= out.text.chars().count() <= MAX_BLOCK;
    out.text = cap(&out.text, MAX_BLOCK);
    out
}

/// A table's Markdown with its cells' marks, when each cell is one line and
/// none of it would be cut.
fn table_text(node: &Value) -> Option<String> {
    let none = BTreeSet::new();
    let rows = children(node);
    let mut lines = Vec::new();
    for row in rows {
        let mut cells = Vec::new();
        for cell in children(row) {
            let text = match children(cell) {
                [] => String::new(),
                [one] if one["type"] == "paragraph" => inline(children(one), &none).1,
                _ => return None,
            };
            if text.contains(['|', '\n']) || text.chars().count() > MAX_CELL {
                return None;
            }
            cells.push(text.trim().to_owned());
        }
        lines.push(format!("| {} |", cells.join(" | ")));
        if lines.len() == 1 {
            lines.push(format!("|{}", " --- |".repeat(cells.len())));
        }
        if cells.len() > MAX_CELLS {
            return None;
        }
    }
    (rows.len() <= MAX_ROWS).then(|| lines.join("\n"))
}

/// A list's items, nested ones indented in its Markdown.
fn list(
    node: &Value,
    depth: usize,
    sites: &BTreeSet<String>,
    out: &mut Block,
    texts: &mut Vec<String>,
) {
    let numbered = node["type"] == "orderedList";
    for (at, item) in children(node).iter().enumerate() {
        let mark = if numbered {
            format!("{}.", at + 1)
        } else {
            "-".into()
        };
        let mut first = true;
        for part in children(item) {
            match part["type"].as_str() {
                Some("paragraph") => {
                    let (lines, text, simple) = inline(children(part), sites);
                    out.editable &= simple && first;
                    let pieces: Vec<Piece> = lines.into_iter().flat_map(|l| l.pieces).collect();
                    out.lines.push(Line { item: true, pieces });
                    texts.push(format!(
                        "{}{mark} {}",
                        "  ".repeat(depth),
                        text.replace('\n', " ")
                    ));
                    first = false;
                }
                Some("bulletList" | "orderedList") if depth < MAX_DEPTH => {
                    list(part, depth + 1, sites, out, texts)
                }
                _ => {
                    out.editable = false;
                    texts.push(format!("{}{mark} {}", "  ".repeat(depth), words(part, 0)));
                }
            }
        }
    }
}

/// A node's words, plain.
pub(super) fn words(node: &Value, depth: usize) -> String {
    if depth > MAX_DEPTH {
        return String::new();
    }
    if let Some(text) = node["text"].as_str() {
        return clean(text);
    }
    let attrs = &node["attrs"];
    if let Some(text) = attrs["text"].as_str().or(attrs["shortName"].as_str()) {
        return clean(text);
    }
    let parts: Vec<String> = children(node)
        .iter()
        .map(|c| words(c, depth + 1))
        .filter(|w| !w.is_empty())
        .collect();
    let inline = node["type"] == "paragraph" || node["type"] == "heading";
    parts.join(if inline { "" } else { " " })
}

/// Inline nodes: the lines drawn, their Markdown, and whether nothing in them
/// would be lost going back from it.
fn inline(nodes: &[Value], sites: &BTreeSet<String>) -> (Vec<Line>, String, bool) {
    let mut lines = vec![Line {
        item: false,
        pieces: Vec::new(),
    }];
    let mut text = String::new();
    let mut simple = true;
    for node in nodes {
        let attrs = &node["attrs"];
        match node["type"].as_str() {
            Some("text") => {
                let words = clean(node["text"].as_str().unwrap_or_default());
                let mut piece = Piece {
                    text: words.clone(),
                    ..Piece::default()
                };
                let mut md = words.clone();
                let mut link = None;
                let mut em = false;
                for mark in node["marks"].as_array().into_iter().flatten() {
                    match mark["type"].as_str() {
                        Some("strong") => piece.strong = true,
                        Some("code") => piece.code = true,
                        Some("em") => em = true,
                        Some("link") => link = mark["attrs"]["href"].as_str().map(str::to_owned),
                        _ => simple = false,
                    }
                }
                if piece.code {
                    md = format!("`{md}`");
                } else {
                    md = escaped(&words);
                    if em {
                        md = format!("*{md}*");
                    }
                    if piece.strong {
                        md = format!("**{md}**");
                    }
                }
                if let Some(href) = link {
                    md = format!("[{md}]({href})");
                    piece.url = is_page(&href, sites).then_some(href);
                }
                text.push_str(&md);
                if let Some(line) = lines.last_mut() {
                    line.pieces.push(piece);
                }
            }
            Some("hardBreak") => {
                text.push('\n');
                lines.push(Line {
                    item: false,
                    pieces: Vec::new(),
                });
            }
            Some(kind) => {
                // A mention, a status, an emoji, a date, a link card: drawn, but its Markdown would lose it.
                simple = false;
                let words = attrs["text"]
                    .as_str()
                    .or(attrs["shortName"].as_str())
                    .or(attrs["url"].as_str())
                    .map(clean)
                    .unwrap_or_else(|| words(node, 0));
                let strong = kind == "status";
                text.push_str(&words);
                if let Some(line) = lines.last_mut() {
                    line.pieces.push(Piece {
                        text: words,
                        strong,
                        ..Piece::default()
                    });
                }
            }
            None => {}
        }
    }
    lines.retain(|l| !l.pieces.is_empty());
    (lines, text, simple)
}

/// The marks an [`inline_nodes`] text has: a `\\` before one says it is none.
const MARKS: [char; 5] = ['\\', '*', '`', '[', '<'];

/// Words as Markdown, their marks escaped when it would read them as more
/// than words ("2 * 3 * 4").
pub(super) fn escaped(words: &str) -> String {
    // Longer than a block is changed here: shown as it is.
    if !words.contains(MARKS) || words.len() > MAX_BLOCK * 4 {
        return words.to_owned();
    }
    if let [one] = &inline_nodes(words)[..] {
        // A `\\` at its end would take the mark after it.
        let last = words.ends_with('\\');
        if !last && one["text"] == *words && one.get("marks").is_none() {
            return words.to_owned();
        }
    }
    let mut out = String::new();
    for c in words.chars() {
        if MARKS.contains(&c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A paragraph's line, escaped when alone it would be another block ("1. Um").
fn guarded(line: &str) -> String {
    let first = line.trim_start();
    let at = line.len() - first.len();
    let like = first.starts_with(['-', '*', '#', '>', '|', '[', '`'])
        || first.starts_with(|c: char| c.is_ascii_digit());
    if !like || matches!(&md_nodes(line)[..], [one] if one["type"] == "paragraph") {
        return line.to_owned();
    }
    let digits = first.bytes().take_while(u8::is_ascii_digit).count();
    format!("{}\\{}", &line[..at + digits], &first[digits..])
}

/// What is before the first `mark` not escaped, and after it.
pub(super) fn until<'a>(text: &'a str, mark: &str) -> Option<(&'a str, &'a str)> {
    let mut from = 0;
    loop {
        let at = from + text[from..].find(mark)?;
        let slashes = text[..at].bytes().rev().take_while(|b| *b == b'\\');
        if slashes.count() % 2 == 0 {
            return Some((&text[..at], &text[at + mark.len()..]));
        }
        from = at + 1;
    }
}
