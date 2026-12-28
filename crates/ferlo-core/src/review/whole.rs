//! A pull request read whole, to be seen beside its list before it is
//! approved: its description, its files' changes, its checks and its
//! conversation. Every file has a `mark`, its path and what it says at this
//! commit: a new commit gives another mark to the files it changes, and only
//! to them, and an approval asks for all of them (ADR 0007).

use serde::Serialize;
use serde_json::Value;

use crate::github::{check_state, is_valid_login, urgency, Checks, PullRequest};
use crate::notices::is_run_page;
use crate::project::{change, MAX_LINES};
use crate::robots::{is_comment_of, one_line, plain, when, MAX_PATH_CHARS};
use crate::suggestion::is_bidi_control;
use crate::transcripts::history::{hunks, Hunk};

/// Files read at once, as many as GitHub gives, and at most.
pub const FILES_PER_PAGE: u64 = 100;
pub const MAX_FILE_PAGES: u64 = 3;
/// What `gh api --jq` keeps of its files: a change too long to read here, or
/// past what one answer may hold, stays out and is seen on GitHub.
pub const FILES_JQ: &str = r#"[foreach .[] as $f (0; . + (($f.patch // "") | length); {filename: $f.filename, previous_filename: $f.previous_filename, status: $f.status, sha: $f.sha, additions: $f.additions, deletions: $f.deletions, patch: (if . > 900000 or (($f.patch // "") | length) > 60000 then null else $f.patch end)})]"#;

/// The rest of it, in one read, by GitHub's own id.
pub const QUERY: &str = "query($id: ID!) { node(id: $id) { ... on PullRequest { headRefOid headRefName baseRefName body changedFiles comments(last: 50) { totalCount nodes { body url createdAt author { __typename login } } } reviews(last: 30) { nodes { state body url submittedAt author { __typename login } } } reviewThreads(last: 30) { totalCount nodes { isResolved path line comments(first: 10) { totalCount nodes { body url createdAt author { __typename login } } } } } commits(last: 1) { nodes { commit { statusCheckRollup { contexts(first: 100) { totalCount nodes { __typename ... on CheckRun { name status conclusion startedAt completedAt detailsUrl } ... on StatusContext { context state createdAt } } } } } } } } } }";
/// The commit it is at, alone: asked again once its files were read, and
/// again just before it is approved.
pub const HEAD: &str = "query($id: ID!) { node(id: $id) { ... on PullRequest { headRefOid } } }";

const MAX_BODY_CHARS: usize = 12_000;
const MAX_SAID_CHARS: usize = 4_000;
const MAX_NAME_CHARS: usize = 120;
const MAX_CHECKS: usize = 60;
/// GitHub gave no id for what a file says: its mark is this commit's.
const NO_SHA: &str = "?";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Whole {
    /// The commit all of it is of.
    pub head: String,
    /// Its branch, and the one it goes into.
    pub from: String,
    pub into: String,
    pub body: String,
    pub files: Vec<File>,
    /// Files past the ones read, seen on GitHub only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rest: Option<Rest>,
    /// The failing first.
    pub checks: Vec<Check>,
    pub checks_more: u64,
    /// What was said on it, the oldest first.
    pub talk: Vec<Said>,
    pub talk_more: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Rest {
    pub count: u64,
    pub mark: String,
}

/// One file it changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct File {
    pub path: String,
    /// Its name before, renamed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
    pub status: Status,
    pub added: u64,
    pub removed: u64,
    pub hunks: Vec<Hunk>,
    /// Lines past the ones shown.
    pub more: usize,
    /// All it changes is in `hunks`, as it is: neither cut, nor a value
    /// hidden, nor a character left out. Otherwise it is seen on GitHub.
    pub whole: bool,
    pub mark: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Added,
    Removed,
    Renamed,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub name: String,
    pub state: Checks,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended: Option<String>,
    /// Its run's page, in this repository's Actions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// What a review said of it, beside its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Voted {
    Approved,
    Changes,
}

/// A comment, a review, or what was said on a line of its code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Said {
    pub by: String,
    pub bot: bool,
    pub at: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voted: Option<Voted>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub resolved: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// What was answered there.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub replies: Vec<Said>,
}

/// Where its files are, `page` from 1.
pub fn files_path(pull: &PullRequest, page: u64) -> Option<String> {
    let path = crate::analysis::pull_path(pull)?;
    Some(format!(
        "{path}/files?per_page={FILES_PER_PAGE}&page={page}"
    ))
}

fn oid(v: &Value) -> Option<&str> {
    v.as_str()
        .filter(|o| (40..=64).contains(&o.len()) && o.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// The commit in the answer to [`HEAD`], or to [`QUERY`].
pub fn head(json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).ok()?;
    oid(v.pointer("/data/node/headRefOid")?).map(str::to_owned)
}

/// A page of its files ([`FILES_JQ`]). One that cannot be read fails them
/// all: left out in silence, it would never be missed.
pub fn read_files(json: &str) -> Option<Vec<File>> {
    let files: Vec<Value> = serde_json::from_str(json).ok()?;
    files.iter().map(file).collect()
}

fn file(f: &Value) -> Option<File> {
    let path = f["filename"].as_str().filter(|p| !p.is_empty())?;
    let sha = oid(&f["sha"]);
    let status = match f["status"].as_str()? {
        "added" | "copied" => Status::Added,
        "removed" => Status::Removed,
        "renamed" => Status::Renamed,
        _ => Status::Changed,
    };
    let (added, removed) = (f["additions"].as_u64()?, f["deletions"].as_u64()?);
    let (hunks, more, whole) = match f["patch"].as_str() {
        Some(patch) => lines(patch),
        // Nothing but its name; a binary changed without a new name has no
        // lines either, and is seen on GitHub.
        None => (
            Vec::new(),
            0,
            status == Status::Renamed && added + removed == 0,
        ),
    };
    Some(File {
        was: f["previous_filename"]
            .as_str()
            .map(|p| one_line(p, MAX_PATH_CHARS)),
        status,
        added,
        removed,
        hunks,
        more,
        whole,
        mark: format!("{} {path}", sha.unwrap_or(NO_SHA)),
        path: one_line(path, MAX_PATH_CHARS),
    })
}

/// Its lines as they are shown, how many are left out, and whether that is
/// all of it. A character that turns text around is drawn as one, never obeyed.
fn lines(patch: &str) -> (Vec<Hunk>, usize, bool) {
    let straight: String = patch
        .chars()
        .map(|c| if is_bidi_control(c) { '\u{FFFD}' } else { c })
        .collect();
    let (shown, more) = change(&straight);
    let wrote = |hunks: &[Hunk]| -> Vec<String> {
        let all = hunks.iter().flat_map(|h| &h.lines);
        all.filter(|l| !l.starts_with('\\')).cloned().collect()
    };
    let raw = wrote(&hunks(patch));
    let whole = !raw.is_empty() && raw.len() <= MAX_LINES && raw == wrote(&shown);
    (shown, more, whole)
}

fn said(v: &Value, at: &str, pull: &str) -> Option<Said> {
    let author = &v["author"];
    Some(Said {
        // A deleted account has no author.
        by: author["login"]
            .as_str()
            .filter(|l| is_valid_login(l))
            .unwrap_or("ghost")
            .into(),
        bot: author["__typename"] == "Bot",
        at: when(&v[at])?.into(),
        text: plain(v["body"].as_str().unwrap_or_default(), MAX_SAID_CHARS),
        voted: None,
        file: None,
        line: None,
        resolved: false,
        url: v["url"]
            .as_str()
            .filter(|url| is_comment_of(url, pull))
            .map(str::to_owned),
        replies: Vec::new(),
    })
}

/// The answer to [`QUERY`] with the `files` read for it.
pub fn read(json: &str, mut files: Vec<File>, pull: &PullRequest) -> Option<Whole> {
    let v: Value = serde_json::from_str(json).ok()?;
    let node = v.pointer("/data/node")?;
    let head = oid(&node["headRefOid"])?.to_owned();
    for file in &mut files {
        if let Some(path) = file.mark.strip_prefix(NO_SHA) {
            file.mark = format!("{head}{path}");
        }
    }
    let list = |v: &Value| v["nodes"].as_array().cloned().unwrap_or_default();
    let total = |v: &Value| v["totalCount"].as_u64().unwrap_or(0);
    let past = |v: &Value, read: usize| total(v).saturating_sub(read as u64);

    let comments = list(&node["comments"]);
    let threads = list(&node["reviewThreads"]);
    let mut talk_more =
        past(&node["comments"], comments.len()) + past(&node["reviewThreads"], threads.len());
    let mut talk: Vec<Said> = comments
        .iter()
        .filter_map(|c| said(c, "createdAt", &pull.url))
        .collect();
    for review in list(&node["reviews"]) {
        let voted = match review["state"].as_str() {
            Some("APPROVED") => Some(Voted::Approved),
            Some("CHANGES_REQUESTED") => Some(Voted::Changes),
            // Yours, not sent yet.
            Some("PENDING") => continue,
            _ => None,
        };
        let Some(one) = said(&review, "submittedAt", &pull.url) else {
            continue;
        };
        // Without a word, it only carried what was said on its lines.
        if voted.is_some() || !one.text.is_empty() {
            talk.push(Said { voted, ..one });
        }
    }
    for thread in threads {
        let all = list(&thread["comments"]);
        talk_more += past(&thread["comments"], all.len());
        let mut all = all.iter().filter_map(|c| said(c, "createdAt", &pull.url));
        let Some(first) = all.next() else { continue };
        talk.push(Said {
            file: thread["path"].as_str().map(|p| one_line(p, MAX_PATH_CHARS)),
            line: thread["line"].as_u64(),
            resolved: thread["isResolved"] == true,
            replies: all.collect(),
            ..first
        });
    }
    talk.sort_by(|a, b| a.at.cmp(&b.at));

    let contexts = node
        .pointer("/commits/nodes/0/commit/statusCheckRollup/contexts")
        .unwrap_or(&Value::Null);
    let runs = list(contexts);
    let mut checks: Vec<Check> = runs
        .iter()
        .filter_map(|run| check(run, &pull.repo))
        .collect();
    checks.sort_by_key(|c| urgency(&c.state));
    let left = checks.len().saturating_sub(MAX_CHECKS) as u64;
    checks.truncate(MAX_CHECKS);

    let count = node["changedFiles"]
        .as_u64()?
        .saturating_sub(files.len() as u64);
    let name = |v: &Value| one_line(v.as_str().unwrap_or_default(), MAX_NAME_CHARS);
    Some(Whole {
        from: name(&node["headRefName"]),
        into: name(&node["baseRefName"]),
        body: plain(node["body"].as_str().unwrap_or_default(), MAX_BODY_CHARS),
        files,
        rest: (count > 0).then(|| Rest {
            count,
            mark: format!("{head} +{count}"),
        }),
        checks,
        checks_more: past(contexts, runs.len()) + left,
        talk,
        talk_more,
        head,
    })
}

fn check(run: &Value, repo: &str) -> Option<Check> {
    let (name, state) = check_state(run)?;
    // "…/actions/runs/1/job/2": the run's own page.
    let url = run["detailsUrl"].as_str().map(|url| {
        let end = url.find("/job/").unwrap_or(url.len());
        &url[..end]
    });
    Some(Check {
        name: one_line(&name, MAX_NAME_CHARS),
        state,
        started: when(&run["startedAt"]).map(str::to_owned),
        ended: when(&run["completedAt"]).map(str::to_owned),
        url: url.filter(|url| is_run_page(url, repo)).map(str::to_owned),
    })
}

impl Whole {
    /// All that must be seen before it is approved.
    pub fn marks(&self) -> Vec<String> {
        let rest = self.rest.iter().map(|rest| &rest.mark);
        self.files
            .iter()
            .map(|f| &f.mark)
            .chain(rest)
            .cloned()
            .collect()
    }
}

/// Whether every one of `marks` was seen. None to see is a pull request
/// that was not read, never one seen whole.
pub fn all_seen(marks: &[String], seen: &[String]) -> bool {
    !marks.is_empty() && marks.iter().all(|mark| seen.contains(mark))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const A: &str = "a";

    fn sha(c: &str) -> String {
        c.repeat(40)
    }

    fn pull() -> PullRequest {
        PullRequest {
            repo: "loja/site".into(),
            number: 128,
            url: "https://github.com/loja/site/pull/128".into(),
            ..PullRequest::default()
        }
    }

    fn one(extra: Value) -> File {
        let mut v = json!({"filename": "src/cupom.ts", "status": "modified", "sha": sha(A), "additions": 1, "deletions": 1, "patch": "@@ -8,2 +8,2 @@ x\n um\n-dois\n+tres"});
        for (field, value) in extra.as_object().unwrap() {
            v[field] = value.clone();
        }
        read_files(&json!([v]).to_string()).unwrap().remove(0)
    }

    #[test]
    fn a_file_is_shown_whole_only_when_every_line_is_there_as_it_is() {
        let plain = one(json!({}));
        assert!(plain.whole);
        assert_eq!(plain.hunks[0].lines, [" um", "-dois", "+tres"]);
        assert_eq!((plain.hunks[0].old, plain.hunks[0].new), (8, 8));
        // "\ No newline…" is the diff's own word: nothing of the file is missing.
        assert!(one(json!({"patch": "@@ -1 +1 @@\n-a\n+b\n\\ No newline at end of file"})).whole);
        for hidden in [
            // A line cut, a credential masked, text turned around, too many lines.
            format!("@@ -1 +1 @@\n+{}", "x".repeat(400)),
            format!("@@ -1 +1 @@\n+token = \"ghp_{}\"", "a1B2".repeat(9)),
            "@@ -1 +1 @@\n+if (\u{202E}admin) {".into(),
            format!("@@ -1 +1 @@\n{}", "+a\n".repeat(MAX_LINES + 1)),
        ] {
            let file = one(json!({"patch": hidden}));
            assert!(!file.whole, "{}", &hidden[..40]);
            assert!(!file.hunks.is_empty());
            let text = file.hunks[0].lines.concat();
            assert!(!text.contains("a1B2a1B2") && !text.contains('\u{202E}'));
        }
        // A binary, or one too long: nothing of it is here.
        let binary = one(json!({"patch": null, "additions": 0, "deletions": 0}));
        assert!(!binary.whole && binary.hunks.is_empty());
        // Only renamed: its names say it all.
        let moved = one(
            json!({"patch": null, "additions": 0, "deletions": 0, "status": "renamed", "previous_filename": "src/velho.ts"}),
        );
        assert!(moved.whole);
        assert_eq!(moved.was.as_deref(), Some("src/velho.ts"));
    }

    #[test]
    fn a_new_commit_asks_only_for_the_files_it_changed_and_every_file_is_asked() {
        let (before, same) = (one(json!({})), one(json!({"filename": "b.ts"})));
        let after = one(json!({"sha": sha("b")}));
        let seen = [before.mark.clone(), same.mark.clone()];
        assert!(all_seen(&[before.mark, same.mark.clone()], &seen));
        assert!(!all_seen(&[after.mark, same.mark], &seen));
        // Nothing read is nothing seen.
        assert!(!all_seen(&[], &seen));
        // One that cannot be read fails them all, rather than go unseen.
        let odd = json!([{"filename": "a.ts", "status": "modified", "additions": 1, "deletions": 0}, {"status": "modified"}]);
        assert_eq!(read_files(&odd.to_string()), None);
    }

    #[test]
    fn it_is_read_with_its_checks_its_talk_and_the_files_left_out() {
        let ana = json!({"__typename": "User", "login": "ana"});
        let page = "https://github.com/loja/site/pull/128";
        let answer = json!({"data": {"node": {
            "headRefOid": sha("c"), "headRefName": "cupom", "baseRefName": "main", "changedFiles": 3,
            "body": "## Por quê\n**Vale** até <!-- segredo --> [23:59](https://x.example).\n<details><summary>Mais</summary>dentro</details>",
            "comments": {"totalCount": 2, "nodes": [
                {"author": ana, "body": "Pode olhar?", "createdAt": "2026-12-28T12:00:00Z", "url": format!("{page}#issuecomment-1")},
            ]},
            "reviews": {"nodes": [
                {"author": {"__typename": "User", "login": "bruno"}, "state": "APPROVED", "body": "", "submittedAt": "2026-12-28T11:00:00Z", "url": format!("{page}#pullrequestreview-2")},
                {"author": ana, "state": "COMMENTED", "body": "", "submittedAt": "2026-12-28T11:30:00Z", "url": ""},
                {"author": ana, "state": "PENDING", "body": "rascunho", "submittedAt": "2026-12-28T11:30:00Z", "url": ""},
            ]},
            "reviewThreads": {"totalCount": 1, "nodes": [{"isResolved": true, "path": "src/cupom.ts", "line": 9, "comments": {"totalCount": 2, "nodes": [
                {"author": null, "body": "E o fuso?", "createdAt": "2026-12-28T10:00:00Z", "url": "https://evil.example"},
                {"author": ana, "body": "Feito", "createdAt": "2026-12-28T10:10:00Z", "url": format!("{page}#discussion_r3")},
            ]}}]},
            "commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"totalCount": 2, "nodes": [
                {"__typename": "CheckRun", "name": "Lint", "status": "COMPLETED", "conclusion": "SUCCESS", "startedAt": "2026-12-28T10:00:00Z", "completedAt": "2026-12-28T10:03:00Z", "detailsUrl": "https://github.com/loja/site/actions/runs/7/job/9"},
                {"__typename": "CheckRun", "name": "Testes", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "https://evil.example/actions/runs/7"},
            ]}}}}]},
        }}}).to_string();
        let odd = read(&answer, vec![one(json!({"sha": null}))], &pull()).unwrap();
        assert_eq!(odd.files[0].mark, format!("{} src/cupom.ts", sha("c")));
        let whole = read(&answer, vec![one(json!({}))], &pull()).unwrap();
        assert_eq!(
            (whole.from.as_str(), whole.into.as_str()),
            ("cupom", "main")
        );
        // The comment for machines is out; what was folded is not.
        assert_eq!(whole.body, "Por quê\nVale até  23:59.\nMaisdentro");
        let rest = whole.rest.clone().unwrap();
        assert_eq!(rest.count, 2);
        assert_eq!(whole.marks().len(), 2);
        assert!(!all_seen(&whole.marks(), &[whole.files[0].mark.clone()]));
        let names: Vec<_> = whole.checks.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Testes", "Lint"]);
        assert_eq!(whole.checks[0].url, None);
        assert_eq!(
            whole.checks[1].url.as_deref(),
            Some("https://github.com/loja/site/actions/runs/7")
        );
        let talk: Vec<_> = whole
            .talk
            .iter()
            .map(|s| (s.by.as_str(), s.voted))
            .collect();
        assert_eq!(
            talk,
            [
                ("ghost", None),
                ("bruno", Some(Voted::Approved)),
                ("ana", None)
            ]
        );
        assert_eq!(whole.talk_more, 1);
        let line = &whole.talk[0];
        assert_eq!(
            (line.file.as_deref(), line.line, line.resolved),
            (Some("src/cupom.ts"), Some(9), true)
        );
        assert_eq!((line.url.as_deref(), line.replies.len()), (None, 1));
        assert_eq!(head(&answer), Some(sha("c")));
        assert_eq!(head(r#"{"data":{"node":null}}"#), None);
    }
}
