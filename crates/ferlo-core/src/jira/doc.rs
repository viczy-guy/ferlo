//! A Jira card or a Confluence page, opened beside the JiraBot (20/12): read
//! whole with the same connector, drawn as each app shows it, and edited
//! block by block. Its text comes in Atlassian's own format (ADF), so what
//! you did not touch goes back exactly as it was; a block you changed goes
//! from its Markdown. The newer connector (22/12) has no ADF: its text comes
//! and goes back in HTML, the same way ([`html`]).
//! Nothing goes without the person's Permitir, and only while it is still
//! what they saw. Pure: the app hands in what was read.

use std::collections::BTreeSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::change::{is_key, Change, Kind, Row};
use super::seen::host_of;
use super::words::{is_page, read_answer, Line, Piece};
use super::{user_line, CONNECTORS};
use crate::diff::{lines as diff_lines, DiffLine};
use crate::notes::secrets;
use crate::requests::cap;

mod html;

/// The connector whose tools take and give ADF: the one the panel uses.
const CONNECTOR: &str = CONNECTORS[0];
/// Blocks a page may have and still be changed here.
pub(super) const MAX_BLOCKS: usize = 400;
/// A block's text, and all of them, in characters.
const MAX_BLOCK: usize = 20_000;
const MAX_BODY: usize = 200_000;
const MAX_TITLE: usize = 255;
const MAX_COMMENTS: usize = 20;
const MAX_COMMENT: usize = 4_000;
/// Cards of one search read for the alerts.
const MAX_LISTED: usize = 50;
const MAX_FIELD: usize = 200;
const MAX_ROWS: usize = 60;
const MAX_CELLS: usize = 12;
/// A table's cell, in characters, as it is read.
const MAX_CELL: usize = 400;
/// How deep a node is read: a hostile page nests thousands.
const MAX_DEPTH: usize = 16;
/// How deep Markdown's lists are built: hundreds of items, each indented one
/// space more, fit in [`MAX_BODY`].
const MAX_LIST_DEPTH: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DocKind {
    Card,
    Page,
}

impl DocKind {
    fn word(self) -> &'static str {
        match self {
            Self::Card => "card",
            Self::Page => "page",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BlockKind {
    Heading,
    Paragraph,
    Bullets,
    Numbers,
    Code,
    Quote,
    Panel,
    Table,
    Rule,
    Expand,
    Media,
    Other,
}

/// One block of the text, as drawn and as its field shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Block {
    pub kind: BlockKind,
    /// A heading's level.
    pub level: u8,
    /// What is drawn: a list's items, a paragraph's lines, the code's lines.
    pub lines: Vec<Line>,
    /// A table's cells, the first row its head.
    pub rows: Vec<Vec<String>>,
    /// A panel's kind (info, note, warning, error, success); an expand's title; the code's language.
    pub label: Option<String>,
    /// In Markdown: what its field shows, and what is compared.
    pub text: String,
    /// Its words can be changed here: no table, panel, picture, mention or
    /// status in it, which its Markdown would lose.
    pub editable: bool,
}

/// A comment, read only.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Note {
    pub who: String,
    pub at: String,
    pub lines: Vec<Line>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Doc {
    /// "card:acme.atlassian.net:PROJ-9", "page:acme.atlassian.net:123".
    pub id: String,
    pub kind: DocKind,
    /// The card's key, or the page's id.
    pub key: String,
    pub site: String,
    pub url: String,
    pub title: String,
    /// A card's state and its color (gray, blue, green).
    pub status: Option<String>,
    pub tone: Option<String>,
    /// A card's details, by Jira's name: assignee, reporter, priority, issuetype, labels.
    pub fields: Vec<(String, String)>,
    /// The project, or the space.
    pub place: Option<String>,
    pub blocks: Vec<Block>,
    pub comments: Vec<Note>,
    /// Its text came whole (ADF, or the newer connector's HTML) and can go back.
    pub editable: bool,
    #[serde(skip)]
    pub(super) cloud: String,
    #[serde(skip)]
    pub(super) body: Value,
    /// What changes with every edit there: a card's `updated`, a page's version.
    #[serde(skip)]
    pub(super) stamp: Option<String>,
    /// Read with the newer connector (22/12): it goes back with its tools, in HTML.
    #[serde(skip)]
    pub(super) newer: bool,
    /// Confluence's token of that read, which the newer connector's edit of a page needs.
    #[serde(skip)]
    pub(super) snapshot: Option<String>,
}

/// "card:acme.atlassian.net:PROJ-9", as the panel names it.
pub fn doc_id(kind: DocKind, site: &str, key: &str) -> String {
    format!("{}:{site}:{key}", kind.word())
}

/// A page id: digits only.
fn is_page_id(text: &str) -> bool {
    (1..=24).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit())
}

/// The card or page a link of one of your sites opens: `/browse/PROJ-9`, `…/pages/123/…`.
pub fn doc_link(url: &str, sites: &BTreeSet<String>) -> Option<(DocKind, String, String)> {
    if !is_page(url, sites) {
        return None;
    }
    let host = host_of(url)?.to_owned();
    let path = url
        .strip_prefix("https://")?
        .split(['?', '#'])
        .next()?
        .split('/')
        .collect::<Vec<_>>();
    let after = |word: &str| {
        path.iter()
            .position(|p| *p == word)
            .and_then(|at| path.get(at + 1))
    };
    if let Some(key) = after("browse").filter(|k| is_key(k)) {
        return Some((DocKind::Card, host, (*key).to_owned()));
    }
    // "…/pages/123/Title", or Confluence's own "…/viewpage.action?pageId=123".
    let asked = url
        .split_once("pageId=")
        .filter(|_| url.contains("/viewpage.action?"))
        .and_then(|(_, rest)| rest.split(['&', '#']).next());
    [after("pages").copied(), asked]
        .into_iter()
        .flatten()
        .find(|id| is_page_id(id))
        .map(|id| (DocKind::Page, host, id.to_owned()))
}

/// What a tool that reads answered, when it is a card or a page; `host`, its site.
pub fn read_doc(
    tool: &str,
    input: &Value,
    data: &Value,
    host: &str,
    sites: &BTreeSet<String>,
) -> Option<Doc> {
    read_doc_via(tool, input, data, host, sites, false)
}

/// The same, `newer`: through the newer connector, its answer unwrapped.
pub fn read_doc_via(
    tool: &str,
    input: &Value,
    data: &Value,
    host: &str,
    sites: &BTreeSet<String>,
    newer: bool,
) -> Option<Doc> {
    let cloud = input["cloudId"].as_str().unwrap_or(host);
    let (found, mut doc) = match tool {
        "getJiraIssue" => {
            let found = holder(data, |v| v["key"].as_str().is_some_and(is_key))?;
            (found, read_card(found, host, cloud, sites, newer)?)
        }
        "getConfluencePage" | "getConfluenceContent" => {
            let found = holder(data, |v| v["title"].is_string() && v.get("body").is_some())?;
            (found, read_page(found, input, host, cloud, sites, newer)?)
        }
        _ => return None,
    };
    if newer {
        doc.snapshot = [data, found].into_iter().find_map(snapshot_of);
        let text = match doc.kind {
            DocKind::Card => &found
                .get("fields")
                .filter(|f| f.is_object())
                .unwrap_or(found)["description"],
            DocKind::Page => page_body(&found["body"]),
        };
        // A card nobody described comes without the field.
        let none = doc.kind == DocKind::Card
            && text.is_null()
            && !doc.title.is_empty()
            && input["responseContentFormat"] == "html";
        let read = text
            .as_str()
            .or(none.then_some(""))
            .filter(|_| [data, found].into_iter().all(|v| came_as(v, "html")))
            .and_then(|text| Some((text, html::blocks(text, sites)?)));
        if let Some((text, mut blocks)) = read {
            // A page goes back only with its token.
            doc.editable =
                blocks.len() <= MAX_BLOCKS && (doc.kind == DocKind::Card || doc.snapshot.is_some());
            blocks.truncate(MAX_BLOCKS);
            doc.blocks = blocks;
            doc.body = json!(text);
            return stamped(doc);
        }
    }
    Some(doc)
}

/// Nothing in it says it came in another format than `format`: the newer
/// connector sends HTML in Markdown's place when Markdown would lose something.
fn came_as(value: &Value, format: &str) -> bool {
    [
        &value["appliedContentFormat"],
        &value["fields"]["appliedContentFormat"],
        &value["body"]["format"],
        &value["body"]["representation"],
    ]
    .into_iter()
    .all(|said| match said {
        Value::Null => true,
        Value::String(f) => f == format,
        Value::Object(each) => each.values().all(|f| f == format),
        _ => false,
    })
}

/// Words with the same marks and link; spaces between them made one, none
/// in code. A line break (`BREAK`) and the end of a paragraph inside a
/// quote, an item or a cell (`PARAGRAPH`) are spans of their own.
#[derive(Debug, Clone, PartialEq)]
struct Span {
    text: String,
    marks: u8,
    href: Option<Arc<str>>,
}

const STRONG: u8 = 1;
const EM: u8 = 2;
const CODE: u8 = 4;
const STRIKE: u8 = 8;
const BREAK: u8 = 16;
const PARAGRAPH: u8 = 32;

/// A link's address longer than this is not one to change here.
const MAX_HREF: usize = 2_048;
/// Spans in one block: one with more is only shown.
const MAX_SPANS: usize = 50_000;

/// What a part is read as: words with their marks and link, a line break,
/// or the end of a paragraph.
enum Token {
    Text(String, u8, Option<Arc<str>>),
    Break,
    Paragraph,
}

/// The words of one text, part by part, as they are read.
#[derive(Default)]
struct Words {
    runs: Vec<Token>,
    /// Spans in the parts read so far.
    spans: usize,
}

impl Words {
    fn push(&mut self, text: &str, marks: u8, href: Option<&Arc<str>>) {
        self.runs
            .push(Token::Text(text.to_owned(), marks, href.cloned()));
    }

    /// The words read so far, as one part; `None` past [`MAX_SPANS`].
    fn part(&mut self) -> Option<Vec<Span>> {
        let mut out: Vec<Span> = Vec::new();
        let (mut space, mut paragraph) = (false, false);
        for run in std::mem::take(&mut self.runs) {
            let (text, marks, href) = match run {
                Token::Text(text, marks, href) => (text, marks, href),
                Token::Break => ("\n".to_owned(), BREAK, None),
                Token::Paragraph => {
                    paragraph = true;
                    continue;
                }
            };
            for c in text.chars() {
                if c.is_whitespace() && marks & (CODE | BREAK) == 0 {
                    space = true;
                    continue;
                }
                // Only between paragraphs: none before the first nor after the last.
                if std::mem::take(&mut paragraph) && !out.is_empty() {
                    add(&mut out, '\n', PARAGRAPH, None);
                }
                // A space next to a break or a paragraph's end is none.
                let after_words = out
                    .last()
                    .is_some_and(|s| s.marks & (BREAK | PARAGRAPH) == 0);
                if std::mem::take(&mut space) && after_words && marks & BREAK == 0 {
                    add(&mut out, ' ', 0, None);
                }
                add(&mut out, c, marks, href.as_ref());
            }
        }
        self.spans += out.len();
        (self.spans <= MAX_SPANS).then_some(out)
    }

    /// ADF's text: marks, links, line breaks and the paragraphs of a quote,
    /// an item or a cell; `None` for anything more.
    fn adf(&mut self, nodes: &[Value]) -> Option<()> {
        for node in nodes {
            match node["type"].as_str()? {
                "text" => {
                    let (mut marks, mut href) = (0, None);
                    for mark in node["marks"].as_array().into_iter().flatten() {
                        match mark["type"].as_str()? {
                            "strong" => marks |= STRONG,
                            "em" => marks |= EM,
                            "code" => marks |= CODE,
                            "strike" => marks |= STRIKE,
                            "link" => {
                                let link = mark["attrs"]["href"].as_str();
                                href = Some(Arc::from(link.filter(|l| l.len() <= MAX_HREF)?));
                            }
                            _ => return None,
                        }
                    }
                    self.push(node["text"].as_str()?, marks, href.as_ref());
                }
                "hardBreak" => self.runs.push(Token::Break),
                "paragraph" => {
                    self.runs.push(Token::Paragraph);
                    self.adf(content(node))?;
                    self.runs.push(Token::Paragraph);
                }
                _ => return None,
            }
        }
        Some(())
    }
}

/// `c` at the end of `out`, in the last span when it has the same marks and link.
fn add(out: &mut Vec<Span>, c: char, marks: u8, href: Option<&Arc<str>>) {
    match out.last_mut() {
        Some(last) if last.marks == marks && last.href.as_ref() == href => last.text.push(c),
        _ => out.push(Span {
            text: c.to_string(),
            marks,
            href: href.cloned(),
        }),
    }
}

fn content(node: &Value) -> &[Value] {
    node["content"].as_array().map_or(&[], Vec::as_slice)
}

/// Confluence's token of a read, however the newer connector puts it.
fn snapshot_of(value: &Value) -> Option<String> {
    [
        "/snapshotToken",
        "/snapshot/token",
        "/metadata/snapshotToken",
        "/metadata/snapshot/token",
    ]
    .iter()
    .find_map(|at| value.pointer(at)?.as_str())
    .filter(|t| (1..=4_096).contains(&t.len()) && !t.chars().any(char::is_control))
    .map(str::to_owned)
}

/// The object `is` finds: the answer itself, or one it is wrapped in.
fn holder(data: &Value, is: impl Fn(&Value) -> bool) -> Option<&Value> {
    if is(data) {
        return Some(data);
    }
    ["issue", "page", "content", "data", "result"]
        .iter()
        .filter_map(|k| data.get(*k))
        .chain(data["issues"].as_array().into_iter().flatten().take(1))
        .find(|v| is(v))
}

fn text_at(value: &Value, max: usize) -> Option<String> {
    let text = value.as_str()?.trim();
    (!text.is_empty()).then(|| cap(&clean(text), max))
}

/// Without the marks that turn a text's direction, nor control characters.
fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'))
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect()
}

fn read_card(
    data: &Value,
    host: &str,
    cloud: &str,
    sites: &BTreeSet<String>,
    newer: bool,
) -> Option<Doc> {
    let key = data["key"].as_str()?.to_owned();
    let fields = if data["fields"].is_object() {
        &data["fields"]
    } else {
        data
    };
    let name = |v: &Value| {
        ["displayName", "name", "value"]
            .iter()
            .find_map(|k| text_at(&v[*k], MAX_FIELD))
    };
    let mut details = Vec::new();
    for field in ["assignee", "reporter", "priority", "issuetype"] {
        if let Some(value) = name(&fields[field]) {
            details.push((field.to_owned(), value));
        }
    }
    let labels: Vec<String> = fields["labels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| text_at(l, 60))
        .take(12)
        .collect();
    if !labels.is_empty() {
        details.push(("labels".into(), labels.join(", ")));
    }
    let tone = match fields["status"]["statusCategory"]["key"].as_str() {
        Some("done") => "green",
        Some("indeterminate") => "blue",
        _ => "gray",
    };
    // A card nobody described: an empty text, to write there.
    let none = json!({ "type": "doc", "version": 1, "content": [] });
    let described = match fields.get("description") {
        Some(Value::Null) if !newer => &none,
        _ => &fields["description"],
    };
    let (blocks, body, editable) = body_of(described, sites, newer);
    let comments = notes(
        fields["comment"]["comments"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default(),
        sites,
    );
    stamped(Doc {
        id: doc_id(DocKind::Card, host, &key),
        kind: DocKind::Card,
        url: format!("https://{host}/browse/{key}"),
        title: text_at(&fields["summary"], MAX_TITLE).unwrap_or_default(),
        status: name(&fields["status"]),
        tone: Some(tone.into()),
        fields: details,
        place: name(&fields["project"]),
        blocks,
        comments,
        editable,
        cloud: cloud.to_owned(),
        body,
        stamp: fields["updated"].as_str().map(str::to_owned),
        newer,
        snapshot: None,
        site: host.to_owned(),
        key,
    })
}

/// The last comments, as Jira shows them: the newest at the end.
fn notes(all: &[Value], sites: &BTreeSet<String>) -> Vec<Note> {
    let name = |v: &Value| {
        ["displayName", "name", "value"]
            .iter()
            .find_map(|k| text_at(&v[*k], MAX_FIELD))
    };
    all[all.len().saturating_sub(MAX_COMMENTS)..]
        .iter()
        .map(|c| Note {
            who: name(&c["author"]).unwrap_or_default(),
            at: text_at(&c["created"], 40).unwrap_or_default(),
            lines: plain_lines(&c["body"], sites, MAX_COMMENT),
        })
        .collect()
}

/// Cards in a search's answer, and a card's comments listed alone (21/12):
/// read only for the alerts, and only when the card's key and title are
/// known (`title`, by its key, from what was read before).
pub fn listed(
    tool: &str,
    input: &Value,
    data: &Value,
    host: &str,
    sites: &BTreeSet<String>,
    title: impl Fn(&str) -> Option<String>,
) -> Vec<Doc> {
    let cloud = input["cloudId"].as_str().unwrap_or(host);
    let list = |keys: &[&str]| {
        keys.iter()
            .find_map(|k| data[*k].as_array())
            .or(data.as_array())
            .map(Vec::as_slice)
            .unwrap_or_default()
    };
    match tool {
        "searchJiraIssuesUsingJql" => list(&["issues"])
            .iter()
            .take(MAX_LISTED)
            .filter(|i| i["key"].as_str().is_some_and(is_key))
            .filter_map(|i| read_card(i, host, cloud, sites, false))
            .collect(),
        "listJiraIssueComments" => {
            let key = input["issueIdOrKey"].as_str().filter(|k| is_key(k));
            let Some((key, title)) = key.and_then(|k| Some((k, title(k)?))) else {
                return Vec::new();
            };
            vec![Doc {
                id: doc_id(DocKind::Card, host, key),
                kind: DocKind::Card,
                key: key.to_owned(),
                site: host.to_owned(),
                url: format!("https://{host}/browse/{key}"),
                title: cap(&clean(&title), MAX_TITLE),
                status: None,
                tone: None,
                fields: Vec::new(),
                place: None,
                blocks: Vec::new(),
                comments: notes(list(&["comments", "values"]), sites),
                editable: false,
                cloud: cloud.to_owned(),
                body: Value::Null,
                stamp: None,
                newer: false,
                snapshot: None,
            }]
        }
        _ => Vec::new(),
    }
}

fn read_page(
    data: &Value,
    input: &Value,
    host: &str,
    cloud: &str,
    sites: &BTreeSet<String>,
    newer: bool,
) -> Option<Doc> {
    let asked = ["pageId", "contentId"]
        .iter()
        .find_map(|k| input[*k].as_str())
        .unwrap_or_default();
    let id = data["id"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| data["id"].as_u64().map(|n| n.to_string()))
        .filter(|id| is_page_id(id))
        .or_else(|| is_page_id(asked).then(|| asked.to_owned()))?;
    let webui = data["_links"]["webui"].as_str().unwrap_or_default();
    let candidate = format!("https://{host}/wiki{webui}");
    // Only one Ferlo reads back as this page: a short link ("/x/…") or a
    // space's home would open in the browser from the recent ones.
    let back = doc_link(&candidate, sites)
        .is_some_and(|(kind, _, key)| kind == DocKind::Page && key == id);
    // Nor one that holds a credential: it would be shown.
    let url = if webui.starts_with('/') && back && secrets::mask(&candidate) == candidate {
        candidate
    } else {
        format!("https://{host}/wiki/pages/viewpage.action?pageId={id}")
    };
    // "/spaces/DEV/pages/…": the space's key.
    let space = webui
        .strip_prefix("/spaces/")
        .and_then(|rest| rest.split('/').next())
        .filter(|s| !s.is_empty() && s.len() <= 60)
        .map(str::to_owned);
    let (blocks, body, editable) = body_of(page_body(&data["body"]), sites, newer);
    let version = version_of(data);
    stamped(Doc {
        fields: page_details(data),
        id: doc_id(DocKind::Page, host, &id),
        kind: DocKind::Page,
        url,
        title: text_at(&data["title"], MAX_TITLE).unwrap_or_default(),
        status: None,
        tone: None,
        place: space,
        blocks,
        comments: Vec::new(),
        editable,
        cloud: cloud.to_owned(),
        body,
        stamp: version["number"]
            .as_u64()
            .map(|n| n.to_string())
            .or_else(|| version["createdAt"].as_str().map(str::to_owned)),
        newer,
        snapshot: None,
        site: host.to_owned(),
        key: id,
    })
}

/// A page's version: where Confluence puts it, or under `metadata`, as the
/// newer connector does (21/12).
fn version_of(data: &Value) -> &Value {
    if data["version"].is_object() {
        &data["version"]
    } else {
        &data["metadata"]["version"]
    }
}

/// A page's byline and labels, as Confluence shows them, however the
/// connector names them: "author", "updated" and "labels".
fn page_details(data: &Value) -> Vec<(String, String)> {
    let version = version_of(data);
    let author = [
        &version["by"]["displayName"],
        &version["author"]["displayName"],
        &data["author"]["displayName"],
        &data["history"]["createdBy"]["displayName"],
        &version["authorName"],
    ]
    .into_iter()
    .find_map(|v| text_at(v, MAX_FIELD));
    let updated = [&version["createdAt"], &version["when"]]
        .into_iter()
        .find_map(|v| text_at(v, 40));
    let labels: Vec<String> = [&data["labels"], &data["metadata"]["labels"]]
        .into_iter()
        .flat_map(|v| {
            v["results"]
                .as_array()
                .or(v.as_array())
                .into_iter()
                .flatten()
        })
        .filter_map(|l| text_at(&l["name"], 60).or_else(|| text_at(l, 60)))
        .take(12)
        .collect();
    let mut out = Vec::new();
    if let Some(author) = author {
        out.push(("author".into(), author));
    }
    if let Some(updated) = updated {
        out.push(("updated".into(), updated));
    }
    if !labels.is_empty() {
        out.push(("labels".into(), labels.join(", ")));
    }
    out
}

/// Without what tells it changed since it was read, it is only read.
fn stamped(mut doc: Doc) -> Option<Doc> {
    doc.editable &= doc
        .stamp
        .as_ref()
        .is_some_and(|s| !s.is_empty() && s.len() <= 60);
    Some(doc)
}

/// Where a page's text is: the body itself, or under its format's name.
fn page_body(body: &Value) -> &Value {
    if body.is_string() || body["type"] == "doc" {
        return body;
    }
    for format in ["atlas_doc_format", "adf", "markdown", "storage", "view"] {
        let inside = &body[format];
        if inside.is_string() || inside["type"] == "doc" {
            return inside;
        }
        if inside["value"].is_string() {
            return &inside["value"];
        }
    }
    if body["value"].is_string() {
        &body["value"]
    } else {
        body
    }
}

/// An ADF document, also when it came as its JSON text.
fn adf(value: &Value) -> Option<Value> {
    if value["type"] == "doc" && value["content"].is_array() {
        return Some(value.clone());
    }
    let text = value.as_str()?.trim_start();
    if !text.starts_with('{') || text.len() > MAX_BODY * 4 {
        return None;
    }
    serde_json::from_str::<Value>(text)
        .ok()
        .filter(|v| v["type"] == "doc" && v["content"].is_array())
}

/// Its blocks, the document as read, and whether it can go back whole;
/// `newer`, read with the newer connector, whose edits take no ADF.
fn body_of(value: &Value, sites: &BTreeSet<String>, newer: bool) -> (Vec<Block>, Value, bool) {
    if let Some(doc) = adf(value) {
        let nodes = doc["content"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let blocks: Vec<Block> = nodes
            .iter()
            .take(MAX_BLOCKS)
            .map(|n| block(n, sites))
            .collect();
        let editable = nodes.len() <= MAX_BLOCKS && !newer;
        return (blocks, doc, editable);
    }
    if let Some(md) = value
        .as_str()
        .filter(|text| newer && !text.trim_start().starts_with('<'))
    {
        // As the JiraBot asks for it, to read: it leaves out what it cannot say.
        let blocks = md_nodes(&cap(&clean(md), MAX_BODY))
            .iter()
            .take(MAX_BLOCKS)
            .map(|n| block(n, sites))
            .collect();
        return (blocks, Value::Null, false);
    }
    // Markdown or HTML, as the other connector sends it: read only.
    let text = value.as_str().map(strip_tags).unwrap_or_default();
    let blocks = read_answer(&cap(&text, MAX_BODY), sites)
        .into_iter()
        .map(|line| Block {
            kind: if line.item {
                BlockKind::Bullets
            } else {
                BlockKind::Paragraph
            },
            level: 0,
            text: line.pieces.iter().map(|p| p.text.as_str()).collect(),
            lines: vec![line],
            rows: Vec::new(),
            label: None,
            editable: false,
        })
        .collect();
    (blocks, Value::Null, false)
}

/// HTML's text, a line per block: what the other connector sends for rich text.
fn strip_tags(text: &str) -> String {
    if !text.trim_start().starts_with('<') {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut tag = false;
    for c in text.chars() {
        match c {
            '<' => {
                tag = true;
                out.push('\n');
            }
            '>' => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

/// A comment's lines, whatever its format.
fn plain_lines(value: &Value, sites: &BTreeSet<String>, max: usize) -> Vec<Line> {
    let text = match adf(value) {
        Some(doc) => doc["content"]
            .as_array()
            .into_iter()
            .flatten()
            .take(MAX_BLOCKS)
            .map(|n| block(n, sites).text)
            .collect::<Vec<_>>()
            .join("\n"),
        None => value.as_str().map(strip_tags).unwrap_or_default(),
    };
    read_answer(&cap(&clean(&text), max), sites)
}

fn children(node: &Value) -> &[Value] {
    node["content"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
}

/// One top-level node as a block.
fn block(node: &Value, sites: &BTreeSet<String>) -> Block {
    block_at(node, sites, 0)
}

fn block_at(node: &Value, sites: &BTreeSet<String>, depth: usize) -> Block {
    let mut out = Block {
        kind: BlockKind::Other,
        level: 0,
        lines: Vec::new(),
        rows: Vec::new(),
        label: None,
        text: String::new(),
        editable: false,
    };
    let kind = node["type"].as_str().unwrap_or_default();
    match kind {
        "paragraph" | "heading" => {
            let (lines, text, simple) = inline(children(node), sites);
            out.lines = lines;
            out.editable = simple;
            if kind == "heading" {
                let level = node["attrs"]["level"].as_u64().unwrap_or(1).clamp(1, 6) as u8;
                out.kind = BlockKind::Heading;
                out.level = level;
                out.text = format!("{} {}", "#".repeat(level.into()), text.replace('\n', " "));
            } else {
                out.kind = BlockKind::Paragraph;
                out.text = text.split('\n').map(guarded).collect::<Vec<_>>().join("\n");
            }
        }
        "bulletList" | "orderedList" => {
            out.kind = if kind == "bulletList" {
                BlockKind::Bullets
            } else {
                BlockKind::Numbers
            };
            out.editable = true;
            let mut texts = Vec::new();
            list(node, 0, sites, &mut out, &mut texts);
            out.text = texts.join("\n");
        }
        "codeBlock" => {
            out.kind = BlockKind::Code;
            out.label = node["attrs"]["language"].as_str().map(|l| cap(l, 30));
            let code: String = children(node)
                .iter()
                .filter_map(|t| t["text"].as_str())
                .collect();
            out.lines = code
                .lines()
                .map(|l| Line {
                    item: false,
                    pieces: vec![Piece {
                        text: l.to_owned(),
                        code: true,
                        ..Piece::default()
                    }],
                })
                .collect();
            out.text = format!(
                "```{}\n{code}\n```",
                out.label.as_deref().unwrap_or_default()
            );
            out.editable = true;
        }
        "blockquote" => {
            out.kind = BlockKind::Quote;
            out.editable = children(node).iter().all(|c| c["type"] == "paragraph");
            let mut texts = Vec::new();
            for child in children(node) {
                let (lines, text, simple) = inline(children(child), sites);
                out.editable &= simple;
                out.lines.extend(lines);
                texts.push(
                    text.lines()
                        .map(|l| format!("> {l}"))
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
            }
            out.text = texts.join("\n>\n");
        }
        "rule" => {
            out.kind = BlockKind::Rule;
            out.text = "---".into();
        }
        "table" => {
            out.kind = BlockKind::Table;
            for row in children(node).iter().take(MAX_ROWS) {
                let cells: Vec<String> = children(row)
                    .iter()
                    .take(MAX_CELLS)
                    .map(|cell| cap(&words(cell, 0).replace('|', "/"), MAX_CELL))
                    .collect();
                out.text.push_str(&format!("| {} |\n", cells.join(" | ")));
                if out.rows.is_empty() {
                    out.text
                        .push_str(&format!("|{}\n", " --- |".repeat(cells.len())));
                }
                out.rows.push(cells);
            }
            out.text = table_text(node).unwrap_or_else(|| out.text.trim_end().to_owned());
        }
        "mediaSingle" | "mediaGroup" | "media" => {
            out.kind = BlockKind::Media;
            out.text = "[media]".into();
        }
        _ => {
            out.kind = match kind {
                "panel" => BlockKind::Panel,
                "expand" | "nestedExpand" => BlockKind::Expand,
                _ => BlockKind::Other,
            };
            out.label = node["attrs"]["panelType"]
                .as_str()
                .or(node["attrs"]["title"].as_str())
                .map(|l| cap(l, 120));
            for child in children(node).iter().filter(|_| depth < MAX_DEPTH) {
                let shown = block_at(child, sites, depth + 1);
                out.lines.extend(shown.lines);
            }
            let inner = words(node, 0);
            out.text = match &out.label {
                Some(label) => format!("[{label}] {inner}"),
                None => inner,
            };
        }
    }
    // Cut to fit: its Markdown would lose the rest.
    out.editable &= out.text.chars().count() <= MAX_BLOCK;
    out.text = cap(&out.text, MAX_BLOCK);
    out
}

/// A table's Markdown with its cells' marks, when each cell is one line and
/// none of it would be cut.
fn table_text(node: &Value) -> Option<String> {
    let none = BTreeSet::new();
    let rows = children(node);
    let mut lines = Vec::new();
    for row in rows {
        let mut cells = Vec::new();
        for cell in children(row) {
            let text = match children(cell) {
                [] => String::new(),
                [one] if one["type"] == "paragraph" => inline(children(one), &none).1,
                _ => return None,
            };
            if text.contains(['|', '\n']) || text.chars().count() > MAX_CELL {
                return None;
            }
            cells.push(text.trim().to_owned());
        }
        lines.push(format!("| {} |", cells.join(" | ")));
        if lines.len() == 1 {
            lines.push(format!("|{}", " --- |".repeat(cells.len())));
        }
        if cells.len() > MAX_CELLS {
            return None;
        }
    }
    (rows.len() <= MAX_ROWS).then(|| lines.join("\n"))
}

/// A list's items, nested ones indented in its Markdown.
fn list(
    node: &Value,
    depth: usize,
    sites: &BTreeSet<String>,
    out: &mut Block,
    texts: &mut Vec<String>,
) {
    let numbered = node["type"] == "orderedList";
    for (at, item) in children(node).iter().enumerate() {
        let mark = if numbered {
            format!("{}.", at + 1)
        } else {
            "-".into()
        };
        let mut first = true;
        for part in children(item) {
            match part["type"].as_str() {
                Some("paragraph") => {
                    let (lines, text, simple) = inline(children(part), sites);
                    out.editable &= simple && first;
                    let pieces: Vec<Piece> = lines.into_iter().flat_map(|l| l.pieces).collect();
                    out.lines.push(Line { item: true, pieces });
                    texts.push(format!(
                        "{}{mark} {}",
                        "  ".repeat(depth),
                        text.replace('\n', " ")
                    ));
                    first = false;
                }
                Some("bulletList" | "orderedList") if depth < MAX_DEPTH => {
                    list(part, depth + 1, sites, out, texts)
                }
                _ => {
                    out.editable = false;
                    texts.push(format!("{}{mark} {}", "  ".repeat(depth), words(part, 0)));
                }
            }
        }
    }
}

/// A node's words, plain.
fn words(node: &Value, depth: usize) -> String {
    if depth > MAX_DEPTH {
        return String::new();
    }
    if let Some(text) = node["text"].as_str() {
        return clean(text);
    }
    let attrs = &node["attrs"];
    if let Some(text) = attrs["text"].as_str().or(attrs["shortName"].as_str()) {
        return clean(text);
    }
    let parts: Vec<String> = children(node)
        .iter()
        .map(|c| words(c, depth + 1))
        .filter(|w| !w.is_empty())
        .collect();
    let inline = node["type"] == "paragraph" || node["type"] == "heading";
    parts.join(if inline { "" } else { " " })
}

/// Inline nodes: the lines drawn, their Markdown, and whether nothing in them
/// would be lost going back from it.
fn inline(nodes: &[Value], sites: &BTreeSet<String>) -> (Vec<Line>, String, bool) {
    let mut lines = vec![Line {
        item: false,
        pieces: Vec::new(),
    }];
    let mut text = String::new();
    let mut simple = true;
    for node in nodes {
        let attrs = &node["attrs"];
        match node["type"].as_str() {
            Some("text") => {
                let words = clean(node["text"].as_str().unwrap_or_default());
                let mut piece = Piece {
                    text: words.clone(),
                    ..Piece::default()
                };
                let mut md = words.clone();
                let mut link = None;
                let mut em = false;
                for mark in node["marks"].as_array().into_iter().flatten() {
                    match mark["type"].as_str() {
                        Some("strong") => piece.strong = true,
                        Some("code") => piece.code = true,
                        Some("em") => em = true,
                        Some("link") => link = mark["attrs"]["href"].as_str().map(str::to_owned),
                        _ => simple = false,
                    }
                }
                if piece.code {
                    md = format!("`{md}`");
                } else {
                    md = escaped(&words);
                    if em {
                        md = format!("*{md}*");
                    }
                    if piece.strong {
                        md = format!("**{md}**");
                    }
                }
                if let Some(href) = link {
                    md = format!("[{md}]({href})");
                    piece.url = is_page(&href, sites).then_some(href);
                }
                text.push_str(&md);
                if let Some(line) = lines.last_mut() {
                    line.pieces.push(piece);
                }
            }
            Some("hardBreak") => {
                text.push('\n');
                lines.push(Line {
                    item: false,
                    pieces: Vec::new(),
                });
            }
            Some(kind) => {
                // A mention, a status, an emoji, a date, a link card: drawn, but its Markdown would lose it.
                simple = false;
                let words = attrs["text"]
                    .as_str()
                    .or(attrs["shortName"].as_str())
                    .or(attrs["url"].as_str())
                    .map(clean)
                    .unwrap_or_else(|| words(node, 0));
                let strong = kind == "status";
                text.push_str(&words);
                if let Some(line) = lines.last_mut() {
                    line.pieces.push(Piece {
                        text: words,
                        strong,
                        ..Piece::default()
                    });
                }
            }
            None => {}
        }
    }
    lines.retain(|l| !l.pieces.is_empty());
    (lines, text, simple)
}

/// The marks an [`inline_nodes`] text has: a `\\` before one says it is none.
const MARKS: [char; 5] = ['\\', '*', '`', '[', '<'];

/// Words as Markdown, their marks escaped when it would read them as more
/// than words ("2 * 3 * 4").
fn escaped(words: &str) -> String {
    // Longer than a block is changed here: shown as it is.
    if !words.contains(MARKS) || words.len() > MAX_BLOCK * 4 {
        return words.to_owned();
    }
    if let [one] = &inline_nodes(words)[..] {
        // A `\\` at its end would take the mark after it.
        let last = words.ends_with('\\');
        if !last && one["text"] == *words && one.get("marks").is_none() {
            return words.to_owned();
        }
    }
    let mut out = String::new();
    for c in words.chars() {
        if MARKS.contains(&c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A paragraph's line, escaped when alone it would be another block ("1. Um").
fn guarded(line: &str) -> String {
    let first = line.trim_start();
    let at = line.len() - first.len();
    let like = first.starts_with(['-', '*', '#', '>', '|', '[', '`'])
        || first.starts_with(|c: char| c.is_ascii_digit());
    if !like || matches!(&md_nodes(line)[..], [one] if one["type"] == "paragraph") {
        return line.to_owned();
    }
    let digits = first.bytes().take_while(u8::is_ascii_digit).count();
    format!("{}\\{}", &line[..at + digits], &first[digits..])
}

/// What is before the first `mark` not escaped, and after it.
fn until<'a>(text: &'a str, mark: &str) -> Option<(&'a str, &'a str)> {
    let mut from = 0;
    loop {
        let at = from + text[from..].find(mark)?;
        let slashes = text[..at].bytes().rev().take_while(|b| *b == b'\\');
        if slashes.count() % 2 == 0 {
            return Some((&text[..at], &text[at + mark.len()..]));
        }
        from = at + 1;
    }
}

/// Markdown's inline marks as ADF text nodes: `**strong**`, `*em*`, `` `code` ``, `[text](https://…)`.
fn inline_nodes(text: &str) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let push = |out: &mut Vec<Value>, words: &str, marks: Vec<Value>| {
        if words.is_empty() {
            return;
        }
        let mut node = json!({ "type": "text", "text": words });
        if !marks.is_empty() {
            node["marks"] = Value::Array(marks);
        }
        out.push(node);
    };
    for (at, line) in text.split('\n').enumerate() {
        if at > 0 {
            out.push(json!({ "type": "hardBreak" }));
        }
        let mut plain = String::new();
        let mut rest = line;
        let mut marks: Vec<Value> = Vec::new();
        while let Some(c) = rest.chars().next() {
            let mark = rest[c.len_utf8()..].chars().next();
            if let Some(mark) = mark.filter(|m| c == '\\' && m.is_ascii_punctuation()) {
                plain.push(mark);
                rest = &rest[2..];
                continue;
            }
            let found = if let Some((code, after)) =
                rest.strip_prefix('`').and_then(|r| r.split_once('`'))
            {
                Some((code.to_owned(), vec![json!({ "type": "code" })], after))
            } else if let Some((inner, after)) =
                rest.strip_prefix("**").and_then(|r| until(r, "**"))
            {
                Some((inner.to_owned(), vec![json!({ "type": "strong" })], after))
            } else if let Some((inner, after)) = rest
                .strip_prefix('*')
                .filter(|r| !r.starts_with('*'))
                .and_then(|r| until(r, "*"))
            {
                Some((inner.to_owned(), vec![json!({ "type": "em" })], after))
            } else {
                link_at(rest).map(|(label, href, after)| {
                    (
                        label.to_owned(),
                        vec![json!({ "type": "link", "attrs": { "href": href } })],
                        after,
                    )
                })
            };
            match found {
                Some((inner, kinds, after)) if !inner.is_empty() => {
                    push(&mut out, &plain, marks.clone());
                    plain.clear();
                    // `**[x](u)**` and `[**x**](u)`: both marks on it.
                    if kinds[0]["type"] == "code" {
                        push(&mut out, &inner, kinds);
                    } else {
                        for one in inline_nodes(&inner) {
                            let mut kinds = kinds.clone();
                            kinds.extend(one["marks"].as_array().cloned().unwrap_or_default());
                            push(&mut out, one["text"].as_str().unwrap_or_default(), kinds);
                        }
                    }
                    rest = after;
                    marks.clear();
                }
                _ => {
                    plain.push(c);
                    rest = &rest[c.len_utf8()..];
                }
            }
        }
        push(&mut out, &plain, marks);
    }
    out
}

/// `[label](https://…)` at the start of `text`, or `<https://…>`, its address its label.
fn link_at(text: &str) -> Option<(&str, &str, &str)> {
    if let Some((href, after)) = text.strip_prefix('<').and_then(|t| t.split_once('>')) {
        let whole = !href.contains(|c: char| c.is_whitespace() || matches!(c, '<' | '(' | ')'));
        return (whole && (href.starts_with("https://") || href.starts_with("http://")))
            .then_some((href, href, after));
    }
    let (label, rest) = text.strip_prefix('[')?.split_once("](")?;
    let end = super::link_end(rest)?;
    let href = &rest[..end];
    (href.starts_with("https://") || href.starts_with("http://") || href.starts_with("mailto:"))
        .then_some((label, href, &rest[end + 1..]))
        .filter(|(label, href, _)| !label.contains('[') && !href.contains(char::is_whitespace))
}

fn paragraph(text: &str) -> Value {
    let content = inline_nodes(text);
    if content.is_empty() {
        json!({ "type": "paragraph" })
    } else {
        json!({ "type": "paragraph", "content": content })
    }
}

/// A list's item: its marker's width and its words; `None` for any other line.
fn item_of(line: &str) -> Option<(usize, bool, &str)> {
    let words = line.trim_start();
    let indent = line.len() - words.len();
    if let Some(rest) = words.strip_prefix("- ").or(words.strip_prefix("* ")) {
        return Some((indent, false, rest));
    }
    let (number, rest) = words.split_once(". ")?;
    (!number.is_empty() && number.len() <= 4 && number.bytes().all(|b| b.is_ascii_digit()))
        .then_some((indent, true, rest))
}

/// Lines of list items as one list, nested by their indent, `depth` lists
/// in: never past [`MAX_LIST_DEPTH`], where deeper items stay. The editor
/// shows lists only [`MAX_DEPTH`] deep, so such a text is never read whole:
/// it is read only.
fn list_node(items: &[(usize, bool, &str)], depth: usize) -> Value {
    let Some(&(base, numbered, _)) = items.first() else {
        return json!({ "type": "bulletList", "content": [] });
    };
    let mut content: Vec<Value> = Vec::new();
    let mut at = 0;
    while at < items.len() {
        let (_, _, words) = items[at];
        let inner_end = items[at + 1..]
            .iter()
            .position(|(indent, ..)| *indent <= base || depth + 1 >= MAX_LIST_DEPTH)
            .map_or(items.len(), |p| at + 1 + p);
        let mut parts = vec![paragraph(words)];
        if inner_end > at + 1 {
            parts.push(list_node(&items[at + 1..inner_end], depth + 1));
        }
        content.push(json!({ "type": "listItem", "content": parts }));
        at = inner_end;
    }
    json!({ "type": if numbered { "orderedList" } else { "bulletList" }, "content": content })
}

/// The panels a line opens with "[info] …", as a panel's block reads.
const PANELS: [&str; 5] = ["info", "note", "warning", "error", "success"];

/// "[info] words": a panel's kind and its words.
fn panel_of(line: &str) -> Option<(&str, &str)> {
    let (kind, words) = line.trim().strip_prefix('[')?.split_once("] ")?;
    PANELS.contains(&kind).then_some((kind, words))
}

/// "| a | b |": a table's row, its cells; none when it is more than a table
/// is read back with, so nothing of it is left out of what you are shown.
fn row_of(line: &str) -> Option<Vec<&str>> {
    let inner = line.trim().strip_prefix('|')?.strip_suffix('|')?;
    let cells: Vec<&str> = inner.split('|').map(str::trim).collect();
    (cells.len() <= MAX_CELLS && cells.iter().all(|c| c.chars().count() <= MAX_CELL))
        .then_some(cells)
}

/// "| --- | :-: |": under a table's head.
fn is_rule_row(line: &str) -> bool {
    row_of(line).is_some_and(|cells| {
        cells.iter().all(|c| {
            let dashes = c.trim_matches(':');
            !dashes.is_empty() && dashes.bytes().all(|b| b == b'-')
        })
    })
}

fn table_node(rows: &[Vec<&str>]) -> Value {
    let content: Vec<Value> = rows
        .iter()
        .enumerate()
        .map(|(at, cells)| {
            let kind = if at == 0 { "tableHeader" } else { "tableCell" };
            let cells: Vec<Value> = cells
                .iter()
                .map(|c| json!({ "type": kind, "content": [paragraph(c)] }))
                .collect();
            json!({ "type": "tableRow", "content": cells })
        })
        .collect();
    json!({ "type": "table", "content": content })
}

/// Markdown as ADF nodes: headings, paragraphs, lists, code, quotes, rules,
/// tables ("| a | b |" over "| --- | --- |") and panels ("[info] …").
pub fn md_nodes(md: &str) -> Vec<Value> {
    let lines: Vec<&str> = md.lines().collect();
    let mut out = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        let words = line.trim();
        if words.is_empty() {
            at += 1;
            continue;
        }
        if let Some(language) = words.strip_prefix("```") {
            let end = lines[at + 1..]
                .iter()
                .position(|l| l.trim() == "```")
                .map_or(lines.len(), |p| at + 1 + p);
            let code = lines[at + 1..end].join("\n");
            let mut node = json!({ "type": "codeBlock" });
            if !language.trim().is_empty() {
                node["attrs"] = json!({ "language": language.trim() });
            }
            if !code.is_empty() {
                node["content"] = json!([{ "type": "text", "text": code }]);
            }
            out.push(node);
            at = end + 1;
            continue;
        }
        let hashes = words.bytes().take_while(|b| *b == b'#').count();
        if (1..=6).contains(&hashes) && words[hashes..].starts_with(' ') {
            let mut node = paragraph(words[hashes..].trim());
            node["type"] = json!("heading");
            node["attrs"] = json!({ "level": hashes });
            out.push(node);
            at += 1;
            continue;
        }
        if words == "---" || words == "***" {
            out.push(json!({ "type": "rule" }));
            at += 1;
            continue;
        }
        if let Some((kind, said)) = panel_of(line) {
            out.push(json!({ "type": "panel", "attrs": { "panelType": kind }, "content": [paragraph(said)] }));
            at += 1;
            continue;
        }
        if let (Some(head), true) = (
            row_of(line),
            lines.get(at + 1).is_some_and(|l| is_rule_row(l)),
        ) {
            let mut rows = vec![head];
            let mut end = at + 2;
            while let Some(cells) = lines.get(end).and_then(|l| row_of(l)) {
                rows.push(cells);
                end += 1;
            }
            // Longer than a table is read back: its lines as they are, none lost.
            if rows.len() <= MAX_ROWS {
                out.push(table_node(&rows));
                at = end;
                continue;
            }
        }
        if item_of(line).is_some() {
            let mut items: Vec<(usize, bool, &str)> = Vec::new();
            while let Some(line) = lines.get(at) {
                if let Some(item) = item_of(line) {
                    items.push(item);
                    at += 1;
                    continue;
                }
                // After a blank line, one further in is the same list still;
                // so is the number after an inner list's end.
                let base = items[0].0;
                let next = lines.get(at + 1).copied().unwrap_or_default();
                let same = item_of(next).is_some_and(|(indent, numbered, _)| {
                    indent > base
                        || (indent == base
                            && numbered
                            && !next.trim_start().starts_with("1.")
                            && items.last().is_some_and(|(last, ..)| *last > base))
                });
                if !line.trim().is_empty() || !same {
                    break;
                }
                at += 1;
            }
            out.push(list_node(&items, 0));
            continue;
        }
        if words.starts_with('>') {
            let mut quoted = Vec::new();
            while let Some(rest) = lines.get(at).and_then(|l| l.trim().strip_prefix('>')) {
                quoted.push(rest.strip_prefix(' ').unwrap_or(rest));
                at += 1;
            }
            let content: Vec<Value> = quoted
                .split(|l| l.trim().is_empty())
                .filter(|p| !p.is_empty())
                .map(|p| paragraph(&p.join("\n")))
                .collect();
            out.push(json!({ "type": "blockquote", "content": content }));
            continue;
        }
        let mut text = Vec::new();
        while let Some(l) = lines.get(at).filter(|l| {
            let w = l.trim();
            !w.is_empty()
                && !w.starts_with("```")
                && !w.starts_with('#')
                && !w.starts_with('>')
                && item_of(l).is_none()
                && panel_of(l).is_none()
                && row_of(l).is_none()
        }) {
            text.push(l.trim());
            at += 1;
        }
        if text.is_empty() {
            // A line that starts like something else and is not: as it is.
            text.push(words);
            at += 1;
        }
        out.push(paragraph(&text.join("\n")));
    }
    out
}

/// The texts of `md` as this page's blocks would show them.
pub fn md_blocks(md: &str) -> Vec<String> {
    let none = BTreeSet::new();
    md_nodes(md).iter().map(|n| block(n, &none).text).collect()
}

/// The longest run of the same texts in both, as pairs of places: each in
/// its own where that is as long.
pub(super) fn common(a: &[String], b: &[String]) -> Vec<(usize, usize)> {
    let mut table = vec![vec![0u32; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            table[i][j] = if a[i] == b[j] {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            out.push((i, j));
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    let same = (0..a.len().min(b.len())).filter(|i| a[*i] == b[*i]);
    let same: Vec<_> = same.map(|i| (i, i)).collect();
    if same.len() == out.len() {
        same
    } else {
        out
    }
}

/// Why a change cannot be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// Its text did not come whole: it would lose what it cannot show.
    NotEditable,
    TooLong,
    /// The same as it is.
    Nothing,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotEditable => "not-editable",
            Self::TooLong => "too-long",
            Self::Nothing => "nothing",
        })
    }
}

/// What would go: its title and its text, and the lines that change.
#[derive(Debug, Clone, PartialEq)]
pub struct Edit {
    pub title: Option<String>,
    pub body: Option<Value>,
    pub diff: Vec<DiffLine>,
    /// The text as it would be, drawn as the panel draws a read one.
    pub blocks: Vec<Block>,
}

/// All the newer connector's text says, drawn by the panel or not.
pub(super) fn all_said(doc: &Doc) -> Vec<String> {
    doc.body.as_str().map(html::all_said).unwrap_or_default()
}

/// The JiraBot's rewrite of `doc` (`texts`), with what the Markdown it reads
/// leaves out of the newer connector's text put back ([`html::fit`]).
pub fn fitted(doc: &Doc, texts: &[String]) -> Vec<String> {
    let texts = texts.iter().map(|t| clean(t)).collect();
    match doc.body.as_str() {
        Some(html) => html::fit(html, &doc.blocks, texts),
        None => texts,
    }
}

/// `doc` with `title` and its blocks as `texts`: a block whose text stayed
/// goes back as it was read; one changed, from its Markdown.
pub fn edit(doc: &Doc, title: &str, texts: &[String]) -> Result<Edit, Refused> {
    let title = clean(title).replace('\n', " ").trim().to_owned();
    if title.chars().count() > MAX_TITLE
        || texts.len() > MAX_BLOCKS * 4
        || texts.iter().any(|t| t.chars().count() > MAX_BLOCK)
        || texts.iter().map(|t| t.chars().count()).sum::<usize>() > MAX_BODY
    {
        return Err(Refused::TooLong);
    }
    let was: Vec<String> = doc.blocks.iter().map(|b| b.text.clone()).collect();
    let texts: Vec<String> = texts.iter().map(|t| clean(t)).collect();
    let body = if texts == was {
        None
    } else if !doc.editable {
        return Err(Refused::NotEditable);
    } else {
        let nodes = doc.body["content"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let kept = common(&was, &texts);
        // A table, a panel, a picture: its Markdown would lose it.
        let lost = doc
            .blocks
            .iter()
            .enumerate()
            .any(|(i, b)| !b.editable && !kept.iter().any(|(a, _)| *a == i));
        if lost {
            return Err(Refused::NotEditable);
        }
        if let Some(html) = doc.body.as_str() {
            let body = html::edit(html, &was, &texts, &kept)?;
            let body = (body != html).then(|| json!(body));
            return finish(doc, title, &was, body);
        }
        let mut content = Vec::new();
        for (j, text) in texts.iter().enumerate() {
            match kept.iter().find(|(_, b)| *b == j) {
                Some((i, _)) => content.extend(nodes.get(*i).cloned()),
                None => {
                    let made = md_nodes(text);
                    // Read back cut, what you were shown would not be all that goes.
                    if made
                        .iter()
                        .any(|n| block(n, &BTreeSet::new()).text.chars().count() >= MAX_BLOCK)
                    {
                        return Err(Refused::TooLong);
                    }
                    content.extend(made);
                }
            }
        }
        let mut body = doc.body.clone();
        body["content"] = Value::Array(content);
        Some(body)
    };
    finish(doc, title, &was, body)
}

/// The edit with `title` and `body`, drawn and compared with what was read.
fn finish(doc: &Doc, title: String, was: &[String], body: Option<Value>) -> Result<Edit, Refused> {
    let title = (!title.is_empty() && title != doc.title).then_some(title);
    if title.is_none() && body.is_none() {
        return Err(Refused::Nothing);
    }
    let none = BTreeSet::new();
    let blocks: Vec<Block> = match &body {
        // What Ferlo made and cannot read back is never sent.
        Some(Value::String(html)) => html::blocks(html, &none).ok_or(Refused::NotEditable)?,
        Some(body) => children(body).iter().map(|n| block(n, &none)).collect(),
        None => doc.blocks.clone(),
    };
    let shown: Vec<String> = blocks.iter().map(|b| b.text.clone()).collect();
    let mut diff = Vec::new();
    if let Some(new) = &title {
        diff.extend(diff_lines(&doc.title, new));
    }
    if body.is_some() {
        diff.extend(diff_lines(&was.join("\n\n"), &shown.join("\n\n")));
    }
    Ok(Edit {
        title,
        body,
        diff,
        blocks,
    })
}

/// The tool and its input that make `edit` there, exactly; with the first
/// connector's tools, the ones that take ADF, or the newer one's, in HTML,
/// for what it read (22/12).
pub fn edit_input(doc: &Doc, edit: &Edit) -> (&'static str, Value) {
    if doc.newer {
        return newer_edit_input(doc, edit);
    }
    match doc.kind {
        DocKind::Card => {
            let mut fields = Map::new();
            if let Some(title) = &edit.title {
                fields.insert("summary".into(), json!(title));
            }
            if let Some(body) = &edit.body {
                fields.insert("description".into(), body.clone());
            }
            let mut input =
                json!({ "cloudId": doc.cloud, "issueIdOrKey": doc.key, "fields": fields });
            if edit.body.is_some() {
                input["contentFormat"] = json!("adf");
            }
            ("editJiraIssue", input)
        }
        DocKind::Page => {
            let body = edit.body.as_ref().unwrap_or(&doc.body);
            (
                "updateConfluencePage",
                json!({
                    "cloudId": doc.cloud,
                    "pageId": doc.key,
                    "title": edit.title.as_deref().unwrap_or(&doc.title),
                    "body": body.to_string(),
                    "contentFormat": "adf",
                    "versionMessage": "Ferlo",
                }),
            )
        }
    }
}

/// The same with the newer connector: the fields as a list, the page's
/// text with Confluence's token of the read, each only when it changes.
fn newer_edit_input(doc: &Doc, edit: &Edit) -> (&'static str, Value) {
    match doc.kind {
        DocKind::Card => {
            let mut fields = Vec::new();
            if let Some(title) = &edit.title {
                fields.push(json!({ "key": "summary", "value": title }));
            }
            if let Some(body) = &edit.body {
                fields.push(json!({ "key": "description", "value": body }));
            }
            let mut input =
                json!({ "cloudId": doc.cloud, "issueIdOrKey": doc.key, "fields": fields });
            if edit.body.is_some() {
                input["contentFormat"] = json!("html");
            }
            ("editJiraIssue", input)
        }
        DocKind::Page => {
            let mut input =
                json!({ "cloudId": doc.cloud, "contentId": doc.key, "versionMessage": "Ferlo" });
            if let Some(token) = &doc.snapshot {
                input["snapshotToken"] = json!(token);
            }
            if let Some(title) = &edit.title {
                input["title"] = json!(title);
            }
            if let Some(body) = &edit.body {
                input["body"] = json!({ "format": "html", "value": body });
            }
            ("updateConfluenceContent", input)
        }
    }
}

/// The tool and its input that read a card or a page whole, for the panel.
pub fn read_call(kind: DocKind, cloud: &str, key: &str) -> (&'static str, Value) {
    match kind {
        DocKind::Card => (
            "getJiraIssue",
            json!({
                "cloudId": cloud,
                "issueIdOrKey": key,
                "responseContentFormat": "adf",
                "fields": ["summary", "description", "status", "assignee", "reporter", "priority", "issuetype", "labels", "project", "updated", "comment"],
            }),
        ),
        DocKind::Page => (
            "getConfluencePage",
            json!({ "cloudId": cloud, "pageId": key, "contentFormat": "adf" }),
        ),
    }
}

/// The same read on the newer connector (21/12), which has no ADF: in HTML,
/// which leaves nothing out, with Confluence's token to write it back (22/12).
fn newer_read_call(kind: DocKind, cloud: &str, key: &str) -> (&'static str, Value) {
    match kind {
        DocKind::Card => (
            "getJiraIssue",
            json!({ "cloudId": cloud, "issueIdOrKey": key, "view": "full", "responseContentFormat": "html" }),
        ),
        DocKind::Page => (
            "getConfluenceContent",
            json!({ "cloudId": cloud, "contentId": key, "detail": "full", "content_format": "html" }),
        ),
    }
}

/// The JiraBot's rewrite of a card's description or a page (20/12): shown
/// beside as a change to accept or undo, never sent by itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    pub kind: DocKind,
    /// The site it is on, one of yours.
    pub site: String,
    pub key: String,
    /// The new title, when it changes it.
    pub title: Option<String>,
    /// Its text, as the blocks it would make.
    pub texts: Vec<String>,
}

/// A rewrite of text only, the bot's: a card's description (its title
/// besides), or a page's text.
pub fn proposal(tool: &str, input: &Value) -> Option<Proposal> {
    let html = [&input["contentFormat"], &input["body"]["format"]]
        .into_iter()
        .any(|f| *f == "html");
    let text = |v: &Value| -> Option<Vec<String>> {
        let none = BTreeSet::new();
        if html {
            let blocks = html::blocks(v.as_str()?, &none)?;
            return Some(blocks.into_iter().map(|b| b.text).collect());
        }
        if let Some(doc) = adf(v) {
            return Some(
                children(&doc)
                    .iter()
                    .map(|n| block(n, &none).text)
                    .collect(),
            );
        }
        let md = v.as_str()?;
        (md.chars().count() <= MAX_BODY).then(|| md_blocks(&clean(md)))
    };
    let title = |v: &Value| v.as_str().map(|t| cap(&clean(t), MAX_TITLE));
    if input["contentFormat"]
        .as_str()
        .is_some_and(|f| !matches!(f, "markdown" | "adf" | "html"))
    {
        return None;
    }
    match tool {
        "editJiraIssue" => {
            let key = input["issueIdOrKey"].as_str().filter(|k| is_key(k))?;
            let fields = &input["fields"];
            // An object by name, or the newer connector's list of {name, key or id; value}.
            let field = |name: &str| -> Option<&Value> {
                fields.get(name).or_else(|| {
                    fields.as_array()?.iter().find_map(|f| {
                        ["name", "key", "id"]
                            .iter()
                            .find_map(|k| f[*k].as_str())
                            .filter(|n| n.eq_ignore_ascii_case(name))?;
                        f.as_object().filter(|o| o.len() == 2)?.get("value")
                    })
                })
            };
            let count = fields
                .as_object()
                .map(Map::len)
                .or(fields.as_array().map(Vec::len))?;
            let description = field("description")?;
            let summary = field("summary");
            let extra = input.as_object()?.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "cloudId"
                        | "issueIdOrKey"
                        | "fields"
                        | "contentFormat"
                        | "responseContentFormat"
                        | "actionSource"
                )
            });
            if extra || count != 1 + usize::from(summary.is_some()) {
                return None;
            }
            Some(Proposal {
                kind: DocKind::Card,
                site: String::new(),
                key: key.to_owned(),
                title: summary.and_then(title),
                texts: text(description)?,
            })
        }
        "updateConfluencePage" | "updateConfluenceContent" => {
            let key = ["pageId", "contentId"]
                .iter()
                .find_map(|k| input[*k].as_str())
                .filter(|id| is_page_id(id))?;
            let body = &input["body"];
            if body["format"]
                .as_str()
                .is_some_and(|f| f != "markdown" && f != "html")
            {
                return None;
            }
            let body = if body.is_object() {
                &body["value"]
            } else {
                body
            };
            Some(Proposal {
                kind: DocKind::Page,
                site: String::new(),
                key: key.to_owned(),
                title: title(&input["title"]),
                texts: text(body)?,
            })
        }
        _ => None,
    }
}

/// The newer connector's text of it, to tell whether it is still what you
/// saw: a card's `updated` comes to the minute only. Without the names of
/// its nodes, which one read may give and the next not.
pub(super) fn seen_text(doc: &Doc) -> Option<String> {
    doc.body.as_str().map(html::without_ids)
}

/// What goes once you allow `edit` in the panel: exactly its input, to that
/// card or page, while it is still as `doc` was.
pub fn doc_change(doc: &Doc, edit: &Edit) -> Change {
    let (tool, input) = edit_input(doc, edit);
    let rows = edit
        .title
        .iter()
        .map(|title| Row {
            name: "summary".into(),
            before: Some(doc.title.clone()),
            after: title.clone(),
        })
        .collect();
    Change {
        tool: tool.to_owned(),
        input,
        call: None,
        kind: Kind::Edit,
        site: Some(doc.site.clone()),
        key: doc.key.clone(),
        title: doc.title.clone(),
        url: Some(doc.url.clone()),
        text: None,
        rows,
        destructive: false,
        made: None,
        base: Some((doc.id.clone(), doc.stamp.clone())),
        newer: doc.newer,
        was: seen_text(doc),
    }
}

/// The panel's run reads one card or page whole, with the first connector's
/// tool that gives its text as ADF.
pub fn read_message(kind: DocKind, site: &str, key: &str) -> String {
    let (tool, input) = read_call(kind, site, key);
    let (other, other_input) = newer_read_call(kind, site, key);
    let newer = CONNECTORS[1];
    user_line(&format!(
        "This is Ferlo's panel, not the person: call {CONNECTOR}{tool} once, with exactly this input, then write only OK.\n{input}\nIf {CONNECTOR}{tool} is not among your tools, call {newer}{other} once instead, with exactly this input:\n{other_input}"
    ))
}

/// The panel's run sends what you allowed: it lists your sites, reads it
/// again, makes the change (Ferlo puts in the text you saw), and reads it
/// once more, with the connector it was read with.
pub fn send_message(change: &Change) -> String {
    let mut short = change.input.clone();
    for big in ["/fields/description", "/body/value"] {
        if let Some(value) = short.pointer_mut(big) {
            *value = json!("FERLO");
        }
    }
    if short["body"].is_string() {
        short["body"] = json!("FERLO");
    }
    for field in short
        .get_mut("fields")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if field["key"] == "description" {
            field["value"] = json!("FERLO");
        }
    }
    let base = change
        .base
        .as_ref()
        .map(|(id, _)| id.as_str())
        .unwrap_or_default();
    let (kind, site, key) = match base.split(':').collect::<Vec<_>>()[..] {
        ["page", site, key] => (DocKind::Page, site, key),
        [_, site, key] => (DocKind::Card, site, key),
        _ => (DocKind::Card, "", ""),
    };
    let via = if change.newer {
        CONNECTORS[1]
    } else {
        CONNECTOR
    };
    let (read, input) = if change.newer {
        newer_read_call(kind, site, key)
    } else {
        read_call(kind, site, key)
    };
    // The sites first: a change goes only to one this run lists (22/12).
    let mut steps = vec![
        format!("Call {via}getAccessibleAtlassianResources with {{}}"),
        format!("Call {via}{read} with {input}"),
    ];
    steps.push(format!(
        "Call {via}{} with {short} (Ferlo puts in the text the person allowed).",
        change.tool
    ));
    steps.push(format!("Call {via}{read} with the same input as in 2."));
    let steps: Vec<String> = steps
        .iter()
        .enumerate()
        .map(|(at, step)| format!("{}. {step}", at + 1))
        .collect();
    user_line(&format!(
        "This is Ferlo's panel: the person allowed one change, as Ferlo showed it. Do exactly this, in order, then write only OK:\n{}",
        steps.join("\n")
    ))
}

#[cfg(test)]
mod tests;
