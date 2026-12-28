//! Your guides (20/12): kept in Ferlo's own `guides.json`, never in the
//! agents' files. The island reads them, and saves or removes one on a click.

use std::path::{Path, PathBuf};

use cortex_core::guides::{guides_from_json, guides_to_json, with_guide, Guide, MAX_GUIDES_BYTES};

fn path() -> Result<PathBuf, String> {
    Ok(crate::hooks::data_dir()?.join("guides.json"))
}

/// Shown by the island (in Portuguese too: `FROM_RUST`).
const UNREADABLE: &str = "Ferlo cannot read its guides file, so it changed nothing in it.";

/// None when there is no file yet, or it holds no list (not text). One that
/// cannot be read now, too big to be Ferlo's, or another version's is an
/// error: written over, its guides would be lost.
fn read_at(path: &Path) -> Result<Vec<Guide>, String> {
    match crate::files::read_bounded_bytes(path, MAX_GUIDES_BYTES) {
        Ok(Some(bytes)) => std::str::from_utf8(&bytes)
            .map_or(Some(Vec::new()), guides_from_json)
            .ok_or_else(|| UNREADABLE.to_owned()),
        Ok(None) if std::fs::symlink_metadata(path).is_err() => Ok(Vec::new()),
        Ok(None) | Err(_) => Err(UNREADABLE.to_owned()),
    }
}

fn write_at(path: &Path, list: &[Guide]) -> Result<(), String> {
    crate::files::write_private(path, guides_to_json(list).as_bytes()).map_err(|e| e.to_string())
}

/// One lock for the reading and the writing: two saves never lose one.
static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[tauri::command(async)]
pub fn guides_list() -> Result<Vec<Guide>, String> {
    read_at(&path()?)
}

/// A guide made, or changed: in place of the one with its id. Answers the list.
#[tauri::command(async)]
pub fn guides_save(guide: Guide) -> Result<Vec<Guide>, String> {
    let _lock = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    save_at(&path()?, guide)
}

fn save_at(path: &Path, guide: Guide) -> Result<Vec<Guide>, String> {
    let list = with_guide(&read_at(path)?, guide).ok_or("invalid")?;
    write_at(path, &list)?;
    Ok(list)
}

/// A guide removed; its conversations stay where they are. Answers the list.
#[tauri::command(async)]
pub fn guides_remove(id: String) -> Result<Vec<Guide>, String> {
    let _lock = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    remove_at(&path()?, &id)
}

fn remove_at(path: &Path, id: &str) -> Result<Vec<Guide>, String> {
    let mut list = read_at(path)?;
    list.retain(|g| g.id != id);
    write_at(path, &list)?;
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guide_is_saved_changed_and_removed_in_ferlos_own_file() {
        let dir = std::env::temp_dir().join(format!("cortex-guides-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("guides.json");
        assert!(read_at(&file).unwrap().is_empty());
        let guide = Guide {
            id: "g-1".into(),
            name: "DevOps".into(),
            base: "claude-code".into(),
            color: "cyan".into(),
            instructions: "Read only".into(),
            model: String::new(),
            read_only: false,
        };
        assert_eq!(save_at(&file, guide.clone()).unwrap(), vec![guide.clone()]);
        let renamed = Guide {
            name: "Infra".into(),
            ..guide.clone()
        };
        assert_eq!(save_at(&file, renamed.clone()).unwrap(), vec![renamed]);
        assert!(save_at(
            &file,
            Guide {
                id: "bad".into(),
                ..guide
            }
        )
        .is_err());
        assert!(remove_at(&file, "g-1").unwrap().is_empty());
        assert!(read_at(&file).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_guides_file_of_another_version_or_too_big_is_never_written_over() {
        let dir = std::env::temp_dir().join(format!("cortex-guides-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("guides.json");
        let guide = Guide {
            id: "g-1".into(),
            name: "DevOps".into(),
            base: "claude-code".into(),
            color: "cyan".into(),
            instructions: String::new(),
            model: String::new(),
            read_only: false,
        };
        let big = format!(
            "{{\"version\":1,\"pad\":\"{}\"}}",
            "x".repeat(MAX_GUIDES_BYTES as usize)
        );
        for kept in [r#"{"version":2,"guides":[{"id":"g-9"}]}"#, big.as_str()] {
            std::fs::write(&file, kept).unwrap();
            assert_eq!(save_at(&file, guide.clone()), Err(UNREADABLE.to_owned()));
            assert_eq!(remove_at(&file, "g-9"), Err(UNREADABLE.to_owned()));
            assert_eq!(std::fs::read_to_string(&file).unwrap(), kept);
        }
        // Not text at all: nothing to keep in it.
        std::fs::write(&file, [0xff, 0xfe]).unwrap();
        assert_eq!(save_at(&file, guide.clone()).unwrap(), vec![guide]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
