//! The repositories of each GitHub account, on the island (#333): the list,
//! how the ones in sight stand, the first page of one (#335), its open pull
//! requests, and the pins.
//! Only read (ADR 0007): what an account listed here opens its code, its
//! Actions and its pull requests to be read, never to be written to.

use std::sync::{Mutex, MutexGuard};
use std::thread;

use ferlo_core::github::PullRequest;
use ferlo_core::photos::person_face;
use ferlo_core::repos::front::{self, About, Files};
use ferlo_core::repos::{self, Now, Pin, Repo, RepoPulls};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::github::{self, GhError, GithubState};
use crate::review::ODD;
use crate::runs::{aside, get, may_read, may_read_code, shows, LOG_TIMEOUT, MAX_LOG, NO_REPO};

const NO_ACCOUNT: &str = "Ferlo does not read that account.";
const NO_ROOM: &str = "No room for one more pinned: take one off first.";
const NO_GH: &str = "GitHub CLI not found";

/// What one account listed last: each repository's name and GitHub's id.
struct Listed {
    login: String,
    repos: Vec<(String, String)>,
}
static LISTED: Mutex<Vec<Listed>> = Mutex::new(Vec::new());
/// The pull requests shown in a repository's list, the latest last, with the
/// account each was read as.
static PULLS: Mutex<Vec<(String, PullRequest)>> = Mutex::new(Vec::new());
const KEPT_PULLS: usize = 300;

fn hold<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether `repo` is among the ones `login` listed last.
pub(crate) fn listed(login: &str, repo: &str) -> bool {
    hold(&LISTED).iter().any(|of| {
        of.login.eq_ignore_ascii_case(login)
            && of.repos.iter().any(|(n, _)| n.eq_ignore_ascii_case(repo))
    })
}

/// The pull request at `url` (`id`, GitHub's own) a repository's list showed
/// to `login`, while Ferlo reads that account: only to be read.
pub(crate) fn pull(state: &GithubState, login: &str, url: &str, id: &str) -> Option<PullRequest> {
    let shown = hold(&PULLS)
        .iter()
        .find(|(of, pull)| of == login && pull.url == url && pull.node_id == id)
        .map(|(_, pull)| pull.clone());
    shown.filter(|_| state.reads(login))
}

/// A page of one of those, or an account's own list: it opens in the browser.
pub(crate) fn has_page(state: &GithubState, url: &str) -> bool {
    let logins = state.logins();
    let list = |login| format!("https://github.com/{login}?tab=repositories");
    logins.iter().any(|login| url == list(login))
        || hold(&PULLS)
            .iter()
            .any(|(of, pull)| logins.contains(of) && pull.has_page(url))
}

#[derive(Serialize)]
pub struct Repos {
    repos: Vec<Repo>,
    total: u64,
}

/// The repositories `login` sees, the ones pushed to last first; the first
/// 100 alone come sooner.
#[tauri::command]
pub async fn github_repos(app: AppHandle, login: String, all: bool) -> Result<Repos, String> {
    aside(move || {
        let reads = || app.state::<GithubState>().reads(&login);
        if !reads() {
            return Err(NO_ACCOUNT.into());
        }
        let gh = github::find_gh().ok_or(NO_GH)?;
        let token = github::check_token(&gh, &login).map_err(|GhError(e)| e)?;
        let mut read = Repos {
            repos: Vec::new(),
            total: 0,
        };
        let mut fields = Vec::new();
        for _ in 0..if all { repos::MAX_PAGES } else { 1 } {
            // Hidden or turned off meanwhile: no more of it is read.
            if !reads() {
                return Err(NO_ACCOUNT.into());
            }
            // An organization that asks for its own sign-in refuses its part only.
            let answer = github::graphql_partly(&gh, &token, repos::LIST, &fields)
                .map_err(|GhError(e)| e)?;
            let page = repos::read_list(&answer).ok_or(ODD)?;
            read.total = page.total;
            for one in page.repos {
                // Pushed to between two pages, one comes twice.
                if !read.repos.iter().any(|r| r.id == one.id) {
                    read.repos.push(one);
                }
            }
            match page.next {
                Some(next) => fields = vec![format!("after={next}")],
                None => break,
            }
        }
        keep(&login, &read.repos, all);
        Ok(read)
    })
    .await
}

/// The whole list is all there is; its beginning alone only adds to it.
pub(crate) fn keep(login: &str, repos: &[Repo], all: bool) {
    let mut listed = hold(&LISTED);
    let mut kept = match listed.iter().position(|of| of.login == login) {
        Some(at) => listed.remove(at).repos,
        None => Vec::new(),
    };
    kept.retain(|(name, _)| !all && !repos.iter().any(|r| r.name == *name));
    kept.extend(repos.iter().map(|r| (r.name.clone(), r.id.clone())));
    listed.push(Listed {
        login: login.into(),
        repos: kept,
    });
}

/// How some of the repositories `login` listed stand now; one GitHub did not
/// answer for is left out.
#[tauri::command]
pub async fn github_repo_nows(
    app: AppHandle,
    login: String,
    names: Vec<String>,
) -> Result<Vec<Now>, String> {
    aside(move || {
        if !app.state::<GithubState>().reads(&login) {
            return Err(NO_ACCOUNT.into());
        }
        let asked: Vec<(String, String)> = hold(&LISTED)
            .iter()
            .filter(|of| of.login == login)
            .flat_map(|of| &of.repos)
            .filter(|(name, _)| names.contains(name))
            .take(repos::MAX_NOWS)
            .cloned()
            .collect();
        let gh = github::find_gh().ok_or(NO_GH)?;
        let token = github::check_token(&gh, &login).map_err(|GhError(e)| e)?;
        let ask = |some: &[(String, String)]| {
            let ids: Vec<String> = some.iter().map(|(_, id)| format!("ids[]={id}")).collect();
            let answer = github::graphql_partly(&gh, &token, repos::NOWS, &ids).ok()?;
            repos::read_nows(&answer, some)
        };
        // Together: one after the other, 30 would take three times as long.
        let read: Vec<Option<Vec<Now>>> = thread::scope(|scope| {
            let going: Vec<_> = asked
                .chunks(repos::NOWS_EACH)
                .map(|some| scope.spawn(|| ask(some)))
                .collect();
            going.into_iter().map(|one| one.join().ok()?).collect()
        });
        Ok(read.into_iter().flatten().flatten().collect())
    })
    .await
}

/// What a repository is, beside its folders.
#[tauri::command]
pub async fn github_about(app: AppHandle, login: String, repo: String) -> Result<About, String> {
    aside(move || {
        let gh = may_read_code(&app, &login, &repo)?;
        let fields = repos::pulls_fields(&repo).ok_or(NO_REPO)?;
        let (about, people) = thread::scope(|scope| {
            let people = scope.spawn(|| {
                let path = front::people_path(&repo);
                front::read_people(&get(&gh, &login, path, Some(front::PEOPLE_JQ)).ok()?)
            });
            let about = github::graphql(&gh, &login, front::ABOUT, &fields);
            (about, people.join().ok().flatten())
        });
        let mut read = front::read_about(&about.map_err(|GhError(e)| e)?).ok_or(ODD)?;
        let owner = repo.split('/').next().and_then(person_face);
        let faces = people.iter().flat_map(|p| p.faces.clone());
        crate::photos::fetch_page(&app, owner.into_iter().chain(faces).collect());
        read.people = people;
        Ok(read)
    })
    .await
}

/// Every file of a repository as of `commit`, to find one by its name.
#[tauri::command]
pub async fn github_files(
    app: AppHandle,
    login: String,
    repo: String,
    commit: String,
) -> Result<Files, String> {
    aside(move || {
        let gh = may_read_code(&app, &login, &repo)?;
        let path = front::files_path(&repo, &commit).ok_or(NO_REPO)?;
        let token = github::check_token(&gh, &login).map_err(|GhError(e)| e)?;
        let mut args = vec!["api", "--hostname", "github.com", "--method", "GET", &path];
        args.extend(["--jq", front::FILES_JQ]);
        let (ok, text, _) = github::gh_output_most(&gh, &args, &token, LOG_TIMEOUT, MAX_LOG)
            .map_err(|GhError(e)| e)?;
        if !ok {
            return Err("GitHub request failed".into());
        }
        front::read_files(&String::from_utf8_lossy(&text)).ok_or_else(|| ODD.into())
    })
    .await
}

/// The open pull requests of a repository `login` reads.
#[tauri::command]
pub async fn github_repo_pulls(
    app: AppHandle,
    login: String,
    repo: String,
) -> Result<RepoPulls, String> {
    aside(move || {
        let gh = may_read(&app, &login, &repo)?;
        let fields = repos::pulls_fields(&repo).ok_or(NO_REPO)?;
        let answer = github::graphql(&gh, &login, repos::PULLS, &fields).map_err(|GhError(e)| e)?;
        let read = repos::read_pulls(&answer).ok_or(ODD)?;
        keep_pulls(&login, read.pulls.iter().map(|r| &r.pull));
        Ok(read)
    })
    .await
}

pub(crate) fn keep_pulls<'a>(login: &str, pulls: impl Iterator<Item = &'a PullRequest>) {
    let mut kept = hold(&PULLS);
    for pull in pulls {
        kept.retain(|(of, old)| of != login || old.node_id != pull.node_id);
        kept.push((login.into(), pull.clone()));
    }
    let over = kept.len().saturating_sub(KEPT_PULLS);
    kept.drain(..over);
}

/// A repository pinned on top of its account's list, or not.
#[tauri::command]
pub fn github_pin(app: AppHandle, login: String, repo: String, on: bool) -> Result<(), String> {
    if on && !shows(&app.state::<GithubState>(), &login, &repo) {
        return Err(NO_REPO.into());
    }
    let pin = Pin { login, repo };
    let mut room = true;
    let prefs = crate::prefs::update(|p| match repos::pinned(&p.github_pins, pin, on) {
        Some(pins) => p.github_pins = pins,
        None => room = false,
    })?;
    if !room {
        return Err(NO_ROOM.into());
    }
    crate::prefs::emit(&app, crate::prefs::IslandPrefs::from(&prefs));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(name: &str, id: &str) -> Repo {
        Repo {
            name: name.into(),
            id: id.into(),
            about: None,
            private: true,
            archived: false,
            language: None,
            pushed_at: None,
        }
    }

    #[test]
    fn a_repository_opens_only_to_the_account_that_listed_it_until_it_leaves_the_whole_list() {
        // A login of its own: the list is one for every test.
        let login = "listed-test";
        keep(
            login,
            &[repo("loja/site", "R_1"), repo("loja/app", "R_2")],
            true,
        );
        assert!(listed(login, "loja/site") && listed("LISTED-TEST", "Loja/App"));
        assert!(!listed("listed-other", "loja/site") && !listed(login, "loja/infra"));
        // The beginning alone: what is past it is still there.
        keep(login, &[repo("loja/novo", "R_3")], false);
        assert!(listed(login, "loja/site") && listed(login, "loja/novo"));
        keep(login, &[repo("loja/novo", "R_3")], true);
        assert!(!listed(login, "loja/site"));
    }
}
