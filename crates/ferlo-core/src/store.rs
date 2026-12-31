//! The Microsoft Store's copy (#340). Its package hides what the app makes in
//! `AppData` from every other program, and the agents call the relay from
//! outside it: this copy keeps its data folder in the user's own.

use std::path::Path;

/// Its data folder, in `%USERPROFILE%`.
pub const FOLDER: &str = ".ferlo";

/// The Store copy's data folder, told by where its relay runs from:
/// `.ferlo/bin/cortex-hook.exe`. `None` for the relay of any other copy.
pub fn folder_of(relay: &Path) -> Option<&Path> {
    let bin = relay.parent()?;
    let folder = bin.parent()?;
    (bin.file_name()? == "bin" && folder.file_name()? == FOLDER).then_some(folder)
}

/// What comes along from the other copy's data folder, by its name there: all
/// but its relay, an update waiting for a click, what was allowed once (each
/// relay would let it run) and the programs of an install up to 0.10, which
/// lived in that same folder.
pub fn comes_along(name: &str) -> bool {
    !matches!(name, "bin" | "update-package" | crate::protection::ONCE_DIR)
        && !name.ends_with(".exe")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_store_copys_relay_tells_its_folder() {
        assert_eq!(
            folder_of(Path::new("/u/ana/.ferlo/bin/cortex-hook.exe")),
            Some(Path::new("/u/ana/.ferlo"))
        );
        for other in [
            "/u/ana/AppData/Local/Cortex/bin/cortex-hook.exe",
            "/u/ana/.ferlo/cortex-hook.exe",
            "/u/ana/.ferlo/old/cortex-hook.exe",
            "cortex-hook.exe",
        ] {
            assert_eq!(folder_of(Path::new(other)), None, "{other}");
        }
    }

    #[test]
    fn what_was_saved_comes_along_and_programs_do_not() {
        for saved in [
            "prefs.json",
            "ferlo-protection.json",
            "attachments",
            "Tarefas.md",
        ] {
            assert!(comes_along(saved), "{saved}");
        }
        for left in [
            "bin",
            "update-package",
            "ferlo-protection-once",
            "cortex-app.exe",
            "uninstall.exe",
        ] {
            assert!(!comes_along(left), "{left}");
        }
    }
}
