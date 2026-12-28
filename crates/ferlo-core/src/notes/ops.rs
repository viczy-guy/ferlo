//! What the ObsidianBot may change in the vault (23/12): the operations it
//! writes in `ops`, checked here against the vault as Ferlo read it and
//! turned into the steps the app does, each shown before, only once you
//! allowed. Never a hidden note or folder; a new note, a rename or a move
//! never over a file; a note's text only over what was read; and never the
//! text of a note with a credential: the bot read it masked, so its text
//! would put the mask where the credential was. Renaming, moving or
//! trashing that note is fine. A note deleted goes to the system's Trash.
//! Every line a change adds or takes away is shown, so a proposal shows
//! [`MAX_SHOWN`] lines at most: past them, a change is refused.

use serde::Serialize;
use serde_json::Value;

use super::bot::{diff, Change, DiffLine};
use super::{
    folder_of, in_hidden, is_vault_folder, note_named, stamp, title_of, MAX_NOTE_BYTES, MAX_PATH,
};

/// Operations in one answer, at most; notes merged into one, or made from one.
pub const MAX_OPS: usize = 12;
pub const MAX_PARTS: usize = 8;
/// Lines added and taken away shown in one proposal, at most.
pub const MAX_SHOWN: usize = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OpKind {
    Create,
    Edit,
    Append,
    Rename,
    Move,
    Folder,
    Link,
    Merge,
    Split,
    Trash,
}

impl OpKind {
    fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "create" => Self::Create,
            "edit" => Self::Edit,
            "append" => Self::Append,
            "rename" => Self::Rename,
            "move" => Self::Move,
            "folder" => Self::Folder,
            "link" => Self::Link,
            "merge" => Self::Merge,
            "split" => Self::Split,
            "trash" => Self::Trash,
            _ => return None,
        })
    }
}

/// An operation as the bot wrote it: untrusted, checked by [`plan`]. A
/// field it did not write (or wrote as no text) is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub kind: OpKind,
    /// The note (or the folder, for [`OpKind::Folder`]).
    pub path: String,
    /// A rename's new name, a move's folder, a link's note.
    pub to: Option<String>,
    pub text: Option<String>,
    /// A merge's other notes.
    pub from: Vec<String>,
    /// A split's new notes: path and text.
    pub parts: Vec<(String, Option<String>)>,
}

fn str_of<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key)?.as_str()
}

/// A name it wrote, trimmed; `None` when too long to be a place in the
/// vault: never cut, as a cut name could be another note's.
fn named(raw: Option<&str>) -> Option<Option<String>> {
    match raw.map(str::trim) {
        Some(name) if name.len() > MAX_PATH => None,
        name => Some(name.map(str::to_owned)),
    }
}

fn read_op(op: &Value) -> Option<Asked> {
    let kind = OpKind::parse(str_of(op, "op")?.trim())?;
    let path = named(str_of(op, "path"))?.filter(|p| !p.is_empty())?;
    let list = |key: &str| {
        op.get(key)
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .take(MAX_PARTS + 1)
    };
    let from = list("from")
        .map(|p| named(p.as_str()).flatten())
        .collect::<Option<Vec<_>>>()?;
    let parts = list("parts")
        .map(|p| {
            Some((
                named(str_of(p, "path"))??,
                str_of(p, "text").map(str::to_owned),
            ))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Asked {
        kind,
        path,
        to: named(str_of(op, "to"))?,
        text: str_of(op, "text").map(str::to_owned),
        from,
        parts,
    })
}

/// The operations in the answer's `ops`, each once, [`MAX_OPS`] at most;
/// one of another kind, with no path, a name too long or a list with
/// something not a name, is dropped.
pub fn read_ops(value: &Value) -> Vec<Asked> {
    let mut out: Vec<Asked> = Vec::new();
    for op in value
        .get("ops")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if out.len() == MAX_OPS {
            break;
        }
        match read_op(op) {
            Some(asked) if !out.contains(&asked) => out.push(asked),
            _ => {}
        }
    }
    out
}

/// A note of the vault as Ferlo knows it when it plans.
pub struct Known<'a> {
    pub path: &'a str,
    /// Its text: what the bot was given when it read it, else the index's;
    /// none when not read (too big).
    pub text: Option<&'a str>,
    /// The bot was given all of it.
    pub seen: bool,
    /// A credential in its text or its name.
    pub secret: bool,
}

/// One change on disk, in the order it is done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum Step {
    /// A folder, made where missing.
    Folder { path: String },
    /// A new note, never over a file.
    New { path: String, text: String },
    /// The note's whole new text, only over what was read (`stamp`); shown
    /// as the lines it adds and takes away (`diff`, the lines kept between
    /// them as one empty line each).
    Over {
        path: String,
        stamp: String,
        #[serde(skip_serializing)]
        text: String,
        diff: Vec<DiffLine>,
    },
    /// `more` added at the note's end ([`appended`]), only over what was read.
    Append {
        path: String,
        stamp: String,
        more: String,
    },
    /// Renamed or moved, never over a file.
    Rename { path: String, to: String },
    /// To the system's Trash, only while it is still what was read.
    Trash { path: String, stamp: String },
}

impl Step {
    /// The lines it shows.
    fn shown(&self) -> usize {
        match self {
            Self::New { text, .. } => text.lines().count(),
            Self::Append { more, .. } => more.lines().count(),
            Self::Over { diff, .. } => diff.iter().filter(|l| l.change != Change::Same).count(),
            _ => 1,
        }
    }
}

/// Why an operation is not offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// Not a place inside the vault Ferlo may touch (a hidden one too), or
    /// a field it needs is missing.
    Invalid,
    /// No such note.
    Missing,
    /// A note or folder of that name is there.
    Taken,
    /// It has a credential: the bot read it masked, so never rewrites it.
    Secret,
    /// The bot did not read all of it: never rewritten blind.
    Unread,
    TooBig,
    /// It would leave a note with no text: deleting is its own operation.
    Empty,
    /// More lines than a proposal shows.
    TooLong,
}

/// An operation as shown for your Permitir: its steps, or why there are none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Op {
    pub kind: OpKind,
    pub path: String,
    pub steps: Vec<Step>,
    pub refused: Option<Refusal>,
}

/// `asked` checked against `notes` (the vault's, never a hidden one) and
/// the folders hidden in Settings.
pub fn plan(asked: &Asked, notes: &[Known], hidden: &[String]) -> Op {
    let (steps, refused) = match steps(asked, notes, hidden) {
        Ok(steps) => (steps, None),
        Err(refusal) => (Vec::new(), Some(refusal)),
    };
    Op {
        kind: asked.kind,
        path: asked.path.clone(),
        steps,
        refused,
    }
}

/// Each operation planned in turn: one that would show more lines than
/// are left of [`MAX_SHOWN`] is refused as too long.
pub fn plan_all(asked: &[Asked], notes: &[Known], hidden: &[String]) -> Vec<Op> {
    let mut left = MAX_SHOWN;
    asked
        .iter()
        .map(|one| {
            let mut op = plan(one, notes, hidden);
            let lines: usize = op.steps.iter().map(Step::shown).sum();
            if lines > left {
                op.steps.clear();
                op.refused = Some(Refusal::TooLong);
            } else {
                left -= lines;
            }
            op
        })
        .collect()
}

/// The note at `path`, a note of the vault Ferlo may touch.
fn note<'a>(
    notes: &'a [Known<'a>],
    path: &str,
    hidden: &[String],
) -> Result<&'a Known<'a>, Refusal> {
    let path = note_named(path).ok_or(Refusal::Invalid)?;
    if in_hidden(&path, hidden) {
        return Err(Refusal::Invalid);
    }
    notes
        .iter()
        .find(|n| n.path == path)
        .ok_or(Refusal::Missing)
}

/// Its text, to be added to: read, with no credential.
fn addable<'a>(known: &Known<'a>) -> Result<&'a str, Refusal> {
    if known.secret {
        return Err(Refusal::Secret);
    }
    known.text.ok_or(Refusal::Unread)
}

/// Its text, to be replaced: read whole by the bot, with no credential.
fn rewritable<'a>(known: &Known<'a>) -> Result<&'a str, Refusal> {
    let text = addable(known)?;
    known.seen.then_some(text).ok_or(Refusal::Unread)
}

/// A new note's place: no note there, whatever the case (the disk may not
/// tell them apart).
fn free(notes: &[Known], path: &str, hidden: &[String]) -> Result<String, Refusal> {
    let path = note_named(path).ok_or(Refusal::Invalid)?;
    if in_hidden(&path, hidden) {
        return Err(Refusal::Invalid);
    }
    let lower = path.to_lowercase();
    if notes.iter().any(|n| n.path.to_lowercase() == lower) {
        return Err(Refusal::Taken);
    }
    Ok(path)
}

/// The text it wrote, when what it leaves is no empty note.
fn words(text: &Option<String>) -> Result<&str, Refusal> {
    text.as_deref()
        .filter(|t| !t.trim().is_empty())
        .ok_or(Refusal::Empty)
}

/// Whether a note of the vault is in `folder`, at any depth.
fn known_folder(notes: &[Known], folder: &str) -> bool {
    let lower = folder.to_lowercase();
    notes.iter().any(|n| {
        let at = n.path.to_lowercase();
        at.strip_prefix(lower.as_str())
            .is_some_and(|rest| rest.starts_with('/'))
    })
}

/// The folders the new notes at `paths` need, made first: none for a
/// folder a note is in already.
fn folders_for(notes: &[Known], paths: &[&str]) -> Vec<Step> {
    let mut out: Vec<Step> = Vec::new();
    for path in paths {
        let folder = folder_of(path);
        let made = out
            .iter()
            .any(|s| matches!(s, Step::Folder { path } if path == folder));
        if !folder.is_empty() && !made && !known_folder(notes, folder) {
            out.push(Step::Folder {
                path: folder.to_owned(),
            });
        }
    }
    out
}

/// The lines added and taken away, each run of lines kept between them as
/// one empty line: what is shown, never the whole note again.
fn changed_only(lines: Vec<DiffLine>) -> Vec<DiffLine> {
    let mut out: Vec<DiffLine> = Vec::new();
    for line in lines {
        let kept = line.change == Change::Same;
        if !kept {
            out.push(line);
        } else if out.last().is_some_and(|l| l.change != Change::Same) {
            out.push(DiffLine {
                change: Change::Same,
                text: String::new(),
            });
        }
    }
    if out.last().is_some_and(|l| l.change == Change::Same) {
        out.pop();
    }
    out
}

fn over(path: &str, was: &str, text: &str) -> Result<Step, Refusal> {
    if text.len() as u64 > MAX_NOTE_BYTES {
        return Err(Refusal::TooBig);
    }
    Ok(Step::Over {
        path: path.to_owned(),
        stamp: stamp(was.as_bytes()),
        diff: changed_only(diff(was, text)),
        text: text.to_owned(),
    })
}

/// `was` with `more` after it, on lines of its own.
pub fn appended(was: &str, more: &str) -> String {
    let gap = if was.is_empty() || was.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    let end = if more.ends_with('\n') { "" } else { "\n" };
    format!("{was}{gap}{more}{end}")
}

fn append(known: &Known, more: &str) -> Result<Step, Refusal> {
    let was = addable(known)?;
    if appended(was, more).len() as u64 > MAX_NOTE_BYTES {
        return Err(Refusal::TooBig);
    }
    Ok(Step::Append {
        path: known.path.to_owned(),
        stamp: stamp(was.as_bytes()),
        more: more.to_owned(),
    })
}

fn new_note(path: String, text: &str) -> Result<Step, Refusal> {
    if text.len() as u64 > MAX_NOTE_BYTES {
        return Err(Refusal::TooBig);
    }
    Ok(Step::New {
        path,
        text: text.to_owned(),
    })
}

fn steps(asked: &Asked, notes: &[Known], hidden: &[String]) -> Result<Vec<Step>, Refusal> {
    let Asked { path, to, text, .. } = asked;
    let to = || to.as_deref().ok_or(Refusal::Invalid);
    Ok(match asked.kind {
        OpKind::Create => {
            let text = words(text)?;
            let path = free(notes, path, hidden)?;
            let mut steps = folders_for(notes, &[&path]);
            steps.push(new_note(path, text)?);
            steps
        }
        OpKind::Edit => {
            let text = words(text)?;
            let known = note(notes, path, hidden)?;
            vec![over(known.path, rewritable(known)?, text)?]
        }
        OpKind::Append => {
            let text = words(text)?;
            vec![append(note(notes, path, hidden)?, text)?]
        }
        OpKind::Link => {
            let known = note(notes, path, hidden)?;
            let target = note(notes, to()?, hidden)?;
            if target.path == known.path {
                return Err(Refusal::Invalid);
            }
            let title = title_of(target.path);
            let alone = notes
                .iter()
                .filter(|n| title_of(n.path).eq_ignore_ascii_case(title))
                .count()
                == 1;
            // Two notes of that name: its folder too, as Obsidian writes it.
            let name = if alone {
                title
            } else {
                target.path.strip_suffix(".md").unwrap_or(target.path)
            };
            vec![append(known, &format!("[[{name}]]"))?]
        }
        OpKind::Rename | OpKind::Move => {
            let known = note(notes, path, hidden)?;
            let to = to()?;
            let name = known.path.rsplit('/').next().unwrap_or(known.path);
            let place = if asked.kind == OpKind::Move {
                let folder = to.trim_matches('/');
                if !folder.is_empty() && !is_vault_folder(folder) {
                    return Err(Refusal::Invalid);
                }
                format!("{folder}/{name}")
            } else if to.is_empty() {
                return Err(Refusal::Invalid);
            } else if to.contains('/') {
                to.to_owned()
            } else {
                format!("{}/{to}", folder_of(known.path))
            };
            let to = free(notes, &place, hidden)?;
            let mut steps = folders_for(notes, &[&to]);
            steps.push(Step::Rename {
                path: known.path.to_owned(),
                to,
            });
            steps
        }
        OpKind::Folder => {
            let folder = path.trim_matches('/');
            if !is_vault_folder(folder) || in_hidden(folder, hidden) {
                return Err(Refusal::Invalid);
            }
            if known_folder(notes, folder) {
                return Err(Refusal::Taken);
            }
            vec![Step::Folder {
                path: folder.to_owned(),
            }]
        }
        OpKind::Merge => {
            let text = words(text)?;
            let into = note(notes, path, hidden)?;
            let was = rewritable(into)?;
            if asked.from.is_empty() || asked.from.len() > MAX_PARTS {
                return Err(Refusal::Invalid);
            }
            let mut gone: Vec<Step> = Vec::new();
            for other in &asked.from {
                let other = note(notes, other, hidden)?;
                let theirs = rewritable(other)?;
                let twice = gone
                    .iter()
                    .any(|s| matches!(s, Step::Trash { path, .. } if path == other.path));
                if other.path == into.path || twice {
                    return Err(Refusal::Invalid);
                }
                gone.push(Step::Trash {
                    path: other.path.to_owned(),
                    stamp: stamp(theirs.as_bytes()),
                });
            }
            // What is joined is written before anything goes.
            let mut steps = vec![over(into.path, was, text)?];
            steps.extend(gone);
            steps
        }
        OpKind::Split => {
            let text = words(text)?;
            let known = note(notes, path, hidden)?;
            let was = rewritable(known)?;
            if asked.parts.is_empty() || asked.parts.len() > MAX_PARTS {
                return Err(Refusal::Invalid);
            }
            let mut made: Vec<Step> = Vec::new();
            for (part, part_text) in &asked.parts {
                let part_text = words(part_text)?;
                let part = free(notes, part, hidden)?;
                let lower = part.to_lowercase();
                let twice = made
                    .iter()
                    .any(|s| matches!(s, Step::New { path, .. } if path.to_lowercase() == lower));
                if twice {
                    return Err(Refusal::Taken);
                }
                made.push(new_note(part, part_text)?);
            }
            let paths: Vec<&str> = made
                .iter()
                .filter_map(|s| match s {
                    Step::New { path, .. } => Some(path.as_str()),
                    _ => None,
                })
                .collect();
            // The new notes are written before the old one loses their text.
            let mut steps = folders_for(notes, &paths);
            steps.extend(made);
            steps.push(over(known.path, was, text)?);
            steps
        }
        OpKind::Trash => {
            let known = note(notes, path, hidden)?;
            let text = known.text.ok_or(Refusal::Unread)?;
            vec![Step::Trash {
                path: known.path.to_owned(),
                stamp: stamp(text.as_bytes()),
            }]
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(kind: OpKind, path: &str) -> Asked {
        Asked {
            kind,
            path: path.into(),
            to: None,
            text: None,
            from: Vec::new(),
            parts: Vec::new(),
        }
    }

    fn with(text: &str, asked: Asked) -> Asked {
        Asked {
            text: Some(text.into()),
            ..asked
        }
    }

    fn to(to: &str, asked: Asked) -> Asked {
        Asked {
            to: Some(to.into()),
            ..asked
        }
    }

    const VAULT: [(&str, &str, bool, bool); 5] = [
        (
            "Infra/Runbook.md",
            "# Runbook\n- ver alertas\n",
            true,
            false,
        ),
        ("Alertas.md", "Ver o Grafana.\n", true, false),
        ("Acessos.md", "senha: hunter22\n", true, true),
        ("Longa.md", "muito texto", false, false),
        ("Estudo/Runbook.md", "outro\n", true, false),
    ];

    fn vault() -> Vec<Known<'static>> {
        VAULT
            .iter()
            .map(|&(path, text, seen, secret)| Known {
                path,
                text: Some(text),
                seen,
                secret,
            })
            .collect()
    }

    fn refused(asked: &Asked, hidden: &[String]) -> Option<Refusal> {
        plan(asked, &vault(), hidden).refused
    }

    #[test]
    fn the_operations_are_read_from_the_answer_each_once_and_capped() {
        let long = "a/".repeat(MAX_PATH);
        let value = serde_json::json!({"ops": [
            {"op": "create", "path": " Inbox/Nova ", "text": "oi\n"},
            {"op": "create", "path": "Inbox/Nova", "text": "oi\n"},
            {"op": "delete", "path": "Alertas.md"},
            {"op": "trash", "path": ""},
            {"op": "trash", "path": long},
            {"op": "merge", "path": "A.md", "from": ["B.md", 3], "text": "x"},
            {"op": "merge", "path": "A.md", "from": ["B.md", " C.md "], "text": "x"},
            {"op": "split", "path": "A.md", "parts": [{"path": "B.md", "text": "b"}, {"path": "C.md"}], "text": "a"},
            {"op": "edit", "path": "A.md", "text": 7}
        ]});
        let read = read_ops(&value);
        assert_eq!(
            read.iter().map(|a| a.kind).collect::<Vec<_>>(),
            [OpKind::Create, OpKind::Merge, OpKind::Split, OpKind::Edit],
            "the same twice, another kind, no path, a name too long and a list with no name are dropped"
        );
        assert_eq!(read[0].path, "Inbox/Nova");
        assert_eq!(read[1].from, ["B.md", "C.md"]);
        assert_eq!(
            read[2].parts,
            [("B.md".into(), Some("b".into())), ("C.md".into(), None)]
        );
        assert_eq!(read[3].text, None, "a text that is no text is none");
        let many = serde_json::json!({"ops": (0..MAX_OPS + 5)
            .map(|n| serde_json::json!({"op": "folder", "path": format!("X{n}")}))
            .collect::<Vec<_>>()});
        assert_eq!(read_ops(&many).len(), MAX_OPS);
        assert!(read_ops(&serde_json::json!({})).is_empty());
    }

    #[test]
    fn a_change_that_would_leave_a_note_empty_or_lacks_what_it_needs_is_refused() {
        for kind in [
            OpKind::Create,
            OpKind::Edit,
            OpKind::Append,
            OpKind::Merge,
            OpKind::Split,
        ] {
            assert_eq!(
                refused(&ask(kind, "Alertas.md"), &[]),
                Some(Refusal::Empty),
                "{kind:?}: no text"
            );
            assert_eq!(
                refused(&with(" \n", ask(kind, "Alertas.md")), &[]),
                Some(Refusal::Empty),
                "{kind:?}: a blank text"
            );
        }
        let part_empty = Asked {
            parts: vec![("Nova.md".into(), None)],
            ..with("fica", ask(OpKind::Split, "Alertas.md"))
        };
        assert_eq!(refused(&part_empty, &[]), Some(Refusal::Empty));
        for kind in [OpKind::Rename, OpKind::Move, OpKind::Link] {
            assert_eq!(
                refused(&ask(kind, "Alertas.md"), &[]),
                Some(Refusal::Invalid),
                "{kind:?}: no `to`"
            );
        }
        assert_eq!(
            refused(&to("", ask(OpKind::Rename, "Alertas.md")), &[]),
            Some(Refusal::Invalid)
        );
        assert!(
            refused(&ask(OpKind::Trash, "Alertas.md"), &[]).is_none(),
            "a delete needs no text"
        );
    }

    #[test]
    fn a_new_note_is_made_with_its_folder_and_never_over_one() {
        let made = plan(
            &with("# Plano\n", ask(OpKind::Create, "Projetos/Q1/Plano")),
            &vault(),
            &[],
        );
        assert_eq!(
            made.steps,
            [
                Step::Folder {
                    path: "Projetos/Q1".into()
                },
                Step::New {
                    path: "Projetos/Q1/Plano.md".into(),
                    text: "# Plano\n".into()
                }
            ]
        );
        assert_eq!(
            plan(
                &with("x", ask(OpKind::Create, "Infra/Nova.md")),
                &vault(),
                &[]
            )
            .steps,
            [Step::New {
                path: "Infra/Nova.md".into(),
                text: "x".into()
            }],
            "its folder is there already"
        );
        assert_eq!(
            refused(&with("x", ask(OpKind::Create, "alertas.md")), &[]),
            Some(Refusal::Taken)
        );
    }

    #[test]
    fn nothing_is_planned_outside_the_vault_nor_in_a_hidden_folder() {
        let hidden = vec!["Infra".to_owned()];
        for path in ["../fora.md", ".obsidian/x.md", "a\\b.md", "C:x.md"] {
            assert_eq!(
                refused(&with("x", ask(OpKind::Create, path)), &[]),
                Some(Refusal::Invalid),
                "{path}"
            );
        }
        for asked in [
            with("x", ask(OpKind::Edit, "Infra/Runbook.md")),
            ask(OpKind::Trash, "Infra/Runbook.md"),
            to("Novo", ask(OpKind::Rename, "Infra/Runbook.md")),
            with("x", ask(OpKind::Append, "Infra/Runbook.md")),
            with("x", ask(OpKind::Create, "Infra/Nova.md")),
            ask(OpKind::Folder, "Infra/Novo"),
            to("Infra", ask(OpKind::Move, "Alertas.md")),
        ] {
            assert_eq!(
                refused(&asked, &hidden),
                Some(Refusal::Invalid),
                "{asked:?}"
            );
        }
        assert_eq!(
            refused(&ask(OpKind::Folder, ".git"), &[]),
            Some(Refusal::Invalid)
        );
        assert_eq!(
            refused(&to("../fora", ask(OpKind::Move, "Alertas.md")), &[]),
            Some(Refusal::Invalid)
        );
        assert_eq!(
            refused(&ask(OpKind::Trash, "Falta.md"), &[]),
            Some(Refusal::Missing)
        );
    }

    #[test]
    fn an_edit_shows_only_the_lines_it_changes_over_what_was_read() {
        let edit = plan(
            &with(
                "# Runbook novo\n- ver alertas\n- reiniciar o nó\n",
                ask(OpKind::Edit, "Infra/Runbook.md"),
            ),
            &vault(),
            &[],
        );
        let Step::Over {
            stamp: at, diff, ..
        } = &edit.steps[0]
        else {
            panic!("{edit:?}")
        };
        assert_eq!(*at, stamp(b"# Runbook\n- ver alertas\n"));
        let shown: Vec<(Change, &str)> = diff.iter().map(|l| (l.change, l.text.as_str())).collect();
        assert_eq!(
            shown,
            [
                (Change::Added, "# Runbook novo"),
                (Change::Removed, "# Runbook"),
                (Change::Same, ""),
                (Change::Added, "- reiniciar o nó"),
            ],
            "the line kept between them as one empty line, never the note again"
        );
        assert_eq!(
            refused(&with("x", ask(OpKind::Edit, "Longa.md")), &[]),
            Some(Refusal::Unread),
            "only part of it was read"
        );
    }

    #[test]
    fn a_note_with_a_credential_is_never_rewritten_but_may_be_renamed_moved_or_trashed() {
        for kind in [OpKind::Edit, OpKind::Append, OpKind::Split] {
            let asked = Asked {
                parts: vec![("Nova.md".into(), Some("x".into()))],
                ..with("senha: ••••••••\n", ask(kind, "Acessos.md"))
            };
            assert_eq!(refused(&asked, &[]), Some(Refusal::Secret), "{kind:?}");
        }
        let link = to("Alertas.md", ask(OpKind::Link, "Acessos.md"));
        assert_eq!(refused(&link, &[]), Some(Refusal::Secret));
        let merge_into = Asked {
            from: vec!["Alertas.md".into()],
            ..with("x", ask(OpKind::Merge, "Acessos.md"))
        };
        assert_eq!(refused(&merge_into, &[]), Some(Refusal::Secret));
        let merge_from = Asked {
            from: vec!["Acessos.md".into()],
            ..with("x", ask(OpKind::Merge, "Alertas.md"))
        };
        assert_eq!(refused(&merge_from, &[]), Some(Refusal::Secret));
        assert_eq!(
            plan(
                &to("Contas", ask(OpKind::Rename, "Acessos.md")),
                &vault(),
                &[]
            )
            .steps,
            [Step::Rename {
                path: "Acessos.md".into(),
                to: "Contas.md".into()
            }]
        );
        assert_eq!(
            plan(&ask(OpKind::Trash, "Acessos.md"), &vault(), &[]).steps,
            [Step::Trash {
                path: "Acessos.md".into(),
                stamp: stamp(b"senha: hunter22\n")
            }]
        );
    }

    #[test]
    fn a_rename_or_a_move_never_lands_on_a_note() {
        let rename = |name: &str| to(name, ask(OpKind::Rename, "Infra/Runbook.md"));
        assert_eq!(
            plan(&rename("EKS"), &vault(), &[]).steps,
            [Step::Rename {
                path: "Infra/Runbook.md".into(),
                to: "Infra/EKS.md".into()
            }],
            "a bare name stays in its folder"
        );
        assert_eq!(
            refused(&rename("Infra/runbook.md"), &[]),
            Some(Refusal::Taken)
        );
        let into = |folder: &str| to(folder, ask(OpKind::Move, "Infra/Runbook.md"));
        assert_eq!(refused(&into("Estudo"), &[]), Some(Refusal::Taken));
        assert_eq!(
            plan(&into("Arquivo/2025"), &vault(), &[]).steps,
            [
                Step::Folder {
                    path: "Arquivo/2025".into()
                },
                Step::Rename {
                    path: "Infra/Runbook.md".into(),
                    to: "Arquivo/2025/Runbook.md".into()
                }
            ]
        );
        assert_eq!(
            plan(&into(""), &vault(), &[]).steps,
            [Step::Rename {
                path: "Infra/Runbook.md".into(),
                to: "Runbook.md".into()
            }],
            "to the top of the vault"
        );
    }

    #[test]
    fn an_append_or_a_link_shows_only_what_it_adds() {
        let more = plan(
            &with("- novo", ask(OpKind::Append, "Alertas.md")),
            &vault(),
            &[],
        );
        assert_eq!(
            more.steps,
            [Step::Append {
                path: "Alertas.md".into(),
                stamp: stamp(b"Ver o Grafana.\n"),
                more: "- novo".into()
            }]
        );
        assert_eq!(appended("a", "- novo"), "a\n- novo\n");
        assert_eq!(appended("a\n", "b\n"), "a\nb\n");
        let link = |target: &str, notes: &[Known]| {
            plan(&to(target, ask(OpKind::Link, "Alertas.md")), notes, &[])
        };
        let Step::Append { more, .. } = &link("Infra/Runbook.md", &vault()).steps[0] else {
            panic!()
        };
        assert_eq!(more, "[[Infra/Runbook]]", "two notes of that name");
        let mut alone = vault();
        alone.remove(4);
        let Step::Append { more, .. } = &link("Infra/Runbook.md", &alone).steps[0] else {
            panic!()
        };
        assert_eq!(more, "[[Runbook]]");
        assert_eq!(
            link("Alertas.md", &vault()).refused,
            Some(Refusal::Invalid),
            "not to itself"
        );
        assert_eq!(link("Falta.md", &vault()).refused, Some(Refusal::Missing));
    }

    #[test]
    fn a_merge_writes_the_joined_note_before_the_others_go_to_the_trash() {
        let merge = plan(
            &Asked {
                from: vec!["Estudo/Runbook.md".into()],
                ..with("tudo\n", ask(OpKind::Merge, "Infra/Runbook.md"))
            },
            &vault(),
            &[],
        );
        assert!(matches!(&merge.steps[0], Step::Over { path, .. } if path == "Infra/Runbook.md"));
        assert_eq!(
            merge.steps[1],
            Step::Trash {
                path: "Estudo/Runbook.md".into(),
                stamp: stamp(b"outro\n")
            }
        );
        let into_itself = Asked {
            from: vec!["Infra/Runbook.md".into()],
            ..with("x", ask(OpKind::Merge, "Infra/Runbook.md"))
        };
        assert_eq!(refused(&into_itself, &[]), Some(Refusal::Invalid));
        let unread = Asked {
            from: vec!["Longa.md".into()],
            ..with("x", ask(OpKind::Merge, "Alertas.md"))
        };
        assert_eq!(refused(&unread, &[]), Some(Refusal::Unread));
    }

    #[test]
    fn a_split_makes_new_notes_first_and_never_over_one() {
        let split = |parts: &[&str]| {
            plan(
                &Asked {
                    parts: parts
                        .iter()
                        .map(|p| ((*p).into(), Some("parte\n".into())))
                        .collect(),
                    ..with("# Runbook\n", ask(OpKind::Split, "Infra/Runbook.md"))
                },
                &vault(),
                &[],
            )
        };
        let done = split(&["Infra/Alertas EKS", "Novos/Rede.md"]);
        let kinds: Vec<&str> = done
            .steps
            .iter()
            .map(|s| match s {
                Step::Folder { .. } => "folder",
                Step::New { .. } => "new",
                Step::Over { .. } => "over",
                _ => "other",
            })
            .collect();
        assert_eq!(kinds, ["folder", "new", "new", "over"]);
        assert_eq!(split(&["Alertas.md"]).refused, Some(Refusal::Taken));
        assert_eq!(split(&["A.md", "a.md"]).refused, Some(Refusal::Taken));
        assert_eq!(split(&[]).refused, Some(Refusal::Invalid));
    }

    #[test]
    fn a_note_too_big_is_refused() {
        let big = "a".repeat(MAX_NOTE_BYTES as usize + 1);
        assert_eq!(
            refused(&with(&big, ask(OpKind::Edit, "Alertas.md")), &[]),
            Some(Refusal::TooBig)
        );
        assert_eq!(
            refused(&with(&big, ask(OpKind::Append, "Alertas.md")), &[]),
            Some(Refusal::TooBig)
        );
    }

    #[test]
    fn a_proposal_shows_every_line_it_changes_or_the_change_is_refused() {
        let lines = |n: usize| (0..n).map(|i| format!("linha {i}\n")).collect::<String>();
        let asked = [
            with(&lines(MAX_SHOWN - 10), ask(OpKind::Create, "Grande.md")),
            with(&lines(5), ask(OpKind::Create, "Pequena.md")),
            with(&lines(20), ask(OpKind::Create, "Outra.md")),
            ask(OpKind::Trash, "Alertas.md"),
        ];
        let planned = plan_all(&asked, &vault(), &[]);
        let refusals: Vec<Option<Refusal>> = planned.iter().map(|op| op.refused).collect();
        assert_eq!(
            refusals,
            [None, None, Some(Refusal::TooLong), None],
            "past the lines left, refused; what still fits, shown"
        );
        assert!(planned[2].steps.is_empty());
        let one = plan_all(
            &[with(
                &lines(MAX_SHOWN + 1),
                ask(OpKind::Create, "Enorme.md"),
            )],
            &vault(),
            &[],
        );
        assert_eq!(one[0].refused, Some(Refusal::TooLong));
    }
}
