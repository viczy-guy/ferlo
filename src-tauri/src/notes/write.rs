use super::*;

/// The note at `path` inside the vault as it is on disk. Refused when the
/// path is not a note's, is in a hidden folder, or when a folder on the
/// way, or the note itself, is a link (it could lead out of the vault);
/// `new`, the note must not exist yet.
pub(super) fn real(
    root: &Path,
    hidden: &[String],
    path: &str,
    new: bool,
) -> Result<PathBuf, String> {
    if !core::is_note_path(path) {
        return Err(INVALID.into());
    }
    real_file(root, hidden, path, new)
}

/// Where a file of the vault really is, a note's or a picture's: the same
/// checks, from the path's shape on.
pub(super) fn real_file(
    root: &Path,
    hidden: &[String],
    path: &str,
    new: bool,
) -> Result<PathBuf, String> {
    if core::in_hidden(path, hidden) {
        return Err(INVALID.into());
    }
    let parts: Vec<&str> = path.split('/').collect();
    let mut at = root.to_path_buf();
    for (i, part) in parts.iter().enumerate() {
        at.push(part);
        let last = i + 1 == parts.len();
        match std::fs::symlink_metadata(&at) {
            Ok(meta) if meta.file_type().is_symlink() => return Err(INVALID.into()),
            Ok(meta) if last && (new || !meta.is_file()) => return Err(INVALID.into()),
            Ok(meta) if !last && !meta.is_dir() => return Err(INVALID.into()),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && last && new => {}
            Err(_) => return Err(INVALID.into()),
        }
    }
    // Once more, where its folder really is: inside the vault, and not a
    // hidden folder written another way (the system's own spelling of it).
    let folder = at.parent().and_then(|f| std::fs::canonicalize(f).ok());
    let inside = folder
        .as_deref()
        .and_then(|f| f.strip_prefix(root).ok())
        .and_then(Path::to_str)
        .map(|f| f.replace(std::path::MAIN_SEPARATOR, "/"));
    match inside {
        Some(folder) if !core::in_hidden(&folder, hidden) => Ok(at),
        _ => Err(INVALID.into()),
    }
}

/// The whole note as bytes, never more than a note may be.
pub(super) fn read_note(file: &Path) -> Result<Vec<u8>, String> {
    match crate::files::read_bounded_bytes(file, MAX_NOTE_BYTES) {
        Ok(Some(bytes)) => Ok(bytes),
        Ok(None) if file.exists() => Err(TOO_BIG.into()),
        _ => Err(INVALID.into()),
    }
}

/// A temporary file's name beside the note at `file`: hidden, so Obsidian
/// lists it not.
fn temp_beside(file: &Path) -> PathBuf {
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    file.with_file_name(format!(
        ".{name}.ferlo-{:016x}",
        crate::requests::random_u128() as u64
    ))
}

/// `text` written whole to the new file `temp`, on disk before it is used;
/// `private`, readable by you alone from the start.
fn write_temp(temp: &Path, text: &str, private: bool) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if private {
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    let mut out = options.open(temp)?;
    out.write_all(text.as_bytes())?;
    out.sync_all()
}

/// `text` over the note at `file`, if it still is `stamp`: written to a
/// temporary file beside it, given the note's permissions, and renamed
/// over it.
pub(super) fn write_over(file: &Path, text: &str, stamp: &str) -> Result<(), String> {
    if text.len() as u64 > MAX_NOTE_BYTES {
        return Err(TOO_BIG.into());
    }
    if core::stamp(&read_note(file)?) != stamp {
        return Err(CHANGED.into());
    }
    let meta = std::fs::metadata(file).map_err(|e| e.to_string())?;
    let temp = temp_beside(file);
    let written = (|| -> Result<(), String> {
        let io = |e: std::io::Error| e.to_string();
        write_temp(&temp, text, true).map_err(io)?;
        std::fs::set_permissions(&temp, meta.permissions()).map_err(io)?;
        // shortcut: Obsidian can still save between this read and the rename; no portable compare-and-swap rename closes it.
        if core::stamp(&read_note(file)?) != stamp {
            return Err(CHANGED.into());
        }
        std::fs::rename(&temp, file).map_err(io)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

/// A new note at `file`, never over one that is there: written whole to a
/// temporary file beside it, then linked in under its name, which fails
/// when the name is taken, so no half note is ever seen.
pub(super) fn write_new(file: &Path, text: &str) -> Result<(), String> {
    if text.len() as u64 > MAX_NOTE_BYTES {
        return Err(TOO_BIG.into());
    }
    let temp = temp_beside(file);
    let written = write_temp(&temp, text, false).and_then(|()| {
        match std::fs::hard_link(&temp, file) {
            // A disk without hard links (exFAT, some network drives): in place, as before.
            Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => write_in_place(file, text),
            linked => linked,
        }
    });
    let _ = std::fs::remove_file(&temp);
    written.map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            TAKEN.to_owned()
        } else {
            e.to_string()
        }
    })
}

/// A new note straight into its name, never over one there; taken away if
/// the write fails, so no half note is left.
pub(super) fn write_in_place(file: &Path, text: &str) -> std::io::Result<()> {
    let mut out = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)?;
    let written = out.write_all(text.as_bytes()).and_then(|()| out.sync_all());
    if written.is_err() {
        let _ = std::fs::remove_file(file);
    }
    written
}
