//! The lines of a Terraform block, told field by field (#324).

use super::sheet::{Field, Shown, MAX_FIELDS, MAX_LINE_CHARS, MAX_VALUE_CHARS};
use super::*;
use crate::notes::secrets::{hidden, mask, spans};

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
            if words == end
                || words
                    .strip_prefix(end.as_str())
                    .is_some_and(|r| r.starts_with(" ->") || r.starts_with(" #"))
            {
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

/// "~ name = 1" → "~", "name = 1".
pub(super) fn signed(words: &str) -> (&str, &str) {
    ["-/+ ", "+/- ", "+ ", "- ", "~ ", "<= "]
        .iter()
        .find_map(|s| Some((s.trim_end(), words.strip_prefix(s)?.trim_start())))
        .unwrap_or(("", words))
}

fn forced(words: &str) -> (&str, bool) {
    match words.strip_suffix("# forces replacement") {
        Some(rest) => (rest.trim_end(), true),
        None => (words, false),
    }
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
    while let Some(line) = body.get(at) {
        let words = line.trim();
        let (sign, rest) = signed(words);
        let (rest, forces) = forced(rest);
        let mut nest = Nest::default();
        nest.take(words);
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
        if sign.is_empty() {
            out.same = out.same.saturating_add(1);
            continue;
        }
        if out.fields.len() >= MAX_FIELDS {
            out.cut = true;
            break;
        }
        let (name, value) = match rest.split_once(" = ") {
            Some((name, value)) => (name, Some(value)),
            None => (rest.trim_end_matches(['{', '[', '(']), None),
        };
        let name: String = name
            .trim()
            .trim_matches('"')
            .chars()
            .take(MAX_NAME_CHARS)
            .collect();
        if at == from {
            let (before, after) = sides(sign, value.unwrap_or(rest));
            let (before, after) = (
                before.and_then(|v| shown(&name, v)),
                after.and_then(|v| shown(&name, v)),
            );
            if after == Some(Shown::Later) && !forces && !all {
                out.later.push(name);
            } else {
                out.fields.push(Field {
                    name,
                    before,
                    after,
                    forces,
                    diff: Vec::new(),
                });
            }
            continue;
        }
        let end = if nest.depth > 0 { at } else { at - 1 };
        let inside = &body[from..end];
        let plain = value.is_none_or(|v| v == "{")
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
            out.fields.extend(read.fields.into_iter().map(|f| Field {
                name: under(f.name),
                forces: f.forces || told,
                ..f
            }));
            out.later.extend(read.later.into_iter().map(under));
        } else {
            let (diff, cut) = diff(sign, inside);
            out.cut |= cut;
            out.fields.push(Field {
                name,
                forces: forces || forced(body[end.min(body.len() - 1)].trim()).1,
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
fn arrow(value: &str) -> Option<(&str, &str)> {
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

fn shown(name: &str, value: &str) -> Option<Shown> {
    let value = value.trim();
    Some(match value {
        "null" | "" => return None,
        "(known after apply)" => Shown::Later,
        "(sensitive value)" | "(sensitive)" | "<sensitive>" => Shown::Hidden,
        _ => {
            let text = crate::session::truncate(value, MAX_VALUE_CHARS);
            let covered = hidden(format!("{name} = {value}").lines())
                .iter()
                .any(|found| !found.is_empty())
                || value.lines().any(|line| !spans(line).is_empty());
            if covered {
                Shown::Covered(text)
            } else {
                Shown::Text(text)
            }
        }
    })
}

/// A value of many lines, as lines in and out. `sign`, the whole block's: of
/// one that comes or goes whole, so does each line.
fn diff(sign: &str, inside: &[&str]) -> (Vec<String>, bool) {
    let mut out: Vec<(char, String)> = Vec::new();
    for line in inside {
        let deep = line.len() - line.trim_start().len();
        let (own, rest) = signed(line.trim());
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
        .map(|(_, l)| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    let cut = out.len() > MAX_DIFF;
    out.truncate(MAX_DIFF);
    let text: Vec<&str> = out
        .iter()
        .map(|(_, l)| l.get(edge..).unwrap_or(""))
        .collect();
    let text = mask(&text.join("\n"));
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
            out.push(Field {
                name: name.trim().chars().take(MAX_NAME_CHARS).collect(),
                after: shown(name, &value.join("\n")),
                ..Field::default()
            });
        }
    }
    out
}
