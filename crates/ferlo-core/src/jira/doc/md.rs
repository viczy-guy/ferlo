use super::*;

/// Markdown's inline marks as ADF text nodes: `**strong**`, `*em*`, `` `code` ``, `[text](https://…)`.
pub(super) fn inline_nodes(text: &str) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let push = |out: &mut Vec<Value>, words: &str, marks: Vec<Value>| {
        if words.is_empty() {
            return;
        }
        let mut node = json!({ "type": "text", "text": words });
        if !marks.is_empty() {
            node["marks"] = Value::Array(marks);
        }
        out.push(node);
    };
    for (at, line) in text.split('\n').enumerate() {
        if at > 0 {
            out.push(json!({ "type": "hardBreak" }));
        }
        let mut plain = String::new();
        let mut rest = line;
        let mut marks: Vec<Value> = Vec::new();
        while let Some(c) = rest.chars().next() {
            let mark = rest[c.len_utf8()..].chars().next();
            if let Some(mark) = mark.filter(|m| c == '\\' && m.is_ascii_punctuation()) {
                plain.push(mark);
                rest = &rest[2..];
                continue;
            }
            let found = if let Some((code, after)) =
                rest.strip_prefix('`').and_then(|r| r.split_once('`'))
            {
                Some((code.to_owned(), vec![json!({ "type": "code" })], after))
            } else if let Some((inner, after)) =
                rest.strip_prefix("**").and_then(|r| until(r, "**"))
            {
                Some((inner.to_owned(), vec![json!({ "type": "strong" })], after))
            } else if let Some((inner, after)) = rest
                .strip_prefix('*')
                .filter(|r| !r.starts_with('*'))
                .and_then(|r| until(r, "*"))
            {
                Some((inner.to_owned(), vec![json!({ "type": "em" })], after))
            } else {
                link_at(rest).map(|(label, href, after)| {
                    (
                        label.to_owned(),
                        vec![json!({ "type": "link", "attrs": { "href": href } })],
                        after,
                    )
                })
            };
            match found {
                Some((inner, kinds, after)) if !inner.is_empty() => {
                    push(&mut out, &plain, marks.clone());
                    plain.clear();
                    // `**[x](u)**` and `[**x**](u)`: both marks on it.
                    if kinds[0]["type"] == "code" {
                        push(&mut out, &inner, kinds);
                    } else {
                        for one in inline_nodes(&inner) {
                            let mut kinds = kinds.clone();
                            kinds.extend(one["marks"].as_array().cloned().unwrap_or_default());
                            push(&mut out, one["text"].as_str().unwrap_or_default(), kinds);
                        }
                    }
                    rest = after;
                    marks.clear();
                }
                _ => {
                    plain.push(c);
                    rest = &rest[c.len_utf8()..];
                }
            }
        }
        push(&mut out, &plain, marks);
    }
    out
}

/// `[label](https://…)` at the start of `text`, or `<https://…>`, its address its label.
fn link_at(text: &str) -> Option<(&str, &str, &str)> {
    if let Some((href, after)) = text.strip_prefix('<').and_then(|t| t.split_once('>')) {
        let whole = !href.contains(|c: char| c.is_whitespace() || matches!(c, '<' | '(' | ')'));
        return (whole && (href.starts_with("https://") || href.starts_with("http://")))
            .then_some((href, href, after));
    }
    let (label, rest) = text.strip_prefix('[')?.split_once("](")?;
    let end = super::link_end(rest)?;
    let href = &rest[..end];
    (href.starts_with("https://") || href.starts_with("http://") || href.starts_with("mailto:"))
        .then_some((label, href, &rest[end + 1..]))
        .filter(|(label, href, _)| !label.contains('[') && !href.contains(char::is_whitespace))
}

fn paragraph(text: &str) -> Value {
    let content = inline_nodes(text);
    if content.is_empty() {
        json!({ "type": "paragraph" })
    } else {
        json!({ "type": "paragraph", "content": content })
    }
}

/// A list's item: its marker's width and its words; `None` for any other line.
fn item_of(line: &str) -> Option<(usize, bool, &str)> {
    let words = line.trim_start();
    let indent = line.len() - words.len();
    if let Some(rest) = words.strip_prefix("- ").or(words.strip_prefix("* ")) {
        return Some((indent, false, rest));
    }
    let (number, rest) = words.split_once(". ")?;
    (!number.is_empty() && number.len() <= 4 && number.bytes().all(|b| b.is_ascii_digit()))
        .then_some((indent, true, rest))
}

/// Lines of list items as one list, nested by their indent, `depth` lists
/// in: never past [`MAX_LIST_DEPTH`], where deeper items stay. The editor
/// shows lists only [`MAX_DEPTH`] deep, so such a text is never read whole:
/// it is read only.
fn list_node(items: &[(usize, bool, &str)], depth: usize) -> Value {
    let Some(&(base, numbered, _)) = items.first() else {
        return json!({ "type": "bulletList", "content": [] });
    };
    let mut content: Vec<Value> = Vec::new();
    let mut at = 0;
    while at < items.len() {
        let (_, _, words) = items[at];
        let inner_end = items[at + 1..]
            .iter()
            .position(|(indent, ..)| *indent <= base || depth + 1 >= MAX_LIST_DEPTH)
            .map_or(items.len(), |p| at + 1 + p);
        let mut parts = vec![paragraph(words)];
        if inner_end > at + 1 {
            parts.push(list_node(&items[at + 1..inner_end], depth + 1));
        }
        content.push(json!({ "type": "listItem", "content": parts }));
        at = inner_end;
    }
    json!({ "type": if numbered { "orderedList" } else { "bulletList" }, "content": content })
}

/// The panels a line opens with "[info] …", as a panel's block reads.
const PANELS: [&str; 5] = ["info", "note", "warning", "error", "success"];

/// "[info] words": a panel's kind and its words.
fn panel_of(line: &str) -> Option<(&str, &str)> {
    let (kind, words) = line.trim().strip_prefix('[')?.split_once("] ")?;
    PANELS.contains(&kind).then_some((kind, words))
}

/// "| a | b |": a table's row, its cells; none when it is more than a table
/// is read back with, so nothing of it is left out of what you are shown.
fn row_of(line: &str) -> Option<Vec<&str>> {
    let inner = line.trim().strip_prefix('|')?.strip_suffix('|')?;
    let cells: Vec<&str> = inner.split('|').map(str::trim).collect();
    (cells.len() <= MAX_CELLS && cells.iter().all(|c| c.chars().count() <= MAX_CELL))
        .then_some(cells)
}

/// "| --- | :-: |": under a table's head.
fn is_rule_row(line: &str) -> bool {
    row_of(line).is_some_and(|cells| {
        cells.iter().all(|c| {
            let dashes = c.trim_matches(':');
            !dashes.is_empty() && dashes.bytes().all(|b| b == b'-')
        })
    })
}

fn table_node(rows: &[Vec<&str>]) -> Value {
    let content: Vec<Value> = rows
        .iter()
        .enumerate()
        .map(|(at, cells)| {
            let kind = if at == 0 { "tableHeader" } else { "tableCell" };
            let cells: Vec<Value> = cells
                .iter()
                .map(|c| json!({ "type": kind, "content": [paragraph(c)] }))
                .collect();
            json!({ "type": "tableRow", "content": cells })
        })
        .collect();
    json!({ "type": "table", "content": content })
}

/// Markdown as ADF nodes: headings, paragraphs, lists, code, quotes, rules,
/// tables ("| a | b |" over "| --- | --- |") and panels ("[info] …").
pub fn md_nodes(md: &str) -> Vec<Value> {
    let lines: Vec<&str> = md.lines().collect();
    let mut out = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        let words = line.trim();
        if words.is_empty() {
            at += 1;
            continue;
        }
        if let Some(language) = words.strip_prefix("```") {
            let end = lines[at + 1..]
                .iter()
                .position(|l| l.trim() == "```")
                .map_or(lines.len(), |p| at + 1 + p);
            let code = lines[at + 1..end].join("\n");
            let mut node = json!({ "type": "codeBlock" });
            if !language.trim().is_empty() {
                node["attrs"] = json!({ "language": language.trim() });
            }
            if !code.is_empty() {
                node["content"] = json!([{ "type": "text", "text": code }]);
            }
            out.push(node);
            at = end + 1;
            continue;
        }
        let hashes = words.bytes().take_while(|b| *b == b'#').count();
        if (1..=6).contains(&hashes) && words[hashes..].starts_with(' ') {
            let mut node = paragraph(words[hashes..].trim());
            node["type"] = json!("heading");
            node["attrs"] = json!({ "level": hashes });
            out.push(node);
            at += 1;
            continue;
        }
        if words == "---" || words == "***" {
            out.push(json!({ "type": "rule" }));
            at += 1;
            continue;
        }
        if let Some((kind, said)) = panel_of(line) {
            out.push(json!({ "type": "panel", "attrs": { "panelType": kind }, "content": [paragraph(said)] }));
            at += 1;
            continue;
        }
        if let (Some(head), true) = (
            row_of(line),
            lines.get(at + 1).is_some_and(|l| is_rule_row(l)),
        ) {
            let mut rows = vec![head];
            let mut end = at + 2;
            while let Some(cells) = lines.get(end).and_then(|l| row_of(l)) {
                rows.push(cells);
                end += 1;
            }
            // Longer than a table is read back: its lines as they are, none lost.
            if rows.len() <= MAX_ROWS {
                out.push(table_node(&rows));
                at = end;
                continue;
            }
        }
        if item_of(line).is_some() {
            let mut items: Vec<(usize, bool, &str)> = Vec::new();
            while let Some(line) = lines.get(at) {
                if let Some(item) = item_of(line) {
                    items.push(item);
                    at += 1;
                    continue;
                }
                // After a blank line, one further in is the same list still;
                // so is the number after an inner list's end.
                let base = items[0].0;
                let next = lines.get(at + 1).copied().unwrap_or_default();
                let same = item_of(next).is_some_and(|(indent, numbered, _)| {
                    indent > base
                        || (indent == base
                            && numbered
                            && !next.trim_start().starts_with("1.")
                            && items.last().is_some_and(|(last, ..)| *last > base))
                });
                if !line.trim().is_empty() || !same {
                    break;
                }
                at += 1;
            }
            out.push(list_node(&items, 0));
            continue;
        }
        if words.starts_with('>') {
            let mut quoted = Vec::new();
            while let Some(rest) = lines.get(at).and_then(|l| l.trim().strip_prefix('>')) {
                quoted.push(rest.strip_prefix(' ').unwrap_or(rest));
                at += 1;
            }
            let content: Vec<Value> = quoted
                .split(|l| l.trim().is_empty())
                .filter(|p| !p.is_empty())
                .map(|p| paragraph(&p.join("\n")))
                .collect();
            out.push(json!({ "type": "blockquote", "content": content }));
            continue;
        }
        let mut text = Vec::new();
        while let Some(l) = lines.get(at).filter(|l| {
            let w = l.trim();
            !w.is_empty()
                && !w.starts_with("```")
                && !w.starts_with('#')
                && !w.starts_with('>')
                && item_of(l).is_none()
                && panel_of(l).is_none()
                && row_of(l).is_none()
        }) {
            text.push(l.trim());
            at += 1;
        }
        if text.is_empty() {
            // A line that starts like something else and is not: as it is.
            text.push(words);
            at += 1;
        }
        out.push(paragraph(&text.join("\n")));
    }
    out
}

/// The texts of `md` as this page's blocks would show them.
pub fn md_blocks(md: &str) -> Vec<String> {
    let none = BTreeSet::new();
    md_nodes(md).iter().map(|n| block(n, &none).text).collect()
}

/// The longest run of the same texts in both, as pairs of places: each in
/// its own where that is as long.
pub(super) fn common(a: &[String], b: &[String]) -> Vec<(usize, usize)> {
    let mut table = vec![vec![0u32; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            table[i][j] = if a[i] == b[j] {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            out.push((i, j));
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    let same = (0..a.len().min(b.len())).filter(|i| a[*i] == b[*i]);
    let same: Vec<_> = same.map(|i| (i, i)).collect();
    if same.len() == out.len() {
        same
    } else {
        out
    }
}
