//! What takes back a change the ObsidianBot made, kept with the
//! conversation it was allowed in: for each step done, the step back, in the
//! order to do them, through the same checks as any change ([`Step`]). The
//! file it is kept in masks credentials: a text or a path with one is never
//! kept, and that change is taken back by hand. A folder made stays.

use serde::{Deserialize, Serialize};

use super::ops::{appended, Step};
use super::{folder_of, secrets, stamp};

/// What is kept to take changes back, at most, all together and as the file
/// writes it: half of what the conversations' file may have.
// shortcut: a change with more text than this has no Undo; raise it with `kept::MAX_BYTES`.
pub const MAX_KEPT: usize = 2 * 1024 * 1024;

/// A step back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "back", rename_all = "snake_case")]
pub enum Back {
    /// The note's text as it `was`, only over what the change left (`stamp`).
    Text {
        path: String,
        stamp: String,
        was: String,
    },
    /// A note it made: to the system's Trash, only while it is as it was made.
    Made { path: String, stamp: String },
    /// A note it moved or renamed: from where it is back `to` where it was.
    Moved { path: String, to: String },
    /// A note it sent to the Trash: made again, as it `was`.
    Gone { path: String, was: String },
}

/// What takes one change back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Undo {
    /// The note the change was about.
    pub path: String,
    pub back: Vec<Back>,
}

impl Undo {
    /// From the steps `done`, each with the text its note had before. None
    /// when there is nothing to take back, or a text that cannot be kept:
    /// a change is taken back whole or not at all.
    pub fn of(path: &str, done: &[(&Step, String)]) -> Option<Self> {
        let mut back = Vec::new();
        let plain = |text: &str| secrets::mask(text) == text;
        for (step, was) in done.iter().rev() {
            let kept = || plain(was).then(|| was.clone());
            let (Step::Folder { path }
            | Step::New { path, .. }
            | Step::Over { path, .. }
            | Step::Append { path, .. }
            | Step::Rename { path, .. }
            | Step::Trash { path, .. }) = step;
            // Masked, a path could be another note's.
            if !plain(path) || matches!(step, Step::Rename { to, .. } if !plain(to)) {
                return None;
            }
            back.push(match step {
                Step::Folder { .. } => continue,
                Step::New { path, text } => Back::Made {
                    path: path.clone(),
                    stamp: stamp(text.as_bytes()),
                },
                Step::Over { path, text, .. } => Back::Text {
                    path: path.clone(),
                    stamp: stamp(text.as_bytes()),
                    was: kept()?,
                },
                Step::Append { path, more, .. } => Back::Text {
                    path: path.clone(),
                    stamp: stamp(appended(was, more).as_bytes()),
                    was: kept()?,
                },
                Step::Rename { path, to } => Back::Moved {
                    path: to.clone(),
                    to: path.clone(),
                },
                Step::Trash { path, .. } => Back::Gone {
                    path: path.clone(),
                    was: kept()?,
                },
            });
        }
        (!back.is_empty()).then(|| Self {
            path: path.to_owned(),
            back,
        })
    }

    /// The steps that take it back; the folder a note goes back to is made
    /// again when it is gone.
    pub fn steps(&self) -> Vec<Step> {
        let mut out = Vec::new();
        for back in &self.back {
            if let Back::Moved { to: path, .. } | Back::Gone { path, .. } = back {
                let folder = folder_of(path);
                if !folder.is_empty() {
                    out.push(Step::Folder {
                        path: folder.to_owned(),
                    });
                }
            }
            out.push(match back.clone() {
                Back::Text { path, stamp, was } => Step::Over {
                    path,
                    stamp,
                    text: was,
                    diff: Vec::new(),
                },
                Back::Made { path, stamp } => Step::Trash { path, stamp },
                Back::Moved { path, to } => Step::Rename { path, to },
                Back::Gone { path, was } => Step::New { path, text: was },
            });
        }
        out
    }

    /// What is left of it once `did`, the first of [`Self::steps`], are done.
    pub fn after(&self, did: &[(&Step, String)]) -> Self {
        let went = did
            .iter()
            .filter(|(step, _)| !matches!(step, Step::Folder { .. }))
            .count();
        Self {
            path: self.path.clone(),
            back: self.back[went..].to_vec(),
        }
    }

    /// What it takes in the file, in bytes.
    pub fn size(&self) -> usize {
        serde_json::to_string(self).map_or(usize::MAX, |text| text.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn over(path: &str, was: &str, text: &str) -> Step {
        Step::Over {
            path: path.into(),
            stamp: stamp(was.as_bytes()),
            text: text.into(),
            diff: Vec::new(),
        }
    }

    #[test]
    fn a_split_goes_back_by_giving_the_note_its_text_before_its_parts_go() {
        let folder = Step::Folder { path: "Q1".into() };
        let part = Step::New {
            path: "Q1/Parte.md".into(),
            text: "parte\n".into(),
        };
        let short = over("Plano.md", "tudo\n", "resto\n");
        let done = [
            (&folder, String::new()),
            (&part, String::new()),
            (&short, "tudo\n".to_owned()),
        ];
        let undo = Undo::of("Plano.md", &done).unwrap();
        assert_eq!(
            undo.steps(),
            [
                over("Plano.md", "resto\n", "tudo\n"),
                Step::Trash {
                    path: "Q1/Parte.md".into(),
                    stamp: stamp(b"parte\n"),
                },
            ]
        );
    }

    #[test]
    fn a_note_goes_back_where_it_was_its_folder_made_again() {
        let moved = Step::Rename {
            path: "Infra/EKS.md".into(),
            to: "Arquivo/EKS.md".into(),
        };
        let trash = Step::Trash {
            path: "Nota.md".into(),
            stamp: String::new(),
        };
        let done = [(&moved, String::new()), (&trash, "texto\n".to_owned())];
        assert_eq!(
            Undo::of("x", &done).unwrap().steps(),
            [
                Step::New {
                    path: "Nota.md".into(),
                    text: "texto\n".into(),
                },
                Step::Folder {
                    path: "Infra".into(),
                },
                Step::Rename {
                    path: "Arquivo/EKS.md".into(),
                    to: "Infra/EKS.md".into(),
                },
            ]
        );
    }

    #[test]
    fn an_addition_goes_back_only_over_what_it_left() {
        let more = Step::Append {
            path: "Alertas.md".into(),
            stamp: String::new(),
            more: "[[Runbook]]".into(),
        };
        let undo = Undo::of("Alertas.md", &[(&more, "sem fim".to_owned())]).unwrap();
        assert_eq!(
            undo.steps(),
            [over("Alertas.md", "sem fim\n[[Runbook]]\n", "sem fim")]
        );
    }

    #[test]
    fn a_text_with_a_credential_is_never_kept_and_a_folder_has_nothing_to_take_back() {
        let trash = Step::Trash {
            path: "Acessos.md".into(),
            stamp: String::new(),
        };
        let part = Step::New {
            path: "Nova.md".into(),
            text: "x".into(),
        };
        let done = [
            (&part, String::new()),
            (&trash, "senha: hunter22\n".to_owned()),
        ];
        assert_eq!(Undo::of("Acessos.md", &done), None);
        let named = Step::Rename {
            path: "A.md".into(),
            to: "senha=hunter22x.md".into(),
        };
        assert_eq!(Undo::of("A.md", &[(&named, String::new())]), None);
        let folder = Step::Folder { path: "Q1".into() };
        assert_eq!(Undo::of("Q1", &[(&folder, String::new())]), None);
    }
}
