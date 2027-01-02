//! The ObsidianBot reads what it needs and changes the vault (23/12): the
//! notes it asks for, given to it with every credential masked, and, once
//! you allowed, the changes it proposed (`ferlo_core::notes::ops`) done
//! here, step by step. A reviewed write (see AGENTS.md): only inside the
//! vault picked, never a hidden note or folder nor through a link out of it
//! (`real`), a new note, a rename or a move never over a file, a note's
//! text only over what was read (its stamp) and never over a note with a
//! credential; a note deleted goes to the system's Trash. What it did is
//! taken back on your Desfazer (`ferlo_core::notes::undo`) the same way.

use std::path::{Path, PathBuf};

use ferlo_core::notes::ops::{self, Asked, Known, Op, Step};
use ferlo_core::notes::undo::Undo;
use ferlo_core::notes::{self as core, bot::MAX_MORE, secrets};
use tauri::AppHandle;

use super::bot::Done;
use super::organize::{make_folder, move_file, same_vault};
use super::{
    open_note, read_note, real, refresh, with_index, write_new, write_over, Index, NoteView, Ref,
    CHANGED, INVALID, NO_VAULT, SECRET,
};

/// A note it asked to read: where, what it is, and what it is given (masked).
pub(super) struct More {
    pub at: Ref,
    pub text: String,
    pub masked: String,
}

/// The notes of `paths` it asked to read, from the vault as last read;
/// `given`, the ones it has already.
pub(super) fn more(app: &AppHandle, paths: &[String], given: &[&str]) -> Result<Vec<More>, String> {
    with_index(app, |index| {
        refresh(index)?;
        Ok(more_in(index, paths, given))
    })
}

/// Never a hidden note, one whose name has a credential (its title goes
/// with it), one not read (too big) nor one given already; [`MAX_MORE`] at
/// most.
fn more_in(index: &Index, paths: &[String], given: &[&str]) -> Vec<More> {
    let mut out: Vec<More> = Vec::new();
    for path in paths {
        let Some(path) = core::note_named(path) else {
            continue;
        };
        let Some(entry) = index.notes.iter().find(|e| e.path == path) else {
            continue;
        };
        let Some(text) = &entry.text else { continue };
        let again = given.contains(&path.as_str()) || out.iter().any(|m| m.at.path == path);
        if again
            || core::in_hidden(&path, &index.hidden)
            || secrets::in_note(&path, "").is_some()
            || out.len() == MAX_MORE
        {
            continue;
        }
        out.push(More {
            at: Ref::of(&path),
            masked: secrets::mask(text),
            text: text.clone(),
        });
    }
    out
}

/// A note it was given: its path, what it really was, and whether all of it went.
pub(super) type Seen = (String, String, bool);

/// The changes it proposed, checked against the vault as last read; the
/// vault they are for.
pub(super) fn plan(
    app: &AppHandle,
    asked: &[Asked],
    seen: &[Seen],
) -> Result<(PathBuf, Vec<Op>), String> {
    with_index(app, |index| {
        refresh(index)?;
        let root = index.root.clone().ok_or(NO_VAULT)?;
        Ok((root, plan_in(index, asked, seen)))
    })
}

/// A note it was given is planned on what it was given (a change since is
/// then refused when written); any other on the index's text.
fn plan_in(index: &Index, asked: &[Asked], seen: &[Seen]) -> Vec<Op> {
    let known: Vec<Known> = index
        .notes
        .iter()
        .filter(|e| !core::in_hidden(&e.path, &index.hidden))
        .map(|e| {
            let given = seen.iter().find(|(path, _, _)| *path == e.path);
            let text = given
                .map(|(_, text, _)| text.as_str())
                .or(e.text.as_deref());
            Known {
                path: &e.path,
                text,
                seen: given.is_some_and(|(_, _, whole)| *whole),
                secret: secrets::in_note(&e.path, text.unwrap_or_default()).is_some(),
            }
        })
        .collect();
    ops::plan_all(asked, &known, &index.hidden)
}

/// Your Permitir: each operation's steps in order, in the vault it was
/// planned for; one that cannot be done is said, the others done.
pub(super) fn apply(app: &AppHandle, root: &Path, ops: &[Op]) -> Result<Done, String> {
    with_index(app, |index| {
        let (root, hidden) = same_vault(root)?;
        let mut done = Done::default();
        for op in ops {
            let trash = crate::transcripts::tidy::move_to_trash;
            let mut did = Vec::new();
            match do_steps(&root, &hidden, &op.steps, trash, &mut did) {
                Ok(()) => done.done += 1,
                Err(_) => done.left.push(Ref::of(&op.path)),
            }
            // Of one stopped half way too.
            done.back.extend(Undo::of(&op.path, &did));
        }
        // Done and told, whatever reading the vault again says.
        let _ = refresh(index);
        Ok(done)
    })
}

/// The note as it is now, and what takes the change back.
type Accepted = (Result<NoteView, String>, Option<Undo>);

/// Your Aceitar of the change it proposed to the open note (`step`), in the
/// vault it was read in.
pub(super) fn accept(
    app: &AppHandle,
    root: &Path,
    path: &str,
    step: Step,
) -> Result<Accepted, String> {
    with_index(app, |index| {
        let (root, hidden) = same_vault(root)?;
        let trash = |_: &Path| Err(INVALID.to_owned());
        let mut did = Vec::new();
        do_steps(&root, &hidden, std::slice::from_ref(&step), trash, &mut did)?;
        Ok((open_note(index, path), Undo::of(path, &did)))
    })
}

/// Your Desfazer: the changes of `undos` taken back, the last done first,
/// in the vault they were done in. One whose notes changed since stays as it
/// is, said and kept (`back`).
pub(super) fn take_back(app: &AppHandle, root: &Path, undos: &[Undo]) -> Result<Done, String> {
    with_index(app, |index| {
        let (root, hidden) = same_vault(root)?;
        let done = take_back_in(
            &root,
            &hidden,
            undos,
            crate::transcripts::tidy::move_to_trash,
        );
        let _ = refresh(index);
        Ok(done)
    })
}

fn take_back_in(
    root: &Path,
    hidden: &[String],
    undos: &[Undo],
    trash: impl Fn(&Path) -> Result<(), String>,
) -> Done {
    let mut done = Done::default();
    for undo in undos.iter().rev() {
        let steps = undo.steps();
        let mut did = Vec::new();
        match do_steps(root, hidden, &steps, &trash, &mut did) {
            Ok(()) => done.done += 1,
            Err(_) => {
                done.left.push(Ref::of(&undo.path));
                // What went back is not tried again.
                done.back.insert(0, undo.after(&did));
            }
        }
    }
    done
}

/// The note at `path` and its text, if it is still `stamp`; `rewrite`, and
/// with no credential: the bot read it masked, so its text would lose it.
fn still(
    root: &Path,
    hidden: &[String],
    path: &str,
    stamp: &str,
    rewrite: bool,
) -> Result<(PathBuf, String), String> {
    let file = real(root, hidden, path, false)?;
    let bytes = read_note(&file)?;
    if core::stamp(&bytes) != stamp {
        return Err(CHANGED.into());
    }
    let text = String::from_utf8(bytes).map_err(|_| INVALID.to_owned())?;
    if rewrite && secrets::in_note(path, &text).is_some() {
        return Err(SECRET.into());
    }
    Ok((file, text))
}

/// `steps` done in order, once every note they change or send to the Trash
/// is still what was read; the first that cannot be done stops the rest.
/// Each note's stamp is checked again right before it is written (in
/// `write_over`, just before the rename) or sent to the Trash. `did`: each
/// step done, with the text its note had.
// shortcut: a folder swapped for a link by another local process between `real` and the write is followed; closing that needs openat-style I/O.
fn do_steps<'a>(
    root: &Path,
    hidden: &[String],
    steps: &'a [Step],
    trash: impl Fn(&Path) -> Result<(), String>,
    did: &mut Vec<(&'a Step, String)>,
) -> Result<(), String> {
    for step in steps {
        match step {
            Step::Over { path, stamp, .. } | Step::Append { path, stamp, .. } => {
                still(root, hidden, path, stamp, true)?;
            }
            Step::Trash { path, stamp } => {
                still(root, hidden, path, stamp, false)?;
            }
            _ => {}
        }
    }
    for step in steps {
        let mut was = String::new();
        match step {
            Step::Folder { path } => make_folder(root, hidden, path)?,
            Step::New { path, text } => write_new(&real(root, hidden, path, true)?, text)?,
            Step::Over {
                path, stamp, text, ..
            } => {
                let (file, now) = still(root, hidden, path, stamp, true)?;
                write_over(&file, text, stamp)?;
                was = now;
            }
            Step::Append { path, stamp, more } => {
                let (file, now) = still(root, hidden, path, stamp, true)?;
                write_over(&file, &ops::appended(&now, more), stamp)?;
                was = now;
            }
            Step::Rename { path, to } => move_file(
                &real(root, hidden, path, false)?,
                &real(root, hidden, to, true)?,
            )?,
            // shortcut: Obsidian can still write between this read and the move; the Trash gives it back ("Put Back").
            Step::Trash { path, stamp } => {
                let (file, now) = still(root, hidden, path, stamp, false)?;
                trash(&file)?;
                was = now;
            }
        }
        did.push((step, was));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::refresh_at;
    use super::super::tests::vault;
    use super::*;

    fn stamp_of(root: &Path, path: &str) -> String {
        core::stamp(&std::fs::read(root.join(path)).unwrap())
    }

    fn over(root: &Path, path: &str, text: &str) -> Step {
        Step::Over {
            path: path.into(),
            stamp: stamp_of(root, path),
            text: text.into(),
            diff: Vec::new(),
        }
    }

    fn apply_steps(
        root: &Path,
        hidden: &[String],
        steps: &[Step],
        trash: impl Fn(&Path) -> Result<(), String>,
    ) -> Result<(), String> {
        do_steps(root, hidden, steps, trash, &mut Vec::new())
    }

    fn never(_: &Path) -> Result<(), String> {
        panic!("nothing goes to the Trash")
    }

    #[test]
    fn the_notes_it_asks_for_are_given_masked_and_never_a_hidden_one() {
        let root = vault("ops-more");
        std::fs::write(root.join("Acessos.md"), "senha: hunter22\nresto\n").unwrap();
        std::fs::create_dir_all(root.join("Pessoal")).unwrap();
        std::fs::write(root.join("Pessoal/Diário.md"), "segredo\n").unwrap();
        let named = format!("ghp_{}.md", "a1".repeat(18));
        std::fs::write(root.join(&named), "lembrete\n").unwrap();
        let mut index = Index::default();
        let hidden = vec!["Pessoal".to_owned()];
        refresh_at(
            &mut index,
            Some((root.clone(), hidden)),
            core::MAX_INDEX_BYTES,
        );
        let asked: Vec<String> = [
            "Acessos",
            "Pessoal/Diário.md",
            &named,
            "Alertas.md",
            "Infra/Runbook.md",
            "Falta.md",
            "../fora.md",
            "Acessos.md",
        ]
        .map(String::from)
        .to_vec();
        let given = more_in(&index, &asked, &["Alertas.md"]);
        let read: Vec<(&str, &str)> = given
            .iter()
            .map(|m| (m.at.path.as_str(), m.masked.as_str()))
            .collect();
        assert_eq!(
            read,
            [
                ("Acessos.md", "senha: ••••••••\nresto\n"),
                ("Infra/Runbook.md", "# Runbook\n- [ ] ver [[Alertas]]\n")
            ]
        );
        assert_eq!(
            given[0].text, "senha: hunter22\nresto\n",
            "planned on what it is"
        );
        let many: Vec<String> = (0..MAX_MORE + 2)
            .map(|n| {
                let path = format!("N{n}.md");
                std::fs::write(root.join(&path), "x").unwrap();
                path
            })
            .collect();
        refresh_at(
            &mut index,
            Some((root.clone(), Vec::new())),
            core::MAX_INDEX_BYTES,
        );
        assert_eq!(more_in(&index, &many, &[]).len(), MAX_MORE);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_change_is_planned_on_what_it_was_given_and_never_on_a_hidden_note() {
        let root = vault("ops-plan");
        let mut index = Index::default();
        refresh_at(
            &mut index,
            Some((root.clone(), vec!["Infra".to_owned()])),
            core::MAX_INDEX_BYTES,
        );
        let edit = |path: &str| Asked {
            kind: ops::OpKind::Edit,
            path: path.into(),
            to: None,
            text: Some("novo\n".into()),
            from: Vec::new(),
            parts: Vec::new(),
        };
        let seen: Vec<Seen> = vec![("Alertas.md".into(), "como li\n".into(), true)];
        let planned = plan_in(
            &index,
            &[edit("Alertas.md"), edit("Infra/Runbook.md")],
            &seen,
        );
        assert!(matches!(
            &planned[0].steps[0],
            Step::Over { stamp, .. } if *stamp == core::stamp(b"como li\n")
        ));
        assert_eq!(planned[1].refused, Some(ops::Refusal::Invalid));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn steps_write_only_inside_the_vault_never_over_a_note() {
        let root = vault("ops-apply");
        let steps = [
            Step::Folder {
                path: "Projetos/Q1".into(),
            },
            Step::New {
                path: "Projetos/Q1/Plano.md".into(),
                text: "# Plano\n".into(),
            },
            over(&root, "Alertas.md", "Ver o Grafana e o Loki.\n"),
            Step::Rename {
                path: "Infra/Runbook.md".into(),
                to: "Infra/EKS.md".into(),
            },
        ];
        apply_steps(&root, &[], &steps, never).unwrap();
        assert_eq!(
            std::fs::read_to_string(root.join("Projetos/Q1/Plano.md")).unwrap(),
            "# Plano\n"
        );
        assert_eq!(
            std::fs::read_to_string(root.join("Alertas.md")).unwrap(),
            "Ver o Grafana e o Loki.\n"
        );
        assert!(root.join("Infra/EKS.md").exists() && !root.join("Infra/Runbook.md").exists());
        // A new note, a rename: never over one there.
        let new = Step::New {
            path: "Alertas.md".into(),
            text: "por cima".into(),
        };
        assert!(apply_steps(&root, &[], &[new], never).is_err());
        let onto = Step::Rename {
            path: "Infra/EKS.md".into(),
            to: "Alertas.md".into(),
        };
        assert!(apply_steps(&root, &[], &[onto], never).is_err());
        assert_eq!(
            std::fs::read_to_string(root.join("Alertas.md")).unwrap(),
            "Ver o Grafana e o Loki.\n"
        );
        assert!(root.join("Infra/EKS.md").exists());
        // Outside the vault, or a hidden name: nothing.
        for path in ["../fora.md", ".obsidian/x.md"] {
            let out = Step::New {
                path: path.into(),
                text: "x".into(),
            };
            assert!(apply_steps(&root, &[], &[out], never).is_err(), "{path}");
        }
        assert!(!root.with_file_name("fora.md").exists());
        assert!(!root.join(".obsidian/x.md").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn nothing_is_written_in_a_hidden_folder_nor_through_a_link_out() {
        let root = vault("ops-hidden");
        let hidden = vec!["Infra".to_owned()];
        let tries = [
            Step::New {
                path: "Infra/Nova.md".into(),
                text: "x".into(),
            },
            Step::Folder {
                path: "Infra/Sub".into(),
            },
            over(&root, "Infra/Runbook.md", "x"),
            Step::Rename {
                path: "Alertas.md".into(),
                to: "Infra/Alertas.md".into(),
            },
            Step::Trash {
                path: "Infra/Runbook.md".into(),
                stamp: stamp_of(&root, "Infra/Runbook.md"),
            },
        ];
        for step in tries {
            assert!(
                apply_steps(&root, &hidden, std::slice::from_ref(&step), never).is_err(),
                "{step:?}"
            );
        }
        assert_eq!(
            std::fs::read_to_string(root.join("Infra/Runbook.md")).unwrap(),
            "# Runbook\n- [ ] ver [[Alertas]]\n"
        );
        assert!(!root.join("Infra/Nova.md").exists() && !root.join("Infra/Sub").exists());
        #[cfg(unix)]
        {
            let outside = root.with_extension("fora");
            std::fs::create_dir_all(&outside).unwrap();
            std::fs::write(outside.join("x.md"), "fora\n").unwrap();
            std::os::unix::fs::symlink(&outside, root.join("Atalho")).unwrap();
            let out = [
                Step::New {
                    path: "Atalho/Nova.md".into(),
                    text: "x".into(),
                },
                Step::Folder {
                    path: "Atalho/Sub".into(),
                },
                Step::Over {
                    path: "Atalho/x.md".into(),
                    stamp: core::stamp(b"fora\n"),
                    text: "x".into(),
                    diff: Vec::new(),
                },
                Step::Rename {
                    path: "Alertas.md".into(),
                    to: "Atalho/Alertas.md".into(),
                },
                Step::Trash {
                    path: "Atalho/x.md".into(),
                    stamp: core::stamp(b"fora\n"),
                },
            ];
            for step in out {
                assert!(
                    apply_steps(&root, &[], std::slice::from_ref(&step), never).is_err(),
                    "{step:?}"
                );
            }
            let left: Vec<_> = std::fs::read_dir(&outside).unwrap().flatten().collect();
            assert_eq!(left.len(), 1, "nothing made out there");
            assert_eq!(
                std::fs::read_to_string(outside.join("x.md")).unwrap(),
                "fora\n"
            );
            std::fs::remove_dir_all(outside).unwrap();
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_append_adds_at_the_end_of_what_is_on_disk_only_while_it_is_as_read() {
        let root = vault("ops-append");
        let more = || Step::Append {
            path: "Alertas.md".into(),
            stamp: stamp_of(&root, "Alertas.md"),
            more: "[[Runbook]]".into(),
        };
        let first = more();
        apply_steps(&root, &[], std::slice::from_ref(&first), never).unwrap();
        assert_eq!(
            std::fs::read_to_string(root.join("Alertas.md")).unwrap(),
            "Ver o Grafana.\n[[Runbook]]\n"
        );
        // The same again: the note is no longer what was read.
        assert_eq!(
            apply_steps(&root, &[], &[first], never),
            Err(CHANGED.into())
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_note_changed_since_it_was_read_stops_the_whole_operation() {
        let root = vault("ops-changed");
        let merge = [
            over(&root, "Alertas.md", "tudo junto\n"),
            Step::Trash {
                path: "Infra/Runbook.md".into(),
                stamp: stamp_of(&root, "Infra/Runbook.md"),
            },
        ];
        // Written in Obsidian meanwhile: neither is touched.
        std::fs::write(root.join("Infra/Runbook.md"), "escrevi agora\n").unwrap();
        assert_eq!(apply_steps(&root, &[], &merge, never), Err(CHANGED.into()));
        assert_eq!(
            std::fs::read_to_string(root.join("Alertas.md")).unwrap(),
            "Ver o Grafana.\n"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_note_with_a_credential_is_never_rewritten() {
        let root = vault("ops-secret");
        std::fs::write(root.join("Acessos.md"), "senha: hunter22\n").unwrap();
        let mask = over(&root, "Acessos.md", "senha: ••••••••\nmais\n");
        assert_eq!(apply_steps(&root, &[], &[mask], never), Err(SECRET.into()));
        let more = Step::Append {
            path: "Acessos.md".into(),
            stamp: stamp_of(&root, "Acessos.md"),
            more: "mais".into(),
        };
        assert_eq!(apply_steps(&root, &[], &[more], never), Err(SECRET.into()));
        assert_eq!(
            std::fs::read_to_string(root.join("Acessos.md")).unwrap(),
            "senha: hunter22\n"
        );
        // Renamed, it keeps its credential.
        let rename = Step::Rename {
            path: "Acessos.md".into(),
            to: "Contas.md".into(),
        };
        apply_steps(&root, &[], &[rename], never).unwrap();
        assert_eq!(
            std::fs::read_to_string(root.join("Contas.md")).unwrap(),
            "senha: hunter22\n"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_note_deleted_goes_to_the_trash_only_while_it_is_as_read() {
        let root = vault("ops-trash");
        let bin = root.with_extension("lixeira");
        let _ = std::fs::remove_dir_all(&bin);
        std::fs::create_dir_all(&bin).unwrap();
        let trash = |file: &Path| {
            std::fs::rename(file, bin.join(file.file_name().unwrap())).map_err(|e| e.to_string())
        };
        let gone = Step::Trash {
            path: "Alertas.md".into(),
            stamp: stamp_of(&root, "Alertas.md"),
        };
        apply_steps(&root, &[], std::slice::from_ref(&gone), trash).unwrap();
        assert!(!root.join("Alertas.md").exists());
        assert_eq!(
            std::fs::read_to_string(bin.join("Alertas.md")).unwrap(),
            "Ver o Grafana.\n"
        );
        let runbook = Step::Trash {
            path: "Infra/Runbook.md".into(),
            stamp: stamp_of(&root, "Infra/Runbook.md"),
        };
        std::fs::write(root.join("Infra/Runbook.md"), "mudou\n").unwrap();
        assert_eq!(
            apply_steps(&root, &[], &[runbook], trash),
            Err(CHANGED.into())
        );
        assert!(root.join("Infra/Runbook.md").exists());
        std::fs::remove_dir_all(&bin).unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn what_was_done_is_taken_back_the_last_first_and_a_note_written_since_stays() {
        let root = vault("ops-undo");
        let bin = root.with_extension("lixeira");
        let _ = std::fs::remove_dir_all(&bin);
        std::fs::create_dir_all(&bin).unwrap();
        let trash = |file: &Path| {
            std::fs::rename(file, bin.join(file.file_name().unwrap())).map_err(|e| e.to_string())
        };
        let read = |path: &str| std::fs::read_to_string(root.join(path)).ok();
        // Two into one, a new note in a new folder, and one renamed.
        let changes = [
            vec![
                over(&root, "Alertas.md", "tudo junto\n"),
                Step::Trash {
                    path: "Infra/Runbook.md".into(),
                    stamp: stamp_of(&root, "Infra/Runbook.md"),
                },
            ],
            vec![
                Step::Folder { path: "Q1".into() },
                Step::New {
                    path: "Q1/Plano.md".into(),
                    text: "# Plano\n".into(),
                },
            ],
            vec![Step::Rename {
                path: "Alertas.md".into(),
                to: "Q1/Avisos.md".into(),
            }],
        ];
        let mut undos = Vec::new();
        for steps in &changes {
            let mut did = Vec::new();
            do_steps(&root, &[], steps, trash, &mut did).unwrap();
            undos.extend(Undo::of("x", &did));
        }
        assert_eq!(read("Q1/Avisos.md").unwrap(), "tudo junto\n");
        // The new note, written in meanwhile: it stays, and what is left can be tried again.
        std::fs::write(root.join("Q1/Plano.md"), "escrevi agora\n").unwrap();
        std::fs::remove_dir(root.join("Infra")).unwrap();
        let done = take_back_in(&root, &[], &undos, trash);
        assert_eq!((done.done, done.left.len()), (2, 1));
        assert_eq!(done.back, undos[1..2]);
        assert_eq!(read("Alertas.md").unwrap(), "Ver o Grafana.\n");
        assert_eq!(
            read("Infra/Runbook.md").unwrap(),
            "# Runbook\n- [ ] ver [[Alertas]]\n"
        );
        assert_eq!(read("Q1/Avisos.md"), None);
        assert_eq!(read("Q1/Plano.md").unwrap(), "escrevi agora\n");
        // Again: nothing is written twice, nor in a hidden folder.
        assert_eq!(take_back_in(&root, &[], &undos[..1], trash).done, 0);
        std::fs::write(root.join("Q1/Plano.md"), "# Plano\n").unwrap();
        let hidden = ["Q1".to_owned()];
        assert_eq!(take_back_in(&root, &hidden, &done.back, trash).done, 0);
        assert_eq!(take_back_in(&root, &[], &done.back, trash).done, 1);
        assert_eq!(read("Q1/Plano.md"), None);
        std::fs::remove_dir_all(&bin).unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_undo_stopped_half_way_goes_on_from_where_it_stopped() {
        let root = vault("ops-undo-half");
        std::fs::write(root.join("B.md"), "b\n").unwrap();
        let bin = root.with_extension("lixeira");
        let _ = std::fs::remove_dir_all(&bin);
        std::fs::create_dir_all(&bin).unwrap();
        let trash = |file: &Path| {
            std::fs::rename(file, bin.join(file.file_name().unwrap())).map_err(|e| e.to_string())
        };
        let gone = |path: &str| Step::Trash {
            path: path.into(),
            stamp: stamp_of(&root, path),
        };
        let merge = [
            over(&root, "Alertas.md", "tudo junto\n"),
            gone("B.md"),
            gone("Infra/Runbook.md"),
        ];
        let mut did = Vec::new();
        do_steps(&root, &[], &merge, trash, &mut did).unwrap();
        let undo = Undo::of("Alertas.md", &did).unwrap();
        // A note of that name there: the Runbook is back, the rest waits.
        std::fs::write(root.join("B.md"), "outra\n").unwrap();
        let half = take_back_in(&root, &[], &[undo], trash);
        assert_eq!((half.done, half.back.len()), (0, 1));
        assert!(root.join("Infra/Runbook.md").exists());
        std::fs::remove_file(root.join("B.md")).unwrap();
        assert_eq!(take_back_in(&root, &[], &half.back, trash).done, 1);
        let read = |path: &str| std::fs::read_to_string(root.join(path)).unwrap();
        assert_eq!(read("B.md"), "b\n");
        assert_eq!(read("Alertas.md"), "Ver o Grafana.\n");
        std::fs::remove_dir_all(&bin).unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
}
