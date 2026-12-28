//! "@" in a conversation's message (20/12): the files of its folder to pick
//! one from. Pure: the app walks the folder, this says what it skips and
//! which files fit what you typed.

/// Files offered under "@", at most.
pub const MAX_MENTIONS: usize = 30;
/// Entries looked at in a folder, at most: a huge one is only partly offered.
pub const MAX_WALK: usize = 5000;
/// Folders deep, at most.
pub const MAX_DEPTH: usize = 6;
/// What you typed after "@", at most.
pub const MAX_MENTION_QUERY: usize = 100;

/// A folder walked into: not a hidden one, nor what tools make again.
pub fn walks_into(name: &str) -> bool {
    !name.starts_with('.')
        && !matches!(
            name,
            "node_modules" | "target" | "dist" | "build" | "vendor" | "__pycache__" | "venv"
        )
}

/// A file offered: not a hidden one.
pub fn offers(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.')
}

/// How well `path` (relative, with `/`) fits `query`, case aside: its file's
/// name starting with it first, then holding it, then the path holding it;
/// `None` when it does not. An empty query fits every file the same.
pub fn mention_rank(path: &str, query: &str) -> Option<u8> {
    let query = query.trim().to_lowercase();
    let path = path.to_lowercase();
    let name = path.rsplit('/').next().unwrap_or(&path);
    if query.is_empty() || name.starts_with(&query) {
        Some(0)
    } else if name.contains(&query) {
        Some(1)
    } else if path.contains(&query) {
        Some(2)
    } else {
        None
    }
}

/// The files that fit `query`, the best first (then the shortest path), at
/// most [`MAX_MENTIONS`].
pub fn mentions(paths: Vec<String>, query: &str) -> Vec<String> {
    let query: String = query.chars().take(MAX_MENTION_QUERY).collect();
    let mut fit: Vec<(u8, String)> = paths
        .into_iter()
        .filter_map(|path| Some((mention_rank(&path, &query)?, path)))
        .collect();
    fit.sort_by(|(a, x), (b, y)| a.cmp(b).then(x.len().cmp(&y.len())).then(x.cmp(y)));
    fit.into_iter()
        .take(MAX_MENTIONS)
        .map(|(_, path)| path)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_folders_and_what_tools_make_again_are_not_walked() {
        for name in [".git", ".venv", "node_modules", "target", "dist"] {
            assert!(!walks_into(name), "{name}");
        }
        for name in ["src", "docs", "build-tools"] {
            assert!(walks_into(name), "{name}");
        }
        assert!(!offers(".env"));
        assert!(offers("main.rs"));
    }

    #[test]
    fn a_file_whose_name_starts_with_what_you_typed_comes_first() {
        let paths = vec![
            "src/island/main.ts".to_owned(),
            "docs/main-plan.md".to_owned(),
            "src/domain/remain.rs".to_owned(),
            "maintenance/notes.txt".to_owned(),
            "src/app.ts".to_owned(),
        ];
        assert_eq!(
            mentions(paths, "MAIN"),
            vec![
                "docs/main-plan.md",
                "src/island/main.ts",
                "src/domain/remain.rs",
                "maintenance/notes.txt",
            ]
        );
    }

    #[test]
    fn with_nothing_typed_every_file_fits_and_at_most_a_page_comes() {
        let paths: Vec<String> = (0..100).map(|i| format!("f{i:03}.rs")).collect();
        let got = mentions(paths, "  ");
        assert_eq!(got.len(), MAX_MENTIONS);
        assert_eq!(got[0], "f000.rs");
        assert_eq!(mention_rank("a/b.rs", "zzz"), None);
    }
}
