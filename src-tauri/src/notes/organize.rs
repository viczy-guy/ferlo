//! The ObsidianBot's tags and moves (21/12), on the vault as last read: the
//! notes without a tag, the credentials counted, a move found; and, once
//! you allowed, the tags written into each note's properties and the notes
//! moved. Every file goes through the checks of every write here: a note's
//! path inside the vault picked, never a hidden one nor through a link,
//! tags only over what was read (its stamp), a move never over a file.

use std::path::{Path, PathBuf};

use ferlo_core::notes::moves::{self, MoveAsk};
use ferlo_core::notes::ops::Step;
use ferlo_core::notes::undo::Undo;
use ferlo_core::notes::{self as core, tags};
use tauri::AppHandle;

use super::bot::{Done, Moves, Tagged};
use super::{
    picked, read_note, real, refresh, with_index, write_over, Index, Ref, CHANGED, INVALID,
    NO_VAULT, TAKEN,
};

/// The notes without a tag it may read, the last changed first (as many as
/// [`tags::MAX_TAGGED`]), with their text and what each was when read; how
/// many in all, and how many were left out for a credential.
pub(super) struct Untagged {
    pub root: PathBuf,
    pub notes: Vec<(Ref, String, String)>,
    pub total: usize,
    pub out: usize,
}

fn read<T>(app: &AppHandle, work: impl FnOnce(&Index, &Path) -> T) -> Result<T, String> {
    with_index(app, |index| {
        refresh(index)?;
        let root = index.root.clone().ok_or(NO_VAULT)?;
        Ok(work(index, &root))
    })
}

pub(super) fn untagged(app: &AppHandle) -> Result<Untagged, String> {
    read(app, untagged_in)
}

fn untagged_in(index: &Index, root: &Path) -> Untagged {
    let mut found: Vec<_> = index
        .notes
        .iter()
        .filter(|e| !core::in_hidden(&e.path, &index.hidden))
        .filter_map(|e| Some((e, e.text.as_deref()?)))
        .filter(|(_, text)| !tags::has_tags(text))
        .collect();
    let out = found.iter().filter(|(e, _)| e.secret.is_some()).count();
    found.retain(|(e, _)| e.secret.is_none());
    found.sort_by_key(|(e, _)| std::cmp::Reverse(e.modified_ms));
    Untagged {
        root: root.to_path_buf(),
        total: found.len(),
        out,
        notes: found
            .into_iter()
            .take(tags::MAX_TAGGED)
            .map(|(e, text)| {
                (
                    Ref::of(&e.path),
                    text.to_owned(),
                    core::stamp(text.as_bytes()),
                )
            })
            .collect(),
    }
}

/// The notes with a credential, critical and not.
pub(super) fn credentials(app: &AppHandle) -> Result<(usize, usize), String> {
    read(app, |index, _| {
        let all: Vec<bool> = index
            .notes
            .iter()
            .filter(|e| !core::in_hidden(&e.path, &index.hidden))
            .filter_map(|e| e.secret.map(|s| s.critical))
            .collect();
        let critical = all.iter().filter(|&&c| c).count();
        (critical, all.len() - critical)
    })
}

/// The move asked, found in the vault; none when it is not there.
pub(super) fn find_move(app: &AppHandle, asked: &MoveAsk) -> Result<Option<Moves>, String> {
    read(app, |index, root| {
        let paths: Vec<&str> = index
            .notes
            .iter()
            .map(|e| e.path.as_str())
            .filter(|p| !core::in_hidden(p, &index.hidden))
            .collect();
        moves::resolve_move(asked, &paths, &index.hidden).map(|found| Moves {
            from: found.from,
            to: found.to,
            new: found.new,
            notes: found.notes.iter().map(|&at| Ref::of(paths[at])).collect(),
            done: None,
            root: root.to_path_buf(),
        })
    })
}

/// The vault picked now, if it is still `root`, and its hidden folders.
pub(super) fn same_vault(root: &Path) -> Result<(PathBuf, Vec<String>), String> {
    match picked()? {
        Some((now, hidden)) if now == root => Ok((now, hidden)),
        _ => Err(NO_VAULT.into()),
    }
}

/// Each note's tags written; one changed since it was read is left as it is.
pub(super) fn write_tags(app: &AppHandle, root: &Path, tagged: &[Tagged]) -> Result<Done, String> {
    with_index(app, |index| {
        let (root, hidden) = same_vault(root)?;
        let mut done = Done::default();
        for one in tagged {
            match tag_one(&root, &hidden, &one.at.path, &one.tags, &one.stamp) {
                Ok(undo) => {
                    done.done += 1;
                    done.back.extend(undo);
                }
                Err(_) => done.left.push(one.at.clone()),
            }
        }
        // Done and told, whatever reading the vault again says.
        let _ = refresh(index);
        Ok(done)
    })
}

fn tag_one(
    root: &Path,
    hidden: &[String],
    path: &str,
    tags: &[String],
    stamp: &str,
) -> Result<Option<Undo>, String> {
    let file = real(root, hidden, path, false)?;
    let was = String::from_utf8(read_note(&file)?).map_err(|_| INVALID.to_owned())?;
    if core::stamp(was.as_bytes()) != stamp {
        return Err(CHANGED.into());
    }
    let text = tags::with_tags(&was, tags).ok_or(INVALID)?;
    write_over(&file, &text, stamp)?;
    let step = Step::Over {
        path: path.to_owned(),
        stamp: stamp.to_owned(),
        text,
        diff: Vec::new(),
    };
    Ok(Undo::of(path, &[(&step, was)]))
}

/// The notes moved into `to`, made when missing; one that cannot (a note of
/// that name there, gone, now hidden) is left where it is.
pub(super) fn move_notes(
    app: &AppHandle,
    root: &Path,
    notes: &[Ref],
    to: &str,
) -> Result<Done, String> {
    with_index(app, |index| {
        let (root, hidden) = same_vault(root)?;
        if notes.is_empty() {
            return Ok(Done::default());
        }
        make_folder(&root, &hidden, to)?;
        let mut done = Done::default();
        for note in notes {
            match move_one(&root, &hidden, &note.path, to) {
                Ok(undo) => {
                    done.done += 1;
                    done.back.extend(undo);
                }
                Err(_) => done.left.push(note.clone()),
            }
        }
        let _ = refresh(index);
        Ok(done)
    })
}

/// The folder `folder` of the vault, made part by part where missing; never
/// a hidden one, never through a link.
pub(super) fn make_folder(root: &Path, hidden: &[String], folder: &str) -> Result<(), String> {
    if !core::is_vault_folder(folder) || core::in_hidden(folder, hidden) {
        return Err(INVALID.into());
    }
    let mut at = root.to_path_buf();
    for part in folder.split('/') {
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            // A link is neither a folder here nor followed.
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => return Err(INVALID.into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::create_dir(&at).map_err(|e| e.to_string())?
            }
            Err(_) => return Err(INVALID.into()),
        }
    }
    Ok(())
}

fn move_one(root: &Path, hidden: &[String], path: &str, to: &str) -> Result<Option<Undo>, String> {
    let from = real(root, hidden, path, false)?;
    let name = path.rsplit('/').next().unwrap_or(path);
    let to = format!("{to}/{name}");
    move_file(&from, &real(root, hidden, &to, true)?)?;
    let step = Step::Rename {
        path: path.to_owned(),
        to,
    };
    Ok(Undo::of(path, &[(&step, String::new())]))
}

/// `from` renamed to `to` in one step the system refuses when a file is
/// there: whatever is at `from` then moves, a save made just before too.
pub(super) fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    match rename_new(from, to) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(TAKEN.into()),
        Err(e) => Err(e.to_string()),
    }
}

/// A rename that never replaces (macOS `renamex_np` with `RENAME_EXCL`,
/// Linux `renameat2` with `RENAME_NOREPLACE`). A disk that cannot do it
/// (`EINVAL`, `ENOTSUP`) is an error, never a rename that could replace.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn rename_new(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::ffi::{c_char, c_int, c_uint, CString};
    use std::os::unix::ffi::OsStrExt;
    let c = |path: &Path| {
        CString::new(path.as_os_str().as_bytes())
            .map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidInput))
    };
    let (from, to) = (c(from)?, c(to)?);
    #[cfg(target_os = "macos")]
    let done = {
        extern "C" {
            fn renamex_np(from: *const c_char, to: *const c_char, flags: c_uint) -> c_int;
        }
        const RENAME_EXCL: c_uint = 0x0000_0004;
        // SAFETY: two NUL-terminated paths that live through the call.
        unsafe { renamex_np(from.as_ptr(), to.as_ptr(), RENAME_EXCL) }
    };
    #[cfg(target_os = "linux")]
    let done = {
        extern "C" {
            fn renameat2(
                old_dir: c_int,
                old: *const c_char,
                new_dir: c_int,
                new: *const c_char,
                flags: c_uint,
            ) -> c_int;
        }
        const AT_FDCWD: c_int = -100;
        const RENAME_NOREPLACE: c_uint = 1;
        // SAFETY: two NUL-terminated absolute paths that live through the call.
        unsafe {
            renameat2(
                AT_FDCWD,
                from.as_ptr(),
                AT_FDCWD,
                to.as_ptr(),
                RENAME_NOREPLACE,
            )
        }
    };
    if done == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// Elsewhere (Windows) a rename replaces: refused when a file is at `to`
/// right before it.
// shortcut: a file made at `to` between this look and the rename is replaced; `MoveFileExW` without `MOVEFILE_REPLACE_EXISTING` would close it.
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn rename_new(from: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::symlink_metadata(to).is_ok() {
        return Err(std::io::ErrorKind::AlreadyExists.into());
    }
    std::fs::rename(from, to)
}

#[cfg(test)]
mod tests {
    use super::super::refresh_at;
    use super::super::tests::vault;
    use super::*;

    fn index_of(root: &Path, hidden: &[&str]) -> Index {
        let mut index = Index::default();
        let hidden = hidden.iter().map(|h| (*h).to_owned()).collect();
        refresh_at(
            &mut index,
            Some((root.to_path_buf(), hidden)),
            core::MAX_INDEX_BYTES,
        );
        index
    }

    #[test]
    fn the_notes_without_a_tag_are_found_and_one_with_a_credential_stays_out() {
        let root = vault("untagged");
        std::fs::write(root.join("Tags.md"), "---\ntags: [infra]\n---\nx").unwrap();
        std::fs::write(root.join("Senha.md"), "senha: hunter22\n").unwrap();
        std::fs::create_dir_all(root.join("Acessos")).unwrap();
        std::fs::write(root.join("Acessos/Conta.md"), "sem tag\n").unwrap();
        let found = untagged_in(&index_of(&root, &["Acessos"]), &root);
        let mut paths: Vec<&str> = found
            .notes
            .iter()
            .map(|(at, _, _)| at.path.as_str())
            .collect();
        paths.sort_unstable();
        assert_eq!(paths, ["Alertas.md", "Infra/Runbook.md"]);
        assert_eq!((found.total, found.out), (2, 1));
        let (at, text, stamp) = &found.notes[0];
        assert_eq!(
            *stamp,
            core::stamp(&std::fs::read(root.join(&at.path)).unwrap()),
            "{text}"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_tags_are_written_only_over_what_was_read() {
        let root = vault("tag");
        let read = core::stamp(&std::fs::read(root.join("Alertas.md")).unwrap());
        let infra = vec!["infra".to_owned()];
        tag_one(&root, &[], "Alertas.md", &infra, &read).unwrap();
        assert_eq!(
            std::fs::read_to_string(root.join("Alertas.md")).unwrap(),
            "---\ntags:\n  - infra\n---\nVer o Grafana.\n"
        );
        // Changed meanwhile (here, by the tags): refused, and left as it is.
        assert_eq!(
            tag_one(&root, &[], "Alertas.md", &infra, &read),
            Err(CHANGED.into())
        );
        let now = core::stamp(&std::fs::read(root.join("Alertas.md")).unwrap());
        assert_eq!(
            tag_one(&root, &[], "Alertas.md", &infra, &now),
            Err(INVALID.into()),
            "a note with tags gets none"
        );
        let runbook = core::stamp(&std::fs::read(root.join("Infra/Runbook.md")).unwrap());
        assert_eq!(
            tag_one(
                &root,
                &["Infra".into()],
                "Infra/Runbook.md",
                &infra,
                &runbook
            ),
            Err(INVALID.into()),
            "nor one in a hidden folder"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_rename_never_replaces_a_file_and_moves_what_is_there_now() {
        let root = vault("rename");
        let (from, onto) = (root.join("Alertas.md"), root.join("Infra/Runbook.md"));
        assert_eq!(move_file(&from, &onto), Err(TAKEN.into()));
        assert_eq!(
            std::fs::read_to_string(&onto).unwrap(),
            "# Runbook\n- [ ] ver [[Alertas]]\n"
        );
        assert_eq!(std::fs::read_to_string(&from).unwrap(), "Ver o Grafana.\n");
        // Saved just before, as Obsidian saves: the new text is the one that moves.
        std::fs::write(&from, "salvo agora\n").unwrap();
        let into = root.join("Infra/Alertas.md");
        move_file(&from, &into).unwrap();
        assert_eq!(std::fs::read_to_string(&into).unwrap(), "salvo agora\n");
        assert!(!from.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_note_moves_inside_the_vault_never_over_another_nor_out_of_it() {
        let root = vault("move");
        make_folder(&root, &[], "Arquivo/2025").unwrap();
        move_one(&root, &[], "Infra/Runbook.md", "Arquivo/2025").unwrap();
        assert!(!root.join("Infra/Runbook.md").exists());
        assert_eq!(
            std::fs::read_to_string(root.join("Arquivo/2025/Runbook.md")).unwrap(),
            "# Runbook\n- [ ] ver [[Alertas]]\n"
        );
        // A note of that name there: both stay.
        std::fs::write(root.join("Infra/Alertas.md"), "outra\n").unwrap();
        assert!(move_one(&root, &[], "Alertas.md", "Infra").is_err());
        assert_eq!(
            std::fs::read_to_string(root.join("Infra/Alertas.md")).unwrap(),
            "outra\n"
        );
        assert!(root.join("Alertas.md").exists());
        for folder in [".obsidian", "../fora", "Acessos"] {
            assert_eq!(
                make_folder(&root, &["Acessos".into()], folder),
                Err(INVALID.into()),
                "{folder}"
            );
        }
        assert!(!root.join("Acessos").exists());
        assert!(
            move_one(&root, &["Infra".into()], "Infra/Alertas.md", "Arquivo").is_err(),
            "nor out of a hidden folder"
        );
        #[cfg(unix)]
        {
            let outside = root.with_extension("fora");
            std::fs::create_dir_all(&outside).unwrap();
            std::os::unix::fs::symlink(&outside, root.join("Atalho")).unwrap();
            assert_eq!(make_folder(&root, &[], "Atalho/x"), Err(INVALID.into()));
            assert!(move_one(&root, &[], "Alertas.md", "Atalho").is_err());
            assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
            std::fs::remove_dir_all(outside).unwrap();
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
