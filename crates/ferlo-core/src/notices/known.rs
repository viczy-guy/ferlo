use super::*;

/// What the last run saw, compared once per account: only its first good
/// answer after launch tells what came while Ferlo was closed (#157).
#[derive(Debug, Default)]
pub struct LastRun {
    known: Option<Known>,
    /// Saved by a version without #260's kinds: they are not news.
    before_260: bool,
    compared: BTreeSet<String>,
}

impl LastRun {
    /// What [`known_from_json`] read.
    pub fn new(saved: Option<(Known, bool)>) -> Self {
        let (known, before_260) = match saved {
            Some((known, with_260)) => (Some(known), !with_260),
            None => (None, false),
        };
        Self {
            known,
            before_260,
            compared: BTreeSet::new(),
        }
    }

    /// Nothing is news any more: the user changed something (turned GitHub
    /// on, showed an account), which is no coming back.
    pub fn forget(&mut self) {
        self.known = None;
    }

    /// The keys in `login`'s answer the last run did not see; nothing for a
    /// failed answer, after the account's first good one, or for an account
    /// the last run had no answer from.
    pub fn news(&mut self, login: &str, good: bool, notices: &[Notice]) -> Vec<String> {
        let login = login.to_ascii_lowercase();
        let Some(keys) = self.known.as_ref().and_then(|known| known.get(&login)) else {
            return Vec::new();
        };
        if !good || !self.compared.insert(login) {
            return Vec::new();
        }
        notices
            .iter()
            .filter(|n| n.key.len() <= MAX_KNOWN_KEY && !keys.contains(&n.key))
            .filter(|n| !(self.before_260 && SINCE_260.iter().any(|tag| n.key.starts_with(tag))))
            .map(|n| n.key.clone())
            .collect()
    }
}

/// Each account that answered keeps its keys of now; the others keep theirs,
/// so an account without an answer never loses what it had.
pub fn remember<'a>(
    known: &mut Known,
    answers: impl IntoIterator<Item = (&'a str, &'a GithubSummary)>,
) {
    for (login, summary) in answers {
        // The quiet ones too (#308): told again after a restart, they are no news.
        let told = summary.notices.iter().map(|n| &n.key);
        let keys = told.chain(&summary.hushed).cloned().collect();
        known.insert(login.to_ascii_lowercase(), keys);
    }
}

/// The keys the last run saved, and whether it could save #260's kinds;
/// `None` when they cannot be read, and then nothing counts as news.
pub fn known_from_json(text: &str) -> Option<(Known, bool)> {
    let mut accounts: BTreeMap<String, Vec<String>> = serde_json::from_str(text).ok()?;
    let with_260 = accounts.remove(SAVED_WITH_260).is_some();
    let known = capped(
        accounts
            .into_iter()
            .map(|(login, keys)| (login, keys.into_iter().collect())),
    );
    Some((known, with_260))
}

pub fn known_to_json(known: &Known) -> String {
    let mut kept = capped(
        known
            .iter()
            .map(|(login, keys)| (login.clone(), keys.clone())),
    );
    // No login has a "#": the mark never names an account.
    kept.insert(SAVED_WITH_260.into(), BTreeSet::new());
    serde_json::to_string(&kept).unwrap_or_else(|_| "{}".into())
}

/// The same limits on reading and on writing.
fn capped(accounts: impl Iterator<Item = (String, BTreeSet<String>)>) -> Known {
    let mut left = MAX_KNOWN;
    accounts
        .filter(|(login, _)| !login.is_empty() && login.len() <= MAX_KNOWN_LOGIN)
        .take(crate::github::MAX_ACCOUNTS)
        .map(|(login, keys)| {
            let keys: BTreeSet<String> = keys
                .into_iter()
                .filter(|key| key.len() <= MAX_KNOWN_KEY)
                .take(left)
                .collect();
            left -= keys.len();
            (login.to_ascii_lowercase(), keys)
        })
        .collect()
}
