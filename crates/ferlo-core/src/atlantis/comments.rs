use super::*;

/// One comment of a pull request, by Atlantis: its text, link and time.
#[derive(Debug, Clone, Copy)]
pub struct Comment<'a> {
    pub body: &'a str,
    pub url: &'a str,
    pub created_at: &'a str,
}

/// One project of a plan or an apply comment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Project {
    pub name: String,
    pub dir: String,
    /// Its workspace, and whether Atlantis has a name for it (else its
    /// folder stands in for `name`).
    pub workspace: String,
    pub named: bool,
    /// (op, resource type) → (count, first address), as far as kept.
    pub changes: BTreeMap<(Op, String), (u32, String)>,
    /// Every resource line, kept or not, by op (destroy, replace, change, add).
    pub ops: [u32; 4],
    pub no_changes: bool,
    pub drift: bool,
    pub error: Option<String>,
    /// Its error is Atlantis's refusal to run it ("**Apply Failed**: …"),
    /// not Terraform's.
    pub refused: bool,
    pub locked_by: Option<u64>,
    /// Atlantis threw its plan away: another project failed, and it only
    /// keeps them all.
    pub unsaved: bool,
    /// Every resource type with data it destroys or replaces, groups kept or not.
    pub data: std::collections::BTreeSet<String>,
}

impl Project {
    /// Atlantis's id for it, as its statuses name it.
    pub(super) fn id(&self) -> String {
        if self.named {
            self.name.clone()
        } else {
            format!("{}/{}", self.dir, self.workspace)
        }
    }
}

/// The latest plan, or apply, out of a pull request's last comments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Section {
    pub url: String,
    /// When its first part was posted.
    pub created_at: String,
    pub projects: Vec<Project>,
    /// Its beginning was out of the comments read.
    pub cut: bool,
    /// Some of its changes were counted but not kept in the groups.
    pub capped: bool,
}

/// One apply comment's "Apply complete!" lines: when it was posted, what
/// they add up to, and the projects they end (a run-all prints several).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Completed {
    pub created_at: String,
    pub applied: Applied,
    pub projects: u32,
}

/// The pull request's latest plan and apply comments, as far as they were read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Detail {
    pub plan: Option<Section>,
    pub apply: Option<Section>,
    /// The plans before it, oldest first: a project planned alone (`-p`)
    /// leaves the others' as they were.
    pub earlier: Vec<Section>,
    /// Every comment read that tells an apply's end, oldest first: an apply
    /// in parts (`-p`) posts one per part (#248).
    pub completed: Vec<Completed>,
}

/// Read Atlantis's comments of a pull request, oldest first.
pub fn read_comments(comments: &[Comment]) -> Detail {
    Detail {
        plan: section(comments, "Ran Plan for", "Continued plan output"),
        apply: section(comments, "Ran Apply for", "Continued apply output"),
        earlier: earlier(comments),
        completed: apply_ends(comments),
    }
}

/// Every plan read but the latest.
fn earlier(comments: &[Comment]) -> Vec<Section> {
    let begins = |c: &Comment| c.body.trim_start().starts_with("Ran Plan for");
    let starts: Vec<usize> = (0..comments.len())
        .filter(|&i| begins(&comments[i]))
        .collect();
    starts
        .windows(2)
        .filter_map(|w| {
            section(
                &comments[w[0]..w[1]],
                "Ran Plan for",
                "Continued plan output",
            )
        })
        .collect()
}

/// The ends told by apply comments only ("Ran Apply for…" and its continued
/// parts), never a plan's or another command's.
fn apply_ends(comments: &[Comment]) -> Vec<Completed> {
    let mut out = Vec::new();
    let mut in_apply = false;
    // The project the lines belong to has an end counted already: a
    // continued comment carries on the previous one's project.
    let mut counted = false;
    for comment in comments {
        let body = comment.body.trim_start();
        let begins = body.starts_with("Ran Apply for");
        in_apply = begins
            || body.starts_with("Continued apply output")
            || (in_apply && body.starts_with("Continued from previous comment"));
        if !in_apply {
            continue;
        }
        counted &= !begins;
        let mut done = Completed {
            created_at: comment.created_at.chars().take(25).collect(),
            ..Completed::default()
        };
        let mut ends = false;
        for line in comment.body.lines() {
            if header(line.trim()).is_some() {
                counted = false;
            } else if let Some(end) = apply_complete(line) {
                done.applied = done.applied.plus(end);
                done.projects += u32::from(!counted);
                (counted, ends) = (true, true);
            }
        }
        if ends {
            out.push(done);
        }
    }
    out
}

/// "Apply complete! Resources: 1 imported, 2 added, 0 changed, 1 destroyed."
/// → its counts, behind any log prefix; the three always printed must all be
/// there, an import or a forget is left out.
pub(super) fn apply_complete(line: &str) -> Option<Applied> {
    const START: &str = "Apply complete! Resources: ";
    let rest = &line[line.find(START)? + START.len()..];
    let (mut add, mut change, mut destroy) = (None, None, None);
    for part in rest.trim().split(", ") {
        let (n, what) = part.split_once(' ')?;
        let n: u32 = n.parse().ok()?;
        // "destroyed." ends the line, perhaps with a color code after it.
        match what.split(|c: char| !c.is_ascii_alphabetic()).next() {
            Some("added") => add = Some(n),
            Some("changed") => change = Some(n),
            Some("destroyed") => destroy = Some(n),
            _ => {}
        }
    }
    Some(Applied {
        add: add?,
        change: change?,
        destroy: destroy?,
    })
}

/// What the applies of the plan that ran at `planned_at` did, summed; `None`
/// when fewer projects' ends were read than projects applied (a part out of
/// the comments read): the plan's counts then stand in.
pub(super) fn applied(completed: &[Completed], planned_at: &str, projects: u32) -> Option<Applied> {
    let planned = epoch_secs(planned_at)?;
    let mine: Vec<&Completed> = completed
        .iter()
        .filter(|c| epoch_secs(&c.created_at).is_some_and(|at| at >= planned))
        .collect();
    let ended = mine.iter().fold(0u32, |n, c| n.saturating_add(c.projects));
    (ended > 0 && ended >= projects).then(|| {
        mine.iter()
            .fold(Applied::default(), |sum, c| sum.plus(c.applied))
    })
}

fn section(comments: &[Comment], start: &str, continued: &str) -> Option<Section> {
    let begins = |body: &str| body.trim_start().starts_with(start);
    let continues = |body: &str| {
        let body = body.trim_start();
        body.starts_with(continued) || body.starts_with("Continued from previous comment")
    };
    let (from, cut) = match comments.iter().rposition(|c| begins(c.body)) {
        Some(i) => (i, false),
        // The beginning went out of reach: what is left still counts.
        None => (comments.iter().position(|c| continues(c.body))?, true),
    };
    let parts: Vec<&Comment> = comments[from..]
        .iter()
        .enumerate()
        .take_while(|(i, c)| *i == 0 || continues(c.body))
        .map(|(_, c)| c)
        .collect();
    let first = parts
        .first()
        .filter(|c| crate::github::is_github_url(c.url))?;
    let mut read = Section {
        url: first.url.into(),
        created_at: first.created_at.chars().take(25).collect(),
        projects: Vec::new(),
        cut,
        capped: false,
    };
    let mut groups = 0usize;
    'parts: for comment in parts {
        // Each comment is a document of its own: its fences open and close in it.
        let mut fenced = false;
        // After "**Plan Error**": its block's first "Error: …" line, else its first line.
        let mut error_block = false;
        let mut plain_error = false;
        for line in comment.body.lines() {
            let trimmed = line.trim();
            // A fence is indented 3 spaces at most (CommonMark): one deeper is
            // plan output (a heredoc), and must not end the block.
            let after_spaces = line.trim_start_matches(' ');
            if line.len() - after_spaces.len() <= 3 && after_spaces.starts_with("```") {
                fenced = !fenced;
                if !fenced {
                    error_block = false;
                }
                continue;
            }
            if !fenced {
                if let Some(project) = header(trimmed) {
                    if read.projects.len() < MAX_PROJECTS {
                        read.projects.push(project);
                    } else {
                        read.capped = true;
                    }
                    continue;
                }
                if trimmed.starts_with("### Plan Summary")
                    || trimmed.starts_with("### Apply Summary")
                {
                    break 'parts;
                }
            }
            let words = without_log_prefix(line).trim();
            if words.is_empty() {
                continue;
            }
            if let Some(n) = locked_by(words) {
                current(&mut read.projects).locked_by.get_or_insert(n);
            }
            if words.contains("Objects have changed outside of Terraform") {
                current(&mut read.projects).drift = true;
            }
            if words.starts_with("No changes.") {
                current(&mut read.projects).no_changes = true;
            }
            // Atlantis writes its refusal outside a block: inside, it is output.
            let refusal = (!fenced)
                .then(|| {
                    words
                        .strip_prefix("**Plan Failed**:")
                        .or_else(|| words.strip_prefix("**Apply Failed**:"))
                })
                .flatten();
            if let Some(reason) = refusal {
                let project = current(&mut read.projects);
                if project.error.is_none() {
                    project.error = Some(clip(reason));
                    project.refused = true;
                }
                continue;
            }
            if words.starts_with("**Plan Error**") || words.starts_with("**Apply Error**") {
                error_block = true;
                continue;
            }
            if !fenced && words.starts_with("This plan was not saved because") {
                current(&mut read.projects).unsaved = true;
            }
            if !fenced {
                continue;
            }
            if error_block {
                let project = current(&mut read.projects);
                let text = words.trim_start_matches(['│', '╷', '╵', ' ']);
                if let Some(at) = text.find("Error: ") {
                    if project.error.is_none() || plain_error {
                        project.error = Some(clip(&text[at + "Error: ".len()..]));
                        plain_error = false;
                    }
                } else if project.error.is_none() && !text.is_empty() {
                    project.error = Some(clip(text));
                    plain_error = true;
                }
                continue;
            }
            if let Some((op, address)) = change_line(words) {
                let kind: String = resource_type(address)
                    .chars()
                    .take(MAX_NAME_CHARS)
                    .collect();
                let project = current(&mut read.projects);
                if matches!(op, Op::Destroy | Op::Replace) && DATA.contains(&kind.as_str()) {
                    project.data.insert(kind.clone());
                }
                project.ops[op as usize] = project.ops[op as usize].saturating_add(1);
                let key = (op, kind);
                if !project.changes.contains_key(&key) {
                    let room = if matches!(op, Op::Destroy | Op::Replace) {
                        MAX_DANGER_GROUPS
                    } else {
                        MAX_GROUPS
                    };
                    if groups >= room {
                        read.capped = true;
                        continue;
                    }
                    groups += 1;
                }
                let (count, _) = project
                    .changes
                    .entry(key)
                    .or_insert_with(|| (0, address.chars().take(MAX_NAME_CHARS).collect()));
                *count = count.saturating_add(1);
            }
        }
    }
    Some(read)
}

/// The project lines belong to; one without a name when the comment's
/// beginning was out of reach.
fn current(projects: &mut Vec<Project>) -> &mut Project {
    if projects.is_empty() {
        projects.push(Project::default());
    }
    projects.last_mut().expect("never empty here")
}

/// "Ran Plan for project: `a` dir: `b` workspace: `c`", "### 2. project: `a`
/// dir: `b` …", "Ran Plan for dir: `b` workspace: `c`".
pub(super) fn header(line: &str) -> Option<Project> {
    let rest = line
        .strip_prefix("Ran Plan for ")
        .or_else(|| line.strip_prefix("Ran Apply for "))
        .or_else(|| {
            let rest = line.strip_prefix("### ")?;
            let (n, rest) = rest.split_once(". ")?;
            n.bytes().all(|b| b.is_ascii_digit()).then_some(rest)
        })?;
    let field = |key: &str| -> Option<String> {
        let at = rest.find(&format!("{key}: `"))? + key.len() + 3;
        let end = rest[at..].find('`')? + at;
        Some(rest[at..end].chars().take(MAX_NAME_CHARS).collect())
    };
    let dir = field("dir")?;
    let named = field("project");
    Some(Project {
        name: named.clone().unwrap_or_else(|| dir.clone()),
        workspace: field("workspace").unwrap_or_else(|| "default".into()),
        named: named.is_some(),
        dir,
        ..Project::default()
    })
}

/// Terragrunt prints Terraform's lines behind a log prefix:
/// "16:47:01.511 STDOUT terraform: …".
pub(super) fn without_log_prefix(line: &str) -> &str {
    let Some((head, rest)) = line.split_once(": ") else {
        return line;
    };
    let mut words = head.split(' ');
    let (Some(time), Some(stream), Some(_), None) =
        (words.next(), words.next(), words.next(), words.next())
    else {
        return line;
    };
    let clock = time.len() >= 8 && time.as_bytes()[2] == b':' && time.as_bytes()[5] == b':';
    if clock && (stream == "STDOUT" || stream == "STDERR") {
        rest
    } else {
        line
    }
}

/// "# aws_instance.this[0] will be destroyed" → (Destroy, "aws_instance.this[0]").
pub(super) fn change_line(line: &str) -> Option<(Op, &str)> {
    let rest = line.strip_prefix("# ")?;
    const OPS: [(&str, Op); 7] = [
        (" will be created", Op::Add),
        (" will be destroyed", Op::Destroy),
        (" will be updated in-place", Op::Change),
        (" is tainted, so must be replaced", Op::Replace),
        (" must be replaced", Op::Replace),
        (" will be replaced, as requested", Op::Replace),
        (
            " will be replaced due to changes in replace_triggered_by",
            Op::Replace,
        ),
    ];
    OPS.iter().find_map(|(suffix, op)| {
        let address = rest.strip_suffix(suffix)?;
        (!address.is_empty() && !address.starts_with('(')).then_some((*op, address))
    })
}

/// "module.vpc.module.x[\"a.b]\"].aws_subnet.private[0]" → "aws_subnet".
pub(super) fn resource_type(address: &str) -> &str {
    let mut rest = address;
    loop {
        if let Some(after) = rest.strip_prefix("module.") {
            // A module's name, with its key in brackets (quoted keys may hold
            // dots and brackets), up to the next dot.
            let (mut depth, mut quoted, mut escaped) = (0i32, false, false);
            let mut end = None;
            for (i, c) in after.char_indices() {
                if quoted {
                    if escaped {
                        escaped = false;
                    } else if c == '\\' {
                        escaped = true;
                    } else if c == '"' {
                        quoted = false;
                    }
                    continue;
                }
                match c {
                    '"' => quoted = true,
                    '[' => depth += 1,
                    ']' => depth -= 1,
                    '.' if depth == 0 => {
                        end = Some(i);
                        break;
                    }
                    _ => {}
                }
            }
            match end {
                Some(i) => rest = &after[i + 1..],
                None => return address,
            }
        } else if let Some(after) = rest.strip_prefix("data.") {
            rest = after;
        } else {
            return rest.split('.').next().unwrap_or(rest);
        }
    }
}

/// "…currently locked by an unapplied plan from pull #331…" → 331.
pub(super) fn locked_by(line: &str) -> Option<u64> {
    let at = line.find("locked by")?;
    let rest = &line[at..];
    let hash = rest.find('#')?;
    let digits: String = rest[hash + 1..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok().filter(|n| *n > 0)
}

pub(super) fn clip(text: &str) -> String {
    let clean: String = text
        .trim()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    crate::session::truncate(clean.trim(), MAX_ERROR_CHARS)
}

/// GitHub's "2026-11-25T10:00:00Z" in seconds since 1970; `None` for
/// anything else (days from civil: H. Hinnant's algorithm).
pub(super) fn epoch_secs(time: &str) -> Option<i64> {
    let b = time.as_bytes();
    let shape = b.len() == 20
        && b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':'
        && b[19] == b'Z';
    if !shape {
        return None;
    }
    let num = |from: usize, to: usize| -> Option<i64> {
        let text = time.get(from..to)?;
        text.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| text.parse().ok())?
    };
    let (year, month, day) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hour, minute, second) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second)
}

/// A comment posted at `posted` belongs to the run whose last status came at
/// `run`: Atlantis posts it seconds before; an older run's is minutes away.
pub(super) fn same_run(posted: &str, run: &str) -> bool {
    match (epoch_secs(posted), epoch_secs(run)) {
        (Some(posted), Some(run)) => (-BEFORE_RUN_SECS..=AFTER_RUN_SECS).contains(&(posted - run)),
        _ => false,
    }
}
