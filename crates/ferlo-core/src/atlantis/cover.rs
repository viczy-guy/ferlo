//! What a plan says of credentials, covered before it leaves here (#324).

use super::fields::{arrow, signed};
use crate::notes::secrets::{mask, spans};

/// The first `most` characters. The search for credentials may read the rest
/// of a line at each word of it: never one of megabytes.
pub(super) fn start(text: &str, most: usize) -> &str {
    text.char_indices()
        .nth(most)
        .map_or(text, |(at, _)| &text[..at])
}

/// "DB_PASSWORD", what the `value` beside a `name` is of.
pub(super) fn names_one(value: &str) -> bool {
    let one = |v: &str| {
        let v = v.trim().trim_matches(['"', ',']);
        !spans(&format!("{v} = \"abcd-12\"")).is_empty()
    };
    arrow(value).map_or_else(|| one(value), |(before, after)| one(before) || one(after))
}

/// As [`mask`], for Terraform's words: on both sides of `"old" -> "new"`,
/// and in the `value` under a `name` that is a credential's.
pub(super) fn cover(text: &str) -> String {
    let mut named = false;
    let line = |line: &str| {
        let Some((name, value)) = line.split_once(" = ") else {
            named &= !signed(line.trim()).1.starts_with('}');
            return line.to_owned();
        };
        let word = signed(name.trim()).1.trim().trim_matches('"');
        let by = if named && word == "value" {
            "password"
        } else {
            word
        };
        if matches!(word, "name" | "key") {
            named = names_one(value);
        }
        let side = |v: &str| {
            let whole = mask(&format!("{by} = {v}"));
            whole.split_once(" = ").map_or("", |(_, v)| v).to_owned()
        };
        match arrow(value) {
            Some((before, after)) => format!("{name} = {} -> {}", side(before), side(after)),
            None => format!("{name} = {}", side(value)),
        }
    };
    let lines: Vec<String> = mask(text).split('\n').map(line).collect();
    lines.join("\n")
}
