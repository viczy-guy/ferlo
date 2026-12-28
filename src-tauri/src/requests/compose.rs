//! A conversation's message box (20/12): the files of its folder under
//! "@", and "Review now". Only read: the folder's files are listed by name,
//! never opened. What is attached: `attach.rs`.

use super::*;

/// "@": the files of a folder you trusted that fit `query`, as paths from
/// it with `/`. Links are not followed; hidden files and what tools make
/// again are left out.
#[tauri::command]
pub async fn requests_files(
    state: State<'_, RequestsState>,
    folder: String,
    query: String,
) -> Result<Vec<String>, String> {
    let folder = folder_of(&folder)?;
    if !state.lock().saved.is_trusted(&folder) {
        return Err(INVALID.into());
    }
    tauri::async_runtime::spawn_blocking(move || core::mentions(walk(Path::new(&folder)), &query))
        .await
        .map_err(|e| e.to_string())
}

/// The folder's files, breadth first, within [`core::MAX_DEPTH`] and
/// [`core::MAX_WALK`] entries.
fn walk(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let Ok(top) = std::fs::canonicalize(root) else {
        return found;
    };
    let mut seen = 0;
    let mut next: VecDeque<(PathBuf, String, usize)> =
        VecDeque::from([(top.clone(), String::new(), 0)]);
    while let Some((dir, under, depth)) = next.pop_front() {
        let Some(Ok(entries)) = inside(&top, &dir).map(std::fs::read_dir) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            seen += 1;
            if seen > core::MAX_WALK {
                return found;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if under.is_empty() {
                name.clone()
            } else {
                format!("{under}/{name}")
            };
            // The entry's own kind: a link is neither.
            match entry.file_type() {
                Ok(kind) if kind.is_dir() && depth < core::MAX_DEPTH && core::walks_into(&name) => {
                    next.push_back((entry.path(), path, depth + 1));
                }
                Ok(kind) if kind.is_file() && core::offers(&name) => found.push(path),
                _ => {}
            }
        }
    }
    found
}

/// `dir` as it is now, while still in `top`: a folder made a link to
/// another since it was listed is not read.
fn inside(top: &Path, dir: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(dir)
        .ok()
        .filter(|real| real.starts_with(top))
}

/// "⋯ Review now" (20/12): the reviewer reads what the conversation's latest
/// message changed, on your click; refused with `nothing` when Ferlo no
/// longer holds those changes (a restart, an older message) or one reads.
#[tauri::command(async)]
pub fn requests_review_now(app: AppHandle, id: String) -> Result<(), String> {
    let record = {
        let state = app.state::<RequestsState>();
        let mut inner = state.lock();
        let record = inner
            .saved
            .log
            .iter_mut()
            .find(|r| r.id == id && r.can_review_now())
            .ok_or("nothing")?;
        record.review = Some(Review {
            state: ReviewState::Running,
            points: Vec::new(),
            error: None,
            dismissed: false,
        });
        let record = record.clone();
        persist(&inner.saved);
        record
    };
    emit_view(&app);
    start_review(&app, record);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_walk_lists_files_by_their_path_and_skips_hidden_and_built_folders() {
        let root = std::env::temp_dir().join(format!("cortex-mention-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["src/deep", ".git", "node_modules/x"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        for file in [
            "a.rs",
            "src/b.rs",
            "src/deep/c.rs",
            ".env",
            ".git/HEAD",
            "node_modules/x/y.js",
        ] {
            std::fs::write(root.join(file), "").unwrap();
        }
        let mut got = walk(&root);
        got.sort();
        assert_eq!(got, vec!["a.rs", "src/b.rs", "src/deep/c.rs"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_made_a_link_out_of_the_trusted_one_is_not_read() {
        let base = std::env::temp_dir().join(format!("cortex-inside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (root, outside) = (base.join("root"), base.join("outside"));
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("swapped")).unwrap();
        let top = std::fs::canonicalize(&root).unwrap();
        assert!(inside(&top, &top.join("src")).is_some());
        assert_eq!(inside(&top, &top.join("swapped")), None);
        let _ = std::fs::remove_dir_all(&base);
    }
}
