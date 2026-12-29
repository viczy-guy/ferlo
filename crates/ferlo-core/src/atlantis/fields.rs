//! The lines of a Terraform block, told field by field (#324).

use super::cover::{cover, names_one, start};
use super::sheet::{Field, Shown, MAX_FIELDS, MAX_LINE_CHARS, MAX_VALUE_CHARS};
use super::*;
use crate::notes::secrets::mask;

const MAX_DIFF: usize = 400;
/// A block of up to this many plain fields is told field by field.
const FLAT: usize = 12;

/// How deep in brackets and texts of many lines the words are.
#[derive(Default)]
pub(super) struct Nest {
    pub(super) depth: usize,
    /// In a "<<-EOT" text: what ends it.
    pub(super) end: Option<String>,
}

impl Nest {
    pub(super) fn take(&mut self, words: &str) {
        let (_, words) = signed(words);
        if let Some(end) = &self.end {
            if closes(words, end) {
                self.end = None;
                self.depth -= 1;
            }
            return;
        }
        if words.starts_with(['}', ']', ')']) {
            self.depth = self.depth.saturating_sub(1);
        }
        let (words, _) = forced(words);
        if let Some(at) = words.rfind("<<") {
            let end = words[at + 2..].trim_start_matches(['-', '~']);
            if !end.is_empty() && end.bytes().all(|b| b.is_ascii_uppercase() || b == b'_') {
                self.end = Some(end.to_owned());
                self.depth += 1;
                return;
            }
        }
        if words.ends_with(['{', '[', '(']) {
            self.depth += 1;
        }
    }
}

/// Whether the words end a "<<-EOT" text.
fn closes(words: &str, end: &str) -> bool {
    words
        .strip_prefix(end)
        .is_some_and(|r| r.is_empty() || r.starts_with(" ->") || r.starts_with(" #"))
}

/// "~ name = 1" → "~", "name = 1".
pub(super) fn signed(words: &str) -> (&str, &str) {
    ["-/+ ", "+/- ", "+ ", "- ", "~ ", "<= "]
        .iter()
        .find_map(|s| Some((s.trim_end(), words.strip_prefix(s)?.trim_start())))
        .unwrap_or(("", words))
}

/// The words without Terraform's own at their end, and whether those say
/// that it is why the resource is replaced.
fn forced(words: &str) -> (&str, bool) {
    const ENDS: [(&str, bool); 3] = [
        ("# forces replacement", true),
        ("# whitespace changes force replacement", true),
        ("# whitespace changes", false),
    ];
    ENDS.iter()
        .find_map(|(end, forces)| Some((words.strip_suffix(end)?.trim_end(), *forces)))
        .unwrap_or((words, false))
}

#[derive(Default)]
pub(super) struct Fields {
    pub(super) fields: Vec<Field>,
    pub(super) later: Vec<String>,
    pub(super) same: u32,
    pub(super) cut: bool,
}

/// The fields of a block's body. `all`: the ones known later among the
/// others, as an output is.
pub(super) fn fields(body: &[&str], all: bool) -> Fields {
    let mut out = Fields::default();
    let mut at = 0;
    // The `value` that follows is a credential's, by its `name`.
    let mut named = false;
    while let Some(line) = body.get(at) {
        let words = line.trim();
        let (sign, rest) = signed(words);
        let (rest, mut forces) = forced(rest);
        let mut nest = Nest::default();
        nest.take(words);
        let text = nest.end.clone();
        let from = at + 1;
        at += 1;
        while nest.depth > 0 && at < body.len() {
            nest.take(body[at].trim());
            at += 1;
        }
        if words.is_empty() {
            continue;
        }
        if let Some(note) = words.strip_prefix("# (") {
            // "# (27 unchanged attributes hidden)".
            if note.contains("unchanged") {
                let n = note.split(' ').next().and_then(|n| n.parse().ok());
                out.same = out.same.saturating_add(n.unwrap_or(0));
            }
            continue;
        }
        if words.starts_with('#') {
            continue;
        }
        let (name, value) = match rest.split_once(" = ") {
            Some((name, value)) => (name, Some(value)),
            None => (rest.trim_end_matches(['{', '[', '(']), None),
        };
        let name = start(name.trim().trim_matches('"'), MAX_NAME_CHARS);
        if matches!(name, "name" | "key") {
            named = value.is_some_and(names_one);
        }
        if sign.is_empty() {
            out.same = out.same.saturating_add(1);
            continue;
        }
        if out.fields.len() >= MAX_FIELDS {
            out.cut = true;
            break;
        }
        let by = if named && name == "value" {
            "password"
        } else {
            name
        };
        let name = mask(name);
        if at == from {
            let (before, after) = sides(sign, value.unwrap_or(rest));
            let cut = before.is_some_and(long) || after.is_some_and(long);
            let (before, after) = (
                before.and_then(|v| shown(by, v)),
                after.and_then(|v| shown(by, v)),
            );
            if after == Some(Shown::Later) && !forces && !all {
                out.later.push(name);
            } else {
                out.fields.push(Field {
                    name,
                    before,
                    after,
                    forces,
                    cut,
                    diff: Vec::new(),
                });
            }
            continue;
        }
        let end = if nest.depth > 0 { at } else { at - 1 };
        let inside = &body[from..end];
        let (closing, why) = forced(if nest.depth > 0 { "" } else { body[end].trim() });
        forces |= why;
        let later = closing.ends_with("-> (known after apply)");
        let plain = !later
            && value.is_none_or(|v| v == "{")
            && inside.len() <= FLAT
            && inside.iter().all(|l| {
                let mut nest = Nest::default();
                nest.take(l.trim());
                nest.depth == 0
            });
        if plain {
            let read = fields(inside, all);
            let under = |inner: String| format!("{name}.{inner}");
            // Why the whole block is replaced is said once.
            let told = forces && !read.fields.iter().any(|f| f.forces);
            if read.fields.is_empty() && (told || read.later.is_empty()) {
                // Nothing in it to tell the block by.
                let covered = |l: &&str| l.trim().starts_with('#') && l.contains("sensitive");
                let after = match sign {
                    "-" => None,
                    _ if inside.iter().any(covered) => Some(Shown::Hidden),
                    _ if !read.later.is_empty() => Some(Shown::Later),
                    _ => Some(Shown::Text("{}".into())),
                };
                out.fields.push(Field {
                    name: name.clone(),
                    after,
                    forces,
                    ..Field::default()
                });
            }
            out.same = out.same.saturating_add(read.same);
            out.cut |= read.cut;
            out.fields.extend(read.fields.into_iter().map(|f| Field {
                name: under(f.name),
                forces: f.forces || told,
                ..f
            }));
            out.later.extend(read.later.into_iter().map(under));
        } else {
            let close = if nest.depth > 0 { 0 } else { indent(body[end]) };
            let (diff, cut) = diff(sign, inside, text.map(|end| (end, close)));
            out.cut |= cut;
            out.fields.push(Field {
                name,
                after: later.then_some(Shown::Later),
                forces,
                diff,
                ..Field::default()
            });
        }
    }
    out
}

/// What a field was and what it becomes.
fn sides<'a>(sign: &str, value: &'a str) -> (Option<&'a str>, Option<&'a str>) {
    match (sign, arrow(value)) {
        ("+", _) => (None, Some(value)),
        ("-", Some((before, _))) => (Some(before), None),
        ("-", None) => (Some(value), None),
        (_, Some((before, "null"))) => (Some(before), None),
        (_, Some((before, after))) => (Some(before), Some(after)),
        (_, None) => (None, Some(value)),
    }
}

/// `"a -> b" -> "c"`, at the arrow outside of the quotes.
pub(super) fn arrow(value: &str) -> Option<(&str, &str)> {
    let (mut quoted, mut escaped) = (false, false);
    for (at, c) in value.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '-' if !quoted && value[at..].starts_with("-> ") => {
                return Some((value[..at].trim_end(), value[at + 3..].trim_start()));
            }
            _ => {}
        }
    }
    None
}

fn long(value: &str) -> bool {
    value.trim().chars().nth(MAX_VALUE_CHARS).is_some()
}

fn shown(name: &str, value: &str) -> Option<Shown> {
    let value = value.trim();
    Some(match value {
        "null" | "" => return None,
        "(known after apply)" => Shown::Later,
        "(sensitive value)" | "(sensitive)" | "<sensitive>" => Shown::Hidden,
        _ => {
            let text = crate::session::truncate(value, MAX_VALUE_CHARS);
            let said = format!("{name} = {}", start(value, 2 * MAX_VALUE_CHARS));
            if cover(&said) != said {
                Shown::Covered(text)
            } else {
                Shown::Text(text)
            }
        }
    })
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// A value of many lines, as lines in and out. `sign`, the whole block's: of
/// one that comes or goes whole, so does each line. `text`: it is a
/// "<<-EOT" one, by what ends it and where that is.
fn diff(sign: &str, inside: &[&str], text: Option<(String, usize)>) -> (Vec<String>, bool) {
    let mut out: Vec<(char, String)> = Vec::new();
    let mut nest = Nest::default();
    // Of the text it is in: where its lines begin, four after what ends it
    // (Terraform's sign goes two before), and the sign of the whole.
    let (mut column, mut all) = (0, sign);
    if let Some((end, close)) = text {
        (nest.depth, nest.end, column) = (1, Some(end), close + 4);
    }
    for (at, line) in inside.iter().enumerate() {
        let was = nest.end.is_some();
        nest.take(line.trim());
        if was && nest.end.is_some() {
            let sides = (line.get(..column), line.get(column..));
            let (mark, rest) = match (sides.0.map(str::trim), sides.1) {
                (Some(mark @ ("" | "+" | "-")), Some(rest)) => (mark, rest),
                _ => ("", line.trim()),
            };
            let mark = if mark.is_empty() { all } else { mark };
            let c = match mark {
                "+" => '+',
                "-" => '-',
                _ => ' ',
            };
            out.push((c, format!("{}{rest}", " ".repeat(column.min(200)))));
            continue;
        }
        let deep = indent(line);
        let (own, rest) = signed(line.trim());
        if let Some(end) = nest.end.as_deref() {
            let close = inside[at + 1..]
                .iter()
                .find(|l| closes(signed(l.trim()).1, end));
            column = close.map_or(0, |l| indent(l)) + 4;
            all = if own.is_empty() { sign } else { own };
        }
        let (rest, _) = forced(rest);
        let deep = if own.is_empty() {
            deep
        } else {
            deep + own.len() + 1
        };
        let pad = " ".repeat(deep.min(200));
        let mut add = |c: char, words: &str| out.push((c, format!("{pad}{words}")));
        match own {
            "~" | "-/+" | "+/-" => match rest.split_once(" = ") {
                Some((name, value)) => match arrow(value) {
                    Some((before, after)) => {
                        add('-', &format!("{name} = {before}"));
                        if after != "null" {
                            add('+', &format!("{name} = {after}"));
                        }
                    }
                    None => add(' ', rest),
                },
                None => match arrow(rest) {
                    Some((before, after)) => {
                        add('-', before);
                        add('+', after);
                    }
                    None => add(' ', rest),
                },
            },
            "-" => add('-', rest.strip_suffix(" -> null").unwrap_or(rest)),
            "+" => add('+', rest),
            _ if sign == "+" => add('+', rest),
            _ if sign == "-" => add('-', rest),
            _ => add(' ', rest),
        }
    }
    let edge = out
        .iter()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(_, l)| indent(l))
        .min()
        .unwrap_or(0);
    let cut = out.len() > MAX_DIFF;
    out.truncate(MAX_DIFF);
    let text: Vec<&str> = out
        .iter()
        .map(|(_, l)| start(l.get(edge..).unwrap_or(""), 2 * MAX_LINE_CHARS))
        .collect();
    let text = cover(&text.join("\n"));
    let lines = out
        .iter()
        .zip(text.split('\n'))
        .map(|((c, _), l)| format!("{c}{}", l.chars().take(MAX_LINE_CHARS).collect::<String>()))
        .collect();
    (lines, cut)
}

/// "name = value" after an apply, each value whole.
pub(super) fn values(body: &[&str]) -> Vec<Field> {
    let mut out: Vec<Field> = Vec::new();
    let mut at = 0;
    while let Some(line) = body.get(at) {
        let mut nest = Nest::default();
        nest.take(line.trim());
        let from = at;
        at += 1;
        while nest.depth > 0 && at < body.len() {
            nest.take(body[at].trim());
            at += 1;
        }
        let Some((name, first)) = line.split_once(" = ") else {
            continue;
        };
        let mut value = vec![first];
        value.extend(&body[from + 1..at]);
        if out.len() < MAX_FIELDS {
            let value = value.join("\n");
            out.push(Field {
                name: mask(start(name.trim(), MAX_NAME_CHARS)),
                after: shown(name.trim(), &value),
                cut: long(&value),
                ..Field::default()
            });
        }
    }
    out
}
