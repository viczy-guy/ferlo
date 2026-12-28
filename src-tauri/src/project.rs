//! A conversation's folder, beside it in the island (25/12): what Git says
//! changed there, one file, and your edit of it. The folder is the
//! conversation's own, as its file says, never one the page gives; a file is
//! one inside it, never through a link out of it, nor in Git's own folder.
//! Git is only asked, on your click or when the agent stops: nothing watches
//! the folder. A file is written only on your "Save".

use cortex_core::project::{self, Looked, State, Tree};
use cortex_core::transcripts::history::Hunk;
use cortex_core::transcripts::Agent;
use serde::Serialize;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// Why a call did nothing, for the island to word: a code.
/// No Git on this computer.
const NO_GIT: &str = "no-git";
/// The folder is not in a repository.
const NOT_REPO: &str = "not-repo";
/// The repository names a program of its own for its files: Git is not asked.
const OWN_PROGRAMS: &str = "own-programs";
/// Git failed, or took too long.
const FAILED: &str = "failed";
/// The file is no longer there, or is not one inside the folder.
const NO_FILE: &str = "no-file";
/// Not text, or more of it than may be edited here.
const NOT_TEXT: &str = "not-text";
/// The system does not let it be written.
const READ_ONLY: &str = "read-only";

const WITHIN: Duration = Duration::from_secs(5);
/// What Git answers, at most.
const MOST: u64 = 16 << 20;
/// Of a file only shown, its first bytes.
const SHOWN: u64 = 1 << 20;

/// One file, as the panel shows it.
#[derive(Debug, Default, Serialize)]
pub struct Shown {
    hunks: Vec<Hunk>,
    more: usize,
    /// What the lines are: changed since the last commit, or the file as it is.
    changed: bool,
    /// Not text: nothing to show.
    binary: bool,
    editable: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Saved {
    Done,
    /// Written by someone else since you opened it: nothing was saved. What
    /// it says `now`, and yours against it.
    Changed {
        now: String,
        hunks: Vec<Hunk>,
        more: usize,
    },
}

/// Its branch and what changed since the last commit.
#[tauri::command]
pub async fn project_look(app: AppHandle, agent: Agent, id: String) -> Result<Looked, String> {
    there(app, agent, id, look).await
}

/// Every file of its folder, but those Git ignores.
#[tauri::command]
pub async fn project_tree(app: AppHandle, agent: Agent, id: String) -> Result<Tree, String> {
    there(app, agent, id, tree).await
}

/// `path` of its folder: its change, or the file as it is.
#[tauri::command]
pub async fn project_file(
    app: AppHandle,
    agent: Agent,
    id: String,
    path: String,
) -> Result<Shown, String> {
    there(app, agent, id, move |folder| show(folder, &path)).await
}

/// The file's own text, whole and with nothing covered, to be edited.
#[tauri::command]
pub async fn project_text(
    app: AppHandle,
    agent: Agent,
    id: String,
    path: String,
) -> Result<String, String> {
    there(app, agent, id, move |folder| {
        text_of(&existing(folder, &path)?).map(|(page, _)| page)
    })
    .await
}

/// Your "Save": `text` in place of `was`, only while the file still says it.
#[tauri::command]
pub async fn project_save(
    app: AppHandle,
    agent: Agent,
    id: String,
    path: String,
    was: String,
    text: String,
) -> Result<Saved, String> {
    let (to, conversation) = (app.clone(), id.clone());
    there(app, agent, id, move |folder| {
        let saved = save(folder, &path, &was, &text)?;
        if saved == Saved::Done {
            to.state::<crate::pull::PullState>()
                .edited(agent, &conversation, &path);
        }
        Ok(saved)
    })
    .await
}

/// "Open in your editor": this file, in Cursor or VS Code.
#[tauri::command]
pub async fn project_open(
    app: AppHandle,
    agent: Agent,
    id: String,
    path: String,
) -> Result<(), String> {
    there(app, agent, id, move |folder| {
        let file = existing(folder, &path)?;
        crate::transcripts::open_app(&["Cursor", "Visual Studio Code"], file.to_str())
    })
    .await
}

/// `what`, in the conversation's folder, off the island's thread.
async fn there<T: Send + 'static>(
    app: AppHandle,
    agent: Agent,
    id: String,
    what: impl FnOnce(&Path) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        what(&crate::transcripts::resume(&app, agent, &id)?.folder)
    })
    .await
    .map_err(|e| e.to_string())?
}

pub(crate) fn look(folder: &Path) -> Result<Looked, String> {
    let git = Git::of(folder)?;
    let status = git
        .status("all", ".")
        .or_else(|_| git.status("normal", "."))?;
    // None before the first commit: every file is new then.
    let numbers = git
        .ask(&[&DIFF[..], &["--numstat", "-z", "HEAD", "--", "."]].concat())
        .unwrap_or_default();
    Ok(project::looked(
        &status,
        &numbers,
        &git.prefix,
        cfg!(windows),
    ))
}

fn tree(folder: &Path) -> Result<Tree, String> {
    let names = Git::of(folder)?.ask(&[
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
        "--",
        ".",
    ])?;
    Ok(project::tree(&names))
}

pub(crate) const DIFF: [&str; 6] = [
    "diff",
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
    "--no-renames",
    "--ignore-submodules=all",
];

fn show(folder: &Path, path: &str) -> Result<Shown, String> {
    project::inside(path).ok_or(NO_FILE)?;
    let git = Git::of(folder);
    let state = match &git {
        Ok(git) => {
            let status = git.status("all", path)?;
            let all = project::looked(&status, b"", &git.prefix, cfg!(windows));
            all.files.iter().find(|f| f.path == path).map(|f| f.state)
        }
        Err(_) => None,
    };
    let mut out = Shown::default();
    if let (Ok(git), Some(state)) = (&git, state) {
        out.changed = true;
        if state != State::New {
            let diff = git.ask(&[&DIFF[..], &["-U3", "HEAD", "--", path]].concat())?;
            (out.hunks, out.more) = project::change(&String::from_utf8_lossy(&diff));
        }
        if state == State::Gone {
            return Ok(out);
        }
    }
    let file = existing(folder, path)?;
    out.editable = text_of(&file).is_ok();
    if out.hunks.is_empty() {
        let mut bytes = Vec::new();
        File::open(&file)
            .and_then(|file| file.take(SHOWN).read_to_end(&mut bytes))
            .map_err(|_| NO_FILE)?;
        out.binary = bytes.contains(&0);
        if !out.binary {
            let text = String::from_utf8_lossy(&bytes);
            (out.hunks, out.more) = project::whole(&text, state == Some(State::New));
        }
    }
    Ok(out)
}

/// The file `path` names, itself and inside `folder` for real.
pub(crate) fn existing(folder: &Path, path: &str) -> Result<PathBuf, String> {
    let path = project::inside(path).ok_or(NO_FILE)?;
    let named = folder.join(path);
    let top = folder.canonicalize().map_err(|_| NO_FILE)?;
    let real = named.canonicalize().map_err(|_| NO_FILE)?;
    let stays = real
        .strip_prefix(&top)
        .is_ok_and(|rest| rest.components().all(project::is_plain));
    // The last name is not a link either: saved, the link would become a file.
    let file = std::fs::symlink_metadata(&named).is_ok_and(|m| m.is_file());
    (stays && file).then_some(real).ok_or(NO_FILE.into())
}

/// Its text as the page holds it, and as it is.
fn text_of(file: &Path) -> Result<(String, String), String> {
    let text = crate::files::read_bounded(file, project::MAX_EDIT as u64)
        .ok()
        .flatten()
        .ok_or(NOT_TEXT)?;
    Ok((project::to_page(&text).ok_or(NOT_TEXT)?, text))
}

fn save(folder: &Path, path: &str, was: &str, text: &str) -> Result<Saved, String> {
    let file = existing(folder, path)?;
    let (now, whole) = text_of(&file)?;
    if now == was {
        let new = project::to_file(text, &whole).ok_or(NOT_TEXT)?;
        if write_over(&file, whole.as_bytes(), new.as_bytes())? {
            return Ok(Saved::Done);
        }
    }
    let (now, _) = text_of(&file)?;
    let (hunks, more) = project::between(&now, text);
    Ok(Saved::Changed { now, hunks, more })
}

/// Whole or not at all: beside it first, then in its place, as open to
/// others as it was. `false`, and nothing written, when it no longer says
/// `was`: the agent may write it at any moment.
fn write_over(file: &Path, was: &[u8], contents: &[u8]) -> Result<bool, String> {
    let mode = std::fs::metadata(file).map_err(|_| NO_FILE)?.permissions();
    if mode.readonly() {
        return Err(READ_ONLY.into());
    }
    let mut name = std::ffi::OsString::from(".");
    name.push(file.file_name().ok_or(NO_FILE)?);
    name.push(format!(".ferlo-{}", crate::state::now_ms()));
    let beside = file.with_file_name(name);
    // Never one already there: it would be somebody's.
    let mut new = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&beside)
        .map_err(|_| READ_ONLY)?;
    let written = (|| {
        new.set_permissions(mode)?;
        new.write_all(contents)?;
        new.sync_all()?;
        drop(new);
        let same = std::fs::read(file)? == was;
        if same {
            std::fs::rename(&beside, file)?;
        }
        Ok::<_, std::io::Error>(same)
    })();
    if !matches!(written, Ok(true)) {
        let _ = std::fs::remove_file(&beside);
    }
    written.map_err(|_| READ_ONLY.to_owned())
}

/// Git, in a folder it may be asked about.
pub(crate) struct Git {
    pub(crate) program: PathBuf,
    pub(crate) folder: PathBuf,
    /// The folder, from the repository's top: "shop/".
    pub(crate) prefix: String,
}

impl Git {
    pub(crate) fn of(folder: &Path) -> Result<Self, String> {
        let mut git = Self {
            program: find_git().ok_or(NO_GIT)?,
            folder: folder.to_owned(),
            prefix: String::new(),
        };
        let prefix = git
            .ask(&["rev-parse", "--show-prefix"])
            .map_err(|_| NOT_REPO)?;
        git.prefix = String::from_utf8_lossy(&prefix)
            .trim_end_matches(['\n', '\r'])
            .to_owned();
        let config = git.ask(&["config", "--list", "--name-only", "--show-scope", "-z"])?;
        if project::runs_its_own(&config) {
            return Err(OWN_PROGRAMS.into());
        }
        Ok(git)
    }

    fn status(&self, untracked: &str, path: &str) -> Result<Vec<u8>, String> {
        let untracked = format!("--untracked-files={untracked}");
        self.ask(&[
            "status",
            "--porcelain=v2",
            "--branch",
            "-z",
            "--no-renames",
            "--ignore-submodules=all",
            &untracked,
            "--",
            path,
        ])
    }

    /// What it answers. A repository is somebody else's files: nothing it
    /// names is run (a watcher, a hook, a way to reach a server), nothing is
    /// fetched, and it takes no lock the agent may be waiting for.
    pub(crate) fn ask(&self, args: &[&str]) -> Result<Vec<u8>, String> {
        let mut command = Command::new(&self.program);
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                command.env_remove(name);
            }
        }
        command
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_NO_LAZY_FETCH", "1")
            .args(["--no-pager", "--literal-pathspecs"])
            .args(["-c", "core.fsmonitor=false"])
            .args(["-c", "core.quotePath=false"])
            // Yours, they change what is printed: a part of it, or more than it.
            .args(["-c", "diff.relative=false"])
            .args(["-c", "log.showSignature=false"])
            .args(["-c", "log.showRoot=true"])
            .args(["-c", "protocol.allow=never"])
            .args(["-c", "safe.bareRepository=explicit"])
            .arg("-c")
            .arg(if cfg!(windows) {
                "core.hooksPath=NUL"
            } else {
                "core.hooksPath=/dev/null"
            })
            .arg("-C")
            .arg(&self.folder)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        crate::github::no_console(&mut command);
        match crate::github::output_within(command, WITHIN, MOST) {
            Ok((true, out, _)) => Ok(out),
            _ => Err(FAILED.into()),
        }
    }
}

/// `git` where it is installed. Never macOS' own `/usr/bin/git`: without
/// Apple's tools, it opens a window asking to install them.
pub(crate) fn find_git() -> Option<PathBuf> {
    let name = if cfg!(windows) { "git.exe" } else { "git" };
    let mut paths: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).map(|p| p.join(name)).collect())
        .unwrap_or_default();
    paths.extend(
        [
            "/opt/homebrew/bin/git",
            "/usr/local/bin/git",
            "/Library/Developer/CommandLineTools/usr/bin/git",
            "/Applications/Xcode.app/Contents/Developer/usr/bin/git",
            r"C:\Program Files\Git\cmd\git.exe",
        ]
        .map(PathBuf::from),
    );
    paths.into_iter().find(|p| {
        p.is_absolute()
            && p.is_file()
            && !(cfg!(target_os = "macos") && p == Path::new("/usr/bin/git"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cortex_core::project::Staged;

    /// A folder of its own, gone when the test ends.
    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    impl Scratch {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("ferlo-project-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn put(&self, path: &str, text: &str) -> &Self {
            let file = self.0.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
            self
        }
        fn read(&self, path: &str) -> String {
            std::fs::read_to_string(self.0.join(path)).unwrap()
        }
        fn git(&self, args: &[&str]) -> &Self {
            let status = Command::new(find_git().unwrap())
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(["-c", "commit.gpgsign=false", "-C"])
                .arg(&self.0)
                .args(args)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            assert!(status.unwrap().success(), "{args:?}");
            self
        }
        fn repo(name: &str) -> Self {
            let it = Self::new(name);
            it.git(&["init", "-q", "-b", "main"])
                .put("shop/cart.ts", "one\ntwo\n")
                .put("top.txt", "x\n")
                .git(&["add", "."])
                .git(&["commit", "-qm", "first"]);
            it
        }
    }

    #[test]
    fn the_folders_changes_and_a_files_own_are_read_from_a_folder_of_the_repository() {
        let it = Scratch::repo("look");
        it.put("shop/cart.ts", "one\nthree\n")
            .put("shop/new/a.ts", "new\n")
            .put("top.txt", "outside\n");
        let shop = it.0.join("shop");
        let looked = look(&shop).unwrap();
        assert_eq!(looked.branch.as_deref(), Some("main"));
        let said: Vec<_> = looked
            .files
            .iter()
            .map(|f| (f.path.as_str(), f.state, f.staged, f.added))
            .collect();
        assert_eq!(
            said,
            [
                ("cart.ts", State::Edited, Staged::No, Some(1)),
                ("new/a.ts", State::New, Staged::No, None),
            ]
        );
        let cart = show(&shop, "cart.ts").unwrap();
        assert!(cart.changed && cart.editable);
        assert_eq!(cart.hunks[0].lines, [" one", "-two", "+three"]);
        assert_eq!(show(&shop, "new/a.ts").unwrap().hunks[0].lines, ["+new"]);
        assert!(show(&shop, "../top.txt").is_err());
        let same = show(&it.0, "shop/new/a.ts").unwrap();
        assert!(same.changed);
        it.put(".gitignore", "*.log\n").put("shop/x.log", "no\n");
        let mut files = tree(&shop).unwrap().files;
        files.sort();
        assert_eq!(files, ["cart.ts", "new/a.ts"]);
    }

    #[test]
    fn a_file_with_no_change_and_a_folder_with_no_git_show_the_file_as_it_is() {
        let it = Scratch::repo("same");
        let same = show(&it.0, "top.txt").unwrap();
        assert!(!same.changed);
        assert_eq!(same.hunks[0].lines, [" x"]);
        let plain = Scratch::new("plain");
        plain.put("a.txt", "a\n");
        // The system's temporary folder could be in a repository: not on a sane one.
        assert_eq!(look(&plain.0).unwrap_err(), NOT_REPO);
        assert_eq!(show(&plain.0, "a.txt").unwrap().hunks[0].lines, [" a"]);
        std::fs::write(plain.0.join("b"), [0, 1, 2]).unwrap();
        let raw = show(&plain.0, "b").unwrap();
        assert!(raw.binary && !raw.editable);
    }

    #[test]
    fn before_the_first_commit_and_with_a_file_gone_the_changes_still_show() {
        let new = Scratch::new("unborn");
        new.git(&["init", "-q"]).put("a.ts", "a\n");
        assert_eq!(look(&new.0).unwrap().files[0].state, State::New);
        let it = Scratch::repo("gone");
        std::fs::remove_file(it.0.join("top.txt")).unwrap();
        let gone = show(&it.0, "top.txt").unwrap();
        assert_eq!(gone.hunks[0].lines, ["-x"]);
        assert!(!gone.editable);
    }

    #[cfg(unix)]
    #[test]
    fn nothing_a_repository_names_is_run() {
        let it = Scratch::repo("runs");
        let ran = it.0.join("ran");
        let touch = format!("touch '{}'; cat", ran.display());
        it.put(".gitattributes", "*.ts filter=x diff=x\n")
            .git(&["config", "core.fsmonitor", &touch])
            .git(&["config", "diff.external", &touch])
            .git(&["config", "diff.x.textconv", &touch])
            .put("shop/cart.ts", "changed\n");
        assert_eq!(look(&it.0).unwrap().files.len(), 2);
        assert!(show(&it.0, "shop/cart.ts").unwrap().changed);
        assert!(!ran.exists());
        // From a file it includes too: Git is not asked at all.
        it.put("more", &format!("[filter \"x\"]\n\tclean = \"{touch}\"\n"))
            .git(&["config", "include.path", "../more"]);
        assert_eq!(look(&it.0).unwrap_err(), OWN_PROGRAMS);
        assert!(!show(&it.0, "shop/cart.ts").unwrap().changed);
        assert!(!ran.exists());
    }

    #[test]
    fn a_save_writes_over_the_file_only_while_it_says_what_you_opened() {
        let it = Scratch::new("save");
        it.put("a.ts", "one\r\ntwo\r\n");
        let done = save(&it.0, "a.ts", "one\ntwo\n", "one\n2\n").unwrap();
        assert_eq!(done, Saved::Done);
        assert_eq!(it.read("a.ts"), "one\r\n2\r\n");
        let stale = save(&it.0, "a.ts", "one\ntwo\n", "mine\n").unwrap();
        assert!(matches!(stale, Saved::Changed { now, .. } if now == "one\n2\n"));
        assert_eq!(it.read("a.ts"), "one\r\n2\r\n");
        // Written by the agent after it was compared: left as it is too.
        assert!(!write_over(&it.0.join("a.ts"), b"one\r\n", b"mine").unwrap());
        assert_eq!(it.read("a.ts"), "one\r\n2\r\n");
        assert_eq!(std::fs::read_dir(&it.0).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_save_keeps_how_open_the_file_is_and_never_leaves_the_folder() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let it = Scratch::new("links");
        let out = Scratch::new("outside");
        out.put("secret", "s\n");
        it.put("run.sh", "a\n").put(".git/config", "c\n");
        let file = it.0.join("run.sh");
        std::fs::set_permissions(&file, PermissionsExt::from_mode(0o755)).unwrap();
        save(&it.0, "run.sh", "a\n", "b\n").unwrap();
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
        symlink(&out.0, it.0.join("dir")).unwrap();
        symlink(out.0.join("secret"), it.0.join("link")).unwrap();
        symlink(it.0.join(".git"), it.0.join("g")).unwrap();
        for bad in ["dir/secret", "link", "g/config", ".git/config"] {
            assert_eq!(save(&it.0, bad, "s\n", "x").unwrap_err(), NO_FILE, "{bad}");
        }
        std::fs::set_permissions(&file, PermissionsExt::from_mode(0o444)).unwrap();
        assert_eq!(save(&it.0, "run.sh", "b\n", "c").unwrap_err(), READ_ONLY);
        assert_eq!(out.read("secret"), "s\n");
    }
}
