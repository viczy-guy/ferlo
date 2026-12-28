//! What goes and with which words, when a message of yours asked for it, and
//! the texts suggested on the screen.

use super::*;

/// The files the conversation changed, as its own file says.
pub(super) fn touched(app: &AppHandle, agent: Agent, id: &str) -> BTreeSet<String> {
    let entries = crate::transcripts::whole(app, agent, id)
        .map(|h| h.entries)
        .unwrap_or_default();
    entries
        .into_iter()
        .filter_map(|step| match step.entry {
            Entry::Tool(tool)
                if matches!(tool.did, Did::Edited | Did::Created | Did::Deleted)
                    && tool.ok != Some(false) =>
            {
                Some(tool.what)
            }
            _ => None,
        })
        .collect()
}

/// Your last messages and its last answer, for whoever writes the texts.
pub(super) fn talk_of(app: &AppHandle, agent: Agent, id: &str) -> String {
    let entries = crate::transcripts::whole(app, agent, id)
        .map(|h| h.entries)
        .unwrap_or_default();
    let mut said = Vec::new();
    let mut answered = false;
    for step in entries.into_iter().rev() {
        match step.entry {
            Entry::You { text, .. } if !text.is_empty() => said.push(format!("Person: {text}")),
            Entry::Agent { text } if !answered => {
                answered = true;
                said.push(format!("Agent: {text}"));
            }
            _ => {}
        }
        if said.len() == 6 {
            break;
        }
    }
    said.reverse();
    said.join("\n\n")
}

pub(super) fn words(
    app: &AppHandle,
    key: &str,
    folder: &Path,
    files: &[String],
    hub: &Hub,
    talk: &str,
    asked: Option<&str>,
) -> Result<Words, String> {
    let claude = requests::claude_path(app).ok_or(requests::MISSING_AGENT)?;
    let git = Git::of(folder)?;
    let mut chosen = look(folder)?.files;
    chosen.retain(|f| files.contains(&f.path));
    let mut change = change_of(folder, &git, &chosen, &[])
        .map(|c| c.0)
        .unwrap_or_default();
    if change.is_empty() {
        // Nothing to commit: what the branch already has and GitHub does not.
        let away = format!("--remotes={}", hub.remote);
        let log = [
            &["log", "-p", "--format=%s%n%b"],
            &DIFF[1..],
            &["-U0", "HEAD", "--not", &away],
        ]
        .concat();
        change = git
            .ask(&log)
            .map(|out| mask(&String::from_utf8_lossy(&out)))
            .unwrap_or_default();
    }
    let commits = git
        .ask(&["log", "-8", "--no-merges", "--format=%s"])
        .map(|out| mask(&String::from_utf8_lossy(&out)))
        .unwrap_or_default();
    let talk: String = mask(talk).chars().take(12_000).collect();
    let nonce = format!("{:032x}", requests::random_u128());
    let asked = asked.map(mask);
    let prompt = core::words_prompt(
        &About {
            change: &change,
            commits: &commits,
            talk: &talk,
            asked: asked.as_deref(),
        },
        &nonce,
    );
    let (out, said) = crate::explain::run_in_empty_folder(
        app,
        &run_key(key),
        &claude,
        &core::words_args(),
        &prompt,
        WRITING,
    )?;
    core::read_words(&out).map_err(|error| requests::or_said(error, &said))
}

/// Asked in the conversation: what goes is what it changed, and you beside
/// it; its texts are written, and whoever your message names is looked for.
pub(super) fn from_message(app: &AppHandle, key: &str, job: &mut Job) -> Result<(), Failed> {
    let (typed, own, talk) = job.typed.clone().ok_or(Failed::code(GONE))?;
    let asks = core::asks(&typed).ok_or(Failed::code(GONE))?;
    let looked = look(&job.folder).map_err(code_of)?;
    let ready = ready(app, &job.folder, &looked).map_err(code_of)?;
    let mut own: BTreeSet<String> = own.into_iter().collect();
    own.extend(touched(app, job.view.agent, &job.view.id));
    if let Some(yours) = app.state::<PullState>().lock().yours.get(key) {
        own.extend(yours.iter().cloned());
    }
    let (goes, left): (Vec<_>, Vec<_>) = looked
        .files
        .iter()
        .map(|f| f.path.clone())
        .partition(|path| own.contains(path));
    job.view.left = left;
    let open = ready.open.is_some() && !asks.branch;
    if goes.is_empty() && ready.ahead == 0 {
        return Err(Failed::code(if job.view.left.is_empty() {
            NOTHING
        } else {
            NOT_OURS
        }));
    }
    let hub = ready.hub.clone();
    let texts = match words(app, key, &job.folder, &goes, &hub, &talk, Some(&typed)) {
        Ok(texts) => texts,
        // Without Claude Code nobody reads the message a second time: the screen asks for your click.
        Err(e) if e == requests::MISSING_AGENT => return Err(Failed::code(NO_WRITER)),
        Err(e) => return Err(Failed::said(STEP, &e)),
    };
    if !texts.now {
        return Err(Failed::code(NOT_NOW));
    }
    let main = core::is_main(&ready.branch, &hub.base);
    let branch = if main || asks.branch {
        Some(free_name(&job.folder, &texts.branch).map_err(code_of)?)
    } else {
        None
    };
    let mut order = Order {
        files: goes,
        branch,
        commit: texts.commit,
        title: ready
            .open
            .as_ref()
            .filter(|_| open)
            .map_or(texts.title, |made| made.title.clone()),
        body: texts.body,
        draft: asks.draft,
        reviewers: Vec::new(),
    };
    job.view.lost.clear();
    for name in texts.approvers {
        // Whoever only a file or an answer names is nobody you asked.
        if !core::says_name(&typed, &name) {
            continue;
        }
        let found = people(&hub, &name).unwrap_or_default();
        let all = [found.before, found.people].concat();
        let mut known: Vec<cortex_core::people::Found> = Vec::new();
        for one in all {
            if !known.iter().any(|k| k.login == one.login) {
                known.push(one);
            }
        }
        match core::who_is(&name, &known) {
            Some(login) if !order.reviewers.contains(&login) => order.reviewers.push(login),
            Some(_) => {}
            None => job.view.lost.push(name),
        }
    }
    let order = order.checked().ok_or(Failed::code(INVALID))?;
    job.set(order, &ready).map_err(code_of)?;
    job.typed = None;
    app.state::<PullState>()
        .lock()
        .ready
        .insert(key.to_owned(), ready);
    Ok(())
}

/// `name`, or "name-2" when a branch is called that already.
pub(super) fn free_name(folder: &Path, name: &str) -> Result<String, String> {
    let git = Git::of(folder)?;
    let taken = git.ask(&["for-each-ref", "--format=%(refname)"])?;
    let taken = String::from_utf8_lossy(&taken);
    let is_taken = |name: &str| {
        taken.lines().any(|r| {
            r.strip_prefix("refs/heads/") == Some(name)
                || r.strip_prefix("refs/remotes/")
                    .and_then(|r| r.split_once('/'))
                    .is_some_and(|(_, r)| r == name)
        })
    };
    let numbered = (2..100).map(|n| format!("{name}-{n}"));
    std::iter::once(name.to_owned())
        .chain(numbered)
        .find(|n| !is_taken(n))
        .ok_or_else(|| INVALID.into())
}
