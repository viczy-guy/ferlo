//! A change the bot asks for, read whole: what its card cannot show is
//! refused, so nothing you did not see goes to Jira. The kinds Ferlo knows
//! get a card of their own; any other operation (23/12) a card with its
//! name and every input it sends.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::seen::Seen;
use crate::notes::secrets;

/// A text your card shows whole, in characters.
const MAX_TEXT: usize = 8_000;
const MAX_ROWS: usize = 12;
/// How deep an operation's inputs are shown apart; deeper, as JSON.
const MAX_DEPTH: usize = 6;
/// An operation's name, in characters.
const MAX_NAME: usize = 120;
/// An operation's value its card shows whole, in characters.
const MAX_VALUE: usize = 20_000;
/// Words of an operation that may lose something for good: its card is red.
const LOSES: [&str; 26] = [
    "delete",
    "remove",
    "archive",
    "purge",
    "trash",
    "destroy",
    "erase",
    "revoke",
    "deactivate",
    "disable",
    "uninstall",
    "drop",
    "clear",
    "close",
    "reset",
    "wipe",
    "unlink",
    "discard",
    "cancel",
    "terminate",
    "truncate",
    "overwrite",
    "replace",
    "merge",
    "expire",
    "kill",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Comment,
    Move,
    Edit,
    Create,
    /// Any other operation: its name is the key, its inputs the rows.
    Other,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Self::Comment => "comment",
            Self::Move => "move",
            Self::Edit => "edit",
            Self::Create => "create",
            Self::Other => "operation",
        }
    }
}

/// A field, as it is (when it was read) and as it would be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    /// As Jira names it; empty for where the card stands.
    pub name: String,
    pub before: Option<String>,
    /// Empty: cleared.
    pub after: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    #[serde(skip)]
    pub(super) tool: String,
    /// What goes to Jira, exactly.
    #[serde(skip)]
    pub(super) input: Value,
    /// Its call, once made.
    #[serde(skip)]
    pub(super) call: Option<String>,
    pub kind: Kind,
    /// The site it goes to, and only there.
    pub site: Option<String>,
    /// The card, or the project of a new one.
    pub key: String,
    /// The card's name, when it was read; a new one's.
    pub title: String,
    pub url: Option<String>,
    /// The comment, or a new card's description.
    pub text: Option<String>,
    pub rows: Vec<Row>,
    /// It deletes, removes or archives (A1, 23/12): its card is red.
    pub destructive: bool,
    /// Whether it went through; `None` until it answers.
    pub made: Option<bool>,
    /// From the panel (20/12): the card or page it changes and how it was
    /// when you saw it; it goes only while it still is.
    #[serde(skip)]
    pub(super) base: Option<(String, Option<String>)>,
    /// From the panel, with the newer connector's tools (22/12).
    #[serde(skip)]
    pub(super) newer: bool,
    /// The newer connector's text of it as you saw it: it goes only while
    /// what is there, read just before, is the same.
    #[serde(skip)]
    pub(super) was: Option<String>,
}

impl Change {
    pub(super) fn same(&self, other: &Change) -> bool {
        self.tool == other.tool && self.input == other.input
    }

    /// The same tool on the same card: it is this one it means. Any other
    /// operation only when asked again exactly as allowed: two on one card
    /// are never taken for each other.
    pub(super) fn asked_by(&self, tool: &str, input: &Value) -> bool {
        if self.kind == Kind::Other {
            return self.tool == tool && self.input == *input;
        }
        let key = |v: &Value| {
            v["issueIdOrKey"]
                .as_str()
                .or(v["projectKey"].as_str())
                .or(v["pageId"].as_str())
                .or(v["contentId"].as_str())
                .map(str::to_owned)
        };
        self.tool == tool && key(&self.input) == key(input)
    }

    /// The card or page of the panel it changes.
    pub fn doc(&self) -> Option<&str> {
        self.base.as_ref().map(|(id, _)| id.as_str())
    }

    /// The comment as you left it; `None` when it cannot go.
    pub(super) fn rewrite(&mut self, text: &str) -> Option<()> {
        let text = text.trim();
        if self.kind != Kind::Comment || text.is_empty() || !showable(text) {
            return None;
        }
        self.input["commentBody"] = json!(text);
        self.text = Some(text.to_owned());
        Some(())
    }
}

/// "PROJ-12".
pub fn is_key(text: &str) -> bool {
    text.len() <= 60
        && text.split_once('-').is_some_and(|(project, number)| {
            is_project(project) && !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
        })
}

fn is_project(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_uppercase())
        && text
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

/// Short enough to be read, and [`straight`].
fn showable(text: &str) -> bool {
    text.chars().count() <= MAX_TEXT && straight(text)
}

/// With nothing that makes it read another way than it is (the marks that
/// turn the direction of a text).
fn straight(text: &str) -> bool {
    !text
        .chars()
        .any(|c| matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'))
}

/// A field's value as it goes: its name only when it is all there is, for
/// what is beside a name may say something else.
pub fn words_of(value: &Value, seen: &Seen) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(all) => all
            .iter()
            .map(|one| words_of(one, seen))
            .collect::<Vec<_>>()
            .join(", "),
        Value::Object(object) => {
            let only = object.iter().next().filter(|_| object.len() == 1);
            match only.and_then(|(key, one)| Some((key.as_str(), one.as_str()?))) {
                Some(("accountId" | "id", id)) if seen.person_named(id).is_some() => {
                    seen.person_named(id).unwrap_or_default().to_owned()
                }
                Some(("displayName" | "name" | "value" | "key", name)) => name.to_owned(),
                _ => value.to_string(),
            }
        }
        other => other.to_string(),
    }
}

/// Who: by the account, also when it comes alone.
fn person_words(value: &Value, seen: &Seen) -> String {
    match value.as_str() {
        Some(id) => seen.person_named(id).unwrap_or(id).to_owned(),
        None => words_of(value, seen),
    }
}

/// A field as it is, in a word: only to compare, so its name is enough.
pub fn name_of(value: &Value, seen: &Seen) -> String {
    ["displayName", "name", "value"]
        .iter()
        .find_map(|k| value[*k].as_str())
        .map_or_else(|| words_of(value, seen), str::to_owned)
}

/// What goes along with every call and changes nothing.
const QUIET: [&str; 4] = [
    "cloudId",
    "actionSource",
    "responseContentFormat",
    "contentFormat",
];

/// The change `tool` would make with `input`, or why not, for the bot.
pub fn read_change(tool: &str, asked: &Value, seen: &Seen) -> Result<Change, String> {
    let mut input = asked.clone();
    let Some(object) = input.as_object_mut() else {
        return Err("No input.".into());
    };
    let known: &[&str] = match tool {
        "addCommentToJiraIssue" | "addOrEditJiraIssueComment" => &["issueIdOrKey", "commentBody"],
        "transitionJiraIssue" => &["issueIdOrKey", "transition", "targetStatus"],
        "editJiraIssue" => &["issueIdOrKey", "fields", "assignee"],
        "createJiraIssue" => &[
            "projectKey",
            "issueTypeName",
            "issueType",
            "summary",
            "description",
            "additional_fields",
            "assignee_account_id",
            "fields",
            "assignee",
            "labels",
            "parent",
            "priority",
        ],
        _ => return other(tool, asked, seen),
    };
    object.retain(|_, value| !value.is_null());
    // More than its own card shows (someone's comment, a field with a move): every input shown.
    if object
        .keys()
        .any(|k| !known.contains(&k.as_str()) && !QUIET.contains(&k.as_str()))
    {
        return other(tool, asked, seen);
    }
    if object.get("contentFormat").is_some_and(|f| f != "markdown") {
        return Err("Not noted: write it in Markdown (contentFormat \"markdown\").".into());
    }
    // Said, since each tool has its own when it is not.
    if tool != "transitionJiraIssue" {
        object.insert("contentFormat".into(), json!("markdown"));
    }
    let text = |key: &str| input[key].as_str().unwrap_or_default().to_owned();
    let cloud = text("cloudId");
    let Some(site) = seen.site(&cloud) else {
        return Err("Not noted: call getAccessibleAtlassianResources, then ask again with the cloudId of one of those sites.".into());
    };
    let mut change = if tool == "createJiraIssue" {
        created(tool, &input, seen)?
    } else {
        let key = text("issueIdOrKey");
        if !is_key(&key) {
            return Err("Not noted: give the issue by its key, such as PROJ-123.".into());
        }
        let mut change = Change {
            tool: tool.to_owned(),
            call: None,
            kind: Kind::Comment,
            title: seen.field(&cloud, &key, "summary").unwrap_or_default(),
            url: seen.page(&cloud, &key),
            text: None,
            rows: Vec::new(),
            destructive: false,
            made: None,
            base: None,
            newer: false,
            was: None,
            site: None,
            key: key.clone(),
            input: input.clone(),
        };
        match tool {
            "transitionJiraIssue" => {
                change.kind = Kind::Move;
                change.rows = vec![Row {
                    name: String::new(),
                    before: seen.field(&cloud, &key, "status"),
                    after: leads_to(&input, seen, &cloud, &key)?,
                }];
            }
            "editJiraIssue" => {
                change.kind = Kind::Edit;
                change.rows = rows_of(&input["fields"], seen, |name| {
                    seen.field(&cloud, &key, name)
                })?;
                // Only as a proposal: it goes stamped, while it is as the person saw it.
                if change
                    .rows
                    .iter()
                    .any(|r| r.name.eq_ignore_ascii_case("description"))
                {
                    return Err("Not noted: the description goes alone. First ask for the other fields in a call without it, then call editJiraIssue with only the description in fields, the whole new text (and the summary, if it changes): Ferlo shows it to the person as a proposal.".into());
                }
                if let Some(who) = input.get("assignee") {
                    change.rows.push(Row {
                        name: "assignee".into(),
                        before: seen.field(&cloud, &key, "assignee"),
                        after: person_words(who, seen),
                    });
                }
                if change.rows.is_empty() {
                    return Err("Not noted: no field to change.".into());
                }
            }
            _ => {
                let body = text("commentBody");
                if body.trim().is_empty() {
                    return Err("Not noted: the comment is empty.".into());
                }
                change.text = Some(body);
            }
        }
        change
    };
    // Always: the site it was asked for is the only one it goes to (r9 review).
    change.site = Some(site);
    let shown = change
        .text
        .iter()
        .chain(change.rows.iter().flat_map(|r| [&r.name, &r.after]))
        .chain([&change.title]);
    if change.rows.len() > MAX_ROWS || !shown.into_iter().all(|text| showable(text)) {
        return Err(
            "Not noted: too much for the person to read at once. Make it shorter, in plain text."
                .into(),
        );
    }
    Ok(change)
}

/// Where a move leads: the state's name, never a number only.
fn leads_to(input: &Value, seen: &Seen, cloud: &str, key: &str) -> Result<String, String> {
    const READ_FIRST: &str =
        "Not noted: read the issue's transitions first, then ask again with the id of one of them, or with targetStatus and the status's name.";
    let to = match (input.get("transition"), input.get("targetStatus")) {
        (Some(by), None) => by,
        (None, Some(to)) => {
            if let (Some(name), 1) = (to["name"].as_str(), to.as_object().map_or(0, |o| o.len())) {
                return Ok(name.to_owned());
            }
            to
        }
        _ => return Err(READ_FIRST.into()),
    };
    to["id"]
        .as_str()
        .filter(|_| to.as_object().is_some_and(|o| o.len() == 1))
        .and_then(|id| seen.leads_to(cloud, key, id))
        .map(str::to_owned)
        .ok_or_else(|| READ_FIRST.into())
}

/// Fields to set: an object by name, or a list of `{name, value}`.
fn rows_of(
    fields: &Value,
    seen: &Seen,
    before: impl Fn(&str) -> Option<String>,
) -> Result<Vec<Row>, String> {
    let row = |name: &str, value: &Value| Row {
        name: name.to_owned(),
        before: before(name),
        after: words_of(value, seen),
    };
    match fields {
        Value::Null => Ok(Vec::new()),
        Value::Object(object) => Ok(object.iter().map(|(name, v)| row(name, v)).collect()),
        Value::Array(list) => list
            .iter()
            .map(|one| {
                let name = ["name", "id", "key"].iter().find_map(|k| one[*k].as_str());
                match (name, one.as_object().map(serde_json::Map::len)) {
                    (Some(name), Some(2)) if one.get("value").is_some() => {
                        Ok(row(name, &one["value"]))
                    }
                    _ => Err("Not noted: give each field as a name and a value.".to_owned()),
                }
            })
            .collect(),
        _ => Err("Not noted: the fields could not be read.".into()),
    }
}

/// A new card: everything it would have.
fn created(tool: &str, input: &Value, seen: &Seen) -> Result<Change, String> {
    let text = |key: &str| input[key].as_str().unwrap_or_default().to_owned();
    let project = text("projectKey");
    let title = text("summary");
    if !is_project(&project) || title.trim().is_empty() {
        return Err("Not noted: a new issue needs its project's key and a summary.".into());
    }
    if input.get("description").is_some_and(|d| !d.is_string()) {
        return Err("Not noted: write the description as a Markdown text.".into());
    }
    let mut rows = Vec::new();
    for (field, name) in [
        ("issueTypeName", "issuetype"),
        ("issueType", "issuetype"),
        ("assignee_account_id", "assignee"),
        ("assignee", "assignee"),
        ("parent", "parent"),
        ("priority", "priority"),
        ("labels", "labels"),
    ] {
        if let Some(value) = input.get(field) {
            rows.push(Row {
                name: name.into(),
                before: None,
                after: if name == "assignee" {
                    person_words(value, seen)
                } else {
                    words_of(value, seen)
                },
            });
        }
    }
    for fields in ["additional_fields", "fields"] {
        rows.extend(rows_of(&input[fields], seen, |_| None)?);
    }
    Ok(Change {
        tool: tool.to_owned(),
        input: input.clone(),
        call: None,
        kind: Kind::Create,
        key: project,
        title,
        url: None,
        site: None,
        text: Some(text("description")).filter(|d| !d.trim().is_empty()),
        rows,
        destructive: false,
        made: None,
        base: None,
        newer: false,
        was: None,
    })
}

/// The tools with a card of their own, or a proposal: never through `execute*`.
const OWN: [&str; 7] = [
    "addCommentToJiraIssue",
    "addOrEditJiraIssueComment",
    "transitionJiraIssue",
    "editJiraIssue",
    "createJiraIssue",
    "updateConfluencePage",
    "updateConfluenceContent",
];

/// The search through everything at once: it spends the company's Rovo
/// credits (ADR 0008), and what it finds is read by `fetch`.
const SPENDS: [&str; 2] = ["search", "fetch"];

/// Any other change (23/12), whatever its tool or the operation an
/// `execute*` tool runs: its name in plain words and every input it sends
/// but its site, as rows, each value whole. One with a credential in it is
/// refused: masked on its card, it could not be checked.
fn other(tool: &str, input: &Value, seen: &Seen) -> Result<Change, String> {
    if SPENDS.contains(&tool) {
        return Err("Not available here: it spends the company's Rovo credits. Search with JQL or CQL instead.".into());
    }
    let Some(object) = input.as_object() else {
        return Err("No input.".into());
    };
    let execute = tool.starts_with("execute");
    let name = if execute {
        input["name"].as_str().unwrap_or_default()
    } else {
        tool
    };
    let inputs = if execute { &input["inputs"] } else { input };
    if execute
        && (name.is_empty()
            || name.chars().count() > MAX_NAME
            || OWN.contains(&name)
            || super::is_read(name))
    {
        return Err(format!("Not noted: {tool} runs only an operation by the name discover gave, never one with a tool of its own (\"{name}\"): call that tool itself."));
    }
    // Its site is the one beside name and inputs, which the site check reads.
    if execute && inputs.get("cloudId").is_some() {
        return Err("Not noted: give cloudId beside name and inputs, never inside inputs.".into());
    }
    let lower = name.to_ascii_lowercase();
    // What a proposal shows whole, against what is there now, never goes as an operation.
    if !["create", "add"].iter().any(|p| lower.starts_with(p))
        && !lower.contains("comment")
        && rewrites_text(inputs)
    {
        return Err("Not noted: an issue's description or a page's text goes alone, as a proposal: call editJiraIssue with only the description in fields (and the summary, if it changes), or updateConfluenceContent with its contentId and body {\"format\": \"markdown\", \"value\": its whole new text}.".into());
    }
    let cloud = input["cloudId"].as_str().unwrap_or_default();
    let Some(site) = seen.site(cloud) else {
        return Err("Not noted: call getAccessibleAtlassianResources, then ask again with the cloudId of one of those sites.".into());
    };
    let mut rows = Vec::new();
    for (key, value) in object {
        // Its site is on its card, its name is its title.
        let titled = key == "cloudId" || (execute && key == "name");
        match value.as_object() {
            _ if titled => {}
            Some(inside) if execute && key == "inputs" => {
                for (key, value) in inside {
                    flat(key, value, &mut rows, 0);
                }
            }
            _ => flat(key, value, &mut rows, 0),
        }
    }
    let change = Change {
        tool: tool.to_owned(),
        input: input.clone(),
        call: None,
        kind: Kind::Other,
        site: Some(site),
        key: plain_words(name),
        title: String::new(),
        url: None,
        text: None,
        rows,
        destructive: tool == "executeDestructive" || LOSES.iter().any(|w| lower.contains(w)),
        made: None,
        base: None,
        newer: false,
        was: None,
    };
    let shown = change.rows.iter().flat_map(|r| [&r.name, &r.after]);
    if change.rows.len() > MAX_ROWS
        || !shown
            .chain([&change.key])
            .all(|t| t.chars().count() <= MAX_VALUE && straight(t))
    {
        return Err(
            "Not noted: too much for the person to read at once. Make it shorter, in plain text."
                .into(),
        );
    }
    // Read as on its card: a value under `password` or `token` is one too.
    let credential = |text: &str| secrets::mask(text) != text;
    if credential(name)
        || change
            .rows
            .iter()
            .any(|r| credential(&format!("{}: {}", r.name, r.after)))
    {
        return Err("Not noted: it holds something shaped like a credential, which Ferlo never sends without the person seeing it. Tell them to do this in Jira or Confluence themselves.".into());
    }
    Ok(change)
}

/// A page's whole text, or an issue's description, among what goes.
fn rewrites_text(input: &Value) -> bool {
    let description = |name: &str| name.eq_ignore_ascii_case("description");
    let fields = &input["fields"];
    input.get("body").is_some()
        || fields
            .as_object()
            .is_some_and(|o| o.keys().any(|k| description(k)))
        || fields.as_array().is_some_and(|all| {
            all.iter().any(|f| {
                ["name", "key", "id"]
                    .iter()
                    .any(|k| f[*k].as_str().is_some_and(description))
            })
        })
}

/// `value` as rows, label → value: what an object or a list holds under its
/// own label, a list of plain values as one row. One too deep, or empty,
/// shows as its JSON; past the rows a card has, no more are made.
fn flat(label: &str, value: &Value, rows: &mut Vec<Row>, depth: usize) {
    if rows.len() > MAX_ROWS {
        return;
    }
    let under = |key: &str| format!("{label} › {key}");
    let deeper = depth < MAX_DEPTH;
    let after = match value {
        Value::Object(o) if deeper && !o.is_empty() => {
            for (key, inside) in o {
                flat(&under(key), inside, rows, depth + 1);
            }
            return;
        }
        Value::Array(a) if deeper && a.iter().any(|v| v.is_object() || v.is_array()) => {
            for (at, inside) in a.iter().enumerate() {
                flat(&under(&(at + 1).to_string()), inside, rows, depth + 1);
            }
            return;
        }
        Value::Array(a) if !a.is_empty() => a
            .iter()
            .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
            .collect::<Vec<_>>()
            .join(", "),
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    };
    rows.push(Row {
        name: label.to_owned(),
        before: None,
        after,
    });
}

/// "addWorklogToJiraIssue" as "Add worklog to Jira issue".
fn plain_words(name: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut last: Option<char> = None;
    for c in name.chars() {
        let starts =
            c.is_uppercase() && last.is_some_and(|l| l.is_lowercase() || l.is_ascii_digit());
        match words.last_mut() {
            Some(word) if !starts && !matches!(c, '_' | '-' | ' ') => word.push(c),
            _ if matches!(c, '_' | '-' | ' ') => words.push(String::new()),
            _ => words.push(c.to_string()),
        }
        last = Some(c);
    }
    let words: Vec<String> = words
        .into_iter()
        .filter(|w| !w.is_empty())
        .enumerate()
        .map(|(at, word)| match word.to_lowercase().as_str() {
            "jira" => "Jira".into(),
            "confluence" => "Confluence".into(),
            lower if at == 0 => {
                let mut chars = lower.chars();
                chars.next().map_or_else(String::new, |first| {
                    first.to_uppercase().chain(chars).collect()
                })
            }
            // An acronym (JQL) stays as it is.
            _ if word.chars().all(|c| c.is_uppercase()) && word.len() > 1 => word,
            lower => lower.to_owned(),
        })
        .collect();
    words.join(" ")
}
