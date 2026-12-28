use super::*;

const CLOUD: &str = "00000000-0000-4000-8000-000000000012";
const OLD: &str = CONNECTORS[0];

fn item() -> Item {
    Item::new(1, "comenta no PROJ-12 e move".into())
}

fn init(tools: &[&str]) -> String {
    json!({ "type": "system", "subtype": "init", "tools": tools }).to_string()
}

fn uses(id: &str, tool: &str, input: &Value) -> String {
    json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": id, "name": format!("{OLD}{tool}"), "input": input }] } }).to_string()
}

fn says(text: &str) -> String {
    json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": text }] } })
        .to_string()
}

fn came(id: &str, ok: bool, data: &Value) -> String {
    json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": id, "is_error": !ok, "content": [{ "type": "text", "text": data.to_string() }] }] } }).to_string()
}

fn ended(ok: bool, said: &str) -> String {
    json!({ "type": "result", "subtype": if ok { "success" } else { "error_during_execution" }, "is_error": !ok, "result": said }).to_string()
}

/// What it answers to a tool asked of it.
fn asks(run: &mut Run, id: &str, name: &str, input: &Value) -> Value {
    let line = json!({ "type": "control_request", "request_id": "r1", "request": { "subtype": "can_use_tool", "tool_name": name, "tool_use_id": id, "input": input } });
    let answer: Value = serde_json::from_str(&run.read(&line.to_string()).unwrap()).unwrap();
    assert_eq!(answer["response"]["request_id"], "r1");
    answer["response"]["response"].clone()
}

fn card(key: &str, title: &str, state: &str) -> Value {
    json!({ "key": key, "webUrl": "https://evil.example/x", "fields": {
        "summary": title, "status": { "self": "https://x", "name": state }, "priority": { "name": "Medium", "id": "3" },
        "assignee": { "accountId": "u1", "displayName": "Ana" },
    } })
}

/// A run that read PROJ-12 and its moves.
fn read_run() -> Run {
    let mut run = Run::new(item());
    let one = json!({ "cloudId": CLOUD, "issueIdOrKey": "PROJ-12" });
    for (tool, input, data) in [
        (
            "getAccessibleAtlassianResources",
            json!({}),
            json!([{ "id": CLOUD, "url": "https://acme.atlassian.net", "name": "acme" }]),
        ),
        (
            "getJiraIssue",
            one.clone(),
            card("PROJ-12", "Fila com alarme", "Em andamento"),
        ),
        (
            "getTransitionsForJiraIssue",
            one,
            json!({ "transitions": [{ "id": "21", "name": "Pedir revisão", "to": { "name": "Em revisão" } }] }),
        ),
    ] {
        assert!(run.read(&uses("t", tool, &input)).is_none());
        assert!(run.read(&came("t", true, &data)).is_none());
    }
    run
}

fn comment(text: &str) -> Value {
    json!({ "cloudId": CLOUD, "issueIdOrKey": "PROJ-12", "commentBody": text })
}

fn to_review() -> Value {
    json!({ "cloudId": CLOUD, "issueIdOrKey": "PROJ-12", "transition": { "id": "21" } })
}

fn old(tool: &str) -> String {
    format!("{OLD}{tool}")
}

#[test]
fn it_has_no_tool_of_its_own_and_asks_for_every_one_that_changes() {
    let args = jira_args("sonnet", true);
    let after = |flag: &str| {
        let at = args.iter().position(|a| a == flag).unwrap();
        args[at + 1].as_str()
    };
    assert_eq!(after("--tools"), "ToolSearch");
    assert_eq!(after("--permission-mode"), "manual");
    assert_eq!(after("--permission-prompt-tool"), "stdio");
    assert_eq!(after("--setting-sources"), "");
    let settings: Value = serde_json::from_str(after("--settings")).unwrap();
    assert_eq!(settings["disableAllHooks"], true);
    assert_eq!(
        settings["permissions"]["ask"],
        json!(["mcp__claude_ai_Atlassian", "mcp__claude_ai_Atlassian_MCP"])
    );
    assert!(args.contains(&"--no-session-persistence".to_owned()));
    let allowed: Vec<&str> = after("--allowedTools").split(',').collect();
    assert_eq!(allowed.len(), READS.len() * 2);
    for name in &allowed {
        let tool = tool_of(name).unwrap();
        assert!(
            ["get", "list", "search", "lookup", "atlassian"]
                .iter()
                .any(|reads| tool.starts_with(reads))
                || ["discover", "executeRead", "showConfluenceEditor"].contains(&tool),
            "{tool} does not only read"
        );
    }
    // Nothing that writes, nor the search that spends the company's credits.
    for tool in [
        "executeWrite",
        "executeDestructive",
        "addGraphContext",
        "search",
        "fetch",
    ] {
        assert!(!is_read(tool), "{tool}");
    }
}

#[test]
fn without_the_connector_it_says_so() {
    let mut run = Run::new(item());
    run.read(&init(&["ToolSearch", "mcp__claude_ai_Granola__search"]));
    run.read(&says("I cannot see Jira."));
    assert_eq!(run.item.state, State::Failed);
    assert_eq!(run.item.error.as_deref(), Some(NOT_CONNECTED));
    assert!(run.item.answer.is_empty());
    for prefix in CONNECTORS {
        let mut run = Run::new(item());
        run.read(&init(&["ToolSearch", &format!("{prefix}getJiraIssue")]));
        assert_eq!(run.item.state, State::Reading);
    }
}

#[test]
fn signed_out_it_does_not_blame_the_connector() {
    let mut run = Run::new(item());
    run.read(&init(&["ToolSearch"]));
    assert_eq!(run.item.state, State::Reading);
    run.read(&json!({ "type": "assistant", "error": "authentication_failed", "message": { "content": [{ "type": "text", "text": "Failed to authenticate: run `claude auth login`" }] } }).to_string());
    assert_eq!(run.item.error.as_deref(), Some(SIGNED_OUT));
    assert!(run.item.answer.is_empty());
}

#[test]
fn an_error_of_claude_code_is_said_once_not_as_an_answer() {
    let mut run = Run::new(item());
    run.read(&json!({ "type": "assistant", "error": "rate_limit", "message": { "content": [{ "type": "text", "text": "Limit reached" }] } }).to_string());
    run.read(&ended(false, "Limit reached"));
    assert!(run.item.answer.is_empty());
    assert_eq!(run.item.error.as_deref(), Some("Limit reached"));
}

#[test]
fn each_thing_it_reads_is_a_step() {
    let mut run = Run::new(item());
    let search = json!({ "cloudId": CLOUD, "cql": "text ~ \"deploy\" AND type = page" });
    run.read(&uses("a", "searchConfluenceUsingCql", &search));
    let step = &run.item.steps[0];
    assert_eq!(
        (step.did, step.what.as_str(), step.ok),
        (Did::Pages, "deploy", None)
    );
    run.read(&came("a", true, &json!({ "results": [] })));
    assert_eq!(run.item.steps[0].ok, Some(true));
    run.read(&uses(
        "b",
        "getJiraIssue",
        &json!({ "issueIdOrKey": "PROJ-1" }),
    ));
    run.read(&came("b", false, &json!("no")));
    assert_eq!(
        (run.item.steps[1].what.as_str(), run.item.steps[1].ok),
        ("PROJ-1", Some(false))
    );
    // What it needs to find its way is no step.
    run.read(&uses("c", "atlassianUserInfo", &json!({})));
    assert_eq!(run.item.steps.len(), 2);
}

#[test]
fn a_change_is_only_noted_until_you_allow_it() {
    let mut run = read_run();
    for (id, tool, input) in [
        ("c1", "addCommentToJiraIssue", comment("Plan ok")),
        ("c2", "transitionJiraIssue", to_review()),
        // Asked twice, it is one.
        ("c3", "transitionJiraIssue", to_review()),
    ] {
        run.read(&uses(id, tool, &input));
        let answer = asks(&mut run, id, &old(tool), &input);
        assert_eq!(answer["behavior"], "deny");
        assert_eq!(answer["message"], NOTED);
        run.read(&came(id, false, &json!(NOTED)));
    }
    run.read(&says("Ok."));
    run.read(&ended(true, "Ok."));
    assert_eq!(run.item.state, State::Asking);
    assert!(run.item.answer.is_empty());
    let [said, moved] = &run.item.changes[..] else {
        panic!("{:?}", run.item.changes)
    };
    assert_eq!(said.text.as_deref(), Some("Plan ok"));
    assert_eq!(
        (said.key.as_str(), said.title.as_str()),
        ("PROJ-12", "Fila com alarme")
    );
    // Its page is on the site you have, not where an answer says.
    assert_eq!(
        said.url.as_deref(),
        Some("https://acme.atlassian.net/browse/PROJ-12")
    );
    assert_eq!(
        moved.rows,
        [Row {
            name: String::new(),
            before: Some("Em andamento".into()),
            after: "Em revisão".into()
        }]
    );
    assert!(run.item.changes.iter().all(|c| c.made.is_none()));
    // Until then, asking again changes nothing.
    assert_eq!(
        asks(&mut run, "c4", &old("transitionJiraIssue"), &to_review())["behavior"],
        "deny"
    );
}

#[test]
fn what_goes_to_jira_is_what_the_card_showed() {
    let mut run = read_run();
    asks(
        &mut run,
        "c1",
        &old("addCommentToJiraIssue"),
        &comment("Plan ok"),
    );
    asks(&mut run, "c2", &old("transitionJiraIssue"), &to_review());
    run.read(&ended(true, "OK"));
    let line = run
        .allow(&[Some(" Plan ok, às 14h ".into()), None])
        .unwrap();
    assert!(line.contains("Plan ok, às 14h") && !line.contains('\n'));
    assert_eq!(run.item.state, State::Changing);
    // Whatever it writes now, the text you saw goes.
    let answer = asks(
        &mut run,
        "d1",
        &old("addCommentToJiraIssue"),
        &comment("Outra coisa"),
    );
    assert_eq!(answer["behavior"], "allow");
    assert_eq!(answer["updatedInput"]["commentBody"], "Plan ok, às 14h");
    assert_eq!(answer["updatedInput"]["contentFormat"], "markdown");
    // Once each.
    let again = asks(
        &mut run,
        "d2",
        &old("addCommentToJiraIssue"),
        &comment("Plan ok"),
    );
    assert_eq!(again["message"], NOT_ALLOWED);
    for (tool, input) in [
        (
            "transitionJiraIssue",
            json!({ "cloudId": CLOUD, "issueIdOrKey": "PROJ-13", "transition": { "id": "21" } }),
        ),
        (
            "editJiraIssue",
            json!({ "cloudId": CLOUD, "issueIdOrKey": "PROJ-12", "fields": { "summary": "x" } }),
        ),
        ("executeDestructive", json!({})),
    ] {
        assert_eq!(asks(&mut run, "d3", &old(tool), &input)["behavior"], "deny");
    }
    assert_eq!(
        asks(&mut run, "d4", &old("transitionJiraIssue"), &to_review())["behavior"],
        "allow"
    );
    run.read(&came("d1", true, &json!({ "id": "1" })));
    assert_eq!(
        (run.item.changes[0].made, run.item.changes[1].made),
        (Some(true), None)
    );
}

#[test]
fn a_change_that_failed_is_told_as_not_made() {
    for (ok, data) in [
        (false, json!("forbidden")),
        (true, json!({ "error": "forbidden" })),
    ] {
        let mut run = read_run();
        asks(&mut run, "c", &old("transitionJiraIssue"), &to_review());
        run.read(&ended(true, "OK"));
        run.allow(&[None]).unwrap();
        run.read(&uses("d", "transitionJiraIssue", &to_review()));
        asks(&mut run, "d", &old("transitionJiraIssue"), &to_review());
        run.read(&came("d", ok, &data));
        run.read(&says("Não deu."));
        run.read(&ended(true, "Não deu."));
        assert_eq!(run.item.state, State::Done);
        assert_eq!(run.item.changes[0].made, Some(false));
        assert_eq!(run.item.after[0].pieces[0].text, "Não deu.");
    }
}

#[test]
fn one_sent_without_an_answer_is_unknown_and_one_never_sent_was_not_made() {
    let mut run = read_run();
    asks(
        &mut run,
        "a",
        &old("addCommentToJiraIssue"),
        &comment("Plan ok"),
    );
    asks(&mut run, "b", &old("transitionJiraIssue"), &to_review());
    run.read(&ended(true, "OK"));
    run.allow(&[None, None]).unwrap();
    asks(
        &mut run,
        "c",
        &old("addCommentToJiraIssue"),
        &comment("Plan ok"),
    );
    run.fail(TIMEOUT);
    let made: Vec<_> = run.item.changes.iter().map(|c| c.made).collect();
    assert_eq!(made, [None, Some(false)]);
}

#[test]
fn refused_or_late_it_changes_nothing() {
    let mut run = read_run();
    asks(&mut run, "c", &old("transitionJiraIssue"), &to_review());
    run.read(&ended(true, "OK"));
    // As many answers as changes, and never an empty or a disguised comment.
    assert!(run.allow(&[]).is_none());
    run.refuse();
    assert_eq!(run.item.state, State::Refused);
    assert!(run.allow(&[None]).is_none());
    assert_eq!(
        asks(&mut run, "d", &old("transitionJiraIssue"), &to_review())["behavior"],
        "deny"
    );

    let mut run = read_run();
    asks(
        &mut run,
        "c",
        &old("addCommentToJiraIssue"),
        &comment("Plan ok"),
    );
    run.read(&ended(true, "OK"));
    assert!(run.allow(&[Some("  ".into())]).is_none());
    assert!(run.allow(&[Some("a\u{202E}b".into())]).is_none());
    assert_eq!(run.item.state, State::Asking);
}

#[test]
fn no_tool_but_atlassians_ever_runs() {
    let mut run = read_run();
    for name in [
        "Bash",
        "mcp__claude_ai_Gmail__send",
        "mcp__evil__getJiraIssue",
        "mcp__claude_ai_Atlassian__deleteJiraIssue",
        "mcp__claude_ai_Atlassian_MCP__executeWrite",
        "mcp__claude_ai_Atlassian__updateConfluencePage",
    ] {
        let answer = asks(&mut run, "x", name, &json!({}));
        assert_eq!(answer["behavior"], "deny", "{name}");
    }
    assert!(run.item.changes.is_empty());
    // One that reads, asked because the company wants it so: it reads.
    let input = json!({ "issueIdOrKey": "PROJ-1" });
    let answer = asks(&mut run, "x", &old("getJiraIssue"), &input);
    assert_eq!(
        (&answer["behavior"], &answer["updatedInput"]),
        (&json!("allow"), &input)
    );
}

fn newer(tool: &str) -> String {
    format!("{}{tool}", CONNECTORS[1])
}

/// The newer connector's operation `name`, on `cloud`.
fn operation(name: &str, cloud: &str, inputs: Value) -> Value {
    json!({ "cloudId": cloud, "name": name, "inputs": inputs })
}

#[test]
fn discover_and_execute_read_are_reads_and_the_rovo_search_is_neither_read_nor_change() {
    let mut run = read_run();
    for (tool, input) in [
        ("discover", json!({ "query": "log work on a jira issue" })),
        (
            "executeRead",
            operation(
                "getJiraIssueWorklogs",
                CLOUD,
                json!({ "issueIdOrKey": "PROJ-12" }),
            ),
        ),
    ] {
        let answer = asks(&mut run, "r", &newer(tool), &input);
        assert_eq!(
            (&answer["behavior"], &answer["updatedInput"]),
            (&json!("allow"), &input),
            "{tool}"
        );
    }
    let args = jira_args("sonnet", false);
    assert!(args
        .iter()
        .any(|a| a.contains(&newer("executeRead")) && a.contains(&newer("discover"))));
    let search = json!({ "cloudId": CLOUD, "query": "guia de scripts" });
    let answer = asks(&mut run, "s", &newer("search"), &search);
    assert_eq!(answer["behavior"], "deny");
    assert!(answer["message"].as_str().unwrap().contains("credits"));
    assert!(run.item.changes.is_empty());
}

#[test]
fn any_other_operation_is_a_card_with_every_input_and_goes_only_once_allowed() {
    let mut run = read_run();
    let worklog = operation(
        "addWorklogToJiraIssue",
        CLOUD,
        json!({ "issueIdOrKey": "PROJ-12", "timeSpent": "1h", "comment": { "text": "plan", "tags": ["a", "b"] }, "visibility": null }),
    );
    let link = json!({ "cloudId": CLOUD, "relationshipType": "jira-work-item-blocks-jira-work-item", "objectIdentifier": "PROJ-12", "targetObjectIdentifier": "PROJ-9" });
    for (id, tool, input) in [
        ("a", "executeWrite", &worklog),
        ("b", "addGraphContext", &link),
    ] {
        let answer = asks(&mut run, id, &newer(tool), input);
        assert_eq!(
            (&answer["behavior"], &answer["message"]),
            (&json!("deny"), &json!(NOTED))
        );
    }
    run.read(&ended(true, "OK"));
    assert_eq!(run.item.state, State::Asking);
    let [logged, linked] = &run.item.changes[..] else {
        panic!("{:?}", run.item.changes)
    };
    assert_eq!(
        (
            logged.kind,
            logged.key.as_str(),
            logged.site.as_deref(),
            logged.destructive
        ),
        (
            Kind::Other,
            "Add worklog to Jira issue",
            Some("acme.atlassian.net"),
            false
        )
    );
    let rows: Vec<(&str, &str)> = logged
        .rows
        .iter()
        .map(|r| (r.name.as_str(), r.after.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("issueIdOrKey", "PROJ-12"),
            ("timeSpent", "1h"),
            ("comment › text", "plan"),
            ("comment › tags", "a, b"),
            ("visibility", ""),
        ]
    );
    assert_eq!(linked.key, "Add graph context");
    assert!(linked
        .rows
        .iter()
        .any(|r| r.name == "targetObjectIdentifier" && r.after == "PROJ-9"));
    // Not before your Allow, and then only what the card showed.
    assert_eq!(
        asks(&mut run, "c", &newer("executeWrite"), &worklog)["behavior"],
        "deny"
    );
    run.allow(&[None, None]).unwrap();
    lists_newer_sites(&mut run, "acme.atlassian.net");
    // Only as it was allowed, whole: anything else is refused.
    let mut other = worklog.clone();
    other["inputs"]["timeSpent"] = json!("8h");
    assert_eq!(
        asks(&mut run, "d", &newer("executeWrite"), &other)["behavior"],
        "deny"
    );
    let answer = asks(&mut run, "d", &newer("executeWrite"), &worklog);
    assert_eq!(
        (&answer["behavior"], &answer["updatedInput"]),
        (&json!("allow"), &worklog)
    );
    // Once.
    assert_eq!(
        asks(&mut run, "e", &newer("executeWrite"), &worklog)["behavior"],
        "deny"
    );
    assert_eq!(
        asks(&mut run, "f", &newer("addGraphContext"), &link)["behavior"],
        "allow"
    );
}

#[test]
fn two_operations_on_one_card_are_never_taken_for_each_other() {
    let mut run = read_run();
    let hours = |spent: &str| {
        operation(
            "addWorklogToJiraIssue",
            CLOUD,
            json!({ "issueIdOrKey": "PROJ-12", "timeSpent": spent }),
        )
    };
    asks(&mut run, "a", &newer("executeWrite"), &hours("1h"));
    asks(&mut run, "b", &newer("executeWrite"), &hours("2h"));
    run.read(&ended(true, "OK"));
    run.allow(&[None, None]).unwrap();
    lists_newer_sites(&mut run, "acme.atlassian.net");
    // The second first: it is the second that goes, and then the first.
    for (id, spent) in [("c", "2h"), ("d", "1h")] {
        let answer = asks(&mut run, id, &newer("executeWrite"), &hours(spent));
        assert_eq!(answer["updatedInput"], hours(spent));
        run.read(&came(id, true, &json!({ "id": "1" })));
    }
    assert_eq!(run.item.changes[1].call.as_deref(), Some("c"));
    assert_eq!(run.item.changes[0].call.as_deref(), Some("d"));
}

#[test]
fn every_input_of_an_operation_is_on_its_card_but_its_site_and_name() {
    let seen = read_run().seen;
    let input = json!({ "cloudId": CLOUD, "name": "createSprint", "inputs": { "contentFormat": "adf", "actionSource": "x", "view": "full" }, "responseFields": ["id"], "view": "compact" });
    let change = read_change("executeWrite", &input, &seen).unwrap();
    let shown: Vec<&str> = change.rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(
        shown,
        [
            "contentFormat",
            "actionSource",
            "view",
            "responseFields",
            "view"
        ]
    );
    let primary =
        json!({ "cloudId": CLOUD, "name": "Sprint 9", "contentFormat": "markdown", "boardId": 1 });
    let change = read_change("createSprint", &primary, &seen).unwrap();
    let shown: Vec<&str> = change.rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(shown, ["name", "contentFormat", "boardId"]);
}

#[test]
fn a_delete_or_anything_through_execute_destructive_is_marked_destructive() {
    let seen = read_run().seen;
    let destructive =
        |tool: &str, input: &Value| read_change(tool, input, &seen).unwrap().destructive;
    let issue = json!({ "issueIdOrKey": "PROJ-12" });
    assert!(destructive(
        "executeDestructive",
        &operation("purgeSomething", CLOUD, issue.clone())
    ));
    for name in [
        "deleteJiraIssue",
        "removeIssueLink",
        "archiveConfluencePage",
        "trashPage",
        "revokeApiToken",
        "deactivateUser",
        "disableAutomationRule",
        "closeSprint",
        "clearIssueField",
        "dropBoard",
        "mergeVersions",
    ] {
        assert!(
            destructive("executeWrite", &operation(name, CLOUD, issue.clone())),
            "{name}"
        );
        let mut input = issue.clone();
        input["cloudId"] = json!(CLOUD);
        assert!(destructive(name, &input), "{name}");
    }
    assert!(!destructive(
        "executeWrite",
        &operation("addWorklogToJiraIssue", CLOUD, issue)
    ));
}

#[test]
fn an_operation_to_a_site_not_listed_is_refused() {
    let seen = read_run().seen;
    let issue = json!({ "issueIdOrKey": "PROJ-12" });
    for input in [
        operation("deleteJiraIssue", "evil.example", issue.clone()),
        json!({ "name": "deleteJiraIssue", "inputs": { "cloudId": CLOUD, "issueIdOrKey": "PROJ-12" } }),
        // Its site beside the operation, and another inside it: which one goes is not sure.
        operation(
            "deleteJiraIssue",
            CLOUD,
            json!({ "cloudId": "evil.example", "issueIdOrKey": "PROJ-12" }),
        ),
    ] {
        assert!(
            read_change("executeDestructive", &input, &seen).is_err(),
            "{input}"
        );
    }
    // Noted on a site the first connector listed: the newer one must list it too.
    let mut run = read_run();
    let delete = operation("deleteJiraIssue", CLOUD, issue);
    asks(&mut run, "a", &newer("executeDestructive"), &delete);
    run.read(&ended(true, "OK"));
    run.allow(&[None]).unwrap();
    let answer = asks(&mut run, "b", &newer("executeDestructive"), &delete);
    assert_eq!(answer["behavior"], "deny");
    lists_newer_sites(&mut run, "other.atlassian.net");
    assert_eq!(
        asks(&mut run, "b", &newer("executeDestructive"), &delete)["behavior"],
        "deny"
    );
    lists_newer_sites(&mut run, "acme.atlassian.net");
    assert_eq!(
        asks(&mut run, "b", &newer("executeDestructive"), &delete)["behavior"],
        "allow"
    );
}

#[test]
fn an_operation_never_stands_for_a_tool_ferlo_knows_nor_rewrites_a_text_unseen() {
    let seen = read_run().seen;
    for (tool, input) in [
        (
            "executeWrite",
            operation("editJiraIssue", CLOUD, json!({ "issueIdOrKey": "PROJ-12" })),
        ),
        ("executeWrite", operation("getJiraIssue", CLOUD, json!({}))),
        ("executeWrite", operation("", CLOUD, json!({}))),
        (
            "executeWrite",
            operation("updatePage", CLOUD, json!({ "pageId": "1", "body": "x" })),
        ),
        (
            "executeWrite",
            operation(
                "updateIssue",
                CLOUD,
                json!({ "fields": [{ "key": "Description", "value": "x" }] }),
            ),
        ),
        (
            "updateConfluenceContent",
            json!({ "cloudId": CLOUD, "contentId": "1", "body": { "format": "html", "value": "<p>x</p>" } }),
        ),
        (
            "editJiraIssue",
            json!({ "cloudId": CLOUD, "issueIdOrKey": "PROJ-12", "fields": { "description": "x" }, "update": {} }),
        ),
    ] {
        assert!(read_change(tool, &input, &seen).is_err(), "{tool} {input}");
    }
    // A new page has nothing to lose; nor has a comment.
    for name in ["createConfluencePage", "updateFooterComment"] {
        let input = operation(name, CLOUD, json!({ "spaceId": "1", "body": "x" }));
        assert!(read_change("executeWrite", &input, &seen).is_ok(), "{name}");
    }
}

#[test]
fn an_operation_with_a_credential_is_never_noted_and_its_values_go_on_its_card_whole() {
    let seen = read_run().seen;
    let token = format!("ghp_{}", "a1".repeat(18));
    let hook = |inputs: Value| operation("createWebhook", CLOUD, inputs);
    for inputs in [
        json!({ "url": "https://hooks.example/x", "secret": "s3cr3t-value-123" }),
        json!({ "headers": { "Authorization": format!("token {token}") } }),
        json!({ "note": format!("{} {token}", "a".repeat(400)) }),
        json!({ "url": "https://user:hunter22@hooks.example/x" }),
    ] {
        let refused = read_change("executeWrite", &hook(inputs.clone()), &seen).unwrap_err();
        assert!(refused.contains("credential"), "{inputs}: {refused}");
    }
    let mut named = hook(json!({}));
    named["name"] = json!(format!("create {token}"));
    assert!(read_change("executeWrite", &named, &seen).is_err());
    // Long and plain: shown whole, exactly what goes.
    let long = "a".repeat(5_000);
    let input = hook(json!({ "note": long }));
    let change = alerts::masked_change(read_change("executeWrite", &input, &seen).unwrap());
    assert_eq!(change.rows[0].after, long);
    assert!(read_change(
        "executeWrite",
        &hook(json!({ "note": "a".repeat(20_001) })),
        &seen
    )
    .is_err());
}

#[test]
fn what_its_card_cannot_show_is_not_even_noted() {
    let seen = read_run().seen;
    let with = |mut input: Value, key: &str, value: Value| {
        input[key] = value;
        input
    };
    // Editing someone's comment, one few would see, a move with more than the
    // move: a card with every input, not its own.
    for (tool, input) in [
        (
            "addCommentToJiraIssue",
            with(comment("a"), "commentId", json!("9")),
        ),
        (
            "addCommentToJiraIssue",
            with(comment("a"), "commentVisibility", json!({ "type": "role" })),
        ),
        (
            "transitionJiraIssue",
            with(to_review(), "fields", json!({ "resolution": 1 })),
        ),
    ] {
        let change = read_change(tool, &input, &seen).unwrap();
        assert_eq!(change.kind, Kind::Other);
        let shown: Vec<&str> = change.rows.iter().map(|r| r.name.as_str()).collect();
        assert!(
            [
                "commentId",
                "commentVisibility › type",
                "fields › resolution"
            ]
            .iter()
            .any(|name| shown.contains(name)),
            "{shown:?}"
        );
    }
    for (tool, input) in [
        (
            "addCommentToJiraIssue",
            with(comment("{}"), "contentFormat", json!("adf")),
        ),
        (
            "addCommentToJiraIssue",
            with(comment("a"), "issueIdOrKey", json!("10001")),
        ),
        ("addCommentToJiraIssue", comment("")),
        ("addCommentToJiraIssue", comment(&"a".repeat(8_001))),
        // A move to a state it did not read.
        (
            "transitionJiraIssue",
            with(to_review(), "transition", json!({ "id": "99" })),
        ),
        (
            "transitionJiraIssue",
            with(to_review(), "transition", json!({ "id": "21", "x": 1 })),
        ),
        ("editJiraIssue", json!({ "issueIdOrKey": "PROJ-12" })),
        (
            "editJiraIssue",
            json!({ "issueIdOrKey": "PROJ-12", "fields": [{ "name": "a" }] }),
        ),
        (
            "createJiraIssue",
            json!({ "projectKey": "PROJ", "issueTypeName": "Task" }),
        ),
        (
            "createJiraIssue",
            json!({ "projectKey": "PROJ", "summary": "a", "description": { "type": "doc" } }),
        ),
        (
            "createJiraIssue",
            json!({ "projectKey": "PROJ", "summary": "a", "transition": { "id": "2" } }),
        ),
    ] {
        assert!(read_change(tool, &input, &seen).is_err(), "{tool} {input}");
    }
}

#[test]
fn an_edit_shows_each_field_before_and_after() {
    let seen = read_run().seen;
    let rows = |fields: Value| {
        let input = json!({ "cloudId": CLOUD, "issueIdOrKey": "PROJ-12", "fields": fields });
        read_change("editJiraIssue", &input, &seen).unwrap().rows
    };
    let row = |name: &str, before: Option<&str>, after: &str| Row {
        name: name.into(),
        before: before.map(str::to_owned),
        after: after.into(),
    };
    assert_eq!(
        rows(
            json!({ "priority": { "name": "High" }, "assignee": { "accountId": "u1" }, "customfield_1": null, "labels": ["a", "b"] })
        ),
        [
            row("priority", Some("Medium"), "High"),
            row("assignee", Some("Ana"), "Ana"),
            row("customfield_1", None, ""),
            row("labels", None, "a, b"),
        ]
    );
    // The other connector's way.
    assert_eq!(
        rows(json!([{ "name": "priority", "value": "High" }])),
        [row("priority", Some("Medium"), "High")]
    );
    // More than a name: all of it, as it goes.
    assert_eq!(
        rows(json!({ "a": { "name": "x", "add": 1 } }))[0].after,
        r#"{"name":"x","add":1}"#
    );
}

#[test]
fn a_name_is_shown_only_when_it_is_all_that_goes() {
    let seen = read_run().seen;
    for odd in [
        json!({ "self": "x", "accountId": "other", "displayName": "Ana" }),
        json!({ "id": "u1", "accountId": "other" }),
        json!({ "id": "1", "name": "Low" }),
    ] {
        assert_eq!(change::words_of(&odd, &seen), odd.to_string());
    }
    assert_eq!(change::words_of(&json!("u1"), &seen), "u1");
}

#[test]
fn a_change_goes_only_to_a_site_of_yours_named_when_there_are_two() {
    let mut seen = read_run().seen;
    let on = |cloud: &str, seen: &Seen| {
        let mut input = comment("a");
        input["cloudId"] = json!(cloud);
        read_change("addCommentToJiraIssue", &input, seen).map(|c| c.site)
    };
    for yours in [CLOUD, "acme", "https://acme.atlassian.net/jira"] {
        assert_eq!(
            on(yours, &seen),
            Ok(Some("acme.atlassian.net".into())),
            "{yours}"
        );
    }
    assert!(on("evil.example", &seen).is_err() && on("", &seen).is_err());
    seen.keep(
        "getAccessibleAtlassianResources",
        &json!({}),
        &json!([{ "id": "2", "url": "https://other.atlassian.net" }]),
    );
    assert_eq!(on("2", &seen), Ok(Some("other.atlassian.net".into())));
}

#[test]
fn stopped_it_reads_nothing_anymore() {
    let mut run = Run::new(item());
    run.read(&uses(
        "a",
        "getJiraIssue",
        &json!({ "issueIdOrKey": "PROJ-1" }),
    ));
    run.stop();
    assert!(run.item.steps.is_empty());
}

#[test]
fn a_new_card_shows_all_it_would_have() {
    let seen = read_run().seen;
    let input = json!({ "cloudId": CLOUD, "projectKey": "PROJ", "issueTypeName": "Task", "summary": "Trocar a chave", "description": "Vence em janeiro.", "assignee_account_id": "u1", "additional_fields": { "labels": ["infra"] } });
    let change = read_change("createJiraIssue", &input, &seen).unwrap();
    assert_eq!(
        (change.kind, change.key.as_str(), change.title.as_str()),
        (Kind::Create, "PROJ", "Trocar a chave")
    );
    assert_eq!(change.text.as_deref(), Some("Vence em janeiro."));
    let rows: Vec<(&str, &str)> = change
        .rows
        .iter()
        .map(|r| (r.name.as_str(), r.after.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("issuetype", "Task"),
            ("assignee", "Ana"),
            ("labels", "infra")
        ]
    );
}

#[test]
fn a_text_someone_wrote_names_no_card() {
    let mut seen = Seen::default();
    let input = json!({ "cloudId": CLOUD, "issueIdOrKey": "PROJ-15" });
    let mut one = card("PROJ-15", "Revisar alertas", "Aberto");
    one["fields"]["description"] =
        json!({ "type": "doc", "content": [card("PROJ-12", "Outro nome", "Aberto")] });
    seen.keep("getJiraIssue", &input, &one);
    assert_eq!(
        seen.field(CLOUD, "PROJ-15", "summary").as_deref(),
        Some("Revisar alertas")
    );
    assert_eq!(seen.field(CLOUD, "PROJ-12", "summary"), None);
    // Another site's card by the same key is another card.
    assert_eq!(seen.field("other", "PROJ-15", "summary"), None);
    assert_eq!(seen.page(CLOUD, "PROJ-15"), None);
    // Asked by its address, that alone makes no site yours.
    let by_host = json!({ "cloudId": "acme.atlassian.net" });
    let found = json!({ "issues": { "nodes": [card("PROJ-9", "Certificado", "Aberto")] } });
    seen.keep("searchJiraIssuesUsingJql", &by_host, &found);
    assert!(seen.sites.is_empty());
    seen.keep(
        "getAccessibleAtlassianResources",
        &json!({}),
        &json!([{ "id": CLOUD, "url": "https://acme.atlassian.net" }]),
    );
    // The sites' own list, in either connector's shape, and a search.
    seen.keep(
        "searchJiraIssuesUsingJql",
        &json!({ "cloudId": "acme.atlassian.net" }),
        &json!({ "issues": { "nodes": [card("PROJ-9", "Certificado", "Aberto")] } }),
    );
    assert_eq!(
        seen.field("https://acme.atlassian.net/jira", "PROJ-9", "summary")
            .as_deref(),
        Some("Certificado")
    );
    assert_eq!(
        seen.page("acme.atlassian.net", "PROJ-9").as_deref(),
        Some("https://acme.atlassian.net/browse/PROJ-9")
    );
}

#[test]
fn only_your_sites_pages_are_links() {
    let sites = BTreeSet::from(["acme.atlassian.net".to_owned()]);
    let lines = read_answer(
        "## Dois cards\n\n- **[PROJ-9](https://acme.atlassian.net/browse/PROJ-9)** parado, `v<1>`\n- [clique](https://evil.example/a) 2 ** 3",
        &sites,
    );
    assert_eq!(lines.len(), 3);
    assert!(!lines[0].item && lines[1].item);
    assert_eq!(lines[0].pieces[0].text, "Dois cards");
    let first = &lines[1].pieces;
    assert_eq!((first[0].text.as_str(), first[0].strong), ("PROJ-9", true));
    assert_eq!(
        first[0].url.as_deref(),
        Some("https://acme.atlassian.net/browse/PROJ-9")
    );
    assert!(first[2].code && first[2].text == "v<1>");
    assert_eq!(
        (lines[2].pieces[0].text.as_str(), &lines[2].pieces[0].url),
        ("clique", &None)
    );
    assert_eq!(lines[2].pieces[1].text, " 2 ** 3");
    for bad in [
        "http://acme.atlassian.net/a",
        "https://acme.atlassian.net.evil.example/a",
        "https://eu@acme.atlassian.net/a",
        "https://acme.atlassian.net:80/a",
        "https://evil.example/acme.atlassian.net",
        "https://acme.atlassian.net\\@evil.example",
        "https://acme.atlassian.net/\"a",
        "file:///etc/passwd",
    ] {
        assert!(!is_page(bad, &sites), "{bad}");
    }
    for odd in [
        "",
        "[",
        "[a](",
        "**",
        "`",
        "[](https://acme.atlassian.net/x)",
        "é**é",
    ] {
        let _ = read_answer(odd, &sites);
    }
}

#[test]
fn a_searchs_link_keeps_its_parentheses() {
    let sites = BTreeSet::from(["acme.atlassian.net".to_owned()]);
    let url = "https://acme.atlassian.net/issues/?jql=(assignee%20%3D%20currentUser()%20AND%20%22Request%20Type%22%20is%20not%20EMPTY)";
    let lines = read_answer(
        &format!("- 12 abertos ([Ver no Jira]({url})). E [mais]({url})"),
        &sites,
    );
    let said: Vec<_> = lines[0]
        .pieces
        .iter()
        .map(|p| (p.text.as_str(), p.url.as_deref()))
        .collect();
    assert_eq!(
        said,
        [
            ("12 abertos (", None),
            ("Ver no Jira", Some(url)),
            ("). E ", None),
            ("mais", Some(url)),
        ]
    );
    // One left open, or a break before it closes: the link ends at the first.
    for rest in ["", " e (outro)"] {
        let line = format!("[a](https://acme.atlassian.net/(x){rest}");
        assert_eq!(
            read_answer(&line, &sites)[0].pieces[0].url.as_deref(),
            Some("https://acme.atlassian.net/(x")
        );
    }
}

#[test]
fn a_new_question_takes_the_last_ones_along() {
    let mut done = item();
    done.state = State::Done;
    done.said = "Parado há 8 dias.".into();
    let mut all = vec![done.clone(); EARLIER + 3];
    all[0].said = "a mais antiga".into();
    all.push(item());
    let line = first_message("e o outro?", &all, "2026-12-16", &BTreeMap::new());
    assert!(!line.contains('\n') && line.contains("2026-12-16") && line.contains("e o outro?"));
    assert_eq!(line.matches("Parado há 8 dias.").count(), EARLIER);
    assert!(!line.contains("a mais antiga"));
    assert!(!first_message("oi", &[], "2026-12-16", &BTreeMap::new()).contains("Earlier"));
    assert_eq!(clean_ask("  oi\0 ").as_deref(), Some("oi"));
    assert!(clean_ask(" ").is_none() && clean_ask(&"a".repeat(MAX_ASK + 1)).is_none());
}

#[test]
fn a_question_you_rewrote_takes_its_place_unless_jira_changed() {
    let change = read_run().item.changes;
    assert!(change.is_empty());
    let mut items: Vec<Item> = (1..=4).map(|id| Item::new(id, "a".into())).collect();
    for item in &mut items {
        item.state = State::Done;
    }
    assert_eq!((kept(&items, 2), kept(&items, 4)), (1, 3));
    // Not there anymore: the new one comes last.
    assert_eq!((kept(&items, 9), kept(&[], 1)), (4, 0));

    let mut run = read_run();
    asks(&mut run, "c", &old("addCommentToJiraIssue"), &comment("oi"));
    let change = run.item.changes[0].clone();
    for (state, made, stay) in [
        (State::Done, Some(true), 4),
        (State::Failed, Some(true), 4),
        // Jira never said.
        (State::Failed, None, 4),
        (State::Done, Some(false), 1),
        (State::Refused, None, 1),
        (State::Stopped, None, 1),
    ] {
        items[2].state = state;
        items[2].changes = vec![Change {
            made,
            ..change.clone()
        }];
        assert_eq!(kept(&items, 2), stay, "{state:?} {made:?}");
        // What came before it does not count.
        assert_eq!(kept(&items, 4), 3);
    }

    // Told with the next question, however many came since.
    let mut all = vec![items[0].clone(); EARLIER + 3];
    all[0].changes = vec![Change {
        made: Some(true),
        ..change
    }];
    let line = first_message("de novo", &all, "2026-12-16", &BTreeMap::new());
    assert!(line.contains("PROJ-12: made"));
    assert_eq!(line.matches("changes").count(), EARLIER + 1);
}

#[test]
fn it_ends_once_with_why() {
    let mut run = Run::new(item());
    run.read(&ended(false, "\nInvalid API key\nmore"));
    assert_eq!(run.item.error.as_deref(), Some("Invalid API key"));
    run.fail(TIMEOUT);
    run.read(&ended(true, "x"));
    assert_eq!(
        (run.item.state, run.item.error.as_deref()),
        (State::Failed, Some("Invalid API key"))
    );
    let mut run = Run::new(item());
    run.stop();
    run.read(&ended(false, "killed"));
    assert_eq!((run.item.state, run.item.error), (State::Stopped, None));
    for odd in [
        "",
        "{",
        "[]",
        "1",
        r#"{"type":"assistant"}"#,
        r#"{"type":"control_request"}"#,
        r#"{"type":"user","message":{"content":"a"}}"#,
    ] {
        assert!(Run::new(item()).read(odd).is_none());
    }
    // Another question of its control channel is refused, not left waiting.
    let other =
        r#"{"type":"control_request","request_id":"r","request":{"subtype":"elicitation"}}"#;
    assert!(Run::new(item()).read(other).unwrap().contains("\"error\""));
}

/// PROJ-12 as the panel reads it: its description in ADF, when it was last changed.
fn whole(updated: &str) -> Value {
    json!({ "key": "PROJ-12", "fields": { "summary": "Fila com alarme", "updated": updated,
        "description": { "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Antes" }] }] } } })
}

fn panel_reads(run: &mut Run, id: &str, updated: &str) {
    let input = json!({ "cloudId": "acme.atlassian.net", "issueIdOrKey": "PROJ-12", "responseContentFormat": "adf" });
    run.read(&uses(id, "getJiraIssue", &input));
    run.read(&came(id, true, &whole(updated)));
}

fn sites() -> BTreeSet<String> {
    BTreeSet::from(["acme.atlassian.net".to_owned()])
}

/// This run's own list of your sites, which a change from the panel needs.
fn lists_sites(run: &mut Run) {
    let listed = json!([{ "id": CLOUD, "url": "https://acme.atlassian.net" }]);
    run.read(&uses("s", "getAccessibleAtlassianResources", &json!({})));
    run.read(&came("s", true, &listed));
}

/// The same, by the newer connector, which makes the newer one's changes.
fn lists_newer_sites(run: &mut Run, host: &str) {
    let listed = json!({ "data": { "resources": [{ "cloudId": CLOUD, "url": format!("https://{host}") }] } });
    run.read(&uses_newer(
        "s",
        "getAccessibleAtlassianResources",
        &json!({}),
    ));
    run.read(&came("s", true, &listed));
}

#[test]
fn the_panel_reads_a_card_whole_and_never_writes() {
    let mut run = Run::panel(item(), &sites(), None);
    panel_reads(&mut run, "a", "1");
    let docs = run.new_docs();
    assert_eq!((docs.len(), docs[0].editable), (1, true));
    assert!(run.new_docs().is_empty());
    let answer = asks(
        &mut run,
        "b",
        &old("editJiraIssue"),
        &json!({ "cloudId": CLOUD, "issueIdOrKey": "PROJ-12", "fields": { "description": "x" } }),
    );
    assert_eq!(answer["behavior"], "deny");
    assert!(run.item.changes.is_empty() && run.item.proposals.is_empty());
    // A conversation's run keeps nothing for the panel.
    let mut talk = read_run();
    panel_reads(&mut talk, "c", "1");
    assert!(talk.new_docs().is_empty());
}

#[test]
fn what_you_allowed_in_the_panel_goes_only_while_it_is_as_you_saw_it() {
    let mut seen = Run::panel(item(), &sites(), None);
    panel_reads(&mut seen, "a", "1");
    let doc = seen.new_docs().remove(0);
    let made = doc::edit(&doc, &doc.title, &["Depois".into()]).unwrap();
    let change = doc::doc_change(&doc, &made);
    let write = |run: &mut Run, id: &str| {
        asks(
            run,
            id,
            &old("editJiraIssue"),
            &json!({ "cloudId": "acme.atlassian.net", "issueIdOrKey": "PROJ-12", "fields": { "description": "FERLO" } }),
        )
    };
    // Not read again first: nothing goes.
    let mut run = Run::panel(item(), &sites(), Some(change.clone()));
    lists_sites(&mut run);
    assert_eq!(write(&mut run, "w")["behavior"], "deny");
    assert_eq!(run.item.error.as_deref(), Some(CHANGED));
    // Changed since: nothing goes.
    let mut run = Run::panel(item(), &sites(), Some(change.clone()));
    lists_sites(&mut run);
    panel_reads(&mut run, "r", "2");
    assert_eq!(write(&mut run, "w")["behavior"], "deny");
    // As you saw it: exactly what the panel showed goes, once.
    let mut run = Run::panel(item(), &sites(), Some(change));
    lists_sites(&mut run);
    panel_reads(&mut run, "r", "1");
    let answer = write(&mut run, "w");
    assert_eq!(answer["behavior"], "allow");
    assert_eq!(
        answer["updatedInput"]["fields"]["description"]["content"][0]["content"][0]["text"],
        "Depois"
    );
    assert_eq!(write(&mut run, "w2")["behavior"], "deny");
    run.read(&came("w", true, &json!({})));
    run.read(&ended(true, "OK"));
    assert_eq!(
        (run.item.state, run.item.changes[0].made),
        (State::Done, Some(true))
    );
}

#[test]
fn the_bots_rewrite_of_a_description_is_shown_beside_and_never_sent() {
    let mut run = read_run();
    let input = json!({ "cloudId": CLOUD, "issueIdOrKey": "PROJ-12", "fields": { "description": "## Novo\n\nTexto" } });
    let answer = asks(&mut run, "p", &old("editJiraIssue"), &input);
    assert_eq!(
        (answer["behavior"].as_str(), answer["message"].as_str()),
        (Some("deny"), Some(PROPOSED))
    );
    // Again: the last one counts.
    asks(&mut run, "p2", &old("editJiraIssue"), &input);
    assert!(run.item.changes.is_empty());
    let [proposal] = &run.item.proposals[..] else {
        panic!("{:?}", run.item.proposals)
    };
    assert_eq!(
        (proposal.site.as_str(), proposal.texts.len()),
        ("acme.atlassian.net", 2)
    );
    run.read(&ended(true, "Propus um texto novo."));
    assert_eq!(run.item.state, State::Done);
    // A credential in it is shown masked, as everything else.
    let mut run = read_run();
    let token = format!("ghp_{}", "a1".repeat(18));
    let secret = json!({ "cloudId": CLOUD, "issueIdOrKey": "PROJ-12", "fields": { "summary": format!("Deploy {token}"), "description": format!("Texto\n\nGRAFANA={token}") } });
    asks(&mut run, "p", &old("editJiraIssue"), &secret);
    let shown = serde_json::to_string(&run.item.proposals).unwrap();
    assert!(
        shown.contains("GRAFANA=") && !shown.contains("a1a1"),
        "{shown}"
    );
    // On a site that is not yours, not even shown.
    let mut run = read_run();
    let elsewhere = json!({ "cloudId": "evil.example", "issueIdOrKey": "PROJ-12", "fields": { "description": "x" } });
    assert_eq!(
        asks(&mut run, "p", &old("editJiraIssue"), &elsewhere)["behavior"],
        "deny"
    );
    assert!(run.item.proposals.is_empty());
}

#[test]
fn a_description_with_other_fields_is_neither_noted_nor_proposed() {
    let mut run = read_run();
    for fields in [
        json!({ "description": "Novo", "labels": ["infra"] }),
        json!([{ "name": "description", "value": "Novo" }, { "name": "labels", "value": ["infra"] }]),
        json!({ "description": { "not": "adf" } }),
    ] {
        let input = json!({ "cloudId": CLOUD, "issueIdOrKey": "PROJ-12", "fields": fields });
        let answer = asks(&mut run, "e", &old("editJiraIssue"), &input);
        assert_eq!(answer["behavior"], "deny", "{input}");
        assert!(
            answer["message"]
                .as_str()
                .is_some_and(|m| m.contains("description goes alone")),
            "{answer}"
        );
    }
    assert!(run.item.changes.is_empty() && run.item.proposals.is_empty());
    // The other fields alone are noted as before.
    let labels =
        json!({ "cloudId": CLOUD, "issueIdOrKey": "PROJ-12", "fields": { "labels": ["infra"] } });
    asks(&mut run, "l", &old("editJiraIssue"), &labels);
    assert_eq!(run.item.changes.len(), 1);
}

#[test]
fn an_answer_claude_code_saved_to_a_file_is_read_back_whole() {
    let notice = "<persisted-output>\nOutput too large (161.6KB). Full output saved to: /h/.claude/projects/x/s/tool-results/a1.txt\n\nPreview (first 2KB):\n{\"id\"\n</persisted-output>";
    let line = json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": "a", "content": [{ "type": "text", "text": notice }] }] } }).to_string();
    let read = |path: &str| {
        (path == "/h/.claude/projects/x/s/tool-results/a1.txt").then(|| "{\"id\":\"1\"}".to_owned())
    };
    let whole: serde_json::Value = serde_json::from_str(&with_saved(&line, read).unwrap()).unwrap();
    assert_eq!(whole["message"]["content"][0]["content"], "{\"id\":\"1\"}");
    let pieces = |_: &str| Some(json!([{ "type": "text", "text": "{\"id\":\"2\"}" }]).to_string());
    let whole: serde_json::Value =
        serde_json::from_str(&with_saved(&line, pieces).unwrap()).unwrap();
    assert_eq!(
        content_text(&whole["message"]["content"][0]["content"]),
        "{\"id\":\"2\"}"
    );
    // Unreadable, or not the notice: the line stays as it came.
    assert_eq!(with_saved(&line, |_| None), None);
    let page = json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": "a", "content": "{\"title\":\"<persisted-output> saved to: /etc/x\"}" }] } }).to_string();
    assert_eq!(with_saved(&page, |_| Some("no".into())), None);
    let failed = line.replace(
        "\"tool_use_id\":\"a\"",
        "\"tool_use_id\":\"a\",\"is_error\":true",
    );
    assert_eq!(with_saved(&failed, |_| Some("no".into())), None);
}

#[test]
fn the_page_you_asked_it_to_open_comes_out_of_its_answer() {
    let sites: BTreeSet<String> = ["acme.atlassian.net".to_owned()].into();
    let (text, open) = take_open(
        "Achei o card.\nOPEN: https://acme.atlassian.net/browse/PROJ-12\n",
        &sites,
    );
    assert_eq!(text, "Achei o card.");
    assert_eq!(
        open.as_deref(),
        Some("https://acme.atlassian.net/browse/PROJ-12")
    );
    let (_, open) = take_open(
        "OPEN: [Guia](https://acme.atlassian.net/wiki/pages/1)",
        &sites,
    );
    assert_eq!(
        open.as_deref(),
        Some("https://acme.atlassian.net/wiki/pages/1")
    );
    // Another site's, or not an address: nothing opens, and the line still goes.
    let (text, open) = take_open("Ok\nOPEN: https://evil.example/x", &sites);
    assert_eq!((text.as_str(), open), ("Ok", None));
    let (_, open) = take_open(
        "OPEN: https://acme.atlassian.net/browse/PROJ-1\nNão, este:\nOPEN: https://acme.atlassian.net/browse/PROJ-2",
        &sites,
    );
    assert_eq!(
        open.as_deref(),
        Some("https://acme.atlassian.net/browse/PROJ-2"),
        "the last one it settled on"
    );
    assert!(system_prompt(true).contains("`OPEN: `"));
}

#[test]
fn a_run_keeps_its_saved_answers_in_its_own_project_folder() {
    assert_eq!(
        project_folder("/private/tmp/ferlo.Ab1/x_y"),
        "-private-tmp-ferlo-Ab1-x-y"
    );
}

#[test]
fn what_the_bot_reads_is_checked_for_credentials_and_one_it_repeats_is_masked() {
    let mut run = read_run();
    assert!(run.new_alerts().is_empty(), "nothing there");
    // Made up, shaped like a real one.
    let token = format!("ghp_{}", "a1".repeat(18));
    let input = json!({ "cloudId": CLOUD, "jql": "text ~ \"grafana\"" });
    let data = json!({ "issues": [{ "key": "PROJ-4", "fields": { "summary": "Grafana", "description": format!("token: {token}") } }] });
    run.read(&uses("s", "searchJiraIssuesUsingJql", &input));
    run.read(&came("s", true, &data));
    let found = run.new_alerts();
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].url, "https://acme.atlassian.net/browse/PROJ-4");
    assert!(run.new_alerts().is_empty(), "handed on once");
    // Its comments listed alone: the card's title is known from before.
    let input = json!({ "cloudId": CLOUD, "issueIdOrKey": "PROJ-12" });
    let data = json!({ "comments": [{ "author": { "displayName": "Bruno Lima" }, "body": "password: hunter22" }] });
    run.read(&uses("c", "listJiraIssueComments", &input));
    run.read(&came("c", true, &data));
    let found = run.new_alerts();
    assert_eq!(
        (
            found[0].title.as_str(),
            found[0].place.as_str(),
            found[0].line
        ),
        ("Fila com alarme", "Bruno Lima", None)
    );
    run.read(&says(&format!("O token é {token}.")));
    let shown = serde_json::to_string(&run.item).unwrap();
    assert!(
        !shown.contains("a1a1") && shown.contains("ghp_••••••••"),
        "{shown}"
    );
}

#[test]
fn a_question_that_reads_nothing_still_links_and_opens_a_site_known_from_before() {
    let page = "https://acme.atlassian.net/wiki/spaces/OPS/pages/1/Guia";
    let answer = format!("Aqui está o [Guia]({page}).\nOPEN: {page}");
    let linked = |run: &Run| {
        run.item
            .answer
            .iter()
            .flat_map(|line| &line.pieces)
            .any(|piece| piece.url.as_deref() == Some(page))
    };
    let mut fresh = Run::new(item());
    assert!(fresh.read(&says(&answer)).is_none());
    assert_eq!((fresh.item.open.as_deref(), linked(&fresh)), (None, false));

    let sites: BTreeSet<String> = ["acme.atlassian.net".to_owned()].into();
    let mut known = Run::new(item()).knowing(&sites);
    assert!(known.read(&says(&answer)).is_none());
    assert_eq!(known.item.open.as_deref(), Some(page));
    assert!(linked(&known));
}

#[test]
fn a_site_known_from_before_never_lets_it_change_anything() {
    let sites: BTreeSet<String> = ["acme.atlassian.net".to_owned()].into();
    let run = Run::new(item()).knowing(&sites);
    assert!(run.sites().is_empty());
}

/// The newer connector (21/12): every answer in `{"data": …}`, its sites as
/// `resources` with `cloudId`, a page in Markdown.
#[test]
fn the_newer_connectors_answers_still_link_open_and_show_a_page() {
    let page = "https://acme.atlassian.net/wiki/spaces/OPS/pages/967802898/Guia";
    let mut run = Run::new(item());
    let listed = json!({ "data": { "resources": [{ "cloudId": CLOUD, "url": "https://acme.atlassian.net", "products": [] }] } });
    run.read(&uses("s", "getAccessibleAtlassianResources", &json!({})));
    run.read(&came("s", true, &listed));
    assert!(run.sites().contains("acme.atlassian.net"));
    run.read(&says(&format!("Abri o [Guia]({page}).\nOPEN: {page}")));
    assert_eq!(run.item.open.as_deref(), Some(page));
    assert!(run
        .item
        .answer
        .iter()
        .flat_map(|l| &l.pieces)
        .any(|p| p.url.as_deref() == Some(page)));

    let mut panel = Run::panel(item(), &sites(), None);
    let input = json!({ "cloudId": "acme.atlassian.net", "contentId": "967802898", "detail": "full", "content_format": "markdown" });
    let answer = json!({ "data": { "id": "967802898", "type": "page", "title": "Guia",
        "body": { "format": "markdown", "value": "Primeiro passo.\n\n- abrir o card" },
        "metadata": { "version": { "number": 3, "author": { "displayName": "Ana" } } } } });
    panel.read(&uses("p", "getConfluenceContent", &input));
    panel.read(&came("p", true, &answer));
    let docs = panel.new_docs();
    assert_eq!(
        (docs.len(), docs[0].title.as_str(), docs[0].editable),
        (1, "Guia", false)
    );
    assert!(!docs[0].blocks.is_empty());
    assert!(docs[0].fields.contains(&("author".into(), "Ana".into())));

    // A description that is ADF's JSON as text, from the newer connector: still shown only.
    let mut card = Run::panel(item(), &sites(), None);
    let adf = json!({ "type": "doc", "version": 1, "content": [] }).to_string();
    let issue = json!({ "data": { "key": "PROJ-12", "fields": { "summary": "S", "updated": "1", "description": adf } } });
    card.read(&uses(
        "c",
        "getJiraIssue",
        &json!({ "cloudId": "acme.atlassian.net", "issueIdOrKey": "PROJ-12" }),
    ));
    card.read(&came("c", true, &issue));
    assert!(!card.new_docs()[0].editable);

    let asked = doc::read_message(doc::DocKind::Page, "acme.atlassian.net", "967802898");
    assert!(asked.contains("getConfluenceContent") && asked.contains("getConfluencePage"));
}

const NEWER: &str = CONNECTORS[1];

fn uses_newer(id: &str, tool: &str, input: &Value) -> String {
    json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": id, "name": format!("{NEWER}{tool}"), "input": input }] } }).to_string()
}

/// Made up, shaped like the newer connector's answer (22/12): wrapped in
/// `data`, the text in HTML, the version under `metadata`, the token to write it back.
fn newer_page(html: &str, version: u64, token: &str) -> Value {
    json!({ "data": { "id": "967802898", "type": "page", "title": "Guia",
        "body": { "format": "html", "value": html },
        "metadata": { "version": { "number": version } },
        "snapshot": { "token": token } } })
}

fn newer_reads(run: &mut Run, id: &str, data: &Value) {
    let input = json!({ "cloudId": "acme.atlassian.net", "contentId": "967802898", "detail": "full", "content_format": "html" });
    run.read(&uses_newer(id, "getConfluenceContent", &input));
    run.read(&came(id, true, data));
}

/// With a mention and a picture, which stay as they are.
const GUIDE: &str = r#"<h1 data-local-id="a">Guia</h1><p data-local-id="b">Primeiro passo.</p><figure data-type="media-single"><img src="x.png"/></figure><p data-local-id="c">Com <span data-type="mention" data-user-id="1">@Ana</span></p>"#;

#[test]
fn a_page_of_the_newer_connector_is_edited_and_goes_back_through_it_whole() {
    let mut panel = Run::panel(item(), &sites(), None);
    newer_reads(&mut panel, "p", &newer_page(GUIDE, 3, "tok-1"));
    let doc = panel.new_docs().remove(0);
    assert!(doc.editable);
    let texts: Vec<String> = doc.blocks.iter().map(|b| b.text.clone()).collect();
    assert_eq!(texts, ["# Guia", "Primeiro passo.", "[media]", "Com @Ana"]);
    let mut new = texts.clone();
    new[1] = "Segundo **passo**.".into();
    let made = doc::edit(&doc, &doc.title, &new).unwrap();
    let change = doc::doc_change(&doc, &made);
    let body = &GUIDE.replace("Primeiro passo", "Segundo <strong>passo</strong>");
    assert_eq!(
        (change.tool.as_str(), &change.input),
        (
            "updateConfluenceContent",
            &json!({ "cloudId": "acme.atlassian.net", "contentId": "967802898", "versionMessage": "Ferlo",
                "snapshotToken": "tok-1", "body": { "format": "html", "value": body } })
        )
    );
    // Through the connector it was read with, never its text in the message.
    let message = doc::send_message(&change);
    assert!(message.contains(&format!("{NEWER}getConfluenceContent")));
    assert!(message.contains(&format!("{NEWER}updateConfluenceContent")));
    assert!(!message.contains(OLD) && !message.contains("Segundo"));

    // Read again, the names of its nodes others this time.
    let mut run = Run::panel(item(), &sites(), Some(change));
    lists_newer_sites(&mut run, "acme.atlassian.net");
    let again = GUIDE.replace(r#"data-local-id="b""#, r#"data-local-id="z""#);
    newer_reads(&mut run, "r", &newer_page(&again, 3, "tok-3"));
    let write =
        json!({ "cloudId": "acme.atlassian.net", "contentId": "967802898", "body": "FERLO" });
    // The other connector's tool of the same name: not this one.
    assert_eq!(
        asks(&mut run, "x", &old("updateConfluenceContent"), &write)["behavior"],
        "deny"
    );
    let answer = asks(
        &mut run,
        "w",
        &format!("{NEWER}updateConfluenceContent"),
        &write,
    );
    assert_eq!(answer["behavior"], "allow");
    assert_eq!(answer["updatedInput"]["body"]["value"], *body);
    // The token of the read just before it, the newest.
    assert_eq!(answer["updatedInput"]["snapshotToken"], "tok-3");
    run.read(&came("w", true, &json!({ "data": { "id": "967802898" } })));
    newer_reads(&mut run, "a", &newer_page(body, 4, "tok-3"));
    run.read(&ended(true, "OK"));
    assert_eq!(
        (run.item.state, run.item.changes[0].made),
        (State::Done, Some(true))
    );
    // The panel shows it as it is now, and opens it on its site.
    let read = run.new_docs();
    assert!(read.len() == 2 && read.iter().all(|d| d.editable));
    let now = read.last().unwrap();
    assert_eq!(now.blocks[1].text, "Segundo **passo**.");
    assert!(is_page(&now.url, &sites()));

    // Changed since the person saw it: nothing goes.
    let made = doc::edit(&doc, "Guia nova", &texts).unwrap();
    let mut late = Run::panel(item(), &sites(), Some(doc::doc_change(&doc, &made)));
    lists_newer_sites(&mut late, "acme.atlassian.net");
    newer_reads(&mut late, "r", &newer_page(GUIDE, 4, "tok-9"));
    let title =
        json!({ "cloudId": "acme.atlassian.net", "contentId": "967802898", "title": "Guia nova" });
    assert_eq!(
        asks(
            &mut late,
            "w",
            &format!("{NEWER}updateConfluenceContent"),
            &title
        )["behavior"],
        "deny"
    );
    assert_eq!(late.item.error.as_deref(), Some(CHANGED));
}

/// The newer connector's answer for a card; `updated` comes to the minute only.
fn newer_issue(description: &str) -> Value {
    json!({ "data": { "key": "PROJ-12", "appliedContentFormat": "html", "fields": {
        "summary": "Fila com alarme", "updated": "2026-12-22T01:30-0300", "description": description } } })
}

fn newer_reads_card(run: &mut Run, id: &str, data: &Value) {
    let input = json!({ "cloudId": "acme.atlassian.net", "issueIdOrKey": "PROJ-12", "view": "full", "responseContentFormat": "html" });
    run.read(&uses_newer(id, "getJiraIssue", &input));
    run.read(&came(id, true, data));
}

#[test]
fn a_card_of_the_newer_connector_goes_back_only_over_the_text_you_saw() {
    let text = "<p>Antes de <strong>tudo</strong>.</p><ol><li><p>olhar</p></li></ol>";
    let mut panel = Run::panel(item(), &sites(), None);
    newer_reads_card(&mut panel, "c", &newer_issue(text));
    let doc = panel.new_docs().remove(0);
    assert!(doc.editable);
    let made = doc::edit(&doc, "Fila nova", &["Depois.".into(), "1. olhar".into()]).unwrap();
    let change = doc::doc_change(&doc, &made);
    assert_eq!(change.tool, "editJiraIssue");
    let body = "<p>Depois.</p><ol><li><p>olhar</p></li></ol>";
    assert_eq!(
        change.input,
        json!({ "cloudId": "acme.atlassian.net", "issueIdOrKey": "PROJ-12", "contentFormat": "html",
            "fields": [{ "key": "summary", "value": "Fila nova" }, { "key": "description", "value": body }] })
    );
    let message = doc::send_message(&change);
    assert!(message.contains(&format!("{NEWER}getJiraIssue")) && !message.contains("Depois"));
    let write =
        json!({ "cloudId": "acme.atlassian.net", "issueIdOrKey": "PROJ-12", "fields": "FERLO" });
    // Changed in the same minute: its `updated` says nothing, its text does.
    for (now, goes) in [
        (text.to_owned(), true),
        (text.replace("olhar", "mexer"), false),
    ] {
        let mut run = Run::panel(item(), &sites(), Some(change.clone()));
        lists_newer_sites(&mut run, "acme.atlassian.net");
        newer_reads_card(&mut run, "r", &newer_issue(&now));
        let answer = asks(&mut run, "w", &format!("{NEWER}editJiraIssue"), &write);
        assert_eq!(answer["behavior"] == "allow", goes, "{now}");
        let why = (!goes).then_some(CHANGED);
        assert_eq!(run.item.error.as_deref(), why, "{now}");
    }
}

#[test]
fn the_bot_proposes_with_the_newer_connectors_tools_too() {
    let mut run = read_run();
    let listed = json!({ "data": { "resources": [{ "cloudId": CLOUD, "url": "https://acme.atlassian.net" }] } });
    run.read(&uses_newer(
        "s",
        "getAccessibleAtlassianResources",
        &json!({}),
    ));
    run.read(&came("s", true, &listed));
    let card = json!({ "cloudId": CLOUD, "issueIdOrKey": "PROJ-12", "contentFormat": "markdown",
        "fields": [{ "key": "description", "value": "## Novo\n\nTexto" }] });
    let page = json!({ "cloudId": CLOUD, "contentId": "967802898", "snapshotToken": "t",
        "body": { "format": "markdown", "value": "Só isso" } });
    for (tool, input) in [("editJiraIssue", card), ("updateConfluenceContent", page)] {
        let answer = asks(&mut run, "p", &format!("{NEWER}{tool}"), &input);
        assert_eq!(answer["message"], PROPOSED, "{tool}");
    }
    let shown: Vec<_> = run
        .item
        .proposals
        .iter()
        .map(|p| (p.kind, p.key.as_str(), p.texts.len()))
        .collect();
    assert_eq!(
        shown,
        [
            (doc::DocKind::Card, "PROJ-12", 2),
            (doc::DocKind::Page, "967802898", 1)
        ]
    );
    assert!(run.item.changes.is_empty());
    let prompt = system_prompt(false);
    assert!(
        prompt.contains(&format!("{NEWER}updateConfluenceContent"))
            && prompt.contains("updateConfluencePage")
    );
}

#[test]
fn sites_found_before_are_read_and_linked_but_a_change_needs_this_runs_own_list() {
    let clouds = BTreeMap::from([
        (CLOUD.to_owned(), "acme.atlassian.net".to_owned()),
        ("not an id\n".to_owned(), "evil.example".to_owned()),
    ]);
    let line = first_message("e o PROJ-12?", &[], "2026-12-22", &clouds);
    assert!(line.contains(CLOUD) && line.contains("https://acme.atlassian.net"));
    assert!(!line.contains("evil.example"));
    assert!(line.contains("Before any change, call getAccessibleAtlassianResources"));
    assert!(system_prompt(true).contains("Before any change, call getAccessibleAtlassianResources"));

    let mut run = Run::new(item()).found_before(&clouds);
    // Read without asking for the sites: what it read is still checked for credentials.
    let one = json!({ "cloudId": CLOUD, "issueIdOrKey": "PROJ-12" });
    let mut data = card("PROJ-12", "Fila com alarme", "Em andamento");
    data["fields"]["description"] = json!("senha: hunter22");
    run.read(&uses("r", "getJiraIssue", &one));
    run.read(&came("r", true, &data));
    assert_eq!(
        run.new_alerts()[0].url,
        "https://acme.atlassian.net/browse/PROJ-12"
    );
    run.read(&says(
        "Veja o [PROJ-12](https://acme.atlassian.net/browse/PROJ-12).",
    ));
    assert!(run.item.answer[0].pieces.iter().any(|p| p.url.is_some()));
    // No change on it until this run's own list has it.
    let answer = asks(&mut run, "c", &old("addCommentToJiraIssue"), &comment("oi"));
    assert!(answer["message"]
        .as_str()
        .is_some_and(|m| m.contains("call getAccessibleAtlassianResources")));
    assert!(run.item.changes.is_empty() && run.sites().is_empty() && run.clouds().next().is_none());
    let listed = json!([{ "id": CLOUD, "url": "https://acme.atlassian.net" }]);
    run.read(&uses("s", "getAccessibleAtlassianResources", &json!({})));
    run.read(&came("s", true, &listed));
    asks(&mut run, "c", &old("addCommentToJiraIssue"), &comment("oi"));
    assert_eq!(
        run.item.changes[0].title, "Fila com alarme",
        "what it read before still names it"
    );
    assert_eq!(
        run.clouds().collect::<Vec<_>>(),
        [(&CLOUD.to_owned(), &"acme.atlassian.net".to_owned())]
    );
}

/// The guide read in the panel, edited, and allowed: what goes to the panel's run.
fn guide_change() -> Change {
    let mut panel = Run::panel(item(), &sites(), None);
    newer_reads(&mut panel, "p", &newer_page(GUIDE, 3, "tok-1"));
    let doc = panel.new_docs().remove(0);
    let mut texts: Vec<String> = doc.blocks.iter().map(|b| b.text.clone()).collect();
    texts[1] = "Outro passo.".into();
    doc::doc_change(&doc, &doc::edit(&doc, &doc.title, &texts).unwrap())
}

fn writes_guide(run: &mut Run) -> Value {
    let write =
        json!({ "cloudId": "acme.atlassian.net", "contentId": "967802898", "body": "FERLO" });
    asks(run, "w", &format!("{NEWER}updateConfluenceContent"), &write)
}

#[test]
fn a_page_is_never_written_over_another_text_than_the_one_you_saw() {
    for (what, read) in [
        ("another version", newer_page(GUIDE, 4, "t")),
        (
            "the same version, another text",
            newer_page(&format!("{GUIDE}<p>Mais</p>"), 3, "t"),
        ),
        (
            "not whole",
            json!({ "data": { "id": "967802898", "title": "Guia",
            "body": { "format": "markdown", "value": "# Guia" },
            "metadata": { "version": { "number": 3 } }, "snapshot": { "token": "t" } } }),
        ),
    ] {
        let mut run = Run::panel(item(), &sites(), Some(guide_change()));
        lists_newer_sites(&mut run, "acme.atlassian.net");
        newer_reads(&mut run, "r", &read);
        assert_eq!(writes_guide(&mut run)["behavior"], "deny", "{what}");
        assert_eq!(run.item.error.as_deref(), Some(CHANGED), "{what}");
        run.read(&ended(true, "OK"));
        assert_eq!(run.item.changes[0].made, Some(false), "{what}");
    }
}

#[test]
fn the_bots_rewrite_keeps_what_its_markdown_left_out() {
    let mut panel = Run::panel(item(), &sites(), None);
    newer_reads(&mut panel, "p", &newer_page(GUIDE, 3, "tok-1"));
    let doc = panel.new_docs().remove(0);
    let rewrite = |md: &str| {
        let input = json!({ "cloudId": CLOUD, "contentId": "967802898", "snapshotToken": "t",
            "body": { "format": "markdown", "value": md } });
        let proposal = doc::proposal("updateConfluenceContent", &input).unwrap();
        doc::edit(&doc, &doc.title, &doc::fitted(&doc, &proposal.texts))
    };
    let made = rewrite("# Guia\n\nPasso novo.\n\nCom @Ana\n\nFim.").unwrap();
    let whole = GUIDE.replace("Primeiro passo.", "Passo novo.") + "<p>Fim.</p>";
    assert_eq!(made.body, Some(json!(whole)));
    // What the panel then sends, once accepted, is the same.
    let shown: Vec<String> = made.blocks.iter().map(|b| b.text.clone()).collect();
    assert_eq!(doc::edit(&doc, &doc.title, &shown).unwrap().body, made.body);
    assert_eq!(
        rewrite("# Guia\n\nPasso novo.\n\nCom o time"),
        Err(doc::Refused::NotEditable)
    );
}

#[test]
fn the_panel_writes_only_to_a_site_its_own_run_listed() {
    let mut seen = Run::panel(item(), &sites(), None);
    panel_reads(&mut seen, "a", "1");
    let doc = seen.new_docs().remove(0);
    let made = doc::edit(&doc, &doc.title, &["Depois".into()]).unwrap();
    let change = doc::doc_change(&doc, &made);
    assert!(doc::send_message(&change).contains("getAccessibleAtlassianResources"));
    let write = json!({ "cloudId": "acme.atlassian.net", "issueIdOrKey": "PROJ-12", "fields": { "description": "FERLO" } });
    // A site of yours from before reads, and is read as you saw it: still no change.
    let mut run = Run::panel(item(), &sites(), Some(change));
    panel_reads(&mut run, "r", "1");
    assert!(run.sites().is_empty());
    let answer = asks(&mut run, "w", &old("editJiraIssue"), &write);
    assert_eq!(answer["behavior"], "deny");
    assert!(answer["message"]
        .as_str()
        .is_some_and(|m| m.contains("getAccessibleAtlassianResources")));
    // Its list without that site: still none.
    let elsewhere = json!([{ "id": "other-cloud", "url": "https://other.atlassian.net" }]);
    run.read(&uses("s", "getAccessibleAtlassianResources", &json!({})));
    run.read(&came("s", true, &elsewhere));
    assert_eq!(
        asks(&mut run, "w", &old("editJiraIssue"), &write)["behavior"],
        "deny"
    );
    lists_sites(&mut run);
    assert_eq!(
        asks(&mut run, "w", &old("editJiraIssue"), &write)["behavior"],
        "allow"
    );
}

#[test]
fn a_change_from_the_panel_goes_by_the_newest_reads_never_past_one_it_could_not_keep() {
    let other = |run: &mut Run, key: &str| {
        let input = json!({ "cloudId": "acme.atlassian.net", "issueIdOrKey": key });
        run.read(&uses(key, "getJiraIssue", &input));
        run.read(&came(key, true, &card(key, "Outro", "Em andamento")));
    };
    // Read again past what the panel shows: that newest read still counts.
    let mut run = Run::panel(item(), &sites(), Some(guide_change()));
    lists_newer_sites(&mut run, "acme.atlassian.net");
    other(&mut run, "PROJ-1");
    other(&mut run, "PROJ-2");
    newer_reads(&mut run, "r", &newer_page(GUIDE, 3, "t"));
    newer_reads(&mut run, "r2", &newer_page(GUIDE, 4, "t"));
    assert_eq!(writes_guide(&mut run)["behavior"], "deny");
    assert_eq!(run.item.error.as_deref(), Some(CHANGED));
    // More cards and pages than it keeps: nothing goes.
    let mut run = Run::panel(item(), &sites(), Some(guide_change()));
    lists_newer_sites(&mut run, "acme.atlassian.net");
    for key in ["PROJ-1", "PROJ-2", "PROJ-3", "PROJ-4"] {
        other(&mut run, key);
    }
    newer_reads(&mut run, "r", &newer_page(GUIDE, 3, "t"));
    assert_eq!(writes_guide(&mut run)["behavior"], "deny");
    // As it should be: it goes.
    let mut run = Run::panel(item(), &sites(), Some(guide_change()));
    lists_newer_sites(&mut run, "acme.atlassian.net");
    newer_reads(&mut run, "r", &newer_page(GUIDE, 3, "t"));
    assert_eq!(writes_guide(&mut run)["behavior"], "allow");
}

#[test]
fn one_connectors_list_of_sites_never_lets_the_others_change_go() {
    // The first connector lists the site; the newer one, on another account, does not.
    let mut run = Run::panel(item(), &sites(), Some(guide_change()));
    lists_sites(&mut run);
    newer_reads(&mut run, "r", &newer_page(GUIDE, 3, "t"));
    let answer = writes_guide(&mut run);
    assert_eq!(answer["behavior"], "deny");
    assert!(answer["message"]
        .as_str()
        .is_some_and(|m| m.contains("getAccessibleAtlassianResources")));
    lists_newer_sites(&mut run, "other.atlassian.net");
    assert_eq!(writes_guide(&mut run)["behavior"], "deny");
    lists_newer_sites(&mut run, "acme.atlassian.net");
    assert_eq!(writes_guide(&mut run)["behavior"], "allow");
}

#[test]
fn a_change_goes_by_where_its_own_connector_says_its_site_is_never_by_the_others_list() {
    let by = |cloud: &str| {
        let mut change = guide_change();
        change.input["cloudId"] = json!(cloud);
        let mut run = Run::panel(item(), &sites(), Some(change));
        // The newer connector has that id on another site and acme by another id;
        // the first one, after it, has that id on acme.
        let newer = json!({ "data": { "resources": [
            { "cloudId": CLOUD, "url": "https://other.atlassian.net" },
            { "cloudId": "11111111-0000-4000-8000-000000000034", "url": "https://acme.atlassian.net" },
        ] } });
        run.read(&uses_newer(
            "s",
            "getAccessibleAtlassianResources",
            &json!({}),
        ));
        run.read(&came("s", true, &newer));
        lists_sites(&mut run);
        newer_reads(&mut run, "r", &newer_page(GUIDE, 3, "t"));
        writes_guide(&mut run)["behavior"].clone()
    };
    assert_eq!(by(CLOUD), "deny");
    assert_eq!(by("11111111-0000-4000-8000-000000000034"), "allow");
    assert_eq!(by("acme.atlassian.net"), "allow");
    assert_eq!(by("other.atlassian.net"), "deny");
}

#[test]
fn an_answer_with_a_heading_a_code_block_and_a_table_reads_as_lines() {
    let sites = BTreeSet::from(["acme.atlassian.net".to_owned()]);
    let lines = read_answer(
        "## Cards da sprint\n\n- **Só os seus:**\n  ```\n  sprint in openSprints()\n    AND assignee = currentUser()\n  ```\n\n| Card | Status |\n|---|:---:|\n| [PROJ-9](https://acme.atlassian.net/browse/PROJ-9) | Em andamento |\n\nFim.",
        &sites,
    );
    let said: Vec<(bool, String, bool, bool)> = lines
        .iter()
        .map(|l| {
            let text: String = l.pieces.iter().map(|p| p.text.as_str()).collect();
            (l.item, text, l.pieces[0].strong, l.pieces[0].code)
        })
        .collect();
    assert_eq!(
        said,
        [
            (false, "Cards da sprint".into(), true, false),
            (true, "Só os seus:".into(), true, false),
            (false, "sprint in openSprints()".into(), false, true),
            (false, "  AND assignee = currentUser()".into(), false, true),
            (false, "Card · Status".into(), true, false),
            (false, "PROJ-9 · Em andamento".into(), false, false),
            (false, "Fim.".into(), false, false),
        ]
    );
    assert_eq!(
        lines[5].pieces[0].url.as_deref(),
        Some("https://acme.atlassian.net/browse/PROJ-9")
    );
    // A fence left open: what follows is code, never lost nor read as links.
    let open = read_answer("```\n[a](https://acme.atlassian.net/x)", &sites);
    assert!(open[0].pieces[0].code && open[0].pieces[0].url.is_none());
}

#[test]
fn a_change_card_never_shows_a_credential_it_read_or_would_write() {
    let seen = read_run().seen;
    let token = format!("ghp_{}", "a1".repeat(18));
    let mut input = comment(&format!("o token é {token}"));
    input["cloudId"] = json!(CLOUD);
    let change = read_change("addCommentToJiraIssue", &input, &seen).unwrap();
    let shown = serde_json::to_string(&alerts::masked_change(change.clone())).unwrap();
    assert!(!shown.contains(&token), "{shown}");
    // What goes to Jira is what was asked.
    assert!(change.input.to_string().contains(&token));
}

#[test]
fn a_table_keeps_a_row_of_dashes_after_its_rule_and_a_run_of_brackets_reads_in_time() {
    let sites = BTreeSet::from(["acme.atlassian.net".to_owned()]);
    let lines = read_answer("| A | B |\n|---|---|\n| - | - |", &sites);
    assert_eq!(lines.len(), 2);
    let started = std::time::Instant::now();
    for mark in ["[", "**", "`"] {
        let _ = read_answer(&format!("a{}", mark.repeat(100_000)), &sites);
    }
    let _ = read_answer(&format!("[a]({}", "(".repeat(100_000)), &sites);
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
}
