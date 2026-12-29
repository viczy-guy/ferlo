//! A plan whole (#324), out of Atlantis's comments: each project's
//! resources field by field, its outputs, its warnings, and the text it was
//! read from. What is not understood is said (`odd`) and stays in the text.

use super::fields::{fields, signed, values, Nest};
use super::*;
use crate::notes::secrets::{hidden, mask};

/// Comments read, by GitHub's own id for the pull request. A long plan is
/// tens of them, 65,000 characters each.
pub const SHEETS_QUERY: &str = "query($id: ID!) { node(id: $id) { ... on PullRequest { comments(last: 60) { nodes { body url createdAt author { login } } } } } }";

/// Of a project's text: the lines that say something, and the ones of its preparation.
const MAX_LINES: usize = 6_000;
const MAX_NOISE: usize = 1_000;
pub(super) const MAX_LINE_CHARS: usize = 2_000;
const MAX_RESOURCES: usize = 1_000;
pub(super) const MAX_FIELDS: usize = 300;
pub(super) const MAX_VALUE_CHARS: usize = 4_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Sheets {
    /// The plan's comment on GitHub.
    pub url: String,
    pub at: String,
    /// Its beginning was out of the comments read.
    pub cut: bool,
    /// It is the plan its statuses tell of; else an older one's.
    pub current: bool,
    pub projects: Vec<Sheet>,
}

/// One project of the plan.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Sheet {
    /// Atlantis's id for it, as [`Run::name`].
    pub id: String,
    pub label: String,
    pub env: Option<String>,
    pub production: bool,
    #[serde(flatten)]
    pub told: Told,
    pub resources: Vec<Resource>,
    /// What changes in what it hands out.
    pub outputs: Vec<Field>,
    pub no_changes: bool,
    /// Its last apply after this plan.
    pub applied: Option<Applying>,
}

/// What a plan or an apply says beside its changes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Told {
    pub failed: bool,
    /// Atlantis's own words for not running it.
    pub refused: Option<String>,
    pub notices: Vec<Notice>,
    /// Something of it was not understood: it is in `text`.
    pub odd: bool,
    /// What it wrote, credentials covered, without its preparation; that; and
    /// the lines left out of both for size.
    pub text: String,
    pub noise: String,
    pub more: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Applying {
    pub at: String,
    #[serde(flatten)]
    pub told: Told,
    /// What it hands out now.
    pub outputs: Vec<Field>,
}

/// A box of Terraform's, or Terragrunt's errors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notice {
    pub error: bool,
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Act {
    Add,
    Change,
    Replace,
    Destroy,
    Read,
    Move,
    Forget,
    Import,
    /// Changed outside of Terraform.
    Drift,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Resource {
    pub op: Act,
    pub address: String,
    pub kind: String,
    /// "(because … is not in configuration)", "(moved from …)".
    pub why: Option<String>,
    pub fields: Vec<Field>,
    /// Fields known only once applied.
    pub later: Vec<String>,
    /// Fields and blocks that stay as they are.
    pub same: u32,
    /// More of it in the text only.
    pub cut: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Field {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<Shown>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<Shown>,
    /// It is why the resource is replaced.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub forces: bool,
    /// Instead of the two: lines in and out, "+", "-" or " " first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub diff: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Shown {
    Text(String),
    /// It looks like a credential: covered until the user asks.
    Covered(String),
    Later,
    /// Terraform's own "(sensitive value)".
    Hidden,
}

/// A project's part of the comments, as its lines came.
struct Raw {
    head: Project,
    at: String,
    failed: bool,
    refused: Option<String>,
    lines: Vec<String>,
}

/// The answer to [`SHEETS_QUERY`]: the comments of the account that wrote
/// the plan's status only, as [`crate::notices::parse_plans`].
pub fn read_sheets(json: &str, plan: &Plan) -> Option<Option<Sheets>> {
    let v: Value = serde_json::from_str(json).ok()?;
    let nodes = v.pointer("/data/node/comments/nodes")?.as_array()?;
    let comments: Vec<Comment> = nodes
        .iter()
        .filter(|c| {
            let by = c["author"]["login"].as_str();
            !plan.author.is_empty() && by.is_some_and(|by| by.eq_ignore_ascii_case(&plan.author))
        })
        .filter_map(|c| {
            Some(Comment {
                body: c["body"].as_str()?,
                url: c["url"].as_str().unwrap_or(""),
                created_at: c["createdAt"].as_str().unwrap_or(""),
            })
        })
        .collect();
    Some(sheets(&comments, plan))
}

/// The latest plan of `comments` (oldest first) and what was applied of it.
/// shortcut: a project planned alone (`-p`) after the others leaves them out;
/// read the plans before it too, once their commit can be told.
pub fn sheets(comments: &[Comment], plan: &Plan) -> Option<Sheets> {
    let (from, cut) = match comments
        .iter()
        .rposition(|c| begins(c.body, "Ran Plan for"))
    {
        Some(at) => (at, false),
        None => (
            comments
                .iter()
                .position(|c| begins(c.body, "Continued plan output"))?,
            true,
        ),
    };
    let first = Some(&comments[from]).filter(|c| crate::github::is_github_url(c.url))?;
    let mut projects: Vec<Sheet> = gather(&comments[from..], "plan", cut)
        .into_iter()
        .map(|raw| planned(raw, cut))
        .collect();
    for raw in gather(&comments[from..], "apply", false) {
        let head = sheet_of(&raw.head);
        let read = read(&raw, true);
        let applied = Applying {
            at: raw.at,
            told: read.told,
            outputs: read.outputs,
        };
        match projects.iter().position(|p| p.id == head.id) {
            Some(at) => projects[at].applied = Some(applied),
            None if projects.len() < MAX_PROJECTS => projects.push(Sheet {
                applied: Some(applied),
                ..head
            }),
            None => {}
        }
    }
    Some(Sheets {
        url: first.url.into(),
        at: first.created_at.chars().take(25).collect(),
        cut,
        current: same_run(first.created_at, &plan.planned_at),
        projects,
    })
}

fn begins(body: &str, words: &str) -> bool {
    body.trim_start().starts_with(words)
}

fn sheet_of(head: &Project) -> Sheet {
    let env = environment(&head.dir).or_else(|| environment(&head.name));
    Sheet {
        id: head.id(),
        label: project_label(head),
        production: env.is_some_and(is_production),
        env: env.map(str::to_owned),
        ..Sheet::default()
    }
}

/// The lines of each project in the "plan" or "apply" comments. A text too
/// long for a comment goes on in the next one, cut anywhere: its two halves
/// are one line again. `inside`: the first one only goes on.
fn gather(comments: &[Comment], ask: &str, inside: bool) -> Vec<Raw> {
    let start = if ask == "plan" {
        "Ran Plan for"
    } else {
        "Ran Apply for"
    };
    let goes_on = format!("Continued {ask} output");
    let mut all: Vec<Raw> = Vec::new();
    let mut mine = inside;
    for comment in comments {
        let first = begins(comment.body, start);
        let next = begins(comment.body, &goes_on)
            || (mine && begins(comment.body, "Continued from previous comment"));
        mine = first || next;
        if !mine {
            // One plan only: what comes after another comment is another one's.
            if ask == "plan" {
                break;
            }
            continue;
        }
        let mut glue = next && !all.is_empty();
        let mut fenced = false;
        for line in comment.body.lines() {
            let after = line.trim_start_matches(' ');
            if line.len() - after.len() <= 3 && after.starts_with("```") {
                // "```diff" only ever opens.
                fenced = after.trim_end().len() > 3 || !fenced;
                continue;
            }
            // Of a text cut between two blocks, the fences open where they close.
            if line.starts_with("### ") || !fenced {
                if let Some(head) = header(line.trim()) {
                    if all.len() >= MAX_PROJECTS {
                        return all;
                    }
                    all.push(Raw {
                        head,
                        at: comment.created_at.chars().take(25).collect(),
                        failed: false,
                        refused: None,
                        lines: Vec::new(),
                    });
                    (fenced, glue) = (false, false);
                    continue;
                }
            }
            if all.is_empty() && fenced {
                // Its beginning is out of reach.
                all.push(Raw {
                    head: Project::default(),
                    at: comment.created_at.chars().take(25).collect(),
                    failed: false,
                    refused: None,
                    lines: Vec::new(),
                });
            }
            let Some(now) = all.last_mut() else { continue };
            if fenced {
                match now.lines.last_mut().filter(|_| glue) {
                    Some(last) => last.push_str(line),
                    None => now.lines.push(line.to_owned()),
                }
                glue = false;
                continue;
            }
            let words = line.trim();
            if words.starts_with("### Plan Summary") || words.starts_with("### Apply Summary") {
                break;
            }
            let refused = ["**Plan Failed**:", "**Apply Failed**:"]
                .iter()
                .find_map(|w| words.strip_prefix(w));
            if let Some(why) = refused {
                now.failed = true;
                now.refused = Some(clip(why));
            } else if words.starts_with("**Plan Error**") || words.starts_with("**Apply Error**") {
                now.failed = true;
            }
        }
    }
    all
}

#[derive(Clone, Copy, PartialEq)]
enum From {
    /// Terraform, behind Terragrunt's prefix or not.
    Tool,
    /// Terragrunt itself, and whether it is an error.
    Runner { error: bool },
}

/// "16:47:01.511 STDOUT [unit] terraform: words" → Terraform's, "words".
fn source(line: &str) -> (From, &str) {
    let none = (From::Tool, line);
    let Some((time, rest)) = line.split_once(' ') else {
        return none;
    };
    let b = time.as_bytes();
    let clock = b.len() >= 8 && b[2] == b':' && b[5] == b':' && b[0].is_ascii_digit();
    if !clock {
        return none;
    }
    let (level, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    match level {
        "STDOUT" | "STDERR" => {}
        "ERROR" => return (From::Runner { error: true }, rest.trim_start()),
        "INFO" | "WARN" | "DEBUG" | "TRACE" => {
            return (From::Runner { error: false }, rest.trim_start())
        }
        _ => return none,
    }
    let after_unit = rest
        .strip_prefix('[')
        .and_then(|r| r.split_once("] "))
        .map_or(rest, |(_, r)| r);
    let (tool, words) = after_unit.split_once(':').unwrap_or(("", after_unit));
    let named = ["terraform", "tofu"].iter().any(|name| {
        tool.strip_prefix(name)
            .is_some_and(|v| v.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
    });
    if named {
        (From::Tool, words.strip_prefix(' ').unwrap_or(words))
    } else {
        (From::Tool, after_unit)
    }
}

/// What Terraform writes while it gets ready, and its legend.
fn prepares(words: &str) -> bool {
    const STARTS: [&str; 30] = [
        "Initializing",
        "Installing ",
        "- Install",
        "- Finding ",
        "- Reusing ",
        "- Using ",
        "- Downloading ",
        "Downloading ",
        "Upgrading modules",
        "Acquiring state lock",
        "Releasing state lock",
        "Terraform has been successfully initialized",
        "OpenTofu has been successfully initialized",
        "Terraform has created a lock file",
        "OpenTofu has created a lock file",
        "Terraform has made some changes to the provider",
        "Partner and community providers",
        "If you'd like to know more",
        "https://developer.hashicorp.com/terraform/cli/plugins",
        "You may now begin working",
        "any changes that are required",
        "should now work",
        "If you ever set or change",
        "rerun this command",
        "commands will detect it",
        "selections it made above",
        "so that Terraform can guarantee",
        "Terraform used the selected providers",
        "OpenTofu used the selected providers",
        "plan. Resource actions are indicated",
    ];
    const INSIDE: [&str; 5] = [
        ": Refreshing state...",
        ": Reading...",
        ": Still reading...",
        ": Read complete after",
        "Resource actions are indicated with the following symbols",
    ];
    STARTS.iter().any(|s| words.starts_with(s)) || INSIDE.iter().any(|s| words.contains(s))
}

struct Known {
    told: Told,
    resources: Vec<Resource>,
    outputs: Vec<Field>,
    no_changes: bool,
}

fn planned(raw: Raw, cut: bool) -> Sheet {
    let mut read = read(&raw, false);
    // The head of a cut one's first project is gone, with what it said.
    let nothing = read.resources.is_empty()
        && read.outputs.is_empty()
        && !read.no_changes
        && !read.told.failed
        && read.told.notices.is_empty();
    read.told.odd |= nothing && !(cut && raw.head.dir.is_empty());
    Sheet {
        told: read.told,
        resources: read.resources,
        outputs: read.outputs,
        no_changes: read.no_changes,
        ..sheet_of(&raw.head)
    }
}

/// One project's text, understood. `applied`: an apply's, whose outputs are
/// values and whose resources are the plan's again.
fn read(raw: &Raw, applied: bool) -> Known {
    let lines: Vec<(From, &str)> = raw.lines.iter().map(|l| source(l)).collect();
    let mut out = Known {
        told: Told {
            failed: raw.failed,
            refused: raw.refused.clone(),
            ..Told::default()
        },
        resources: Vec::new(),
        outputs: Vec::new(),
        no_changes: false,
    };
    // As its "Plan:" lines say: created, changed, destroyed.
    let mut tally: Option<[u64; 3]> = None;
    let mut at = 0;
    while let Some(&(from, line)) = lines.get(at) {
        let words = line.trim();
        if from == (From::Runner { error: true }) && !words.is_empty() {
            let end = until(&lines, at, |(f, _)| *f != From::Runner { error: true });
            notice(&mut out.told, true, lines[at..end].iter().map(|(_, l)| *l));
            at = end;
            continue;
        }
        if words.starts_with('╷') {
            let end = until(&lines, at, |(_, l)| l.trim().starts_with('╵'));
            let inside = lines[at + 1..end.max(at + 1).min(lines.len())]
                .iter()
                .filter(|(f, _)| *f == From::Tool)
                .map(|(_, l)| {
                    let l = l.trim_start().trim_start_matches('│');
                    l.strip_prefix(' ').unwrap_or(l)
                });
            let inside: Vec<&str> = inside.collect();
            let error = inside.iter().any(|l| l.trim().starts_with("Error:"));
            notice(&mut out.told, error, inside.into_iter());
            at = end + 1;
            continue;
        }
        if let Some((op, address)) = line.strip_prefix("  # ").and_then(|_| act(words)) {
            let (one, end, whole) = resource(&lines, at, op, address);
            out.told.odd |= !whole;
            if out.resources.len() < MAX_RESOURCES {
                out.resources.push(one);
            } else {
                out.told.odd = true;
            }
            at = end;
            continue;
        }
        if words == "Changes to Outputs:" {
            let (body, end) = paragraph(&lines, at + 1);
            let read = fields(&body, true);
            out.told.odd |= read.cut;
            out.outputs.extend(read.fields);
            at = end;
            continue;
        }
        if applied && words == "Outputs:" {
            let from = until(&lines, at + 1, |(_, l)| !l.trim().is_empty());
            let (body, end) = paragraph(&lines, from);
            out.outputs.extend(values(&body));
            at = end;
            continue;
        }
        if words.starts_with("No changes.") {
            out.no_changes = true;
        }
        if let Some(counts) = words.strip_prefix("Plan: ") {
            let [add, change, destroy] = tally.get_or_insert_default();
            for part in counts.split(", ") {
                let mut part = part.split(' ');
                let n = part.next().and_then(|n| n.parse().ok()).unwrap_or(0u64);
                match part.nth(1).map(|w| w.trim_end_matches('.')) {
                    Some("add") => *add += n,
                    Some("change") => *change += n,
                    Some("destroy") => *destroy += n,
                    _ => {}
                }
            }
        }
        at += 1;
    }
    if !applied {
        let count = |op: Act| out.resources.iter().filter(|r| r.op == op).count() as u64;
        let twice = count(Act::Replace);
        let read = [
            count(Act::Add) + twice,
            count(Act::Change),
            count(Act::Destroy) + twice,
        ];
        out.told.odd |= tally.map_or(read != [0; 3] && !raw.failed, |said| said != read);
    }
    write(&mut out.told, raw, &lines);
    out
}

/// The first of `lines` from `at` that `ends` it, else their end.
fn until<'a>(
    lines: &[(From, &'a str)],
    at: usize,
    ends: impl Fn(&(From, &'a str)) -> bool,
) -> usize {
    lines[at.min(lines.len())..]
        .iter()
        .position(ends)
        .map_or(lines.len(), |n| at + n)
}

fn notice<'a>(told: &mut Told, error: bool, lines: impl Iterator<Item = &'a str>) {
    let lines: Vec<&str> = lines.map(str::trim_end).collect();
    let text = lines.join("\n");
    let text = text.trim_matches('\n');
    let title = lines
        .iter()
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .unwrap_or_default();
    let title = title
        .strip_prefix("Warning: ")
        .or_else(|| title.strip_prefix("Error: "))
        .unwrap_or(title);
    let one = Notice {
        error,
        title: mask(&clip(title)),
        text: mask(&crate::session::truncate(text, MAX_VALUE_CHARS)),
    };
    // Terraform says the same one for each resource of a kind.
    if !text.is_empty() && !told.notices.contains(&one) && told.notices.len() < MAX_FIELDS {
        told.notices.push(one);
    }
    told.notices.sort_by_key(|n| !n.error);
}

/// Its text as it came, credentials covered, its preparation apart.
fn write(told: &mut Told, raw: &Raw, lines: &[(From, &str)]) {
    let covered = hidden(raw.lines.iter().map(String::as_str));
    let (mut text, mut noise) = (Vec::new(), Vec::new());
    for ((whole, ranges), (from, words)) in raw.lines.iter().zip(covered).zip(lines) {
        let line = if ranges.is_empty() {
            whole.clone()
        } else {
            let mut out = String::new();
            let mut at = 0;
            for (start, end) in ranges {
                out.push_str(&whole[at..start]);
                out.push_str(crate::notes::secrets::MASK);
                at = end;
            }
            out + &whole[at..]
        };
        // Terraform's own line, without the prefix that repeats on each.
        let line = if *from == From::Tool {
            source(&line).1.to_owned()
        } else {
            line
        };
        let line: String = line
            .chars()
            .filter(|c| *c == '\t' || (!c.is_control() && !crate::analysis::is_unseen(*c)))
            .take(MAX_LINE_CHARS)
            .collect();
        let quiet = *from == (From::Runner { error: false }) || prepares(words.trim());
        if quiet && noise.len() < MAX_NOISE {
            noise.push(line);
        } else if !quiet && text.len() < MAX_LINES {
            // The blanks its preparation leaves behind.
            if !(line.trim().is_empty() && text.last().is_none_or(|l: &String| l.trim().is_empty()))
            {
                text.push(line);
            }
        } else {
            told.more += 1;
        }
    }
    told.text = text.join("\n").trim_end().to_owned();
    told.noise = noise.join("\n");
}

/// "# aws_x.y will be created" → what happens, and to what.
fn act(words: &str) -> Option<(Act, &str)> {
    if let Some((op, address)) = change_line(words) {
        let op = match op {
            Op::Add => Act::Add,
            Op::Change => Act::Change,
            Op::Replace => Act::Replace,
            Op::Destroy => Act::Destroy,
        };
        return Some((op, address));
    }
    let rest = words.strip_prefix("# ")?;
    if let Some((_, to)) = rest.split_once(" has moved to ") {
        return Some((Act::Move, to));
    }
    const ENDS: [(&str, Act); 8] = [
        (" will be read during apply", Act::Read),
        (
            " will no longer be managed by Terraform, but will not be destroyed",
            Act::Forget,
        ),
        (
            " will no longer be managed by OpenTofu, but will not be destroyed",
            Act::Forget,
        ),
        (
            " will be removed from the OpenTofu state but will not be destroyed",
            Act::Forget,
        ),
        (" will be imported", Act::Import),
        (" has changed", Act::Drift),
        (" has been changed", Act::Drift),
        (" has been deleted", Act::Drift),
    ];
    ENDS.iter()
        .find_map(|(end, op)| Some((*op, rest.strip_suffix(end)?)))
        .filter(|(_, address)| !address.is_empty() && !address.contains(' '))
}

/// The resource told at `at`: it, where the next words are, and whether it
/// was read whole.
fn resource(lines: &[(From, &str)], at: usize, op: Act, address: &str) -> (Resource, usize, bool) {
    let mut one = Resource {
        op,
        address: address.chars().take(MAX_NAME_CHARS).collect(),
        kind: resource_type(address)
            .chars()
            .take(MAX_NAME_CHARS)
            .collect(),
        why: None,
        fields: Vec::new(),
        later: Vec::new(),
        same: 0,
        cut: false,
    };
    let mut at = at + 1;
    while let Some(why) = lines
        .get(at)
        .and_then(|(_, l)| l.trim().strip_prefix("# ("))
    {
        one.why
            .get_or_insert_with(|| clip(why.trim_end().trim_end_matches(')')));
        at += 1;
    }
    let Some((_, first)) = lines.get(at) else {
        return (one, at, true);
    };
    let (_, name) = signed(first.trim());
    if !(name.starts_with("resource \"") || name.starts_with("data \"")) {
        return (one, at, true);
    }
    let mut body = Vec::new();
    let mut nest = Nest::default();
    nest.take(name);
    at += 1;
    while nest.depth > 0 {
        let Some((_, line)) = lines.get(at) else {
            return (one, at, false);
        };
        // The next one begins: this one's end was not where it should be.
        if nest.end.is_none() && line.starts_with("  # ") && act(line.trim()).is_some() {
            return (one, at, false);
        }
        nest.take(line.trim());
        if nest.depth > 0 {
            body.push(*line);
        }
        at += 1;
    }
    let read = fields(&body, false);
    (one.fields, one.later, one.same, one.cut) = (read.fields, read.later, read.same, read.cut);
    (one, at, true)
}

/// The lines from `at` to the first one outside of a block that is empty,
/// or begins a box or Terragrunt's own words.
fn paragraph<'a>(lines: &[(From, &'a str)], at: usize) -> (Vec<&'a str>, usize) {
    let mut nest = Nest::default();
    let end = lines[at.min(lines.len())..]
        .iter()
        .position(|(from, line)| {
            let other = line.trim().is_empty() || line.starts_with('╷') || *from != From::Tool;
            if nest.depth == 0 && other {
                return true;
            }
            nest.take(line.trim());
            false
        })
        .map_or(lines.len(), |n| at + n);
    (
        lines[at.min(end)..end].iter().map(|(_, l)| *l).collect(),
        end,
    )
}
