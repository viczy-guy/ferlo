//! A pull request made by Ferlo from a conversation's folder (25/12, ADR
//! 0006): which repository and branch it goes to, what stops it, the texts
//! suggested for it, and whether a message you wrote asks for one. What runs
//! is `src-tauri/src/pull.rs`.

use crate::github::is_valid_login;
use crate::notes::secrets::{spans, Kind, Span};
use crate::notices::is_repo_name;
use crate::people::Found;
use crate::tasks::words::fold;
use serde::{Deserialize, Serialize};
use serde_json::Value;

mod asks;
mod leaks;
mod words;

pub use asks::{asks, no_push, speaks_of_push, without_note, Asks, NOTE, NO_PUSH};
pub use leaks::{leaks, leaks_in, Leak};
pub use words::{read_words, says_name, words_args, words_prompt, About, Words};

/// Files that go at once, at most.
pub const MAX_FILES: usize = 300;
pub const MAX_TITLE: usize = 250;
pub const MAX_COMMIT: usize = 5_000;
/// The description: it goes as an argument, and Windows takes 32 KB of them.
pub const MAX_BODY: usize = 20_000;
const MAX_BRANCH: usize = 100;
/// The change handed to whoever writes the texts, in characters.
pub const MAX_CHANGE: usize = 40_000;
/// What stops it is listed up to here; one is enough to stop.
const MAX_LEAKS: usize = 50;
/// A message longer than this is not a request alone: a text pasted.
const MAX_SENTENCE: usize = 300;

/// "owner/name" on github.com, from a remote's address. Another host, or
/// one that cannot be told, is none: what is sent goes to github.com by its
/// name, never to the address itself.
pub fn repo_of(url: &str) -> Option<String> {
    let url = url.trim();
    let (host, path) = match url.split_once("://") {
        Some((scheme, rest)) => {
            let (host, path) = rest.split_once('/')?;
            let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
            let host = host.split_once(':').map_or(host, |(host, _)| host);
            let ssh = matches!(scheme, "ssh" | "git+ssh");
            (ssh || matches!(scheme, "https" | "http")).then_some(())?;
            (host, path)
        }
        // "git@github.com:owner/name.git"
        None => {
            let (host, path) = url.split_once(':')?;
            (host.rsplit_once('@').map_or(host, |(_, host)| host), path)
        }
    };
    let host = host.to_ascii_lowercase();
    // "github.com-work": how two accounts are told apart in ~/.ssh/config.
    let known = matches!(
        host.as_str(),
        "github.com" | "www.github.com" | "ssh.github.com"
    ) || host
        .strip_prefix("github.com-")
        .is_some_and(|alias| !alias.contains('.'));
    let name = path.trim_matches('/');
    let name = name.strip_suffix(".git").unwrap_or(name);
    (known && is_repo_name(name)).then(|| name.to_owned())
}

/// Branches a team shares, whatever the repository's main one is.
const SHARED: [&str; 12] = [
    "main",
    "master",
    "trunk",
    "develop",
    "development",
    "dev",
    "staging",
    "stage",
    "homolog",
    "hml",
    "production",
    "prod",
];

/// A branch Ferlo never sends to: the repository's main one, or another one
/// a team shares.
pub fn is_main(branch: &str, base: &str) -> bool {
    let name = branch.to_ascii_lowercase();
    branch.eq_ignore_ascii_case(base)
        || SHARED.contains(&name.as_str())
        || name.starts_with("release/")
}

/// Where a pull request made from `branch` goes: back to it when it is one
/// a team shares ("develop"), else to the repository's main one.
pub fn base_of(branch: &str, base: &str) -> String {
    let old = ["main", "master"]
        .iter()
        .any(|main| branch.eq_ignore_ascii_case(main));
    let to = if is_main(branch, base) && !old {
        branch
    } else {
        base
    };
    to.to_owned()
}

/// A new branch's name: a stricter form of what Git takes, never an option.
pub fn is_branch(name: &str) -> bool {
    (1..=MAX_BRANCH).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-' | b'#'))
        && !name.contains("..")
        && name.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with(['.', '-'])
                && !part.ends_with('.')
                && !part.ends_with(".lock")
        })
        && !name.eq_ignore_ascii_case("head")
}

/// A branch named after the title: "Arruma a hora do cupom" → "arruma-a-hora-do-cupom".
pub fn branch_from(title: &str) -> String {
    let mut out = String::new();
    for word in fold(title)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
    {
        if out.len() + word.len() > 48 {
            break;
        }
        if !out.is_empty() {
            out.push('-');
        }
        out.push_str(word);
    }
    if out.is_empty() || is_main(&out, "") {
        out = "mudancas".into();
    }
    out
}

/// What you chose on the screen, or what your message asked.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    /// From the conversation's folder.
    pub files: Vec<String>,
    /// A new branch; `None` sends the one the folder is on.
    #[serde(default)]
    pub branch: Option<String>,
    pub commit: String,
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub draft: bool,
    /// Logins whose approval is asked once it is there.
    #[serde(default)]
    pub reviewers: Vec<String>,
}

impl Order {
    /// As it may go, or `None`: nothing of it is cut in silence.
    pub fn checked(mut self) -> Option<Self> {
        self.commit = self.commit.trim().to_owned();
        self.title = self.title.split_whitespace().collect::<Vec<_>>().join(" ");
        self.body = self.body.trim().to_owned();
        self.files.sort();
        self.files.dedup();
        let sized = self.files.len() <= MAX_FILES
            && self.commit.chars().count() <= MAX_COMMIT
            && self.title.chars().count() <= MAX_TITLE
            // As the screen counts, and Windows' command line.
            && self.body.encode_utf16().count() <= MAX_BODY
            && ![&self.commit, &self.body].iter().any(|t| t.contains('\0'));
        let named = !self.title.is_empty() && (self.files.is_empty() || !self.commit.is_empty());
        let inside = self
            .files
            .iter()
            .all(|f| !f.contains('\0') && crate::project::inside(f).is_some());
        let branch = self.branch.as_deref().is_none_or(is_branch);
        let people = self.reviewers.len() <= crate::review::MAX_REVIEWERS
            && self.reviewers.iter().all(|login| is_valid_login(login));
        (sized && named && inside && branch && people).then_some(self)
    }
}

impl Order {
    /// Whether one of its texts looks like it has a credential in it.
    pub fn tells(&self) -> bool {
        [&self.commit, &self.title, &self.body]
            .iter()
            .any(|text| told(text))
    }
}

/// Whether words for people (a commit's message, a description) look like
/// they have a credential in them.
pub fn told(text: &str) -> bool {
    !leaks_in("words.md", text, &[]).is_empty()
}

/// What GitHub says of a repository to one account (`repos/{owner}/{name}`):
/// its name now, its main branch, and whether that account may send to it.
pub fn parse_repo(json: &str) -> Option<(String, String, bool)> {
    let it: Value = serde_json::from_str(json).ok()?;
    let name = it["full_name"].as_str().filter(|n| is_repo_name(n))?;
    let base = it["default_branch"].as_str().filter(|b| !b.is_empty())?;
    let may = it["permissions"]["push"] == true && it["archived"] != true;
    Some((name.to_owned(), base.to_owned(), may))
}

/// A pull request, as it is on GitHub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Made {
    pub number: u64,
    pub url: String,
    pub title: String,
    pub draft: bool,
}

/// GitHub's answer with one pull request of `repo`, just made.
pub fn parse_made(json: &str, repo: &str) -> Option<Made> {
    made(&serde_json::from_str(json).ok()?, repo)
}

/// The open one of a branch, from a list; `Some(None)` when it has none.
pub fn parse_open(json: &str, repo: &str) -> Option<Option<Made>> {
    let list: Value = serde_json::from_str(json).ok()?;
    match list.as_array()?.first() {
        Some(one) => made(one, repo).map(Some),
        None => Some(None),
    }
}

fn made(it: &Value, repo: &str) -> Option<Made> {
    let number = it["number"].as_u64().filter(|n| *n > 0)?;
    let url = format!("https://github.com/{repo}/pull/{number}");
    // Only its own address, never one an answer names.
    (it["html_url"].as_str()?.eq_ignore_ascii_case(&url)).then_some(())?;
    Some(Made {
        number,
        url,
        title: it["title"].as_str().unwrap_or_default().to_owned(),
        draft: it["draft"] == true,
    })
}

/// Who may approve one before it exists: who approved the user's last ones
/// there (`$s`, a search), and who has access and matches `$q`.
pub const PEOPLE_QUERY: &str = "query($o: String!, $n: String!, $q: String!, $s: String!) { repository(owner: $o, name: $n) { assignableUsers(query: $q, first: 10) { nodes { login name } } } search(query: $s, type: ISSUE, first: 15) { nodes { ... on PullRequest { reviews(states: APPROVED, first: 5) { nodes { author { login ... on User { name } } } } } } } }";

/// The search for [`PEOPLE_QUERY`]: the user's own merged ones, the last changed first.
pub fn approved_search(repo: &str, login: &str) -> String {
    format!("repo:{repo} is:pr is:merged author:{login} sort:updated-desc")
}

/// People to pick from: who approved last, the most often first, and who matches.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct People {
    pub before: Vec<Found>,
    pub people: Vec<Found>,
}

pub fn parse_people(json: &str, author: &str) -> Option<People> {
    let answer: Value = serde_json::from_str(json).ok()?;
    let data = answer.get("data")?;
    let found = |who: &Value| -> Option<Found> {
        let login = who["login"].as_str().filter(|l| is_valid_login(l))?;
        (!login.eq_ignore_ascii_case(author)).then(|| Found {
            login: login.to_owned(),
            name: who["name"].as_str().and_then(crate::people::person_name),
        })
    };
    let nodes = |at: &Value| at["nodes"].as_array().cloned().unwrap_or_default();
    let mut counted: Vec<(Found, usize)> = Vec::new();
    for pull in nodes(&data["search"]) {
        for review in nodes(&pull["reviews"]) {
            let Some(who) = found(&review["author"]) else {
                continue;
            };
            match counted.iter_mut().find(|(f, _)| f.login == who.login) {
                Some((_, n)) => *n += 1,
                None => counted.push((who, 1)),
            }
        }
    }
    counted.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    Some(People {
        before: counted.into_iter().take(4).map(|(who, _)| who).collect(),
        people: nodes(&data["repository"]["assignableUsers"])
            .iter()
            .filter_map(found)
            .collect(),
    })
}

/// Who `name` ("Ana", "@ana-work") is among them: only when it can be one
/// person alone.
pub fn who_is(name: &str, people: &[Found]) -> Option<String> {
    let handle = name.strip_prefix('@');
    let word = fold(handle.unwrap_or(name));
    if let Some(one) = people.iter().find(|p| fold(&p.login) == word) {
        return Some(one.login.clone());
    }
    if handle.is_some() {
        return None;
    }
    let mut fits = people.iter().filter(|p| {
        let full = fold(p.name.as_deref().unwrap_or_default());
        full == word || full.split_whitespace().any(|part| part == word)
    });
    let one = fits.next()?;
    fits.next().is_none().then(|| one.login.clone())
}

#[cfg(test)]
mod tests;
