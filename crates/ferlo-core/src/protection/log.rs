use super::*;

/// One call the relay blocked: a line of the log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blocked {
    pub at_ms: u64,
    pub agent: String,
    pub session: String,
    #[serde(default)]
    pub cwd: String,
    pub tool: String,
    pub detail: String,
    /// Too long to keep whole: it cannot be allowed once.
    #[serde(default)]
    pub cut: bool,
    pub why: Why,
    #[serde(default)]
    pub note: Option<String>,
    /// The whole call, as [`digest`] gives it; a line without one cannot be allowed once.
    #[serde(default)]
    pub digest: String,
}

impl Blocked {
    /// The log's line for a block; `None` without a session to tie it to.
    pub fn new(
        at_ms: u64,
        agent: &str,
        session: &str,
        call: &Call<'_>,
        verdict: &Verdict,
    ) -> Option<Self> {
        let why = verdict
            .why
            .clone()
            .filter(|_| verdict.level == Level::Block)?;
        if session.is_empty() || session.chars().count() > MAX_SESSION {
            return None;
        }
        let (detail, cut) = detail(call.tool, call.input);
        let (cwd, tool) = (call.cwd.unwrap_or_default(), call.tool);
        Some(Self {
            at_ms,
            agent: truncate(agent, MAX_ID),
            session: session.to_owned(),
            cwd: truncate(cwd, MAX_CWD),
            tool: truncate(tool, MAX_TOOL),
            detail,
            cut: cut || cwd.chars().count() > MAX_CWD || tool.chars().count() > MAX_TOOL,
            why,
            note: verdict.note.clone(),
            digest: digest(call.tool, call.input, call.cwd),
        })
    }

    pub fn line(&self) -> String {
        let mut line = serde_json::to_string(self).unwrap_or_default();
        line.push('\n');
        line
    }

    /// Ferlo's own guard is never allowed once, nor a call not kept whole,
    /// longer than the system's question shows, or logged without its digest.
    pub fn releasable(&self) -> bool {
        !self.cut
            && self.why != Why::Ferlo
            && !self.digest.is_empty()
            && self.detail.chars().count() <= MAX_RELEASE
    }
}

/// The log's lines, the newest first, at most [`MAX_SHOWN`]; a line that
/// does not read as one is left out.
pub fn blocked_from_log(text: &str) -> Vec<Blocked> {
    let mut all: Vec<Blocked> = text
        .lines()
        .filter_map(|line| serde_json::from_str::<Blocked>(line).ok())
        .filter(|b| !b.session.is_empty() && b.detail.chars().count() <= MAX_DETAIL)
        .collect();
    all.sort_by_key(|b| std::cmp::Reverse(b.at_ms));
    all.truncate(MAX_SHOWN);
    all
}

/// "Allow once": this exact call, in this conversation, until `until_ms`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Once {
    pub session: String,
    pub tool: String,
    pub detail: String,
    /// The whole call: its input and its folder ([`digest`]).
    pub digest: String,
    pub until_ms: u64,
}

impl Once {
    pub fn of(blocked: &Blocked, now_ms: u64) -> Option<Self> {
        blocked.releasable().then(|| Self {
            session: blocked.session.clone(),
            tool: blocked.tool.clone(),
            detail: blocked.detail.clone(),
            digest: blocked.digest.clone(),
            until_ms: now_ms + ONCE_MS,
        })
    }

    pub fn file_name(&self) -> String {
        once_name(&self.session, &self.tool, &self.digest)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }

    /// This call, before its time; one that would last longer than Ferlo
    /// ever gives was not written by Ferlo.
    pub fn allows(
        &self,
        session: &str,
        tool: &str,
        detail: &str,
        digest: &str,
        now_ms: u64,
    ) -> bool {
        self.session == session
            && self.tool == tool
            && self.detail == detail
            && !self.digest.is_empty()
            && self.digest == digest
            && now_ms < self.until_ms
            && self.until_ms <= now_ms.saturating_add(ONCE_MS)
    }
}

/// The whole call an exception stands for: its input, keys in order, and
/// the folder it runs in. Written by the relay into the log, compared by it.
/// A shell's `description` is only shown, and an agent words it again when it
/// tries once more: it is not part of the call. Any other tool's is.
pub fn digest(tool: &str, input: &Value, cwd: Option<&str>) -> String {
    let mut input = input.clone();
    if let Some(fields) = input
        .as_object_mut()
        .filter(|_| matches!(tool, "Bash" | "PowerShell"))
    {
        fields.remove("description");
    }
    input.sort_all_objects();
    format!(
        "{:016x}",
        fnv(&[&input.to_string(), cwd.unwrap_or_default()])
    )
}

/// The file an exception for this call is kept in: its name only says where
/// to look; what it holds is compared whole.
pub fn once_name(session: &str, tool: &str, digest: &str) -> String {
    format!("{:016x}.json", fnv(&[session, tool, digest]))
}

/// A name [`once_name`] gives: the only files the app clears in [`ONCE_DIR`].
pub fn is_once_name(name: &str) -> bool {
    name.strip_suffix(".json").is_some_and(|hex| {
        hex.len() == 16
            && hex
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

/// FNV-1a 64 of the parts, a 0 between them: the same in the app and the
/// relay, whatever the Rust version. Not a signature: it only tells calls apart.
fn fnv(parts: &[&str]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (at, part) in parts.iter().enumerate() {
        let gap: &[u8] = if at == 0 { b"" } else { b"\0" };
        for byte in gap.iter().chain(part.as_bytes()) {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}
