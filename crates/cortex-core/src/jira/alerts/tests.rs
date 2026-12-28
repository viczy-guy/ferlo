use std::collections::BTreeSet;

use serde_json::{json, Value};

use super::*;
use crate::jira::doc::{listed, read_doc};

const SITE: &str = "acme.atlassian.net";

// Made up, shaped like the real ones; none of them works anywhere.
fn token() -> String {
    format!("ghp_{}", "a1".repeat(18))
}

fn sites() -> BTreeSet<String> {
    BTreeSet::from([SITE.to_owned()])
}

fn para(content: Value) -> Value {
    json!({ "type": "paragraph", "content": content })
}

fn text(words: &str) -> Value {
    json!({ "type": "text", "text": words })
}

fn adf(content: Vec<Value>) -> Value {
    json!({ "type": "doc", "version": 1, "content": content })
}

/// PROJ-4: a token in its description's third line, a password in a comment.
fn card() -> Doc {
    let issue = json!({ "key": "PROJ-4", "fields": {
        "summary": "Acesso ao banco de homologação",
        "project": { "name": "Projeto Plataforma" },
        "updated": "2026-12-20T09:00:00.000-0300",
        "description": adf(vec![
            para(json!([text("Dar acesso de leitura.")])),
            json!({ "type": "codeBlock", "content": [text(&format!("export A=1\nGRAFANA={}", token()))] }),
        ]),
        "comment": { "comments": [
            { "author": { "displayName": "Bruno Lima" }, "created": "2026-11-12T10:00:00.000-0300",
              "body": adf(vec![para(json!([text("Criei o usuário. password: "), { "type": "text", "text": "hunter22", "marks": [{ "type": "code" }] }]))]) },
            { "author": { "displayName": "Ana" }, "body": adf(vec![para(json!([text("Valeu!")]))]) },
        ] },
    } });
    read_doc(
        "getJiraIssue",
        &json!({ "cloudId": SITE }),
        &issue,
        SITE,
        &sites(),
    )
    .unwrap()
}

fn page(lines: &[&str]) -> Doc {
    let data = json!({ "id": "31", "title": "Acesso ao Grafana", "version": { "number": 2 },
        "_links": { "webui": "/spaces/DEVOPS/pages/31/Grafana" },
        "body": { "atlas_doc_format": { "value": adf(lines.iter().map(|l| para(json!([text(l)]))).collect()).to_string() } } });
    read_doc(
        "getConfluencePage",
        &json!({ "pageId": "31" }),
        &data,
        SITE,
        &sites(),
    )
    .unwrap()
}

#[test]
fn a_cards_description_is_checked_by_line_and_each_comment_by_who_wrote_it() {
    let found = found(&card());
    let seen: Vec<(Kind, bool, Option<usize>, &str)> = found
        .iter()
        .map(|a| (a.kind, a.critical, a.line, a.place.as_str()))
        .collect();
    // The code block is the second block: "```", its first line, then the token.
    assert_eq!(
        seen,
        [
            (Kind::Github, true, Some(3), "Projeto Plataforma"),
            (Kind::Assigned, false, None, "Bruno Lima"),
        ]
    );
    let first = &found[0];
    assert_eq!(first.url, "https://acme.atlassian.net/browse/PROJ-4");
    assert_eq!((first.key.as_deref(), first.page), (Some("PROJ-4"), false));
    assert_eq!(first.title, "Acesso ao banco de homologação");
    assert!(!first.done && first.id.starts_with(&first.url));
    // Never the value, in any field.
    let shown = serde_json::to_string(&found).unwrap();
    assert!(!shown.contains("a1a1") && !shown.contains("hunter22"));
    assert!(shown.contains("\"where\":\"Bruno Lima\""));
}

#[test]
fn a_page_is_checked_by_line_and_one_without_a_title_not_at_all() {
    let doc = page(&["Como entrar.", "senha: hunter22", "nada"]);
    let found = found(&doc);
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].page, found[0].key.as_deref(), found[0].line),
        (true, None, Some(1))
    );
    assert_eq!(found[0].place, "DEVOPS");
    let untitled = Doc {
        title: String::new(),
        ..doc
    };
    assert!(super::found(&untitled).is_empty());
}

#[test]
fn one_seen_again_keeps_whether_you_changed_it_and_the_list_has_a_limit() {
    let mut all = Vec::new();
    assert!(merge(&mut all, found(&card())));
    assert!(
        !merge(&mut all, found(&card())),
        "the same twice changes nothing"
    );
    let id = all[0].id.clone();
    assert!(set_done(&mut all, &id, true) && !set_done(&mut all, &id, true));
    assert!(!is_open(&all[..1], &all[0].url));
    assert!(is_open(&all, "https://acme.atlassian.net/browse/PROJ-4"));
    merge(&mut all, found(&card()));
    assert!(all[0].done, "read again, it stays changed");
    assert!(set_done(&mut all, &id, false) && !all[0].done);
    all[0].done = true;
    let many: Vec<Alert> = (0..MAX_ALERTS)
        .map(|n| Alert {
            id: format!("x{n}"),
            ..all[1].clone()
        })
        .collect();
    merge(&mut all, many);
    assert_eq!(all.len(), MAX_ALERTS);
    assert!(all.iter().all(|a| a.id != id), "the changed one went first");
}

#[test]
fn the_panel_shows_each_value_masked_what_names_it_kept() {
    let doc = masked(&card());
    let shown = serde_json::to_string(&doc).unwrap();
    assert!(
        !shown.contains("a1a1") && !shown.contains("hunter22"),
        "{shown}"
    );
    let code: Vec<String> = doc.blocks[1]
        .lines
        .iter()
        .map(|l| l.pieces.iter().map(|p| p.text.as_str()).collect())
        .collect();
    assert_eq!(code, ["export A=1", "GRAFANA=ghp_••••••••"]);
    assert!(doc.blocks[1].text.ends_with("GRAFANA=ghp_••••••••\n```"));
    // Split across pieces, hidden whole, as a piece of its own.
    let comment = &doc.comments[0].lines[0].pieces;
    let texts: Vec<&str> = comment.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(texts, ["Criei o usuário. password: ", MASK]);
    assert!(!comment[1].code);
    assert_eq!(doc.comments[1], card().comments[1]);
}

#[test]
fn a_private_key_split_across_blocks_is_masked_from_one_to_the_next() {
    let doc = masked(&page(&[
        "-----BEGIN RSA PRIVATE KEY-----",
        "MIIEowIBAAKCAQEA",
        "-----END RSA PRIVATE KEY-----",
        "depois",
    ]));
    let texts: Vec<&str> = doc.blocks.iter().map(|b| b.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "-----BEGIN RSA PRIVATE KEY-----",
            MASK,
            "-----END RSA PRIVATE KEY-----",
            "depois"
        ]
    );
    assert_eq!(doc.blocks[1].lines[0].pieces[0].text, MASK);
}

#[test]
fn what_a_search_and_a_comment_list_answered_is_checked_when_the_card_is_known() {
    let input = json!({ "cloudId": SITE, "jql": "assignee = currentUser()" });
    let data = json!({ "issues": [
        { "key": "PROJ-1", "fields": { "summary": "Um", "description": format!("token: {}", token()) } },
        { "key": "nada", "fields": { "summary": "Dois" } },
    ] });
    let docs = listed(
        "searchJiraIssuesUsingJql",
        &input,
        &data,
        SITE,
        &sites(),
        |_| None,
    );
    assert_eq!(docs.len(), 1);
    assert_eq!(found(&docs[0])[0].kind, Kind::Github);
    let input = json!({ "cloudId": SITE, "issueIdOrKey": "PROJ-1" });
    let data =
        json!({ "comments": [{ "author": { "displayName": "Bia" }, "body": "senha: hunter22" }] });
    assert!(listed(
        "listJiraIssueComments",
        &input,
        &data,
        SITE,
        &sites(),
        |_| None
    )
    .is_empty());
    let docs = listed(
        "listJiraIssueComments",
        &input,
        &data,
        SITE,
        &sites(),
        |_| Some("Um".into()),
    );
    let alert = &found(&docs[0])[0];
    assert_eq!(
        (alert.place.as_str(), alert.line, alert.title.as_str()),
        ("Bia", None, "Um")
    );
}

#[test]
fn one_found_elsewhere_after_you_changed_it_is_a_new_one_and_a_title_is_checked_and_masked() {
    let mut all = Vec::new();
    merge(&mut all, found(&card()));
    let id = all[0].id.clone();
    set_done(&mut all, &id, true);
    let mut moved = found(&card());
    moved[0].line = Some(9);
    merge(&mut all, moved);
    assert!(!all[0].done, "another place: you did not change this one");

    let mut titled = card();
    titled.title = format!("Deploy {}", token());
    let alerts = found(&titled);
    assert!(alerts.iter().any(|a| a.kind == Kind::Github));
    assert!(alerts.iter().all(|a| !a.title.contains(&token())));
    assert!(!masked(&titled).title.contains(&token()));
}

#[test]
fn one_you_changed_opens_again_in_another_version_of_its_card() {
    let mut all = Vec::new();
    merge(&mut all, found(&card()));
    let id = all[0].id.clone();
    set_done(&mut all, &id, true);
    // Read again in a search, which says no version: still changed.
    let mut listed = card();
    listed.stamp = None;
    merge(&mut all, found(&listed));
    assert!(all[0].done);
    // Another version, another value on the same line: a new one.
    let mut later = card();
    later.stamp = Some("2026-12-21T09:00:00.000-0300".into());
    assert!(merge(&mut all, found(&later)));
    assert!(!all[0].done);
    // Never the version, nor the value, to the island.
    let shown = serde_json::to_string(&all).unwrap();
    assert!(!shown.contains("2026-12-2") && !shown.contains("a1a1"));
}

#[test]
fn a_card_holding_a_credential_is_never_edited_from_ferlo_and_a_mask_never_goes() {
    let doc = card();
    let shown = masked(&doc);
    let mut texts: Vec<String> = shown.blocks.iter().map(|b| b.text.clone()).collect();
    texts[0] = "Dar acesso de escrita.".into();
    // Still there, "Já troquei" or not: refused, whatever was changed.
    assert!(!editable(&doc, &shown.title, &texts));
    assert!(!editable(&doc, &shown.title, &[texts[0].clone()]));
    // A card without one: editable, but never with a mask in what comes back.
    let mut clean = doc.clone();
    clean.blocks.truncate(1);
    // A password in a comment only: the text is still editable.
    assert_eq!(masked(&clean).blocks, clean.blocks);
    assert!(editable(&clean, &clean.title, &[texts[0].clone()]));
    assert!(!editable(&clean, &clean.title, &[format!("senha {MASK}")]));
    assert!(!editable(
        &clean,
        &format!("{} {MASK}", clean.title),
        &[texts[0].clone()]
    ));
}

#[test]
fn a_credential_in_any_detail_label_link_or_name_is_found_and_never_reaches_the_island() {
    let issue = json!({ "key": "PROJ-5", "fields": {
        "summary": "Rótulos",
        "labels": ["infra", token()],
        "status": { "name": format!("Feito {}", token()) },
        "project": { "name": format!("Projeto {}", token()) },
        "priority": { "name": format!("Alta {}", token()) },
        "updated": "2026-12-20T09:00:00.000-0300",
        "description": adf(vec![para(json!([
            { "type": "text", "text": "o painel", "marks": [{ "type": "link", "attrs": { "href": format!("https://grafana.example/d?t={}", token()) } }] },
        ]))]),
        "comment": { "comments": [
            { "author": { "displayName": format!("Bot {}", token()) }, "body": adf(vec![para(json!([text("ok")]))]) },
        ] },
    } });
    let doc = read_doc(
        "getJiraIssue",
        &json!({ "cloudId": SITE }),
        &issue,
        SITE,
        &sites(),
    )
    .unwrap();
    // Planted where the panel would show it.
    assert!(serde_json::to_string(&doc).unwrap().contains(&token()));
    let alerts = found(&doc);
    assert!(alerts.iter().any(|a| a.kind == Kind::Github));
    for shown in [
        serde_json::to_string(&masked(&doc)).unwrap(),
        serde_json::to_string(&alerts).unwrap(),
    ] {
        assert!(!shown.contains("a1a1"), "{shown}");
    }
    // A label alone is found too.
    let mut labelled = page(&["nada"]);
    labelled.fields = vec![("labels".into(), token())];
    assert!(!found(&labelled).is_empty());
    // A page's link that would hold one: its plain link instead.
    assert!(labelled.url.ends_with("/spaces/DEVOPS/pages/31/Grafana"));
    let data = json!({ "id": "31", "title": "Grafana", "version": { "number": 2 },
        "_links": { "webui": format!("/spaces/DEVOPS/pages/31/{}", token()) },
        "body": { "atlas_doc_format": { "value": adf(vec![para(json!([text("nada")]))]).to_string() } } });
    let page = read_doc(
        "getConfluencePage",
        &json!({ "pageId": "31" }),
        &data,
        SITE,
        &sites(),
    )
    .unwrap();
    assert_eq!(
        page.url,
        "https://acme.atlassian.net/wiki/pages/viewpage.action?pageId=31"
    );
}

#[test]
fn a_credential_the_panel_does_not_draw_is_found_and_locks_the_page_too() {
    let mut doc = page(&["Texto."]);
    let html = |alt: &str| json!(format!("<figure><img alt=\"{alt}\"></figure><p>Texto.</p>"));
    doc.body = html("Tela de entrada");
    assert!(found(&doc).is_empty());
    assert!(editable(&doc, &doc.title, &["Outro.".into()]));
    let caption = format!(
        "<figure><img><figcaption>{}<br>Produção</figcaption></figure>",
        token()
    );
    for body in [html(&token()), json!(caption)] {
        doc.body = body;
        assert_eq!(found(&doc).len(), 1);
        assert!(!editable(&doc, &doc.title, &["Outro.".into()]));
    }
}
