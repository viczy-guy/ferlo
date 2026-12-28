use super::*;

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
pub(in crate::jira) fn all_said(doc: &Doc) -> Vec<String> {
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
pub(in crate::jira) fn seen_text(doc: &Doc) -> Option<String> {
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
