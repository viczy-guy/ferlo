//! A repository's first page, as GitHub's own (#335): what it is, beside its
//! folders, and every file of a branch, to go to one by its name. Only read.

use serde::Serialize;
use serde_json::Value;

use super::{is_color, Language};
use crate::code::{is_address, is_path, label};
use crate::github::is_valid_login;
use crate::notes::secrets::hidden;
use crate::notices::is_repo_name;
use crate::photos::{person_face, robot_face, Face};
use crate::review::whole::{oid, straight};
use crate::robots::when;

/// The people drawn; the others are counted.
const MAX_PEOPLE: usize = 14;
/// How many GitHub is asked for: past them, "100+".
const PEOPLE_PAGE: usize = 100;
const MAX_FILES: usize = 50_000;

/// What a repository is; its variables are [`super::pulls_fields`].
pub const ABOUT: &str = "query($o: String!, $n: String!) { repository(owner: $o, name: $n) { description isPrivate hasIssuesEnabled hasProjectsEnabled hasWikiEnabled issues(states: OPEN) { totalCount } stargazerCount forkCount watchers { totalCount } licenseInfo { key name } repositoryTopics(first: 20) { nodes { topic { name } } } releases(first: 10, orderBy: {field: CREATED_AT, direction: DESC}) { totalCount nodes { name tagName publishedAt isDraft } } latestRelease { name tagName publishedAt } languages(first: 8, orderBy: {field: SIZE, direction: DESC}) { totalCount totalSize edges { size node { name color } } } } }";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct About {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    pub private: bool,
    pub topics: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    pub stars: u64,
    pub watching: u64,
    pub forks: u64,
    /// The open ones; none when it keeps no issues.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issues: Option<u64>,
    pub projects: bool,
    pub wiki: bool,
    pub releases: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latest: Option<Release>,
    pub languages: Vec<Share>,
    /// What the languages past those take, in thousandths.
    pub others: u64,
    /// Read apart; none when GitHub did not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub people: Option<People>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Release {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Share {
    #[serde(flatten)]
    pub language: Language,
    /// Of all its code, in thousandths.
    pub share: u64,
}

/// Who works on it, the ones with the most commits first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct People {
    pub logins: Vec<String>,
    pub total: usize,
    /// There may be others past `total`.
    pub more: bool,
    #[serde(skip)]
    pub faces: Vec<Face>,
}

/// Every file of a branch, as it was at a commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Files {
    pub paths: Vec<String>,
    /// It has more than these.
    pub cut: bool,
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// The answer to [`ABOUT`], its people still to come.
pub fn read_about(json: &str) -> Option<About> {
    let v: Value = serde_json::from_str(json).ok()?;
    let node = v.pointer("/data/repository").filter(|r| r.is_object())?;
    let said = |v: &Value| v.as_str().map(label).filter(|text| !text.is_empty());
    let count = |v: &Value| v["totalCount"].as_u64().unwrap_or(0);
    let release = |v: &Value| {
        Some(Release {
            name: said(&v["name"]).or_else(|| said(&v["tagName"]))?,
            at: when(&v["publishedAt"]).map(str::to_owned),
        })
    };
    let (languages, others) = languages(&node["languages"]);
    // Whoever writes to it gets the drafts too, which nobody published.
    let (drafts, out): (Vec<&Value>, Vec<&Value>) = list(&node["releases"]["nodes"])
        .iter()
        .partition(|r| r["isDraft"] == true);
    Some(About {
        about: said(&node["description"]),
        // Unknown is said as private: never the other way round.
        private: node["isPrivate"].as_bool().unwrap_or(true),
        topics: list(&node["repositoryTopics"]["nodes"])
            .iter()
            .filter_map(|n| said(&n["topic"]["name"]))
            .collect(),
        // "Other": one GitHub does not know.
        license: said(&node["licenseInfo"]["name"])
            .filter(|_| node["licenseInfo"]["key"] != "other"),
        stars: node["stargazerCount"].as_u64().unwrap_or(0),
        watching: count(&node["watchers"]),
        forks: node["forkCount"].as_u64().unwrap_or(0),
        issues: (node["hasIssuesEnabled"] != false).then(|| count(&node["issues"])),
        projects: node["hasProjectsEnabled"] != false,
        wiki: node["hasWikiEnabled"] != false,
        releases: count(&node["releases"]).saturating_sub(drafts.len() as u64),
        // None is the latest while each one is a first try of another.
        latest: release(&node["latestRelease"]).or_else(|| release(out.first()?)),
        languages,
        others,
        people: None,
    })
}

fn languages(v: &Value) -> (Vec<Share>, u64) {
    let total = v["totalSize"].as_u64().unwrap_or(0).max(1);
    let share = |edge: &Value| {
        let size = edge["size"].as_u64()?.min(total);
        Some(Share {
            language: Language {
                name: edge["node"]["name"].as_str().map(label)?,
                color: edge["node"]["color"]
                    .as_str()
                    .filter(|color| is_color(color))
                    .map(str::to_owned),
            },
            share: ((u128::from(size) * 1_000 + u128::from(total) / 2) / u128::from(total)) as u64,
        })
    };
    let shares: Vec<Share> = list(&v["edges"])
        .iter()
        .filter_map(share)
        .filter(|one| one.share > 0)
        .collect();
    let known: u64 = shares.iter().map(|one| one.share).sum();
    let more = v["totalCount"].as_u64().unwrap_or(0) > shares.len() as u64;
    let others = if more {
        1_000_u64.saturating_sub(known)
    } else {
        0
    };
    (shares, others)
}

/// Where the ones who work on it are, and what is read of each.
pub fn people_path(repo: &str) -> Option<String> {
    is_repo_name(repo).then(|| format!("repos/{repo}/contributors?per_page={PEOPLE_PAGE}"))
}
pub const PEOPLE_JQ: &str = "[.[] | {login, type, avatar_url}]";

pub fn read_people(json: &str) -> Option<People> {
    let v: Value = serde_json::from_str(json).ok()?;
    let all = v.as_array()?;
    let one = |v: &Value| {
        let login = v["login"].as_str()?;
        let face = match login.strip_suffix("[bot]") {
            Some(robot) => robot_face(robot, v["avatar_url"].as_str()),
            None => person_face(login),
        };
        is_valid_login(login.strip_suffix("[bot]").unwrap_or(login))
            .then(|| (login.to_owned(), face))
    };
    let shown: Vec<_> = all.iter().filter_map(one).take(MAX_PEOPLE).collect();
    Some(People {
        faces: shown.iter().filter_map(|(_, face)| face.clone()).collect(),
        logins: shown.into_iter().map(|(login, _)| login).collect(),
        total: all.len(),
        more: all.len() >= PEOPLE_PAGE,
    })
}

/// Where every file is as of `commit`, and what is read of them.
pub fn files_path(repo: &str, commit: &str) -> Option<String> {
    let known = is_repo_name(repo) && oid(&Value::from(commit)).is_some();
    known.then(|| format!("repos/{repo}/git/trees/{commit}?recursive=1"))
}
pub const FILES_JQ: &str =
    "{cut: .truncated, paths: [.tree[] | select(.type == \"blob\") | .path]}";

/// One with a character that is not seen, or with what looks like a
/// credential in it, is not told: it is reached by its folders.
pub fn read_files(json: &str) -> Option<Files> {
    let v: Value = serde_json::from_str(json).ok()?;
    let all = v["paths"].as_array()?;
    let paths: Vec<&str> = all
        .iter()
        .filter_map(Value::as_str)
        .filter(|p| !p.is_empty() && is_path(p) && !p.contains(char::is_control))
        .filter(|p| straight(p) == *p)
        .take(MAX_FILES)
        .collect();
    let covered = hidden(paths.iter().copied());
    Some(Files {
        cut: v["cut"] != false || all.len() > MAX_FILES,
        paths: paths
            .into_iter()
            .zip(covered)
            .filter(|(_, hides)| hides.is_empty())
            .map(|(path, _)| path.to_owned())
            .collect(),
    })
}

/// The pages of a repository its first page leads to.
const PAGES: [&str; 8] = [
    "issues", "projects", "wiki", "security", "pulse", "branches", "tags", "releases",
];

/// The repository `url` is one of those pages of, or of a branch's commits.
pub(super) fn repo_of(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://github.com/")?;
    let (end, _) = rest.match_indices('/').nth(1)?;
    let (repo, page) = (&rest[..end], &rest[end + 1..]);
    let known = PAGES.contains(&page) || page.strip_prefix("commits/").is_some_and(is_address);
    (is_repo_name(repo) && known).then_some(repo)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn about(more: Value) -> About {
        let mut node = json!({
            "description": "O site\nda loja", "isPrivate": true, "hasIssuesEnabled": true,
            "hasProjectsEnabled": false, "hasWikiEnabled": true, "issues": { "totalCount": 4 },
            "stargazerCount": 2, "forkCount": 1, "watchers": { "totalCount": 9 },
            "licenseInfo": { "key": "mit", "name": "MIT License" },
            "repositoryTopics": { "nodes": [{ "topic": { "name": "loja" } }] },
            "releases": { "totalCount": 12, "nodes": [{ "name": "", "tagName": "v2-rc", "publishedAt": null }] },
            "latestRelease": { "name": "Primavera", "tagName": "v1", "publishedAt": "2026-12-01T10:00:00Z" },
            "languages": { "totalCount": 3, "totalSize": 10_000, "edges": [
                { "size": 9_000, "node": { "name": "TypeScript", "color": "#3178c6" } },
                { "size": 700, "node": { "name": "CSS", "color": "url(x)" } },
                { "size": 2, "node": { "name": "Shell", "color": null } }
            ] }
        });
        let more = more.as_object().unwrap().clone();
        node.as_object_mut().unwrap().extend(more);
        read_about(&json!({ "data": { "repository": node } }).to_string()).unwrap()
    }

    #[test]
    fn what_a_repository_is_comes_with_its_last_release_and_its_languages() {
        let read = about(json!({}));
        assert_eq!(read.about.as_deref(), Some("O site da loja"));
        assert_eq!(read.topics, ["loja"]);
        assert_eq!(read.license.as_deref(), Some("MIT License"));
        assert_eq!((read.stars, read.watching, read.forks), (2, 9, 1));
        assert_eq!(
            (read.issues, read.projects, read.wiki),
            (Some(4), false, true)
        );
        let latest = read.latest.unwrap();
        assert_eq!((latest.name.as_str(), read.releases), ("Primavera", 12));
        // Shell takes less than a thousandth: it is among the others.
        let shares: Vec<_> = read.languages.iter().map(|l| l.share).collect();
        assert_eq!((shares, read.others), (vec![900, 70], 30));
        assert_eq!(read.languages[0].language.color.as_deref(), Some("#3178c6"));
        assert_eq!(read.languages[1].language.color, None);
    }

    #[test]
    fn what_github_does_not_say_is_left_out_and_never_said_as_public() {
        let read = about(json!({
            "isPrivate": null, "description": null, "hasIssuesEnabled": false, "latestRelease": null,
            "licenseInfo": { "key": "other", "name": "Other" },
            "languages": { "totalCount": 0, "totalSize": 0, "edges": [] }
        }));
        assert!(read.private && read.about.is_none() && read.license.is_none());
        assert_eq!((read.issues, read.others), (None, 0));
        // Only first tries so far: the last of them, by its tag.
        let latest = read.latest.unwrap();
        assert_eq!((latest.name.as_str(), latest.at), ("v2-rc", None));
        let draft = json!({ "name": "v3", "tagName": "v3", "publishedAt": null, "isDraft": true });
        let rc = json!({ "name": "", "tagName": "v2-rc", "publishedAt": "2026-12-02T10:00:00Z", "isDraft": false });
        let with = |nodes: Value| {
            let count = nodes.as_array().unwrap().len();
            let read = about(
                json!({ "latestRelease": null, "releases": { "totalCount": count, "nodes": nodes } }),
            );
            (read.latest.map(|r| r.name), read.releases)
        };
        assert_eq!(with(json!([draft, rc])), (Some("v2-rc".into()), 1));
        assert_eq!(with(json!([draft])), (None, 0));
        assert_eq!(read_about(r#"{"data":{"repository":null}}"#), None);
        assert_eq!(read_about("{}"), None);
    }

    #[test]
    fn who_works_on_it_is_drawn_up_to_a_few_and_counted_up_to_a_hundred() {
        let person = |n: usize| json!({ "login": format!("ana{n}"), "type": "User", "avatar_url": "https://x.y/z" });
        let robot = json!({ "login": "robo[bot]", "type": "Bot", "avatar_url": "https://avatars.githubusercontent.com/in/12?v=4" });
        let odd = json!({ "login": "../x", "type": "User" });
        let few = read_people(&json!([person(1), robot, odd]).to_string()).unwrap();
        assert_eq!(few.logins, ["ana1", "robo[bot]"]);
        assert_eq!((few.total, few.more), (3, false));
        // A person's image by who they are, never where the answer says.
        let faces: Vec<_> = few.faces.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(faces, ["ana1", "robo[bot]"]);
        assert!(few.faces[0]
            .url
            .starts_with("https://avatars.githubusercontent.com/ana1?"));
        let many: Vec<Value> = (0..PEOPLE_PAGE).map(person).collect();
        let many = read_people(&json!(many).to_string()).unwrap();
        assert_eq!(
            (many.logins.len(), many.total, many.more),
            (MAX_PEOPLE, 100, true)
        );
        // An empty repository's answer is no list.
        assert_eq!(read_people(""), None);
        assert_eq!(people_path("loja"), None);
    }

    #[test]
    fn the_files_of_a_branch_come_without_the_ones_that_cannot_be_shown() {
        let key = format!("ghp_{}", "a1B2".repeat(9));
        let paths = json!([
            "src/a b.ts",
            "../x",
            "src//y",
            "a\u{202e}b",
            "c\nd",
            "",
            key,
            "README.md",
            7
        ]);
        let read = read_files(&json!({ "cut": false, "paths": paths }).to_string()).unwrap();
        assert_eq!(read.paths, ["src/a b.ts", "README.md"]);
        assert!(!read.cut);
        let many: Vec<String> = (0..MAX_FILES + 1).map(|n| format!("a/{n}")).collect();
        let read = read_files(&json!({ "cut": false, "paths": many }).to_string()).unwrap();
        assert_eq!((read.paths.len(), read.cut), (MAX_FILES, true));
        assert!(read_files(r#"{"cut":true,"paths":[]}"#).unwrap().cut);
        assert_eq!(read_files("{}"), None);
        let commit = "a".repeat(40);
        assert_eq!(
            files_path("loja/site", &commit).unwrap(),
            format!("repos/loja/site/git/trees/{commit}?recursive=1")
        );
        for (repo, commit) in [("loja/site", "main"), ("loja", commit.as_str())] {
            assert_eq!(files_path(repo, commit), None);
        }
    }

    #[test]
    fn only_the_pages_the_first_page_leads_to_open() {
        for page in [
            "issues",
            "wiki",
            "commits/main",
            "commits/cupom/novo%23",
            "releases",
        ] {
            let url = format!("https://github.com/loja/site/{page}");
            assert_eq!(repo_of(&url), Some("loja/site"), "{page}");
        }
        // A repository may be named as a page is.
        assert_eq!(
            repo_of("https://github.com/loja/tree/tags"),
            Some("loja/tree")
        );
        for page in [
            "settings",
            "issues/new",
            "issues?q=x",
            "commits/",
            "commits/..",
            "commits/%2e%2e/x",
            "commits/a?b",
            "",
        ] {
            assert_eq!(
                repo_of(&format!("https://github.com/loja/site/{page}")),
                None,
                "{page}"
            );
        }
        assert_eq!(
            repo_of("https://github.com.evil.com/loja/site/issues"),
            None
        );
    }
}
