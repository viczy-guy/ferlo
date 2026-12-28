use super::*;

/// Words with the same marks and link; spaces between them made one, none
/// in code. A line break (`BREAK`) and the end of a paragraph inside a
/// quote, an item or a cell (`PARAGRAPH`) are spans of their own.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Span {
    pub(super) text: String,
    pub(super) marks: u8,
    pub(super) href: Option<Arc<str>>,
}

const STRONG: u8 = 1;
const EM: u8 = 2;
const CODE: u8 = 4;
const STRIKE: u8 = 8;
pub(super) const BREAK: u8 = 16;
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
pub(super) struct Words {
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
    pub(super) fn part(&mut self) -> Option<Vec<Span>> {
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
    pub(super) fn adf(&mut self, nodes: &[Value]) -> Option<()> {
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

pub(super) fn content(node: &Value) -> &[Value] {
    node["content"].as_array().map_or(&[], Vec::as_slice)
}

/// Confluence's token of a read, however the newer connector puts it.
pub(super) fn snapshot_of(value: &Value) -> Option<String> {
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
pub(super) fn holder(data: &Value, is: impl Fn(&Value) -> bool) -> Option<&Value> {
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
pub(super) fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'))
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect()
}

pub(super) fn read_card(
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

pub(super) fn read_page(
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
pub(super) fn stamped(mut doc: Doc) -> Option<Doc> {
    doc.editable &= doc
        .stamp
        .as_ref()
        .is_some_and(|s| !s.is_empty() && s.len() <= 60);
    Some(doc)
}

/// Where a page's text is: the body itself, or under its format's name.
pub(super) fn page_body(body: &Value) -> &Value {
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
