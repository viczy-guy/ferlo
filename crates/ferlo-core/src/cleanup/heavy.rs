//! Who weighs on the memory (23/12): the open apps, the agents, and the
//! tools' servers (MCP) their conversations started, the ones alike on one
//! line. The servers of conversations not used for more than a day may be
//! ended: only the servers, never a conversation.

use super::programs::{bundle_of, file_name, name, under, Program};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// Told, at most: the rest is on the memory's page.
pub const TOLD: usize = 3;
/// A conversation not used for this long is old.
const OLD_SECS: u64 = 24 * 60 * 60;
/// Less than this weighs on nobody.
const MIN_BYTES: u64 = 300 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    App,
    /// Claude Code or Codex: its conversations.
    Agent,
    /// Anything else that runs.
    Program,
    /// Tools' servers of old conversations.
    Old,
}

/// What weighs, on one line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Heavy {
    pub kind: Kind,
    pub name: String,
    pub bytes: u64,
    pub count: usize,
    /// The app its conversations were opened in ("Cursor"), of old ones.
    pub from: Option<String>,
    /// Where an app is.
    #[serde(skip)]
    pub bundle: Option<String>,
    #[serde(skip)]
    pub pids: Vec<u32>,
}

/// Claude Code's or Codex's own process: "claude", never the "Claude" app.
fn agent(program: &Program) -> Option<&'static str> {
    let file = file_name(&program.path);
    if file.starts_with("claude") {
        return Some("Claude Code");
    }
    file.starts_with("codex").then_some("Codex")
}

fn app_name(bundle: &str) -> String {
    file_name(bundle).trim_end_matches(".app").to_owned()
}

/// How long the conversation of `pid` was not used, from what Claude Code
/// notes of it (`sessions/<pid>.json`); `None` when it works now, or it is
/// not known.
pub fn idle_secs(json: &str, pid: u32, now_ms: u64) -> Option<u64> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if v["pid"].as_u64()? != u64::from(pid) || v["status"].as_str()? != "idle" {
        return None;
    }
    Some(now_ms.checked_sub(v["updatedAt"].as_u64()?)? / 1_000)
}

/// The ones that take the most, first. `idle`: the conversations' own
/// ([`idle_secs`]); one not there may be in use, and keeps its servers.
pub fn heavy(
    programs: &[Program],
    memory: &HashMap<u32, u64>,
    idle: &HashMap<u32, u64>,
) -> Vec<Heavy> {
    let by_pid: HashMap<u32, &Program> = programs.iter().map(|p| (p.pid, p)).collect();
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for program in programs {
        let under = children.entry(program.parent).or_default();
        under.push(program.pid);
    }
    let bytes = |pid: u32| memory.get(&pid).copied().unwrap_or(0);
    // What started it, itself first.
    let line = |program: &Program| {
        let mut line = vec![program.pid];
        let mut at = program.parent;
        while let Some(up) = by_pid.get(&at).filter(|up| !line.contains(&up.pid)) {
            line.push(up.pid);
            at = up.parent;
        }
        line
    };
    let app_over = |line: &[u32]| {
        let mut up = line.iter().filter_map(|pid| by_pid.get(pid));
        up.find_map(|p| bundle_of(&p.path))
    };
    let mut groups: HashMap<(Kind, String, Option<String>), Heavy> = HashMap::new();
    let mut add = |kind, name: String, from: Option<String>, bundle: Option<&str>, pid| {
        let key = (kind, bundle.unwrap_or(&name).to_owned(), from.clone());
        let group = groups.entry(key).or_insert_with(|| Heavy {
            kind,
            name,
            bytes: 0,
            count: 0,
            from,
            bundle: bundle.map(str::to_owned),
            pids: Vec::new(),
        });
        group.bytes += bytes(pid);
        group.count += 1;
        group.pids.push(pid);
    };
    // A server is a tree ("uv" and the "python" it runs): named and counted once.
    let mut trees: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut in_trees = HashSet::new();
    for program in programs.iter().filter(|p| agent(p).is_none()) {
        let line = line(program);
        let nearest = line.iter().position(|pid| agent(by_pid[pid]).is_some());
        if let Some(at) = nearest {
            in_trees.insert(program.pid);
            trees.entry(line[at - 1]).or_default().push(program.pid);
        }
    }
    let mut counts: HashMap<(Kind, String, Option<String>), usize> = HashMap::new();
    for (top, all) in trees {
        let Some(root) = by_pid.get(&top) else {
            continue;
        };
        let most = all.iter().max_by_key(|&&pid| (bytes(pid), pid));
        let title = most.map_or_else(String::new, |pid| {
            name(&by_pid[pid].args, &by_pid[pid].path)
        });
        // A command of the agent's is its work, whatever its age.
        let command = root.mark.is_some_and(|mark| mark.by.is_some());
        let unused = |pid: u32| idle.get(&pid).is_some_and(|&secs| secs >= OLD_SECS);
        let old = |pid: u32| by_pid.get(&pid).is_some_and(|p| p.age_secs >= OLD_SECS);
        let whole = {
            let mut started = Vec::new();
            under(top, &children, &mut started);
            started.len() == all.len()
        };
        // Said to be one, by what runs it: a helper of Claude Code's own stays.
        let server = all.iter().any(|pid| {
            let args = by_pid[pid].args.to_ascii_lowercase();
            args.contains("mcp") || args.contains("modelcontextprotocol")
        });
        let of_claude = by_pid.get(&root.parent).and_then(|p| agent(p)) == Some("Claude Code");
        let ends = server && of_claude && !command && whole && old(top) && unused(root.parent);
        let (kind, from) = if ends {
            (Kind::Old, app_over(&line(root)).map(app_name))
        } else {
            (Kind::Program, None)
        };
        *counts
            .entry((kind, title.clone(), from.clone()))
            .or_default() += 1;
        for pid in all {
            add(kind, title.clone(), from.clone(), None, pid);
        }
    }
    for program in programs.iter().filter(|p| !in_trees.contains(&p.pid)) {
        if let Some(name) = agent(program) {
            add(Kind::Agent, name.to_owned(), None, None, program.pid);
        } else if let Some(bundle) = app_over(&line(program)) {
            add(Kind::App, app_name(bundle), None, Some(bundle), program.pid);
        } else {
            let title = name(&program.args, &program.path);
            add(Kind::Program, title, None, None, program.pid);
        }
    }
    for (key, count) in counts {
        if let Some(group) = groups.get_mut(&key) {
            group.count = count;
        }
    }
    let mut all: Vec<Heavy> = groups
        .into_values()
        .filter(|one| one.bytes >= MIN_BYTES)
        .collect();
    all.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    all
}

/// The servers that may be ended now: still there, still of old
/// conversations, and among the ones shown.
pub fn to_end(now: &[Heavy], shown: &Heavy) -> Vec<u32> {
    now.iter()
        .filter(|one| {
            one.kind == Kind::Old
                && shown.kind == Kind::Old
                && one.name == shown.name
                && one.from == shown.from
        })
        .flat_map(|one| &one.pids)
        .copied()
        .filter(|pid| shown.pids.contains(pid))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::programs::Mark;
    use super::*;
    use crate::transcripts::Agent;

    const HOUR: u64 = 3600;

    fn program(pid: u32, parent: u32, hours: u64, path: &str, args: &str) -> Program {
        Program {
            pid,
            parent,
            age_secs: hours * HOUR,
            path: path.into(),
            args: args.into(),
            mark: None,
        }
    }

    /// Two conversations in Cursor, one from days ago, each with its server.
    fn mac() -> (Vec<Program>, HashMap<u32, u64>, HashMap<u32, u64>) {
        let cursor = "/Applications/Cursor.app/Contents/MacOS/Cursor";
        let claude = "/Users/a/.cursor/extensions/claude-code/claude";
        let server = "/usr/bin/python3 /Users/a/.cache/uv/bin/aws-mcp --token hunter22";
        let mut all = vec![
            program(10, 1, 200, cursor, cursor),
            program(
                11,
                10,
                200,
                "Cursor Helper (Plugin): host",
                "Cursor Helper (Plugin): host",
            ),
            program(
                50,
                1,
                100,
                "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
                "",
            ),
            program(
                51,
                50,
                100,
                "/Applications/Microsoft Edge.app/Contents/Helpers/Renderer",
                "",
            ),
        ];
        for (first, hours) in [(20, 90), (30, 2), (40, 80)] {
            all.push(program(first, 11, hours, claude, claude));
            all.push(program(
                first + 1,
                first,
                hours,
                "/opt/bin/uv",
                "/opt/bin/uv tool run aws-mcp",
            ));
            all.push(program(
                first + 2,
                first + 1,
                hours,
                "/usr/bin/python3",
                server,
            ));
        }
        let gb = 1 << 30;
        let memory = all
            .iter()
            .map(|p| (p.pid, if p.path.ends_with("uv") { gb / 64 } else { gb }))
            .collect();
        let idle = [(20, 90), (30, 2), (40, 80)].map(|(pid, hours)| (pid, hours * HOUR));
        (all, memory, idle.into())
    }

    #[test]
    fn an_old_conversation_still_used_or_not_known_keeps_its_servers() {
        let (programs, memory, mut idle) = mac();
        idle.insert(20, HOUR);
        idle.remove(&40);
        let all = heavy(&programs, &memory, &idle);
        assert!(all.iter().all(|one| one.kind != Kind::Old));
        let noted = |status: &str| format!(r#"{{"pid":20,"status":"{status}","updatedAt":5000}}"#);
        assert_eq!(idle_secs(&noted("idle"), 20, 65_000), Some(60));
        assert_eq!(idle_secs(&noted("busy"), 20, 65_000), None);
        assert_eq!(idle_secs(&noted("idle"), 21, 65_000), None, "another's");
        assert_eq!(idle_secs("{", 20, 65_000), None);

        let (mut programs, memory, idle) = mac();
        for one in &mut programs {
            one.args = one.args.replace("aws-mcp", "helper");
        }
        let all = heavy(&programs, &memory, &idle);
        assert!(all.iter().all(|one| one.kind != Kind::Old), "not a server");
        let (mut programs, memory, idle) = mac();
        for one in &mut programs {
            one.path = one.path.replace("claude-code/claude", "codex");
        }
        let all = heavy(&programs, &memory, &idle);
        assert!(all.iter().all(|one| one.kind != Kind::Old), "Codex's");
    }

    #[test]
    fn the_servers_of_old_conversations_are_one_line_and_today_s_another() {
        let (programs, memory, idle) = mac();
        let all = heavy(&programs, &memory, &idle);
        let find = |kind, name: &str| all.iter().find(|h| h.kind == kind && h.name == name);
        let old = find(Kind::Old, "aws-mcp").unwrap();
        assert_eq!((old.count, old.from.as_deref()), (2, Some("Cursor")));
        let mut pids = old.pids.clone();
        pids.sort_unstable();
        assert_eq!(pids, [21, 22, 41, 42], "never a conversation nor today's");
        assert_eq!(find(Kind::Program, "aws-mcp").unwrap().count, 1);
        assert_eq!(find(Kind::Agent, "Claude Code").unwrap().count, 3);
        let edge = find(Kind::App, "Microsoft Edge").unwrap();
        assert_eq!((edge.count, edge.bytes), (2, 2 << 30));
        assert_eq!(find(Kind::App, "Cursor").unwrap().count, 2);
        assert!(all.windows(2).all(|two| two[0].bytes >= two[1].bytes));
        assert!(!format!("{all:?}").contains("hunter22"), "no arguments");
    }

    #[test]
    fn a_command_of_an_old_conversation_is_never_ended_with_its_servers() {
        let (mut programs, memory, idle) = mac();
        for program in programs.iter_mut().filter(|p| p.pid == 21) {
            program.mark = Some(Mark {
                agent: Agent::Claude,
                by: Some(20),
            });
        }
        let all = heavy(&programs, &memory, &idle);
        let old = all.iter().find(|one| one.kind == Kind::Old).unwrap();
        assert!(!old.pids.contains(&21) && old.pids.contains(&41));
    }

    #[test]
    fn only_what_was_shown_and_is_still_old_is_ended() {
        let (mut programs, memory, idle) = mac();
        let shown = heavy(&programs, &memory, &idle);
        let shown = shown.iter().find(|one| one.kind == Kind::Old).unwrap();
        // Conversation 40 went, and another one took its server's number.
        programs.retain(|p| p.pid != 41 && p.pid != 42);
        programs.push(program(
            41,
            30,
            1,
            "/opt/bin/uv",
            "/opt/bin/uv tool run aws-mcp",
        ));
        let mut pids = to_end(&heavy(&programs, &memory, &idle), shown);
        pids.sort_unstable();
        assert_eq!(pids, [21, 22]);
    }
}
