//! The vault's health (21/12): the empty notes you marked go to the
//! system's Trash once you confirmed (a reviewed write, see AGENTS.md), and
//! the credentials you said you changed are kept in the preferences, as a
//! note's path and the credential's kind, never its value. Which notes are
//! empty, and what was said, is `cortex_core::notes::health`'s.

use std::path::Path;

use cortex_core::notes::{self as core};
use serde::Serialize;
use tauri::AppHandle;

use super::{blocking, picked, read_note, real, INVALID, NO_VAULT};

/// Notes moved in one go, at most.
const MAX_TRASH: usize = 1000;

/// What became of the notes marked: moved to the Trash, or left where they
/// were (gone, written meanwhile, not a note Ferlo may touch).
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Trashed {
    pub moved: Vec<String>,
    pub kept: Vec<String>,
}

/// "Mover para a Lixeira", once you confirmed: each note marked, if it is
/// still empty on disk now.
#[tauri::command]
pub async fn notes_trash_empty(paths: Vec<String>) -> Result<Trashed, String> {
    if paths.len() > MAX_TRASH {
        return Err(INVALID.into());
    }
    blocking(move || {
        let (root, hidden) = picked()?.ok_or(NO_VAULT)?;
        Ok(trash_empty(
            &root,
            &hidden,
            &paths,
            crate::transcripts::tidy::move_to_trash,
        ))
    })
    .await
}

/// Only notes inside the vault, never a hidden one nor through a link out
/// of it (`real`), and only while what is on disk now is still empty: one
/// written meanwhile stays.
fn trash_empty(
    root: &Path,
    hidden: &[String],
    paths: &[String],
    trash: impl Fn(&Path) -> Result<(), String>,
) -> Trashed {
    let mut done = Trashed::default();
    for path in paths {
        let empty = real(root, hidden, path, false).ok().filter(|file| {
            read_note(file)
                .ok()
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .is_some_and(|text| core::health::emptiness(path, &text).is_some())
        });
        // shortcut: Obsidian can still write between this read and the move; the Trash gives it back ("Put Back").
        match empty.map(|file| trash(&file)) {
            Some(Ok(())) => done.moved.push(path.clone()),
            _ => done.kept.push(path.clone()),
        }
    }
    done
}

/// A note's name with the credential in it is never copied to the preferences.
pub const NAME_SECRET: &str =
    "The credential is in the note's name: rename the note first, then mark it.";

/// "Já troquei" (`changed`), or "voltar para a lista": said of the
/// credential of kind `kind` in the note at `path`.
#[tauri::command]
pub fn notes_secret_changed(
    app: AppHandle,
    path: String,
    kind: String,
    changed: bool,
) -> Result<(), String> {
    if core::is_note_path(&path) && !core::health::is_kept_path(&path) {
        return Err(NAME_SECRET.into());
    }
    if core::health::mark_changed(&[], &path, &kind, changed).is_none() {
        return Err(INVALID.into());
    }
    let prefs = crate::prefs::update(|p| {
        let now = p.notes_changed.as_deref().unwrap_or_default();
        p.notes_changed =
            core::health::mark_changed(now, &path, &kind, changed).filter(|list| !list.is_empty());
    })?;
    crate::prefs::emit(&app, crate::prefs::IslandPrefs::from(&prefs));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn vault(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ferlo-health-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for folder in [".obsidian", ".trash", "Entrada", "Senhas"] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
        }
        for (path, text) in [
            ("Entrada/Sem título.md", ""),
            ("Entrada/Ideias.md", "# Ideias\n- \n"),
            ("Escrita.md", "# Escrita\nalgo\n"),
            ("Senhas/Vazia.md", ""),
            (".trash/Vazia.md", ""),
        ] {
            std::fs::write(dir.join(path), text).unwrap();
        }
        std::fs::canonicalize(dir).unwrap()
    }

    #[test]
    fn only_notes_still_empty_inside_the_vault_go_to_the_trash() {
        let root = vault("trash");
        let bin = root.with_extension("lixeira");
        let _ = std::fs::remove_dir_all(&bin);
        std::fs::create_dir_all(&bin).unwrap();
        let trash = |file: &Path| {
            std::fs::rename(file, bin.join(file.file_name().unwrap())).map_err(|e| e.to_string())
        };
        let paths: Vec<String> = [
            "Entrada/Sem título.md",
            "Entrada/Ideias.md",
            "Escrita.md",
            "Senhas/Vazia.md",
            ".trash/Vazia.md",
            "../fora.md",
            "Nenhuma.md",
        ]
        .map(String::from)
        .to_vec();
        let done = trash_empty(&root, &["Senhas".to_owned()], &paths, trash);
        assert_eq!(done.moved, ["Entrada/Sem título.md", "Entrada/Ideias.md"]);
        assert_eq!(done.kept, paths[2..]);
        assert!(root.join("Escrita.md").exists(), "written: it stays");
        assert!(
            root.join("Senhas/Vazia.md").exists(),
            "hidden: never touched"
        );
        assert!(bin.join("Ideias.md").exists());
        std::fs::remove_dir_all(&bin).unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_note_written_after_it_was_listed_or_reached_through_a_link_stays() {
        let root = vault("stays");
        std::fs::write(root.join("Entrada/Sem título.md"), "escrevi agora\n").unwrap();
        let never = |_: &Path| -> Result<(), String> { panic!("nothing goes") };
        let one = ["Entrada/Sem título.md".to_owned()];
        assert_eq!(trash_empty(&root, &[], &one, never).kept, one);
        #[cfg(unix)]
        {
            let outside = root.with_extension("fora");
            std::fs::create_dir_all(&outside).unwrap();
            std::fs::write(outside.join("x.md"), "").unwrap();
            std::os::unix::fs::symlink(&outside, root.join("Atalho")).unwrap();
            std::os::unix::fs::symlink(outside.join("x.md"), root.join("Link.md")).unwrap();
            let links = ["Atalho/x.md".to_owned(), "Link.md".to_owned()];
            assert_eq!(trash_empty(&root, &[], &links, never).kept, links);
            assert!(outside.join("x.md").exists());
            std::fs::remove_dir_all(outside).unwrap();
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
