//! What is asked of GitHub: where the branch goes, whose account may send
//! there, who may approve, and the pull request itself.

use super::*;

/// The pull request itself; one that is open by now is that one (a try whose
/// answer did not come).
pub(super) fn create(job: &Job, stopped: &dyn Fn() -> bool) -> Result<Made, Failed> {
    let gh = github::find_gh().ok_or(Failed::code(NO_GH))?;
    let _turn = crate::review::Writing::wait(Duration::from_secs(60))
        .map_err(|e| Failed::said(GITHUB, &e))?;
    let token = github::account_token(&gh, &job.view.login)
        .map_err(|GhError(e)| Failed::said(GITHUB, &e))?;
    if let Some(open) = open_on(&gh, &token, &job.view.repo, &job.view.to).map_err(code_of)? {
        return Ok(open);
    }
    // Stopped while it waited its turn or asked: nothing is written there.
    if stopped() {
        return Err(Failed::code(STOPPED));
    }
    let path = format!("repos/{}/pulls", job.view.repo);
    let fields = [
        format!("title={}", job.order.title),
        format!("body={}", job.order.body),
        format!("head={}", job.view.to),
        format!("base={}", job.view.base),
    ];
    let mut args = vec!["api", "--hostname", "github.com", "--method", "POST", &path];
    for field in &fields {
        args.extend(["-f", field]);
    }
    if job.order.draft {
        args.extend(["-F", "draft=true"]);
    }
    let (_, out, _) = github::gh_output(&gh, &args, Some(&token))
        .map_err(|GhError(e)| Failed::said(GITHUB, &e))?;
    let out = String::from_utf8_lossy(&out);
    core::parse_made(&out, &job.view.repo).ok_or_else(|| Failed::said(GITHUB, &why(&out)))
}

/// GitHub's own reason, from an answer that is a no.
pub(super) fn why(answer: &str) -> String {
    let it: serde_json::Value = serde_json::from_str(answer).unwrap_or_default();
    let said = |v: &serde_json::Value| v["message"].as_str().map(str::to_owned);
    it["errors"]
        .as_array()
        .and_then(|all| all.iter().find_map(said))
        .or_else(|| said(&it))
        .unwrap_or_default()
}

pub(super) fn open_on(
    gh: &Path,
    token: &str,
    repo: &str,
    branch: &str,
) -> Result<Option<Made>, String> {
    let owner = repo.split('/').next().unwrap_or_default();
    let path = format!("repos/{repo}/pulls");
    let head = format!("head={owner}:{branch}");
    let args = [
        "api",
        "--hostname",
        "github.com",
        "--method",
        "GET",
        &path,
        "-f",
        &head,
        "-f",
        "state=open",
    ];
    let answer = github::run_gh(gh, &args, Some(token)).map_err(|_| GITHUB)?;
    core::parse_open(&answer, repo).ok_or_else(|| GITHUB.into())
}

/// Where the folder's branch goes, asked to GitHub.
/// Commits asked about, at most: each is a question to GitHub.
const MOST_EDGES: usize = 10;

/// The last commits of `head`'s history that came from `remote`: with them
/// there, all before them is.
pub(super) fn edge(git: &Git, remote: &str, head: &str) -> Result<Vec<String>, String> {
    let away = format!("--remotes={remote}");
    let out = git.ask(&["rev-list", "--boundary", head, "--not", &away])?;
    let out = String::from_utf8_lossy(&out);
    if out.trim().is_empty() {
        return Ok(vec![head.to_owned()]);
    }
    let edges: Vec<&str> = out.lines().filter_map(|l| l.strip_prefix('-')).collect();
    if edges.is_empty() {
        return Ok(Vec::new());
    }
    // The main branch taken in ten times is ten of them, and only the last says something.
    let last = git.ask(&[&["merge-base", "--independent"], &edges[..]].concat())?;
    Ok(String::from_utf8_lossy(&last)
        .lines()
        .map(str::to_owned)
        .collect())
}

pub(super) fn ready(app: &AppHandle, folder: &Path, looked: &Looked) -> Result<Ready, String> {
    let git = Git::of(folder)?;
    let branch = looked.branch.clone().ok_or(NO_BRANCH)?;
    let said = |args: &[&str]| {
        git.ask(args)
            .map(|out| String::from_utf8_lossy(&out).trim().to_owned())
    };
    let remotes = said(&["remote"])?;
    let remote = remotes
        .lines()
        .find(|r| *r == "origin")
        .or_else(|| remotes.lines().next())
        .ok_or(NOT_GITHUB)?
        .to_owned();
    let url = said(&["remote", "get-url", "--push", "--", &remote])?;
    let repo = core::repo_of(&url).ok_or(NOT_GITHUB)?;
    let head = said(&["rev-parse", "--verify", "HEAD"]).map_err(|_| NO_BRANCH)?;
    let gh = github::find_gh().ok_or(NO_GH)?;
    let logins = app.state::<GithubState>().logins();
    let (login, (repo, base, _)) = who_sends(&gh, &logins, &url, &repo)?;
    let token = github::account_token(&gh, &login).map_err(|_| GITHUB)?;
    // shortcut: a fork's goes to the fork itself; its parent once someone asks for it.
    let open = if core::is_main(&branch, &base) {
        None
    } else {
        open_on(&gh, &token, &repo, &branch)?
    };
    // The remote may have been another repository's, or be read from another
    // place: only what this one has is not new to it.
    let known = edge(&git, &remote, &head)?
        .into_iter()
        .take(MOST_EDGES)
        .filter(|commit| {
            let path = format!("repos/{repo}/git/commits/{commit}");
            let args = ["api", "--hostname", "github.com", &path];
            github::run_gh(&gh, &args, Some(&token)).is_ok()
        })
        .collect();
    let away = format!("--remotes={remote}");
    let ahead = said(&["rev-list", "--count", "HEAD", "--not", &away])
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    Ok(Ready {
        hub: Hub {
            login,
            repo,
            base,
            remote,
            known,
        },
        branch,
        open,
        ahead,
        head,
    })
}

/// The account of `gh` that may send there: the one the address names first.
pub(super) fn who_sends(
    gh: &Path,
    logins: &[String],
    url: &str,
    repo: &str,
) -> Result<(String, (String, String, bool)), String> {
    let mut order: Vec<&String> = logins.iter().collect();
    order.sort_by_key(|login| !url.contains(&format!("//{login}@")));
    let path = format!("repos/{repo}");
    let mut reached = false;
    for login in order {
        let Ok(token) = github::account_token(gh, login) else {
            continue;
        };
        let args = ["api", "--hostname", "github.com", &path];
        let Ok((_, out, _)) = github::gh_output(gh, &args, Some(&token)) else {
            continue;
        };
        // An answer that is a no is still GitHub's.
        reached |= !out.is_empty();
        if let Some(it) = core::parse_repo(&String::from_utf8_lossy(&out)).filter(|it| it.2) {
            return Ok((login.clone(), it));
        }
    }
    Err(if reached || logins.is_empty() {
        NO_ACCESS
    } else {
        GITHUB
    }
    .into())
}

pub(super) fn people(hub: &Hub, query: &str) -> Result<People, String> {
    let gh = github::find_gh().ok_or(NO_GH)?;
    let (owner, name) = hub.repo.split_once('/').ok_or(GITHUB)?;
    let words = cortex_core::people::find_words(query).unwrap_or_default();
    let fields = [
        format!("o={owner}"),
        format!("n={name}"),
        format!("q={words}"),
        format!("s={}", core::approved_search(&hub.repo, &hub.login)),
    ];
    let answer =
        github::graphql(&gh, &hub.login, core::PEOPLE_QUERY, &fields).map_err(|_| GITHUB)?;
    core::parse_people(&answer, &hub.login).ok_or_else(|| GITHUB.into())
}
