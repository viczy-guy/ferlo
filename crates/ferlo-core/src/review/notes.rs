//! What a review says on lines of the changed files (#324): each on a line
//! Ferlo read and showed, at the commit it was read at, all of them in the
//! review's own write (ADR 0007).

use std::fmt;

use serde::Deserialize;

use super::whole::Whole;
use crate::suggestion::{clean_text, TextError};
use crate::transcripts::history::Hunk;

/// Notes in one review (the page stops there too), and all they hold: they go
/// to `gh` as arguments, and Windows takes 32,767 UTF-16 units for all of
/// them, a quote or a backslash with one more to escape it.
pub const MAX_NOTES: usize = 20;
pub const MAX_NOTES_TEXT: usize = 20_000;

/// The side of the change a line is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// As it was: a line taken out.
    Was,
    /// As it is: one that came in, or stayed.
    Is,
}

/// One note, as the page sends it: `path`, the file's `key`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Note {
    pub path: String,
    pub side: Side,
    pub line: usize,
    pub text: String,
}

/// The lines of one file that were shown, by their numbers: first and last of each run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    path: String,
    was: Vec<(usize, usize)>,
    is: Vec<(usize, usize)>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum NoteError {
    Text(TextError),
    /// On a line that was not shown.
    NotThere,
    TooMany,
}

impl fmt::Display for NoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(e) => e.fmt(f),
            Self::NotThere => f.write_str("A comment is on a line that is no longer there."),
            Self::TooMany => {
                f.write_str("Too much for one review: remove a comment, or make some shorter.")
            }
        }
    }
}

impl Whole {
    /// Every line of it that can be commented on.
    pub fn shown(&self) -> Vec<Shown> {
        let files = self.files.iter().filter(|f| !f.hunks.is_empty());
        files.map(|f| lines(&f.key, &f.hunks)).collect()
    }
}

fn lines(path: &str, hunks: &[Hunk]) -> Shown {
    let mut shown = Shown {
        path: path.to_owned(),
        was: Vec::new(),
        is: Vec::new(),
    };
    for hunk in hunks {
        let (mut was, mut is) = (hunk.old, hunk.new);
        for line in &hunk.lines {
            match line.as_bytes().first() {
                Some(b'-') => {
                    add(&mut shown.was, was);
                    was += 1;
                }
                Some(b'+') => {
                    add(&mut shown.is, is);
                    is += 1;
                }
                // "\ No newline at end of file".
                Some(b'\\') => {}
                _ => {
                    add(&mut shown.is, is);
                    was += 1;
                    is += 1;
                }
            }
        }
    }
    shown
}

fn add(runs: &mut Vec<(usize, usize)>, line: usize) {
    match runs.last_mut() {
        Some((_, last)) if *last + 1 == line => *last = line,
        _ => runs.push((line, line)),
    }
}

fn units(text: &str) -> usize {
    text.encode_utf16().count() + text.matches(['"', '\\']).count()
}

/// `notes` as they go: the words checked as a review's, each on a line of `shown`.
pub fn checked(notes: Vec<Note>, shown: &[Shown]) -> Result<Vec<Note>, NoteError> {
    if notes.len() > MAX_NOTES {
        return Err(NoteError::TooMany);
    }
    let mut size = 0;
    let mut out = Vec::with_capacity(notes.len());
    for note in notes {
        let on = |s: &Shown| {
            let runs = match note.side {
                Side::Was => &s.was,
                Side::Is => &s.is,
            };
            s.path == note.path && runs.iter().any(|(a, b)| (*a..=*b).contains(&note.line))
        };
        if !shown.iter().any(on) {
            return Err(NoteError::NotThere);
        }
        let text = clean_text(&note.text).map_err(NoteError::Text)?;
        size += units(&text) + units(&note.path);
        out.push(Note { text, ..note });
    }
    if size > MAX_NOTES_TEXT {
        return Err(NoteError::TooMany);
    }
    Ok(out)
}

/// The review's one write, carrying `notes`: their paths and words go as
/// variables ([`fields`]); only their lines and sides, never anyone's words,
/// are written in it.
pub fn mutation(notes: &[Note]) -> String {
    if notes.is_empty() {
        return super::MUTATION.into();
    }
    let names: String = (0..notes.len())
        .map(|n| format!(", $p{n}: String!, $t{n}: String!"))
        .collect();
    let threads: Vec<String> = notes
        .iter()
        .enumerate()
        .map(|(n, note)| {
            let side = match note.side {
                Side::Was => "LEFT",
                Side::Is => "RIGHT",
            };
            format!(
                "{{path: $p{n}, body: $t{n}, line: {}, side: {side}}}",
                note.line
            )
        })
        .collect();
    super::MUTATION
        .replacen(
            "$commit: GitObjectID",
            &format!("$commit: GitObjectID{names}"),
            1,
        )
        .replacen(
            "commitOID: $commit",
            &format!("commitOID: $commit, threads: [{}]", threads.join(", ")),
            1,
        )
}

/// The variables [`mutation`] names for them.
pub fn fields(notes: &[Note]) -> Vec<String> {
    let both =
        |(n, note): (usize, &Note)| [format!("p{n}={}", note.path), format!("t{n}={}", note.text)];
    notes.iter().enumerate().flat_map(both).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(path: &str, side: Side, line: usize, text: &str) -> Note {
        Note {
            path: path.into(),
            side,
            line,
            text: text.into(),
        }
    }

    fn shown() -> Vec<Shown> {
        vec![Shown {
            path: "src/a.ts".into(),
            was: vec![(9, 10)],
            is: vec![(8, 11), (40, 40)],
        }]
    }

    #[test]
    fn the_lines_shown_have_the_numbers_the_page_gives_them() {
        let hunk = |old, new, lines: &[&str]| Hunk {
            old,
            new,
            lines: lines.iter().map(|l| (*l).to_owned()).collect(),
        };
        let no_end = "\\ No newline at end of file";
        let first = hunk(8, 8, &[" a", "-b", "-c", "+B", "", "+e", no_end]);
        let got = lines("src/a.ts", &[first, hunk(40, 40, &["+x"])]);
        assert_eq!(got, shown().remove(0));
    }

    #[test]
    fn a_key_covered_on_its_lines_moves_no_line_after_it() {
        let gone = "-";
        let patch = format!("@@ -3,5 +3,2 @@\n a\n{gone}-----BEGIN PRIVATE KEY-----\n{gone}MIIEvQIBADANBgkqhkiG9w0BAQEFAASC\n{gone}-----END PRIVATE KEY-----\n+b");
        let (hunks, _) = crate::project::change(&patch);
        assert!(!format!("{hunks:?}").contains("MIIE"));
        let got = lines("k.pem", &hunks);
        assert_eq!((got.was, got.is), (vec![(4, 6)], vec![(3, 4)]), "{hunks:?}");
    }

    #[test]
    fn a_note_goes_only_on_a_line_that_was_shown() {
        for (path, side, line, ok) in [
            ("src/a.ts", Side::Is, 8, true),
            ("src/a.ts", Side::Is, 40, true),
            ("src/a.ts", Side::Was, 10, true),
            ("src/a.ts", Side::Was, 8, false),
            ("src/a.ts", Side::Is, 12, false),
            ("src/a.ts", Side::Is, 0, false),
            ("src/b.ts", Side::Is, 8, false),
        ] {
            let got = checked(vec![note(path, side, line, " Oi \r\n")], &shown());
            let want = if ok {
                Ok(vec![note(path, side, line, "Oi")])
            } else {
                Err(NoteError::NotThere)
            };
            assert_eq!(got, want, "{path} {side:?} {line}");
        }
    }

    #[test]
    fn notes_without_words_or_too_many_of_them_go_nowhere() {
        let one = |text: &str| note("src/a.ts", Side::Is, 8, text);
        let empty = checked(vec![one("Oi"), one(" \n")], &shown());
        assert_eq!(empty, Err(NoteError::Text(TextError::Empty)));
        let many = checked(vec![one("Oi"); MAX_NOTES + 1], &shown());
        assert_eq!(many, Err(NoteError::TooMany));
        let long = checked(vec![one(&"a".repeat(2_000)); 10], &shown());
        assert_eq!(long, Err(NoteError::TooMany));
        // As many characters, and twice as many once escaped.
        assert!(checked(vec![one(&"a".repeat(1_500)); 10], &shown()).is_ok());
        let quotes = checked(vec![one(&"\"".repeat(1_500)); 10], &shown());
        assert_eq!(quotes, Err(NoteError::TooMany));
        assert_eq!(checked(Vec::new(), &[]), Ok(Vec::new()));
    }

    #[test]
    fn the_write_has_their_lines_and_never_their_words() {
        assert_eq!(mutation(&[]), crate::review::MUTATION);
        let notes = [
            note("src/a.ts", Side::Is, 8, "$x} @y"),
            note("b \"c\".ts", Side::Was, 9, "Oi\nali"),
        ];
        let write = mutation(&notes);
        assert!(write.contains(
            "$commit: GitObjectID, $p0: String!, $t0: String!, $p1: String!, $t1: String!)"
        ));
        assert!(write.contains("commitOID: $commit, threads: [{path: $p0, body: $t0, line: 8, side: RIGHT}, {path: $p1, body: $t1, line: 9, side: LEFT}]})"));
        assert_eq!(
            fields(&notes),
            ["p0=src/a.ts", "t0=$x} @y", "p1=b \"c\".ts", "t1=Oi\nali"]
        );
    }
}
