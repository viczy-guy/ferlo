use super::*;

/// The vault's real folder, as Settings picked it, and the folders hidden
/// in it; `None` when none is picked.
pub(super) fn picked() -> Result<Option<(PathBuf, Vec<String>)>, String> {
    let Some(vault) = crate::prefs::load().notes_vault else {
        return Ok(None);
    };
    let root = vault_at(&vault)?;
    Ok(Some((root, hidden()?)))
}

pub(super) fn hidden_file() -> Result<PathBuf, String> {
    Ok(crate::hooks::data_dir()?.join(HIDDEN_FILE))
}

pub(super) fn hidden() -> Result<Vec<String>, String> {
    hidden_at(&hidden_file()?)
}

/// None hidden until one is; a file that cannot be read is an error, never
/// "none hidden".
pub(super) fn hidden_at(path: &Path) -> Result<Vec<String>, String> {
    match crate::files::read_bounded(path, core::MAX_HIDDEN_BYTES) {
        Ok(Some(text)) => core::hidden_from_json(&text).ok_or_else(|| HIDDEN.to_owned()),
        Ok(None) if std::fs::symlink_metadata(path).is_err() => Ok(Vec::new()),
        _ => Err(HIDDEN.into()),
    }
}

/// The vault picked at `picked` (its real path then), if it still is that
/// folder and still a vault: a link put in its place, or in a folder on the
/// way, would lead elsewhere, so it is picked again.
pub(super) fn vault_at(picked: &str) -> Result<PathBuf, String> {
    let real = std::fs::canonicalize(picked).map_err(|_| NO_VAULT.to_owned())?;
    if real != Path::new(picked) || !real.join(".obsidian").is_dir() {
        return Err(NO_VAULT.into());
    }
    Ok(real)
}

fn millis(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

/// The vault's notes, by path: never a hidden name nor in a hidden folder,
/// never through a link, no deeper than [`MAX_DEPTH`], [`MAX_NOTES`] at
/// most (and whether more were left); and its pictures, as many as
/// [`core::MAX_IMAGES`].
pub(super) fn walk(root: &Path, hidden: &[String]) -> (Vec<(String, u64, u64)>, bool, Vec<String>) {
    let mut found = Vec::new();
    let mut images = Vec::new();
    let mut folders = vec![(root.to_path_buf(), String::new(), 0usize)];
    while let Some((dir, prefix, depth)) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            // Its type as it is, a link not followed.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if core::is_hidden(&name) || kind.is_symlink() {
                continue;
            }
            let path = format!("{prefix}{name}");
            if core::in_hidden(&path, hidden) {
                continue;
            }
            if kind.is_dir() && depth < MAX_DEPTH {
                folders.push((entry.path(), format!("{path}/"), depth + 1));
            } else if kind.is_file() && core::is_note_path(&path) {
                if found.len() == MAX_NOTES {
                    return (found, true, images);
                }
                let Ok(meta) = entry.metadata() else { continue };
                found.push((path, millis(&meta), meta.len()));
            } else if kind.is_file()
                && core::is_image_path(&path)
                && images.len() < core::MAX_IMAGES
            {
                images.push(path);
            }
        }
    }
    (found, false, images)
}

/// The vault read again where it changed; an error when it is gone.
pub(super) fn refresh(index: &mut Index) -> Result<(), String> {
    refresh_at(index, picked()?, MAX_INDEX_BYTES);
    Ok(())
}

/// `budget`: the notes' text kept, in bytes, at most; past it, a note is
/// listed without its text.
pub(super) fn refresh_at(
    index: &mut Index,
    picked: Option<(PathBuf, Vec<String>)>,
    mut budget: u64,
) {
    let Some((root, hidden)) = picked else {
        *index = Index::default();
        return;
    };
    if index.root.as_ref() != Some(&root) {
        *index = Index {
            root: Some(root.clone()),
            ..Index::default()
        };
    }
    let (mut found, truncated, mut images) = walk(&root, &hidden);
    index.hidden = hidden;
    // Shortest first: a name alone is the picture nearest the top, as in Obsidian.
    images.sort_by(|a, b| (a.len(), a).cmp(&(b.len(), b)));
    index.images = images;
    found.sort();
    let mut old: std::collections::HashMap<String, Entry> =
        index.notes.drain(..).map(|e| (e.path.clone(), e)).collect();
    for (path, modified_ms, len) in found {
        let fits = len <= MAX_NOTE_BYTES && len <= budget;
        let entry = match old.remove(&path) {
            // Kept as it was only while its text still fits, or it had none.
            Some(kept)
                if kept.modified_ms == modified_ms
                    && kept.len == len
                    && kept.text.is_some() == fits =>
            {
                kept
            }
            _ => {
                let text = if fits {
                    crate::files::read_bounded(&root.join(&path), MAX_NOTE_BYTES)
                        .ok()
                        .flatten()
                } else {
                    None
                };
                let links = text.as_deref().map(core::links).unwrap_or_default();
                let secret = secrets::in_note(&path, text.as_deref().unwrap_or_default());
                let empty = text
                    .as_deref()
                    .and_then(|t| core::health::emptiness(&path, t));
                // One not read is not counted among those without tags.
                let tagged = text.as_deref().is_none_or(core::health::is_tagged);
                Entry {
                    path,
                    modified_ms,
                    len,
                    text,
                    links,
                    secret,
                    empty,
                    tagged,
                }
            }
        };
        if entry.text.is_some() {
            budget = budget.saturating_sub(entry.len);
        }
        index.notes.push(entry);
    }
    index.truncated = truncated;
}

pub(super) fn view_of(index: &Index) -> VaultView {
    let Some(root) = &index.root else {
        return VaultView::default();
    };
    let indexed: Vec<Indexed> = index
        .notes
        .iter()
        .map(|e| Indexed {
            path: e.path.clone(),
            modified_ms: e.modified_ms,
            links: e.links.clone(),
            secret: e.secret,
            empty: e.empty,
            tagged: e.tagged,
        })
        .collect();
    let name = root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    VaultView {
        hidden: index.hidden.clone(),
        ..core::vault_view(&name, &indexed, index.truncated)
    }
}
