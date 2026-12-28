use super::*;

const SITE: &str = "acme.atlassian.net";

fn sites() -> BTreeSet<String> {
    BTreeSet::from([SITE.to_owned()])
}

fn text(words: &str) -> Value {
    json!({ "type": "text", "text": words })
}

fn marked(words: &str, mark: Value) -> Value {
    json!({ "type": "text", "text": words, "marks": [mark] })
}

fn para(content: Value) -> Value {
    json!({ "type": "paragraph", "content": content })
}

/// A description with one of each: what can be changed here and what cannot.
fn body() -> Value {
    json!({ "type": "doc", "version": 1, "content": [
        { "type": "heading", "attrs": { "level": 2 }, "content": [text("Contexto")] },
        para(json!([text("A fila "), marked("alarma", json!({ "type": "strong" })), text(" às "), marked("3h", json!({ "type": "code" }))])),
        { "type": "bulletList", "content": [
            { "type": "listItem", "content": [para(json!([text("um")]))] },
            { "type": "listItem", "content": [para(json!([text("dois")])),
                { "type": "bulletList", "content": [{ "type": "listItem", "content": [para(json!([text("dentro")]))] }] }] },
        ] },
        { "type": "codeBlock", "attrs": { "language": "sh" }, "content": [text("kubectl get pods\nexit")] },
        para(json!([text("Falar com "), { "type": "mention", "attrs": { "id": "u1", "text": "@Ana" } }])),
        { "type": "table", "content": [
            { "type": "tableRow", "content": [
                { "type": "tableHeader", "content": [para(json!([text("Fila")]))] },
                { "type": "tableHeader", "content": [para(json!([text("Dono")]))] }] },
            { "type": "tableRow", "content": [
                { "type": "tableCell", "content": [para(json!([text("pix")]))] },
                { "type": "tableCell", "content": [para(json!([text("infra")]))] }] },
        ] },
    ] })
}

fn issue() -> Value {
    let comments: Vec<Value> = (1..=25)
        .map(|n| json!({ "author": { "displayName": format!("P{n}") }, "created": "2026-12-19T10:00:00.000-0300",
            "body": { "type": "doc", "content": [para(json!([text(&format!("comentário {n}"))]))] } }))
        .collect();
    json!({ "id": "10012", "key": "PROJ-12", "fields": {
        "summary": "Fila com alarme",
        "status": { "name": "Em andamento", "statusCategory": { "key": "indeterminate" } },
        "assignee": { "displayName": "Ana", "accountId": "u1" },
        "reporter": { "displayName": "Bia" },
        "priority": { "name": "High" },
        "issuetype": { "name": "Task" },
        "labels": ["infra", "fila"],
        "project": { "key": "PROJ", "name": "Projeto" },
        "updated": "2026-12-20T09:00:00.000-0300",
        "description": body(),
        "comment": { "comments": comments, "total": 25 },
    } })
}

fn card() -> Doc {
    read_doc(
        "getJiraIssue",
        &json!({ "cloudId": SITE }),
        &issue(),
        SITE,
        &sites(),
    )
    .unwrap()
}

fn page() -> Doc {
    let data = json!({ "id": "98765", "title": "Runbook da fila", "version": { "number": 7 },
        "_links": { "webui": "/spaces/OPS/pages/98765/Runbook" },
        "body": { "atlas_doc_format": { "value": body().to_string() } } });
    read_doc(
        "getConfluencePage",
        &json!({ "pageId": "98765" }),
        &data,
        SITE,
        &sites(),
    )
    .unwrap()
}

#[test]
fn a_page_whose_link_ferlo_cannot_read_back_gets_one_it_can() {
    for webui in [
        "/x/AbCd",
        "/spaces/OPS/overview",
        "/spaces/OPS/pages/111/Other",
    ] {
        let data = json!({ "id": "98765", "title": "Runbook", "version": { "number": 7 },
            "_links": { "webui": webui },
            "body": { "atlas_doc_format": { "value": body().to_string() } } });
        let doc = read_doc(
            "getConfluencePage",
            &json!({ "pageId": "98765" }),
            &data,
            SITE,
            &sites(),
        )
        .unwrap();
        assert_eq!(
            doc.url, "https://acme.atlassian.net/wiki/pages/viewpage.action?pageId=98765",
            "{webui}"
        );
        assert_eq!(
            doc_link(&doc.url, &sites()),
            Some((DocKind::Page, SITE.to_owned(), "98765".to_owned()))
        );
    }
    assert_eq!(
        page().url,
        "https://acme.atlassian.net/wiki/spaces/OPS/pages/98765/Runbook"
    );
}

fn texts(doc: &Doc) -> Vec<String> {
    doc.blocks.iter().map(|b| b.text.clone()).collect()
}

#[test]
fn a_card_is_read_whole_as_jira_shows_it_with_its_last_comments() {
    let doc = card();
    assert_eq!(
        (doc.id.as_str(), doc.url.as_str()),
        (
            "card:acme.atlassian.net:PROJ-12",
            "https://acme.atlassian.net/browse/PROJ-12"
        )
    );
    assert_eq!(
        (
            doc.title.as_str(),
            doc.status.as_deref(),
            doc.tone.as_deref()
        ),
        ("Fila com alarme", Some("Em andamento"), Some("blue"))
    );
    let field = |name: &str| {
        doc.fields
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    };
    assert_eq!(
        (field("assignee"), field("priority"), field("labels")),
        (Some("Ana"), Some("High"), Some("infra, fila"))
    );
    assert!(doc.editable);
    assert_eq!(
        texts(&doc)[..4],
        [
            "## Contexto",
            "A fila **alarma** às `3h`",
            "- um\n- dois\n  - dentro",
            "```sh\nkubectl get pods\nexit\n```"
        ]
    );
    let kinds: Vec<_> = doc.blocks.iter().map(|b| (b.kind, b.editable)).collect();
    assert_eq!(
        kinds,
        [
            (BlockKind::Heading, true),
            (BlockKind::Paragraph, true),
            (BlockKind::Bullets, true),
            (BlockKind::Code, true),
            // A mention would be lost to its Markdown.
            (BlockKind::Paragraph, false),
            (BlockKind::Table, false),
        ]
    );
    assert_eq!(doc.blocks[5].rows, [["Fila", "Dono"], ["pix", "infra"]]);
    assert_eq!(doc.comments.len(), MAX_COMMENTS);
    assert_eq!(doc.comments.last().unwrap().who, "P25");
    assert_eq!(doc.comments[0].lines[0].pieces[0].text, "comentário 6");
}

#[test]
fn a_page_is_read_from_its_adf_however_the_connector_wraps_it() {
    let doc = page();
    assert_eq!(
        (doc.kind, doc.key.as_str(), doc.place.as_deref()),
        (DocKind::Page, "98765", Some("OPS"))
    );
    assert_eq!(
        doc.url,
        "https://acme.atlassian.net/wiki/spaces/OPS/pages/98765/Runbook"
    );
    assert_eq!(doc.stamp.as_deref(), Some("7"));
    assert!(doc.editable);
    assert_eq!(texts(&doc), texts(&card()));
    // As the body itself, or the answer wrapped in another.
    let wrapped = json!({ "page": { "id": 98765, "title": "R", "version": { "number": 8 }, "body": body() } });
    let doc = read_doc("getConfluencePage", &json!({}), &wrapped, SITE, &sites()).unwrap();
    assert_eq!((doc.key.as_str(), doc.blocks.len()), ("98765", 6));
}

#[test]
fn a_text_that_did_not_come_whole_is_drawn_but_never_changed() {
    let mut data = issue();
    data["fields"]["description"] =
        json!("## Contexto\n- **um** [aqui](https://acme.atlassian.net/browse/PROJ-1)");
    let doc = read_doc("getJiraIssue", &json!({}), &data, SITE, &sites()).unwrap();
    assert!(!doc.editable);
    let link = doc.blocks[1].lines[0]
        .pieces
        .iter()
        .find_map(|p| p.url.as_deref());
    assert_eq!(link, Some("https://acme.atlassian.net/browse/PROJ-1"));
    assert_eq!(
        edit(&doc, "Fila com alarme", &["outro".into()]),
        Err(Refused::NotEditable)
    );
    // Its title still can.
    assert!(edit(&doc, "Fila nova", &texts(&doc)).is_ok());
    // Nothing that tells whether it changed since: read only.
    data = issue();
    data["fields"].as_object_mut().unwrap().remove("updated");
    assert!(
        !read_doc("getJiraIssue", &json!({}), &data, SITE, &sites())
            .unwrap()
            .editable
    );
}

#[test]
fn what_you_did_not_touch_goes_back_exactly_as_it_was_read() {
    let doc = card();
    let mut new = texts(&doc);
    new[1] = "A fila **para** às `4h`, veja [o painel](https://grafana.example/d/1)".into();
    new.insert(3, "Passos:".into());
    let made = edit(&doc, " Fila com alarme ", &new).unwrap();
    assert_eq!(made.title, None);
    let content = made.body.unwrap()["content"].as_array().unwrap().clone();
    let old = body()["content"].as_array().unwrap().clone();
    assert_eq!(content.len(), 7);
    // Untouched: as they came, the mention and the table too.
    for (at, was) in [(0, 0), (2, 2), (4, 3), (5, 4), (6, 5)] {
        assert_eq!(content[at], old[was], "{at}");
    }
    assert_eq!(
        content[1]["content"],
        json!([
            text("A fila "),
            marked("para", json!({ "type": "strong" })),
            text(" às "),
            marked("4h", json!({ "type": "code" })),
            text(", veja "),
            marked(
                "o painel",
                json!({ "type": "link", "attrs": { "href": "https://grafana.example/d/1" } })
            )
        ])
    );
    assert_eq!(content[3], para(json!([text("Passos:")])));
    // What it shows is what changes.
    let removed: Vec<_> = made
        .diff
        .iter()
        .filter(|l| l.kind == crate::diff::LineKind::Removed)
        .collect();
    assert_eq!(removed.len(), 1);
}

#[test]
fn a_table_or_a_mention_is_never_lost_to_its_markdown() {
    let doc = card();
    for at in [4, 5] {
        let mut new = texts(&doc);
        new[at] = "outra coisa".into();
        assert_eq!(
            edit(&doc, &doc.title, &new),
            Err(Refused::NotEditable),
            "{at}"
        );
        new.remove(at);
        assert_eq!(
            edit(&doc, &doc.title, &new),
            Err(Refused::NotEditable),
            "{at}"
        );
    }
    assert_eq!(edit(&doc, &doc.title, &texts(&doc)), Err(Refused::Nothing));
    assert_eq!(
        edit(&doc, &"x".repeat(MAX_TITLE + 1), &texts(&doc)),
        Err(Refused::TooLong)
    );
}

#[test]
fn markdown_becomes_headings_lists_code_quotes_and_marks() {
    let nodes = md_nodes("# Título\n\nUma *linha*\noutra\n\n1. a\n2. b\n   - c\n\n```py\nx = 1\n```\n\n> dito\n\n---");
    let kinds: Vec<&str> = nodes.iter().map(|n| n["type"].as_str().unwrap()).collect();
    assert_eq!(
        kinds,
        [
            "heading",
            "paragraph",
            "orderedList",
            "codeBlock",
            "blockquote",
            "rule"
        ]
    );
    assert_eq!(nodes[0]["attrs"]["level"], 1);
    assert_eq!(
        nodes[1]["content"],
        json!([text("Uma "), marked("linha", json!({ "type": "em" })), { "type": "hardBreak" }, text("outra")])
    );
    assert_eq!(nodes[2]["content"][1]["content"][1]["type"], "bulletList");
    assert_eq!(
        nodes[3],
        json!({ "type": "codeBlock", "attrs": { "language": "py" }, "content": [text("x = 1")] })
    );
    // Back again, the same text.
    assert_eq!(md_blocks("- a\n- b\n  - c"), ["- a\n- b\n  - c"]);
    // A link only to a web address.
    assert_eq!(
        md_nodes("[x](javascript:alert(1))")[0]["content"],
        json!([text("[x](javascript:alert(1))")])
    );
}

#[test]
fn the_change_goes_to_that_card_or_page_with_exactly_its_input() {
    let doc = card();
    let mut new = texts(&doc);
    new[0] = "## Contexto novo".into();
    let made = edit(&doc, "Fila nova", &new).unwrap();
    let change = doc_change(&doc, &made);
    assert_eq!(change.tool, "editJiraIssue");
    assert_eq!(change.input["issueIdOrKey"], "PROJ-12");
    assert_eq!(change.input["fields"]["summary"], "Fila nova");
    assert_eq!(
        change.input["fields"]["description"]["content"][0]["content"][0]["text"],
        "Contexto novo"
    );
    assert_eq!(change.input["contentFormat"], "adf");
    assert_eq!(change.base, Some((doc.id.clone(), doc.stamp.clone())));
    assert!(change.asked_by("editJiraIssue", &json!({ "issueIdOrKey": "PROJ-12" })));
    // The page's whole text, as JSON; its title always.
    let doc = page();
    let made = edit(&doc, &doc.title, &new).unwrap();
    let change = doc_change(&doc, &made);
    assert_eq!(
        (
            change.tool.as_str(),
            &change.input["pageId"],
            &change.input["title"]
        ),
        (
            "updateConfluencePage",
            &json!("98765"),
            &json!("Runbook da fila")
        )
    );
    let sent: Value = serde_json::from_str(change.input["body"].as_str().unwrap()).unwrap();
    assert_eq!(sent, made.body.unwrap());
    assert!(change.asked_by("updateConfluencePage", &json!({ "pageId": "98765" })));
    // Its message names the reads and the write, never the text itself.
    let message = send_message(&change);
    assert!(
        message.contains("getConfluencePage")
            && message.contains("FERLO")
            && !message.contains("Contexto novo")
    );
}

#[test]
fn a_link_opens_beside_only_for_a_card_or_page_of_your_sites() {
    let sites = sites();
    assert_eq!(
        doc_link("https://acme.atlassian.net/browse/PROJ-12?focus=1", &sites),
        Some((DocKind::Card, SITE.into(), "PROJ-12".into()))
    );
    assert_eq!(
        doc_link(
            "https://acme.atlassian.net/wiki/spaces/OPS/pages/98765/Runbook",
            &sites
        ),
        Some((DocKind::Page, SITE.into(), "98765".into()))
    );
    assert_eq!(
        doc_link(
            "https://acme.atlassian.net/wiki/pages/viewpage.action?pageId=98765",
            &sites
        ),
        Some((DocKind::Page, SITE.into(), "98765".into()))
    );
    for other in [
        "https://evil.example/browse/PROJ-12",
        "https://acme.atlassian.net/browse/proj-12",
        "https://acme.atlassian.net/wiki/spaces/OPS/overview",
        "http://acme.atlassian.net/browse/PROJ-12",
    ] {
        assert_eq!(doc_link(other, &sites), None, "{other}");
    }
}

#[test]
fn the_bots_rewrite_is_a_proposal_only_when_it_changes_just_the_text() {
    let p = proposal(
        "editJiraIssue",
        &json!({ "cloudId": SITE, "issueIdOrKey": "PROJ-12", "contentFormat": "markdown",
        "fields": { "summary": "Nova", "description": "## Contexto\n\nTexto novo" } }),
    )
    .unwrap();
    assert_eq!(
        (p.kind, p.key.as_str(), p.title.as_deref()),
        (DocKind::Card, "PROJ-12", Some("Nova"))
    );
    assert_eq!(p.texts, ["## Contexto", "Texto novo"]);
    let page = proposal(
        "updateConfluencePage",
        &json!({ "pageId": "98765", "body": "Só isso" }),
    )
    .unwrap();
    assert_eq!(
        (page.kind, page.texts.as_slice()),
        (DocKind::Page, ["Só isso".to_owned()].as_slice())
    );
    for (tool, input) in [
        (
            "editJiraIssue",
            json!({ "issueIdOrKey": "PROJ-12", "fields": { "description": "a", "priority": { "name": "High" } } }),
        ),
        (
            "editJiraIssue",
            json!({ "issueIdOrKey": "PROJ-12", "fields": { "summary": "a" } }),
        ),
        (
            "editJiraIssue",
            json!({ "issueIdOrKey": "PROJ-12", "fields": { "description": "a" }, "assignee": "u1" }),
        ),
        (
            "updateConfluencePage",
            json!({ "pageId": "../1", "body": "a" }),
        ),
        (
            "createConfluencePage",
            json!({ "pageId": "1", "body": "a" }),
        ),
    ] {
        assert_eq!(proposal(tool, &input), None, "{input}");
    }
}

#[test]
fn a_hostile_document_is_capped_and_read_without_running_away() {
    let mut deep = text("fundo");
    for _ in 0..120 {
        deep = json!({ "type": "expand", "content": [deep] });
    }
    let many: Vec<Value> = (0..MAX_BLOCKS + 10)
        .map(|_| para(json!([text("a")])))
        .collect();
    for content in [
        json!([deep]),
        json!(many),
        json!([para(json!([text(&"x".repeat(MAX_BLOCK * 2))]))]),
    ] {
        let mut data = issue();
        data["fields"]["description"] = json!({ "type": "doc", "content": content });
        let doc = read_doc("getJiraIssue", &json!({}), &data, SITE, &sites()).unwrap();
        assert!(
            doc.blocks.len() <= MAX_BLOCKS
                && doc
                    .blocks
                    .iter()
                    .all(|b| b.text.chars().count() <= MAX_BLOCK)
        );
    }
    // Marks that turn a text's direction are gone.
    let mut data = issue();
    data["fields"]["summary"] = json!("a\u{202E}b");
    assert_eq!(
        read_doc("getJiraIssue", &json!({}), &data, SITE, &sites())
            .unwrap()
            .title,
        "ab"
    );
}

#[test]
fn a_block_cut_to_fit_is_drawn_but_never_changed() {
    let long = format!("Começo {}", "x".repeat(MAX_BLOCK + 5_000));
    let mut data = issue();
    data["fields"]["description"] = json!({ "type": "doc", "content": [
        para(json!([text(&long)])),
        para(json!([text("fim")])),
    ] });
    let doc = read_doc("getJiraIssue", &json!({}), &data, SITE, &sites()).unwrap();
    assert!(doc.editable && !doc.blocks[0].editable && doc.blocks[1].editable);
    // Its first word changed would cut its tail: refused.
    let mut new = texts(&doc);
    new[0] = new[0].replacen("Começo", "Início", 1);
    assert_eq!(edit(&doc, &doc.title, &new), Err(Refused::NotEditable));
    // Another block changed: the cut one goes back whole, and the diff shows no loss.
    let mut new = texts(&doc);
    new[1] = "fim novo".into();
    let made = edit(&doc, &doc.title, &new).unwrap();
    assert_eq!(
        made.body.unwrap()["content"][0],
        data["fields"]["description"]["content"][0]
    );
    assert_eq!(
        made.diff
            .iter()
            .filter(|l| l.kind == crate::diff::LineKind::Removed)
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>(),
        ["fim"]
    );
}

#[test]
fn markdown_tables_and_panels_become_the_blocks_they_read_as() {
    let md =
        "| Fila | Dono |\n| --- | :-: |\n| pix | infra |\n\n[info] veja o **painel**\nUma linha";
    let nodes = md_nodes(md);
    let kinds: Vec<&str> = nodes.iter().map(|n| n["type"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["table", "panel", "paragraph"]);
    assert_eq!(nodes[0]["content"][0]["content"][1]["type"], "tableHeader");
    assert_eq!(nodes[0]["content"][1]["content"][0]["type"], "tableCell");
    assert_eq!(nodes[1]["attrs"]["panelType"], "info");
    // Back again, as a table and a panel read.
    assert_eq!(
        md_blocks(md),
        [
            "| Fila | Dono |\n| --- | --- |\n| pix | infra |",
            "[info] veja o painel",
            "Uma linha"
        ]
    );
    // Only the panels Confluence has; a row without its rule under it is text.
    assert_eq!(md_nodes("[aviso] x")[0]["type"], "paragraph");
    assert_eq!(md_nodes("| a |\nb")[0]["type"], "paragraph");
}

#[test]
fn a_table_bigger_than_one_is_read_back_keeps_all_its_words_as_lines() {
    let rule = "| --- |";
    let wide = format!("| {} |\n{rule}", vec!["c"; MAX_CELLS + 1].join(" | "));
    let long_cell = format!("| {} |\n{rule}", "x".repeat(MAX_CELL + 1));
    let tall = format!("| h |\n{rule}\n{}", vec!["| r |"; MAX_ROWS].join("\n"));
    for md in [wide, long_cell, tall] {
        let nodes = md_nodes(&md);
        assert!(nodes.iter().all(|n| n["type"] == "paragraph"), "{md}");
        let said: String = md_blocks(&md).concat();
        assert_eq!(
            said.chars().filter(|c| *c == '|').count(),
            md.chars().filter(|c| *c == '|').count()
        );
    }
}

#[test]
fn a_block_that_would_be_read_back_cut_is_too_long_to_go() {
    let doc = page();
    // Written tight, read back with a space around each cell: past what a block reads.
    let row = format!("|{}|", vec!["x".repeat(26); MAX_CELLS].join("|"));
    let rule = format!("|{}|", ["-"; MAX_CELLS].join("|"));
    let table = format!(
        "{row}\n{rule}\n{}",
        vec![row.as_str(); MAX_ROWS - 1].join("\n")
    );
    assert!(table.chars().count() <= MAX_BLOCK);
    let mut new = texts(&doc);
    new.push(table);
    assert_eq!(edit(&doc, &doc.title, &new), Err(Refused::TooLong));
    new.pop();
    new.push("| a | b |\n| --- | --- |\n| 1 | 2 |".into());
    assert!(edit(&doc, &doc.title, &new).is_ok());
}

#[test]
fn a_page_says_who_wrote_it_when_and_its_labels() {
    let data = json!({ "id": "98765", "title": "R", "version": { "number": 7, "createdAt": "2026-12-18T10:00:00Z", "by": { "displayName": "Ana Souza" } },
        "metadata": { "labels": { "results": [{ "name": "deploy" }, { "name": "processo" }] } },
        "body": { "atlas_doc_format": { "value": body().to_string() } } });
    let doc = read_doc("getConfluencePage", &json!({}), &data, SITE, &sites()).unwrap();
    assert_eq!(
        doc.fields,
        [
            ("author".to_owned(), "Ana Souza".to_owned()),
            ("updated".to_owned(), "2026-12-18T10:00:00Z".to_owned()),
            ("labels".to_owned(), "deploy, processo".to_owned()),
        ]
    );
    // None of them: nothing said.
    assert!(page().fields.is_empty());
}

#[test]
fn an_edit_comes_drawn_as_its_text_would_be() {
    let doc = card();
    let mut new = texts(&doc);
    new[1] = "[info] resumo\n\nA fila **para**".into();
    let made = edit(&doc, &doc.title, &new).unwrap();
    let kinds: Vec<_> = made.blocks.iter().map(|b| b.kind).collect();
    assert_eq!(kinds.len(), doc.blocks.len() + 1);
    assert_eq!(
        (kinds[1], kinds[2]),
        (BlockKind::Panel, BlockKind::Paragraph)
    );
    assert_eq!(made.blocks[2].text, "A fila **para**");
    // Only its title: the text as it is.
    let named = edit(&doc, "Outro", &texts(&doc)).unwrap();
    assert_eq!(named.blocks, doc.blocks);
}

/// Made up, as the newer connector gives a card (22/12): its description in HTML.
fn newer_card(description: Value) -> Doc {
    let mut data = issue();
    data["fields"]["description"] = description;
    let input = json!({ "cloudId": SITE, "responseContentFormat": "html" });
    read_doc_via("getJiraIssue", &input, &data, SITE, &sites(), true).unwrap()
}

#[test]
fn the_newer_connectors_text_is_editable_only_as_html_and_a_page_with_its_token() {
    let doc = newer_card(json!("<p>Antes de <strong>tudo</strong>.</p>"));
    assert!(doc.editable);
    assert_eq!(texts(&doc), ["Antes de **tudo**."]);
    // Markdown leaves out what it cannot say, and ADF is the other connector's: shown only.
    for other in [json!("Antes de **tudo**."), json!(body().to_string())] {
        let doc = newer_card(other);
        assert!(!doc.editable && !doc.blocks.is_empty());
        let mut new = texts(&doc);
        new[0] = "Outro".into();
        assert_eq!(edit(&doc, &doc.title, &new), Err(Refused::NotEditable));
    }
    let page = |body: Value, token: Option<&str>| {
        let mut data = json!({ "id": "98765", "title": "Runbook", "body": body,
            "metadata": { "version": { "number": 2 } } });
        if let Some(token) = token {
            data["snapshotToken"] = json!(token);
        }
        let input = json!({ "cloudId": SITE });
        read_doc_via("getConfluenceContent", &input, &data, SITE, &sites(), true).unwrap()
    };
    let html = json!({ "format": "html", "value": "<p>Texto.</p>" });
    let doc = page(html.clone(), Some("t"));
    assert_eq!((doc.editable, doc.snapshot.as_deref()), (true, Some("t")));
    assert!(!page(html, None).editable);
    assert!(
        !page(
            json!({ "format": "storage", "value": "<p>Texto.</p>" }),
            Some("t")
        )
        .editable
    );
    // More blocks than are edited here: shown to there, and read only.
    let long = "<p>a</p>".repeat(MAX_BLOCKS + 1);
    let doc = page(json!({ "format": "html", "value": long }), Some("t"));
    assert_eq!((doc.editable, doc.blocks.len()), (false, MAX_BLOCKS));
}

#[test]
fn a_card_nobody_described_can_be_described_here() {
    let mut data = issue();
    data["fields"]
        .as_object_mut()
        .unwrap()
        .remove("description");
    let input = json!({ "cloudId": SITE, "responseContentFormat": "html" });
    let newer = read_doc_via("getJiraIssue", &input, &data, SITE, &sites(), true).unwrap();
    assert!(newer.editable && newer.blocks.is_empty());
    let made = edit(&newer, &newer.title, &["Um\n\n- dois".into()]).unwrap();
    assert_eq!(
        made.body,
        Some(json!("<p>Um</p><ul><li><p>dois</p></li></ul>"))
    );
    // Read without its text, as a search gives it: nothing says there is none.
    let short = json!({ "cloudId": SITE });
    let read = read_doc_via("getJiraIssue", &short, &data, SITE, &sites(), true).unwrap();
    assert!(!read.editable);
    // The first connector says it has none.
    data["fields"]["description"] = Value::Null;
    let first = read_doc("getJiraIssue", &short, &data, SITE, &sites()).unwrap();
    assert!(first.editable && first.blocks.is_empty());
    let made = edit(&first, &first.title, &["Um".into()]).unwrap();
    assert_eq!(made.body.unwrap()["content"][0]["content"][0]["text"], "Um");
}

#[test]
fn an_address_alone_is_a_link_as_the_connector_writes_it() {
    let nodes = md_nodes("Veja <https://acme.atlassian.net/x>, a < b e <b>c</b>.");
    let words = nodes[0]["content"].as_array().unwrap();
    assert_eq!(words[1]["text"], "https://acme.atlassian.net/x");
    assert_eq!(
        words[1]["marks"][0]["attrs"]["href"],
        "https://acme.atlassian.net/x"
    );
    assert_eq!(words[2]["text"], ", a < b e <b>c</b>.");
}

#[test]
fn the_newer_connectors_rewrite_is_a_proposal_too() {
    for named in ["name", "key", "id"] {
        let mut entry = json!({ "value": "Novo" });
        entry[named] = json!("description");
        let input = json!({ "issueIdOrKey": "PROJ-12", "contentFormat": "markdown",
            "fields": [entry, { "name": "Summary", "value": "S" }] });
        let p = proposal("editJiraIssue", &input).unwrap();
        assert_eq!(
            (p.title.as_deref(), p.texts.as_slice()),
            (Some("S"), ["Novo".to_owned()].as_slice()),
            "{named}"
        );
    }
    let page = json!({ "contentId": "98765", "snapshotToken": "t",
        "body": { "format": "markdown", "value": "# A\n\nB" } });
    let p = proposal("updateConfluenceContent", &page).unwrap();
    assert_eq!(
        (p.kind, p.texts.as_slice()),
        (DocKind::Page, ["# A".to_owned(), "B".to_owned()].as_slice())
    );
    // Written in HTML, as the connector tells it to: its blocks all the same.
    let html = "<h1>A</h1><p data-local-id=\"1\">B</p>";
    let page = json!({ "contentId": "98765", "body": { "format": "html", "value": html } });
    let card = json!({ "issueIdOrKey": "PROJ-12", "contentFormat": "html",
        "fields": [{ "key": "description", "value": html }] });
    for (tool, input) in [("updateConfluenceContent", page), ("editJiraIssue", card)] {
        assert_eq!(
            proposal(tool, &input).unwrap().texts,
            ["# A", "B"],
            "{tool}"
        );
    }
    for (tool, input) in [
        (
            "editJiraIssue",
            json!({ "issueIdOrKey": "PROJ-12", "fields": [{ "key": "description", "id": "description", "value": "a" }] }),
        ),
        (
            "updateConfluenceContent",
            json!({ "contentId": "98765", "body": { "format": "html", "value": "solto" } }),
        ),
        (
            "updateConfluenceContent",
            json!({ "contentId": "98765", "body": { "format": "storage", "value": "<p>a</p>" } }),
        ),
        (
            "updateConfluenceContent",
            json!({ "contentId": "98765", "edits": [] }),
        ),
    ] {
        assert_eq!(proposal(tool, &input), None, "{input}");
    }
}

#[test]
fn a_list_goes_on_after_a_blank_line_before_an_inner_one() {
    let texts = md_blocks("1. a\n2. b:\n\n    * c\n    * d\n    \n3. e\n\n1. f");
    assert_eq!(texts, ["1. a\n2. b:\n  - c\n  - d\n3. e", "1. f"]);
}

#[test]
fn markdown_lists_nested_too_deep_never_overflow() {
    let deep: String = (0..600)
        .map(|at| format!("{}- a\n", " ".repeat(at)))
        .collect();
    assert!(deep.chars().count() <= MAX_BODY);
    let nodes = md_nodes(&deep);
    assert_eq!(nodes.len(), 1);
    // As many lists in lists as it builds, and every item kept.
    let (mut lists, mut items, mut list) = (1, 0, &nodes[0]);
    loop {
        let all = list["content"].as_array().unwrap();
        items += all.len();
        match all.iter().find_map(|item| item["content"].get(1)) {
            Some(inner) => (lists, list) = (lists + 1, inner),
            None => break,
        }
    }
    assert_eq!((lists, items), (MAX_LIST_DEPTH, 600));
}

#[test]
fn strong_words_that_end_in_a_backslash_stay_strong() {
    let mut said = inline_nodes(&format!("**{}**", escaped("C:\\Temp\\")));
    assert_eq!(said.len(), 1);
    let one = said.remove(0);
    assert_eq!(one["text"], "C:\\Temp\\");
    assert_eq!(one["marks"], json!([{ "type": "strong" }]));
}
