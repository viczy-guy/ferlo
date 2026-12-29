//! What a step did, for its window in the conversation (25/12): the lines a
//! change put and took, a command and the end of what it printed, the first
//! lines of what was read. Bounded, and each credential's value is covered
//! before it leaves here.

use super::read::{Head, Lines};
use crate::notes::secrets::mask;
use serde::Serialize;

/// Lines of a change kept, at most: the code panel shows the whole file.
pub(super) const MAX_LINES: usize = 160;
/// A line's characters, at most.
pub(super) const MAX_WIDE: usize = 300;
/// What of a longer line is looked at for a credential that begins in sight.
const MAX_SECRET: usize = 400;
/// Of what was read or found: its first lines.
const MAX_READ: usize = 40;
/// A command's own characters, at most.
const MAX_COMMAND: usize = 2_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Body {
    /// A change; `more`, its lines left out.
    Diff { hunks: Vec<Hunk>, more: usize },
    /// What a tool answered: a command's last lines, a reading's first;
    /// `more`, those left out before (a command) or after.
    Out {
        command: Option<String>,
        lines: Vec<String>,
        more: usize,
    },
}

/// Lines in a row, each with its sign first (`+`, `-` or a space). `old` and
/// `new` are where they start, from 1; 0 when it is not known yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hunk {
    pub old: usize,
    pub new: usize,
    pub lines: Vec<String>,
}

impl Hunk {
    /// `hunks` as they may be shown, the first `room` lines of them; and how
    /// many lines were left out.
    pub(crate) fn all(
        hunks: impl IntoIterator<Item = Self>,
        mut room: usize,
    ) -> (Vec<Self>, usize) {
        let (mut kept, mut more) = (Vec::new(), 0);
        for mut hunk in hunks {
            // "\ No newline at end of file" is the diff's own word, not a line.
            hunk.lines.retain(|line| !line.starts_with('\\'));
            more += hunk.lines.len().saturating_sub(room);
            hunk.lines.truncate(room);
            room -= hunk.lines.len();
            if !hunk.lines.is_empty() {
                let signs: Vec<char> = hunk.lines.iter().filter_map(|l| l.chars().next()).collect();
                hunk.lines = shown(hunk.lines);
                // A private key is covered whole, its lines' signs with it: without
                // them, each line after it would have another's number.
                for (line, sign) in hunk.lines.iter_mut().zip(signs) {
                    if !line.starts_with(sign) {
                        line.insert(0, sign);
                    }
                }
                kept.push(hunk);
            }
        }
        (kept, more)
    }
}

/// Which lines stay when there are too many: while it is being written, the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    First,
    Last,
}

impl Body {
    /// A change by its hunks, the first [`MAX_LINES`] lines of them.
    pub(super) fn diff(hunks: impl IntoIterator<Item = Hunk>) -> Option<Self> {
        let (hunks, more) = Hunk::all(hunks, MAX_LINES);
        (!hunks.is_empty()).then_some(Self::Diff { hunks, more })
    }

    /// A change as it was asked, before it goes through: what comes out, then
    /// what goes in; where it is in the file is not known.
    pub(super) fn asked(old: &str, new: &str, keep: Keep) -> Option<Self> {
        let lines = |text: &str, sign: char| -> Vec<String> {
            text.lines().map(|line| format!("{sign}{line}")).collect()
        };
        let mut all = lines(old, '-');
        all.extend(lines(new, '+'));
        let more = all.len().saturating_sub(MAX_LINES);
        if keep == Keep::Last {
            all.drain(..more);
        }
        Self::diff([Hunk {
            old: 0,
            new: 0,
            lines: all,
        }])
        .map(|body| match body {
            Self::Diff { hunks, more: cut } => Self::Diff {
                hunks,
                more: more.max(cut),
            },
            other => other,
        })
    }

    /// A file written whole.
    pub(super) fn whole(written: &Lines, keep: Keep) -> Option<Self> {
        let (lines, first) = match keep {
            Keep::First => (&written.first, 1),
            Keep::Last => (&written.last, written.count + 1 - written.last.len()),
        };
        let lines: Vec<String> = lines.iter().map(|line| format!("+{line}")).collect();
        let more = written.count - lines.len();
        (!lines.is_empty()).then(|| Self::Diff {
            hunks: vec![Hunk {
                old: 0,
                new: first,
                lines: shown(lines),
            }],
            more,
        })
    }

    /// A command, and the last lines of what it printed (none yet: it runs).
    pub(super) fn ran(command: &str, printed: Option<&Head>) -> Self {
        let lines = printed.map(|p| p.last.clone()).unwrap_or_default();
        Self::Out {
            command: Some(mask(&wide(command, MAX_COMMAND))),
            more: printed.map_or(0, |p| p.count - lines.len()),
            lines: shown(lines),
        }
    }

    /// The first lines of what was read or found.
    pub(super) fn seen(answer: &Head) -> Option<Self> {
        let lines: Vec<String> = answer.text.lines().take(MAX_READ).map(Into::into).collect();
        (!lines.is_empty()).then(|| Self::Out {
            command: None,
            more: answer.count.saturating_sub(lines.len()),
            lines: shown(lines),
        })
    }

    /// Its size, about, for the budget of a history's bodies.
    pub(super) fn size(&self) -> usize {
        let of = |lines: &[String]| lines.iter().map(|line| line.len() + 4).sum::<usize>();
        match self {
            Self::Diff { hunks, .. } => hunks.iter().map(|hunk| of(&hunk.lines)).sum(),
            Self::Out { command, lines, .. } => command.as_deref().map_or(0, str::len) + of(lines),
        }
    }
}

/// A unified diff's hunks (`@@ -12,3 +12,4 @@`), what comes before the first left out.
pub(crate) fn hunks(diff: &str) -> Vec<Hunk> {
    let mut out: Vec<Hunk> = Vec::new();
    for line in diff.lines() {
        if let Some(head) = line.strip_prefix("@@") {
            let start = |sign: char| {
                head.split_whitespace()
                    .find_map(|word| word.strip_prefix(sign))
                    .and_then(|at| at.split(',').next())
                    .and_then(|at| at.parse().ok())
                    .unwrap_or(0)
            };
            out.push(Hunk {
                old: start('-'),
                new: start('+'),
                lines: Vec::new(),
            });
        } else if let Some(hunk) = out.last_mut() {
            hunk.lines.push(if line.is_empty() {
                " ".into()
            } else {
                line.into()
            });
        }
    }
    out
}

/// The lines as they may be shown: each cut, and what hides a credential's
/// value read over them together (a private key runs over several).
fn shown(lines: Vec<String>) -> Vec<String> {
    // Cut again once covered: half a credential does not look like one.
    let text: Vec<String> = lines
        .iter()
        .map(|line| wide(line, MAX_WIDE + MAX_SECRET))
        .collect();
    mask(&text.join("\n"))
        .split('\n')
        .map(|line| wide(line, MAX_WIDE))
        .collect()
}

/// A line without control characters (a tab stays), cut at `max`.
fn wide(line: &str, max: usize) -> String {
    let mut out: String = line
        .chars()
        .filter(|&c| c == '\t' || c == '\n' || !c.is_control())
        .take(max)
        .collect();
    if out.len() < line.len() && line.chars().nth(max).is_some() {
        out.push('…');
    }
    out
}
