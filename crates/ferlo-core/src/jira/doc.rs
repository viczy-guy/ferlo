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
use super::{link_end, user_line, CONNECTORS};
use crate::diff::{lines as diff_lines, DiffLine};
use crate::notes::secrets;
use crate::requests::cap;

mod adf;
mod edit;
mod html;
mod md;
mod read;

pub(super) use edit::{all_said, seen_text};
pub use edit::{
    doc_change, edit, edit_input, fitted, proposal, read_call, read_message, send_message, Edit,
    Proposal, Refused,
};
pub use md::{md_blocks, md_nodes};
pub use read::listed;

#[cfg(test)]
use adf::escaped;
use adf::{adf, block, body_of, children, plain_lines, until, words};
use md::{common, inline_nodes};
use read::{
    clean, content, holder, page_body, read_card, read_page, snapshot_of, stamped, Span, Words,
    BREAK,
};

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

#[cfg(test)]
mod tests;
