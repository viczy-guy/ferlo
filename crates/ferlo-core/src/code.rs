//! A repository's code (#324): its folders, a file, a README, as GitHub has
//! them on a branch. Only read; what looks like a credential is covered.

use serde::Serialize;
use serde_json::Value;

use crate::analysis::is_unseen;
use crate::notes::markdown::{self, Doc};
use crate::notes::secrets::mask;
use crate::notices::is_repo_name;
use crate::project;
use crate::review::whole::{commit, oid, straight, Commit};
use crate::robots::{one_line, when, without_html};
use crate::transcripts::history::Hunk;

const MAX_PATH: usize = 4_096;
const MAX_BRANCH: usize = 255;
const MAX_NAME_CHARS: usize = 200;
const MAX_ENTRIES: usize = 1_000;
/// A README's characters; the rest is on GitHub.
const MAX_README: usize = 100_000;
/// The entries whose last commit is read: GitHub looks for each one apart.
pub const MAX_LASTS: usize = 60;
/// What their paths take, at most: they go to `gh` as arguments, and Windows takes 32,767 characters for all of them.
const MAX_LASTS_TEXT: usize = 20_000;

/// A branch, and what is at a path in it.
pub const QUERY: &str = "query($o: String!, $n: String!, $c: String!, $e: String!, $r: String!, $s: String!) { repository(owner: $o, name: $n) { defaultBranchRef { name } heads: refs(refPrefix: \"refs/heads/\", first: 50, orderBy: {field: TAG_COMMIT_DATE, direction: DESC}) { totalCount nodes { name } } tags: refs(refPrefix: \"refs/tags/\", first: 1) { totalCount } commit: object(expression: $c) { ... on Commit { oid history { totalCount } messageHeadline committedDate author { name user { login } } statusCheckRollup { state } } } at: object(expression: $e) { __typename ... on Tree { entries { name type } } ... on Blob { text byteSize isBinary isTruncated } } readme: object(expression: $r) { ... on Blob { text } } small: object(expression: $s) { ... on Blob { text } } } }";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Code {
    pub branch: String,
    /// The latest first, at most 50 of `branch_count`.
    pub branches: Vec<String>,
    pub branch_count: u64,
    pub tags: u64,
    /// The branch's last one, and its whole id; none in an empty repository.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<Commit>,
    pub oid: String,
    /// How many the branch has.
    pub commits: u64,
    pub at: At,
    /// Its page on GitHub.
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum At {
    Folder {
        entries: Vec<Entry>,
        more: usize,
        #[serde(skip_serializing_if = "Option::is_none")]
        readme: Option<Doc>,
    },
    File {
        size: u64,
        hunks: Vec<Hunk>,
        /// Lines past the ones shown.
        more: usize,
        /// Why it is seen on GitHub.
        #[serde(skip_serializing_if = "Option::is_none")]
        there: Option<There>,
    },
    /// Nothing at that path, on that branch.
    Gone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum There {
    Binary,
    TooBig,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// What it is asked by.
    pub name: String,
    /// As it may be shown.
    pub shown: String,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Folder,
    /// Another repository, at one of its commits.
    Module,
    File,
}

/// The last commit that changed an entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Last {
    pub name: String,
    pub title: String,
    pub at: String,
}

fn is_branch(name: &str) -> bool {
    (1..=MAX_BRANCH).contains(&name.len())
        && !name.contains("..")
        && !name.contains("@{")
        && !name
            .chars()
            .any(|c| c.is_control() || is_unseen(c) || " ~^:?*[\\".contains(c))
}

/// A name or a title as it may be shown.
pub(crate) fn label(text: &str) -> String {
    one_line(&mask(&straight(text)), MAX_NAME_CHARS)
}

/// "" is the repository's root.
pub(crate) fn is_path(path: &str) -> bool {
    path.is_empty() || (path.len() <= MAX_PATH && path.split('/').all(is_name))
}

fn is_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..") && !name.contains(['/', '\0'])
}

fn inside(path: &str, name: &str) -> String {
    let slash = if path.is_empty() { "" } else { "/" };
    format!("{path}{slash}{name}")
}

/// [`QUERY`]'s variables; without a `branch`, the repository's own.
pub fn fields(repo: &str, branch: Option<&str>, path: &str) -> Option<Vec<String>> {
    if !is_repo_name(repo) || !is_path(path) || !branch.is_none_or(is_branch) {
        return None;
    }
    let (owner, name) = repo.split_once('/')?;
    let from = branch.map_or_else(|| "HEAD".to_owned(), |b| format!("refs/heads/{b}"));
    Some(vec![
        format!("o={owner}"),
        format!("n={name}"),
        format!("c={from}"),
        format!("e={from}:{path}"),
        format!("r={from}:{}", inside(path, "README.md")),
        format!("s={from}:{}", inside(path, "readme.md")),
    ])
}

/// The answer to [`QUERY`], asked with the same three.
pub fn read(json: &str, repo: &str, branch: Option<&str>, path: &str) -> Option<Code> {
    let v: Value = serde_json::from_str(json).ok()?;
    let node = v.pointer("/data/repository").filter(|r| r.is_object())?;
    let own = node["defaultBranchRef"]["name"].as_str();
    let branch = branch.or(own).unwrap_or_default().to_owned();
    let heads = &node["heads"];
    let mut branches: Vec<String> = list(&heads["nodes"])
        .iter()
        .filter_map(|b| b["name"].as_str().filter(|b| is_branch(b) && mask(b) == *b))
        .map(str::to_owned)
        .collect();
    // The repository's own on top, even when it is not among the latest.
    if let Some(own) = own.filter(|b| is_branch(b)) {
        branches.retain(|b| b != own);
        branches.insert(0, own.to_owned());
    }
    let at = &node["at"];
    let at = match at["__typename"].as_str() {
        Some("Tree") => folder(at, [&node["readme"], &node["small"]]),
        Some("Blob") => file(at),
        _ => At::Gone,
    };
    let what = if matches!(at, At::File { .. }) {
        "blob"
    } else {
        "tree"
    };
    Some(Code {
        url: format!(
            "https://github.com/{repo}/{what}/{}",
            encoded(inside(&branch, path).trim_end_matches('/'))
        ),
        branches,
        branch_count: heads["totalCount"].as_u64().unwrap_or(0),
        tags: node["tags"]["totalCount"].as_u64().unwrap_or(0),
        oid: oid(&node["commit"]["oid"]).unwrap_or_default().to_owned(),
        commits: node["commit"]["history"]["totalCount"]
            .as_u64()
            .unwrap_or(0),
        commit: commit(&node["commit"]).map(|c| Commit {
            title: label(&c.title),
            by: label(&c.by),
            ..c
        }),
        branch,
        at,
    })
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn folder(at: &Value, readmes: [&Value; 2]) -> At {
    let mut entries: Vec<Entry> = list(&at["entries"])
        .iter()
        .filter_map(|e| {
            let name = e["name"].as_str().filter(|n| is_name(n))?;
            Some(Entry {
                name: name.to_owned(),
                shown: label(name),
                kind: match e["type"].as_str()? {
                    "tree" => Kind::Folder,
                    "commit" => Kind::Module,
                    _ => Kind::File,
                },
            })
        })
        .collect();
    entries.sort_by_cached_key(|e| (e.kind != Kind::Folder, e.name.to_lowercase()));
    let more = entries.len().saturating_sub(MAX_ENTRIES);
    entries.truncate(MAX_ENTRIES);
    let readme = readmes.iter().find_map(|r| r["text"].as_str());
    At::Folder {
        entries,
        more,
        readme: readme.map(doc),
    }
}

/// A README drawn as a note is: its HTML as the words in it, what it folds open.
fn doc(text: &str) -> Doc {
    let mut text: String = straight(text)
        .chars()
        .filter(|&c| c == '\n' || c == '\t' || !c.is_control())
        .take(MAX_README + 1)
        .collect();
    // Cut at a line's end: half a credential would not look like one.
    if text.chars().count() > MAX_README {
        text.truncate(text.rfind('\n').unwrap_or(0));
    }
    let text = without_html(&text.replace("<details", "<div"));
    markdown::render(&mask(&text), &|_| None)
}

fn file(at: &Value) -> At {
    let size = at["byteSize"].as_u64().unwrap_or(0);
    let text = at["text"].as_str();
    let there = if at["isBinary"] == true {
        Some(There::Binary)
    } else if at["isTruncated"] == true || text.is_none() {
        Some(There::TooBig)
    } else {
        None
    };
    let text = text.filter(|_| there.is_none()).unwrap_or_default();
    let (hunks, more) = project::whole(&straight(text), false);
    At::File {
        size,
        hunks,
        more,
        there,
    }
}

pub(crate) fn encoded(path: &str) -> String {
    path.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// The repository whose folder or file `url` is the page of, as [`read`] writes it.
pub fn repo_of(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://github.com/")?;
    let end = rest
        .find("/tree/")
        .into_iter()
        .chain(rest.find("/blob/"))
        .min()?;
    let (repo, path) = (&rest[..end], &rest[end + 6..]);
    (is_repo_name(repo) && is_address(path)).then_some(repo)
}

/// A path as [`encoded`] writes it, which stays where it is.
pub(crate) fn is_address(path: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-._~/%".contains(&b);
    // A browser reads "%2e%2e" as "..".
    let up = path.split('/').any(|part| {
        matches!(
            part.to_ascii_lowercase().replace("%2e", ".").as_str(),
            "" | "." | ".."
        )
    });
    !up && path.bytes().all(plain)
}

/// The last commit of each of `names`, in the folder `path` at `commit`: the
/// query and its variables. GitHub looks for each apart, so not in [`QUERY`].
pub fn lasts(
    repo: &str,
    commit: &str,
    path: &str,
    names: &[String],
) -> Option<(String, Vec<String>)> {
    let is_oid = oid(&Value::from(commit)).is_some();
    let fine = names.len() <= MAX_LASTS && names.iter().all(|n| is_name(n) && n.len() <= MAX_PATH);
    if !is_repo_name(repo) || !is_oid || !is_path(path) || !fine || names.is_empty() {
        return None;
    }
    let (owner, name) = repo.split_once('/')?;
    let mut fields = vec![
        format!("o={owner}"),
        format!("n={name}"),
        format!("c={commit}"),
    ];
    let (mut vars, mut each) = (String::new(), String::new());
    let mut size = 0;
    for (n, name) in names.iter().enumerate() {
        size += inside(path, name).encode_utf16().count();
        if size > MAX_LASTS_TEXT {
            break;
        }
        vars.push_str(&format!(", $p{n}: String!"));
        each.push_str(&format!(
            " e{n}: history(first: 1, path: $p{n}) {{ nodes {{ messageHeadline committedDate }} }}"
        ));
        fields.push(format!("p{n}={}", inside(path, name)));
    }
    let query = format!("query($o: String!, $n: String!, $c: String!{vars}) {{ repository(owner: $o, name: $n) {{ object(expression: $c) {{ ... on Commit {{{each} }} }} }} }}");
    Some((query, fields))
}

/// The answer to [`lasts`], asked for the same `names`.
pub fn read_lasts(json: &str, names: &[String]) -> Option<Vec<Last>> {
    let v: Value = serde_json::from_str(json).ok()?;
    let node = v.pointer("/data/repository/object")?;
    let one = |(n, name): (usize, &String)| {
        let last = node.pointer(&format!("/e{n}/nodes/0"))?;
        let title = last["messageHeadline"].as_str().unwrap_or_default();
        Some(Last {
            name: name.clone(),
            title: label(title),
            at: when(&last["committedDate"])?.to_owned(),
        })
    };
    Some(names.iter().enumerate().filter_map(one).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn answer(at: Value) -> String {
        json!({"data": {"repository": {
            "defaultBranchRef": {"name": "main"},
            "heads": {"totalCount": 61, "nodes": [{"name": "cupom"}, {"name": "main"}, {"name": "a..b"}]},
            "tags": {"totalCount": 3},
            "commit": {"oid": "a".repeat(40), "history": {"totalCount": 3811}, "messageHeadline": "Troca o banner", "committedDate": "2026-12-28T10:00:00Z", "author": {"name": "Bruno", "user": {"login": "bruno"}}, "statusCheckRollup": {"state": "SUCCESS"}},
            "at": at,
            "readme": null,
            "small": {"text": "<p align=\"center\"><img src=\"x\"></p>\n# Loja\n\n<details>O **site**</details>\npassword: hunter2hunter2"},
        }}})
        .to_string()
    }

    #[test]
    fn a_folder_comes_with_its_folders_first_and_its_readme_drawn() {
        let at = json!({"__typename": "Tree", "entries": [
            {"name": "b.ts", "type": "blob"}, {"name": "A.md", "type": "blob"}, {"name": "src", "type": "tree"},
            {"name": "lib", "type": "commit"}, {"name": "..", "type": "tree"}, {"name": "tro\u{202e}cado", "type": "blob"},
        ]});
        let code = read(&answer(at), "loja/site", None, "").unwrap();
        assert_eq!(
            (
                code.branch.as_str(),
                code.branch_count,
                code.tags,
                code.commits
            ),
            ("main", 61, 3, 3811)
        );
        assert_eq!(code.branches, ["main", "cupom"]);
        assert_eq!(code.commit.unwrap().by, "bruno");
        assert_eq!(code.url, "https://github.com/loja/site/tree/main");
        let At::Folder {
            entries,
            more,
            readme,
        } = code.at
        else {
            panic!("not a folder")
        };
        let got: Vec<_> = entries.iter().map(|e| (e.shown.as_str(), e.kind)).collect();
        assert_eq!(
            got,
            [
                ("src", Kind::Folder),
                ("A.md", Kind::File),
                ("b.ts", Kind::File),
                ("lib", Kind::Module),
                ("tro\u{fffd}cado", Kind::File)
            ]
        );
        assert_eq!(more, 0);
        let drawn = format!("{:?}", readme.unwrap());
        assert!(drawn.contains("Loja") && drawn.contains("site"), "{drawn}");
        assert!(
            !drawn.contains("hunter2") && !drawn.contains("align"),
            "{drawn}"
        );
    }

    #[test]
    fn a_file_comes_by_its_lines_with_credentials_covered_or_says_why_not() {
        let at = |more: Value| {
            let mut at = json!({"__typename": "Blob", "text": "a\npassword = \"hunter2hunter2\"", "byteSize": 31, "isBinary": false, "isTruncated": false});
            at.as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            read(&answer(at), "loja/site", Some("cupom"), "src/a b#.ts").unwrap()
        };
        let code = at(json!({}));
        assert_eq!(
            code.url,
            "https://github.com/loja/site/blob/cupom/src/a%20b%23.ts"
        );
        let At::File {
            hunks, there, size, ..
        } = code.at
        else {
            panic!("not a file")
        };
        assert_eq!((there, size, hunks[0].lines.len()), (None, 31, 2));
        assert!(!format!("{hunks:?}").contains("hunter2"));
        for (more, why) in [
            (json!({"isBinary": true, "text": null}), There::Binary),
            (json!({"isTruncated": true}), There::TooBig),
        ] {
            let At::File { hunks, there, .. } = at(more).at else {
                panic!("not a file")
            };
            assert_eq!((there, hunks.len()), (Some(why), 0));
        }
        let gone = read(&answer(Value::Null), "loja/site", None, "src").unwrap();
        assert_eq!(gone.at, At::Gone);
        assert_eq!(
            read(r#"{"data":{"repository":null}}"#, "loja/site", None, ""),
            None
        );
    }

    #[test]
    fn a_credential_stays_covered_where_a_text_is_cut_and_in_names() {
        let token = format!("ghp_{}", "a1B2".repeat(9));
        let long = format!(
            "{}\n{} {token}",
            "x".repeat(MAX_README - 60),
            "y".repeat(28)
        );
        let drawn = format!("{:?}", doc(&long));
        assert!(!drawn.contains("ghp_a1") && drawn.contains("xxx"));
        let line = format!("{} {token} fim", "z".repeat(266));
        let at = json!({"__typename": "Blob", "text": line, "byteSize": 9, "isBinary": false, "isTruncated": false});
        let shown = format!(
            "{:?}",
            read(&answer(at), "loja/site", None, "a").unwrap().at
        );
        assert!(
            !shown.contains("a1B2") && shown.contains('\u{2022}'),
            "{shown}"
        );
        assert!(!label(&format!("{token}.txt")).contains("a1B2"));
        assert!(!is_branch("a\u{202e}b"));
    }

    #[test]
    fn only_a_path_inside_a_repository_is_asked() {
        let ask = |branch, path| fields("loja/site", branch, path);
        assert_eq!(ask(None, "").unwrap()[3], "e=HEAD:");
        assert_eq!(
            ask(Some("feat/x"), "src/a:b").unwrap()[3],
            "e=refs/heads/feat/x:src/a:b"
        );
        assert_eq!(ask(None, "src").unwrap()[4], "r=HEAD:src/README.md");
        for path in ["/", "a//b", "../x", "a/..", "a\0"] {
            assert_eq!(ask(None, path), None, "{path:?}");
        }
        for branch in ["", "a:b", "a..b", "a b", "x@{1}", "a^"] {
            assert_eq!(ask(Some(branch), ""), None, "{branch:?}");
        }
        assert_eq!(fields("loja", None, ""), None);
        let own = |url| repo_of(url);
        assert_eq!(
            own("https://github.com/loja/site/blob/main/src/a%20b.ts"),
            Some("loja/site")
        );
        for url in [
            "https://github.com/loja/site/settings",
            "https://github.com/loja/site/tree/../../settings",
            "https://github.com/loja/site/tree/%2E%2e/settings",
            "https://github.com/loja/site/tree/",
            "https://github.com.x/loja/site/tree/main",
            "https://github.com/loja/site/tree/main?x=1",
        ] {
            assert_eq!(own(url), None, "{url}");
        }
    }

    #[test]
    fn each_entry_gets_its_own_last_commit_and_its_path_is_never_in_the_query() {
        let names = ["src".to_owned(), "a\"b".to_owned()];
        let oid = "b".repeat(40);
        let (query, fields) = lasts("loja/site", &oid, "app", &names).unwrap();
        assert!(!query.contains("src") && query.contains("e1: history(first: 1, path: $p1)"));
        assert_eq!(fields[3..], ["p0=app/src", "p1=app/a\"b"]);
        assert_eq!(query.matches('{').count(), query.matches('}').count());
        assert!(lasts("loja/site", "main", "app", &names).is_none());
        assert!(lasts("loja/site", &oid, "app", &["../x".to_owned()]).is_none());
        let json = json!({"data": {"repository": {"object": {
            "e0": {"nodes": []},
            "e1": {"nodes": [{"messageHeadline": "Oi", "committedDate": "2026-12-28T10:00:00Z"}]},
        }}}});
        let got = read_lasts(&json.to_string(), &names).unwrap();
        assert_eq!(
            (got.len(), got[0].name.as_str(), got[0].title.as_str()),
            (1, "a\"b", "Oi")
        );
    }
}
