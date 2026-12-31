//! The Microsoft Store's copy (#340, ADR 0010): the same program, in an MSIX
//! package. Its own are the data folder, outside `AppData`; "open at login",
//! a startup task of the package; and its updates, which the Store brings.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ferlo_core::store;
use windows::core::HSTRING;
use windows::ApplicationModel::Activation::ActivationKind;
use windows::ApplicationModel::{AppInstance, StartupTask, StartupTaskState};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

/// Must match the manifest's (`src-tauri/windows/store/AppxManifest.xml`).
const TASK: &str = "FerloAtLogin";

/// Whether this copy runs from its package.
pub fn installed() -> bool {
    const APPMODEL_ERROR_NO_PACKAGE: i32 = 15700;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentPackageFullName(length: *mut u32, name: *mut u16) -> i32;
    }
    static INSTALLED: OnceLock<bool> = OnceLock::new();
    *INSTALLED.get_or_init(|| {
        let mut length = 0;
        // SAFETY: with a length of 0 nothing is written to the null name.
        let code = unsafe { GetCurrentPackageFullName(&mut length, std::ptr::null_mut()) };
        code != APPMODEL_ERROR_NO_PACKAGE
    })
}

/// `USERPROFILE`, not `HOME`: a shell may set that one to another place.
pub fn data_dir() -> Result<PathBuf, String> {
    std::env::var_os("USERPROFILE")
        .filter(|dir| !dir.is_empty())
        .map(|dir| PathBuf::from(dir).join(store::FOLDER))
        .ok_or_else(|| "cannot determine the home directory".to_string())
}

/// On its first launch, what the copy from GitHub saved comes along. Copied:
/// that copy stays as it is. False, once said, when it could not: going on
/// would leave the user without their security notes, and never try again.
pub fn bring_settings() -> bool {
    if !installed() {
        return true;
    }
    let (Some(local), Ok(to)) = (std::env::var_os("LOCALAPPDATA"), data_dir()) else {
        return true;
    };
    let Err(err) = bring(&PathBuf::from(local).join("Cortex"), &to) else {
        return true;
    };
    let lang = crate::language::current(&crate::prefs::load());
    let text = HSTRING::from(crate::language::settings_left_behind(lang, &err));
    // SAFETY: both texts live until the box is closed.
    unsafe { MessageBoxW(None, &text, &HSTRING::from("Ferlo"), MB_OK | MB_ICONERROR) };
    false
}

/// Copied aside, then renamed: half a copy is never taken for the whole.
fn bring(from: &Path, to: &Path) -> Result<(), String> {
    if to.exists() {
        return Ok(());
    }
    // Only a folder that is not there has nothing to bring.
    match std::fs::metadata(from) {
        Ok(_) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(format!("{}: {err}", from.display())),
    }
    let half = to.with_file_name(format!("{}.tmp-{}", store::FOLDER, std::process::id()));
    // One already there is not this launch's to write in, nor to remove.
    std::fs::create_dir(&half).map_err(|err| format!("{}: {err}", half.display()))?;
    let done = copy(from, &half).and_then(|()| {
        std::fs::rename(&half, to).map_err(|err| format!("{}: {err}", to.display()))
    });
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&half);
    }
    done
}

/// Every file of the folder, or an error; of the folders in it (attachments),
/// what can be read.
fn copy(from: &Path, to: &Path) -> Result<(), String> {
    let failed = |err| format!("{}: {err}", from.display());
    for entry in std::fs::read_dir(from).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let (path, name) = (entry.path(), entry.file_name());
        if !name.to_str().is_some_and(store::comes_along) {
            continue;
        }
        let kind = entry.file_type().map_err(failed)?;
        if kind.is_dir() {
            if let Err(err) = copy_folder(&path, &to.join(&name)) {
                eprintln!("ferlo: {} did not come along: {err}", path.display());
            }
        } else if kind.is_file() {
            std::fs::copy(&path, to.join(&name))
                .map_err(|err| format!("{}: {err}", path.display()))?;
        }
    }
    Ok(())
}

/// Never through a link.
fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir(to)?;
    let mut done = Ok(());
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (kind, to) = (entry.file_type()?, to.join(entry.file_name()));
        let one = if kind.is_dir() {
            copy_folder(&entry.path(), &to)
        } else if kind.is_file() {
            std::fs::copy(entry.path(), to).map(drop)
        } else {
            Ok(())
        };
        done = done.and(one);
    }
    done
}

/// Waits for Windows' answer: never on the main thread, whose windows'
/// messages the answer may need.
fn with_task<T>(ask: impl FnOnce(&StartupTask) -> windows::core::Result<T>) -> Result<T, String> {
    StartupTask::GetAsync(&HSTRING::from(TASK))
        .and_then(|found| ask(&found.join()?))
        .map_err(|err| format!("startup task failed: {err}"))
}

fn is_on(state: StartupTaskState) -> bool {
    matches!(
        state,
        StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy
    )
}

pub fn opens_at_login() -> bool {
    with_task(|task| task.State()).is_ok_and(is_on)
}

/// Turned off in Windows' own settings, only there it is turned on again.
pub fn set_open_at_login(on: bool) -> Result<(), String> {
    if !on {
        return with_task(|task| task.Disable());
    }
    if is_on(with_task(|task| task.RequestEnableAsync()?.join())?) {
        return Ok(());
    }
    Err(
        "Windows has Ferlo turned off at login. Turn it on in Windows' Settings, Apps, Startup."
            .into(),
    )
}

/// Whether Windows started it at login: a startup task passes no argument.
pub fn started_at_login() -> bool {
    installed()
        && AppInstance::GetActivatedEventArgs()
            .and_then(|args| args.Kind())
            .is_ok_and(|kind| kind == ActivationKind::StartupTask)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_other_copys_settings_come_along_once_and_stay_where_they_were() {
        let root = std::env::temp_dir().join(format!("ferlo-store-{}", std::process::id()));
        let (from, to) = (root.join("Cortex"), root.join(store::FOLDER));
        std::fs::create_dir_all(from.join("attachments").join("a")).unwrap();
        std::fs::create_dir_all(from.join("bin")).unwrap();
        std::fs::write(from.join("prefs.json"), "mine").unwrap();
        std::fs::write(from.join("attachments").join("a").join("x.txt"), "x").unwrap();
        std::fs::write(from.join("bin").join("cortex-hook.exe"), "old").unwrap();

        bring(&from, &to).unwrap();
        let read = |path: PathBuf| std::fs::read_to_string(path).unwrap();
        assert_eq!(read(to.join("prefs.json")), "mine");
        assert_eq!(read(to.join("attachments").join("a").join("x.txt")), "x");
        assert!(!to.join("bin").exists());
        assert_eq!(read(from.join("prefs.json")), "mine");
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2, "no half copy");

        std::fs::write(to.join("prefs.json"), "changed since").unwrap();
        bring(&from, &to).unwrap();
        assert_eq!(read(to.join("prefs.json")), "changed since");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn notes_that_cannot_be_read_stop_the_copy_and_an_attachment_does_not() {
        use std::os::windows::fs::OpenOptionsExt;
        let root = std::env::temp_dir().join(format!("ferlo-store-held-{}", std::process::id()));
        let (from, to) = (root.join("Cortex"), root.join(store::FOLDER));
        std::fs::create_dir_all(from.join("attachments")).unwrap();
        let notes = from.join("ferlo-protection.json");
        let attached = from.join("attachments").join("x.txt");
        // Open and shared with nobody: no one else reads it.
        let hold = |path: &Path| {
            std::fs::write(path, "x").unwrap();
            let mut open = std::fs::OpenOptions::new();
            open.read(true).share_mode(0).open(path).unwrap()
        };

        let held = hold(&notes);
        assert!(bring(&from, &to)
            .unwrap_err()
            .contains("ferlo-protection.json"));
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1, "nothing left");
        drop(held);

        let held = hold(&attached);
        bring(&from, &to).unwrap();
        assert!(to.join("ferlo-protection.json").is_file());
        drop(held);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_copy_outside_a_package_is_not_the_stores() {
        assert!(!installed());
        assert!(!started_at_login());
    }
}
