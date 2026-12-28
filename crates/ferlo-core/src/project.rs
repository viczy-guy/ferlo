//! A conversation's folder, beside it (25/12): what Git says changed there
//! since the last commit, a file's change or the file as it is, and your
//! edit of one. Read only here: which programs run and which file is
//! written is `src-tauri/src/project.rs`.

use crate::transcripts::history::Hunk;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Component, Path};

/// Files listed as changed, at most.
const MAX_FILES: usize = 300;
/// Files of the folder, at most.
const MAX_TREE: usize = 20_000;
/// Lines of a file or of its change shown, at most.
pub const MAX_LINES: usize = 3_000;
/// A file you may edit here, at most, in bytes.
pub const MAX_EDIT: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    New,
    Edited,
    Gone,
}

/// Whether a change goes in the next commit: `git add`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Staged {
    No,
    /// Added, then changed again.
    Part,
    Yes,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Changed {
    /// From the conversation's folder.
    pub path: String,
    pub state: State,
    pub staged: Staged,
    /// Lines put and taken since the last commit; `None` when not counted.
    pub added: Option<usize>,
    pub removed: Option<usize>,
    /// What adds it, to be typed in your terminal and never run by itself.
    pub add: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Looked {
    /// The branch it is on; `None` when on none.
    pub branch: Option<String>,
    pub files: Vec<Changed>,
    /// Those past [`MAX_FILES`].
    pub more: usize,
}

/// Whether the repository itself names a program Git would run on its files
/// (`git config --list --name-only --show-scope -z`): there, not even a
/// status is asked. One of your own settings is yours.
pub fn runs_its_own(config: &[u8]) -> bool {
    let mut words = config
        .split(|&b| b == 0)
        .map(|word| String::from_utf8_lossy(word).to_ascii_lowercase());
    while let (Some(scope), Some(key)) = (words.next(), words.next()) {
        if matches!(scope.as_str(), "local" | "worktree") && key.starts_with("filter.") {
            return true;
        }
    }
    false
}

/// `git status --porcelain=v2 --branch -z --no-renames` and `git diff
/// --numstat -z --no-renames HEAD`, both from the repository's top: `prefix`
/// is the conversation's folder in it (`git rev-parse --show-prefix`).
pub fn looked(status: &[u8], numbers: &[u8], prefix: &str, windows: bool) -> Looked {
    let counts = counted(numbers, prefix);
    let mut out = Looked::default();
    for entry in status.split(|&b| b == 0) {
        let entry = String::from_utf8_lossy(entry);
        if let Some(head) = entry.strip_prefix("# branch.head ") {
            out.branch = (head != "(detached)").then(|| head.to_owned());
            continue;
        }
        let Some((path, state, staged)) = entry_of(&entry) else {
            continue;
        };
        let Some(path) = path.strip_prefix(prefix).filter(|p| !p.is_empty()) else {
            continue;
        };
        if out.files.len() == MAX_FILES {
            out.more += 1;
            continue;
        }
        let (added, removed) = counts.get(path).copied().unwrap_or_default();
        out.files.push(Changed {
            add: (staged != Staged::Yes)
                .then(|| add_line(path, windows))
                .flatten(),
            path: path.to_owned(),
            state,
            staged,
            added,
            removed,
        });
    }
    out
}

/// Every file of the folder, but those Git ignores.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Tree {
    /// From the conversation's folder, "/" between the names.
    pub files: Vec<String>,
    /// Those past [`MAX_TREE`].
    pub more: usize,
}

/// `git ls-files -z --cached --others --exclude-standard` in the folder. One
/// not merged comes once for each side, side by side; another repository in
/// it, as "name/": it is not a file.
pub fn tree(names: &[u8]) -> Tree {
    let mut out = Tree::default();
    for name in names.split(|&b| b == 0) {
        let name = String::from_utf8_lossy(name);
        if name.is_empty() || name.ends_with('/') || out.files.last().is_some_and(|l| *l == name) {
            continue;
        }
        if out.files.len() == MAX_TREE {
            out.more += 1;
        } else {
            out.files.push(name.into_owned());
        }
    }
    out
}

/// One entry of the status: its path, what happened to it, and `git add`.
fn entry_of(entry: &str) -> Option<(&str, State, Staged)> {
    if let Some(path) = entry.strip_prefix("? ") {
        return Some((path, State::New, Staged::No));
    }
    // "1 XY sub mH mI mW hH hI path"; not merged, "u XY sub m1 m2 m3 mW h1 h2 h3 path".
    let skip = match entry.get(..2)? {
        "1 " => 8,
        "u " => 10,
        _ => return None,
    };
    let path = entry.splitn(skip + 1, ' ').nth(skip)?;
    let mut two = entry.get(2..4)?.chars();
    let (index, tree) = (two.next()?, two.next()?);
    let state = if tree == 'D' || (index == 'D' && tree == '.') {
        State::Gone
    } else if index == 'A' {
        State::New
    } else {
        State::Edited
    };
    let staged = match (index, tree) {
        _ if skip == 10 => Staged::No,
        ('.', _) => Staged::No,
        (_, '.') => Staged::Yes,
        _ => Staged::Part,
    };
    Some((path, state, staged))
}

type Counts = (Option<usize>, Option<usize>);

/// "12\t3\tsrc/a.ts" each; a file that is not text counts "-".
fn counted<'a>(numbers: &'a [u8], prefix: &str) -> HashMap<String, Counts> {
    numbers
        .split(|&b| b == 0)
        .filter_map(|entry: &'a [u8]| {
            let entry = String::from_utf8_lossy(entry).into_owned();
            let mut parts = entry.splitn(3, '\t');
            let (added, removed) = (parts.next()?.parse().ok(), parts.next()?.parse().ok());
            let path = parts.next()?.strip_prefix(prefix)?.to_owned();
            Some((path, (added, removed)))
        })
        .collect()
}

/// `git add -- 'src/a.ts'` as your shell reads it; `None` for a name that
/// would not stay one word on one line there. One Git would read as a
/// pattern (`[id].ts` is `i.ts` too) is said to be a name.
fn add_line(path: &str, windows: bool) -> Option<String> {
    // PowerShell ends a quoted word at a curly quote too; fish reads `\'` as a quote inside one.
    let ends = |c: char| {
        c.is_control()
            || if windows {
                ('\u{2018}'..='\u{201b}').contains(&c)
            } else {
                c == '\\'
            }
    };
    if path.chars().any(ends) {
        return None;
    }
    let pattern = path.starts_with(':') || path.contains(['*', '?', '[', '\\']);
    let name = if pattern { ":(literal)" } else { "" };
    let quoted = path.replace('\'', if windows { "''" } else { r"'\''" });
    Some(format!("git add -- '{name}{quoted}'"))
}

/// A unified diff of one file, as shown; and how many lines were left out.
pub fn change(diff: &str) -> (Vec<Hunk>, usize) {
    Hunk::all(crate::transcripts::history::hunks(diff), MAX_LINES)
}

/// A file as it is, or (`new`) all of it put.
pub fn whole(text: &str, new: bool) -> (Vec<Hunk>, usize) {
    let sign = if new { '+' } else { ' ' };
    let lines = text.lines().map(|line| format!("{sign}{line}")).collect();
    let (old, new) = if new { (0, 1) } else { (1, 1) };
    Hunk::all([Hunk { old, new, lines }], MAX_LINES)
}

/// Lines the same shown around what is different.
const AROUND: usize = 3;

/// What is different from `was` to `now`, with a few lines around it.
pub fn between(was: &str, now: &str) -> (Vec<Hunk>, usize) {
    use crate::diff::{lines, LineKind};
    let lines = lines(was, now);
    let mut near = vec![false; lines.len()];
    for (at, _) in lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.kind != LineKind::Same)
    {
        let to = (at + AROUND + 1).min(lines.len());
        near[at.saturating_sub(AROUND)..to].fill(true);
    }
    let (mut hunks, mut old, mut new) = (Vec::<Hunk>::new(), 1, 1);
    for (at, line) in lines.iter().enumerate() {
        let (sign, out, put) = match line.kind {
            LineKind::Same => (' ', 1, 1),
            LineKind::Added => ('+', 0, 1),
            LineKind::Removed => ('-', 1, 0),
        };
        if near[at] {
            if at == 0 || !near[at - 1] {
                let lines = Vec::new();
                hunks.push(Hunk { old, new, lines });
            }
            if let Some(hunk) = hunks.last_mut() {
                hunk.lines.push(format!("{sign}{}", line.text));
            }
        }
        old += out;
        new += put;
    }
    Hunk::all(hunks, MAX_LINES)
}

/// A path the page gives, only when it stays in the folder and out of Git's
/// own: a hook or a setting written there would run.
pub fn inside(path: &str) -> Option<&Path> {
    let path = Path::new(path);
    (path.components().next().is_some() && !path.components().any(|part| !is_plain(part)))
        .then_some(path)
}

/// A folder's or a file's own name, and not Git's folder.
pub fn is_plain(part: Component) -> bool {
    matches!(part, Component::Normal(name) if !name.eq_ignore_ascii_case(".git"))
}

/// A file's text as a page holds it, each line ending in `\n` alone; `None`
/// for one that is not text, or that ends its lines in more than one way:
/// saved from a page, it would change where you did not.
pub fn to_page(file: &str) -> Option<String> {
    let count = |what: &str| file.matches(what).count();
    match (count("\r"), count("\r\n"), count("\n")) {
        _ if file.contains('\0') => None,
        (0, _, _) => Some(file.to_owned()),
        (all, both, lines) if all == both && both == lines => Some(file.replace("\r\n", "\n")),
        _ => None,
    }
}

/// What a page wrote, its lines ending as `file`'s do; `None` when it is too
/// long, or not what a page writes.
pub fn to_file(page: &str, file: &str) -> Option<String> {
    if page.len() > MAX_EDIT || page.contains(['\0', '\r']) {
        return None;
    }
    let whole = if file.contains("\r\n") {
        page.replace('\n', "\r\n")
    } else {
        page.to_owned()
    };
    (whole.len() <= MAX_EDIT).then_some(whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(status: &str) -> Changed {
        looked(status.as_bytes(), b"", "", false).files.remove(0)
    }

    #[test]
    fn the_status_says_the_branch_and_each_file_with_its_lines_and_its_git_add() {
        let status = "# branch.oid 1234\0# branch.head fix/cart\0\
            1 .M N... 100644 100644 100644 aa aa shop/src/cart.ts\0\
            1 M. N... 100644 100644 100644 aa bb shop/src/a b.ts\0\
            1 MM N... 100644 100644 100644 aa bb shop/part.ts\0\
            1 .D N... 100644 100644 000000 aa aa shop/old.ts\0\
            ? shop/new.ts\0";
        let numbers = "4\t1\tshop/src/cart.ts\0-\t-\tshop/src/a b.ts\0";
        let looked = looked(status.as_bytes(), numbers.as_bytes(), "shop/", false);
        assert_eq!(looked.branch.as_deref(), Some("fix/cart"));
        let said: Vec<_> = looked
            .files
            .iter()
            .map(|f| (f.path.as_str(), f.state, f.staged, f.added, f.removed))
            .collect();
        assert_eq!(
            said,
            [
                ("src/cart.ts", State::Edited, Staged::No, Some(4), Some(1)),
                ("src/a b.ts", State::Edited, Staged::Yes, None, None),
                ("part.ts", State::Edited, Staged::Part, None, None),
                ("old.ts", State::Gone, Staged::No, None, None),
                ("new.ts", State::New, Staged::No, None, None),
            ]
        );
        assert_eq!(
            looked.files[0].add.as_deref(),
            Some("git add -- 'src/cart.ts'")
        );
        assert_eq!(looked.files[1].add, None);
    }

    #[test]
    fn a_name_stays_one_word_in_the_terminal_and_never_brings_an_enter() {
        assert_eq!(
            one("? it's; rm -rf ~\0").add.as_deref(),
            Some(r"git add -- 'it'\''s; rm -rf ~'")
        );
        assert_eq!(
            add_line("it's", true).as_deref(),
            Some("git add -- 'it''s'")
        );
        assert_eq!(add_line("a\u{2019};calc;\u{2018}.txt", true), None);
        assert_eq!(add_line(r"x\'; echo \'y", false), None);
        assert_eq!(one("? a\nrm -rf ~\0").add, None);
        assert_eq!(
            one("? app/[id].ts\0").add.as_deref(),
            Some("git add -- ':(literal)app/[id].ts'")
        );
        assert_eq!(
            one("? :(top)*\0").add.as_deref(),
            Some("git add -- ':(literal):(top)*'")
        );
    }

    #[test]
    fn a_status_past_its_limit_says_how_many_more_and_a_broken_one_nothing() {
        let many: String = (0..MAX_FILES + 7).map(|n| format!("? {n}.ts\0")).collect();
        let all = looked(many.as_bytes(), b"", "", false);
        assert_eq!((all.files.len(), all.more), (MAX_FILES, 7));
        let odd = looked(b"1 .M\0u UU\0\xff\xfe\0? \0\xe9\0", b"x\0\t\t\0", "", false);
        assert_eq!(odd.files, []);
    }

    #[test]
    fn the_folders_files_come_once_each_and_a_repository_in_it_is_not_one() {
        let all = tree(b"src/a.ts\0src/a.ts\0src/a.ts\0inner/\0b c.md\0");
        assert_eq!(
            (all.files, all.more),
            (vec!["src/a.ts".into(), "b c.md".into()], 0)
        );
        let many: String = (0..MAX_TREE + 3).map(|n| format!("{n}\0")).collect();
        let many = tree(many.as_bytes());
        assert_eq!((many.files.len(), many.more), (MAX_TREE, 3));
        assert_eq!(tree(b""), Tree::default());
    }

    #[test]
    fn a_repository_that_names_a_program_for_its_files_is_known() {
        assert!(runs_its_own(b"global\0user.name\0local\0Filter.x.clean\0"));
        assert!(runs_its_own(b"worktree\0filter.x.process\0"));
        assert!(!runs_its_own(
            b"global\0filter.lfs.clean\0local\0core.bare\0"
        ));
    }

    #[test]
    fn a_change_keeps_its_lines_places_and_covers_a_credential() {
        let diff = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -3,2 +3,3 @@ fn a()\n one\n-two\n+password = \"hunter2hunter2\"\n+three\n";
        let (hunks, more) = change(diff);
        assert_eq!((hunks[0].old, hunks[0].new, more), (3, 3, 0));
        assert_eq!(hunks[0].lines.len(), 4);
        assert!(!hunks[0].lines.concat().contains("hunter2"));
        let long = "x\n".repeat(MAX_LINES + 5);
        assert_eq!(whole(&long, true).1, 5);
        assert_eq!(whole("a\nb", false).0[0].lines, [" a", " b"]);
        assert_eq!(whole("", false).0, []);
    }

    #[test]
    fn what_is_different_comes_with_a_few_lines_around_it_and_where_it_is() {
        let was: String = (1..=30).map(|n| format!("{n}\n")).collect();
        let now = was.replace("10\n", "ten\n").replace("25\n", "");
        let (hunks, more) = between(&was, &now);
        let at: Vec<_> = hunks
            .iter()
            .map(|h| (h.old, h.new, h.lines.len()))
            .collect();
        assert_eq!((at, more), (vec![(7, 7, 8), (22, 22, 7)], 0));
        assert_eq!(hunks[1].lines[3], "-25");
        assert_eq!(between("a", "a").0, []);
    }

    #[test]
    fn a_path_stays_in_the_folder_and_out_of_gits_own() {
        assert!(inside("src/a.ts").is_some());
        assert!(inside(".github/workflows/ci.yml").is_some());
        for bad in [
            "",
            "/etc/hosts",
            "../x",
            "src/../../x",
            ".git/hooks/pre-commit",
            "sub/.GIT/config",
        ] {
            assert_eq!(inside(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_file_keeps_how_its_lines_end() {
        let page = to_page("a\r\nb\r\n").unwrap();
        assert_eq!(page, "a\nb\n");
        assert_eq!(
            to_file("a\nc\n", "a\r\nb\r\n").as_deref(),
            Some("a\r\nc\r\n")
        );
        assert_eq!(to_file("a\nc", "a\nb").as_deref(), Some("a\nc"));
        assert_eq!(to_page("a\r\nb\n"), None);
        assert_eq!(to_page("a\0b"), None);
        assert_eq!(to_file("a\rb", ""), None);
        assert_eq!(to_file(&"a".repeat(MAX_EDIT + 1), ""), None);
        assert_eq!(to_file(&"a\n".repeat(MAX_EDIT / 2), "a\r\n"), None);
    }
}
