//! Atlantis's comments of one plan or apply, by project (#324).

use super::cover::{cover, start};
use super::sheet::MAX_VALUE_CHARS;
use super::*;

/// A project's part of the comments, as its lines came.
pub(super) struct Raw {
    pub(super) head: Project,
    pub(super) at: String,
    pub(super) failed: bool,
    pub(super) refused: Option<String>,
    pub(super) lines: Vec<String>,
}

pub(super) fn begins(body: &str, words: &str) -> bool {
    body.trim_start().starts_with(words)
}

/// The lines of each project in the "plan" or "apply" comments, and how many
/// projects they say there are and are not here. `inside`: the first comment
/// only goes on.
pub(super) fn gather(comments: &[Comment], ask: &str, inside: bool) -> (Vec<Raw>, usize) {
    let mut all = Vec::new();
    let mut left = 0;
    for (at, text) in joined(comments, ask, inside) {
        left += split(&text, &at, inside, &mut all);
    }
    (all, left)
}

/// The texts as Atlantis wrote them: one too long for a comment goes on in
/// the next one, cut anywhere.
fn joined(comments: &[Comment], ask: &str, inside: bool) -> Vec<(String, String)> {
    let first = if ask == "plan" {
        "Ran Plan for"
    } else {
        "Ran Apply for"
    };
    let goes_on = format!("Continued {ask} output");
    let mut all: Vec<(String, String)> = Vec::new();
    let mut mine = inside;
    for comment in comments {
        let next = begins(comment.body, &goes_on)
            || (mine && begins(comment.body, "Continued from previous comment"));
        mine = next || begins(comment.body, first);
        match all.last_mut() {
            Some((_, whole)) if next => join(whole, comment.body),
            _ if mine && (!next || inside) => all.push((
                comment.created_at.chars().take(25).collect(),
                comment.body.to_owned(),
            )),
            // One plan only: what comes after another comment is another one's.
            _ if ask == "plan" => break,
            _ => {}
        }
    }
    all
}

/// Without what Atlantis closes one comment with, and opens the next one.
fn join(whole: &mut String, next: &str) {
    const SAID: &str = "**Warning**: Output length greater than max comment size.";
    let end = whole.trim_end();
    let said = end
        .rfind(SAID)
        .filter(|_| end.ends_with("Continued in next comment."));
    match said.map(|at| whole[..at].rfind("\n```").unwrap_or(at)) {
        Some(at) => whole.truncate(at),
        None => whole.push('\n'),
    }
    let text = next
        .split_once("```diff\n")
        .or_else(|| next.split_once("```\n"))
        .or_else(|| next.split_once('\n'));
    whole.push_str(text.map_or("", |(_, text)| text));
}

/// Puts each project of `text` in `all`: how many it leaves out.
fn split(text: &str, at: &str, inside: bool, all: &mut Vec<Raw>) -> usize {
    let raw = |head: Project| Raw {
        head,
        at: at.to_owned(),
        failed: false,
        refused: None,
        lines: Vec::new(),
    };
    // "Ran Plan for 6 projects:".
    let said: usize = text
        .split_whitespace()
        .nth(3)
        .filter(|_| !inside)
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let (had, mut over, mut whole, mut fenced) = (all.len(), 0, false, false);
    for line in text.lines() {
        let line: String = line
            .chars()
            .filter(|c| *c == '\t' || (!c.is_control() && !crate::analysis::is_unseen(*c)))
            .collect();
        let after = line.trim_start_matches(' ');
        if line.len() - after.len() <= 3 && after.starts_with("```") {
            // "```diff" only ever opens.
            fenced = after.trim_end().len() > 3 || !fenced;
            continue;
        }
        // Of a text without its beginning, the fences may open where they close.
        if !fenced || (inside && line.starts_with("### ")) {
            if let Some(head) = header(line.trim()) {
                if all.len() < MAX_PROJECTS {
                    all.push(raw(head));
                } else {
                    over += 1;
                }
                fenced = false;
                continue;
            }
        }
        if over > 0 {
            continue;
        }
        if all.len() == had && fenced && all.len() < MAX_PROJECTS {
            // Its beginning is out of reach.
            all.push(raw(Project::default()));
        }
        let Some(now) = all.get_mut(had..).and_then(<[Raw]>::last_mut) else {
            continue;
        };
        if fenced {
            now.lines.push(line);
            continue;
        }
        let words = line.trim();
        if words.starts_with("### Plan Summary") || words.starts_with("### Apply Summary") {
            whole = true;
            break;
        }
        let refused = ["**Plan Failed**:", "**Apply Failed**:"]
            .iter()
            .find_map(|w| words.strip_prefix(w));
        if let Some(why) = refused {
            now.failed = true;
            now.refused = Some(clip(&cover(start(why, 2 * MAX_VALUE_CHARS))));
        } else if words.starts_with("**Plan Error**") || words.starts_with("**Apply Error**") {
            now.failed = true;
        }
    }
    // Read to its end, one not there is one Atlantis was told not to write.
    if whole {
        over
    } else {
        over.max(said.saturating_sub(all.len() - had))
    }
}
