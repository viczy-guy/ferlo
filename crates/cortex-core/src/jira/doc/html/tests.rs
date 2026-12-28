//! Everything here is made up, shaped as the newer connector gives it.

use super::*;

fn read(html: &str) -> Vec<Block> {
    blocks(html, &BTreeSet::new()).unwrap_or_else(|| panic!("not read: {html}"))
}

fn texts_of(html: &str) -> Vec<String> {
    read(html).into_iter().map(|b| b.text).collect()
}

/// `html` with the text of its block `at` as `new`.
fn with(html: &str, at: usize, new: &str) -> String {
    let was = texts_of(html);
    let mut texts = was.clone();
    texts[at] = new.into();
    edit(html, &was, &texts, &common(&was, &texts)).unwrap()
}

/// A runbook as Confluence keeps it.
const PAGE: &str = concat!(
    r#"<h2 data-local-id="h1">Contexto</h2>"#,
    r#"<p data-local-id="p1" style="text-align: center">Texto <strong data-local-id="s1">forte</strong> &amp; simples.</p>"#,
    r#"<p data-local-id="p2"></p>"#,
    r#"<figure data-type="media-single" data-layout="center"><img src="x" alt="a &gt; b"/></figure>"#,
    r#"<ol start="3" data-local-id="l1"><li data-local-id="i1"><p data-local-id="p3">Abrir o <code>card</code></p></li><li data-local-id="i2"><p data-local-id="p4">Ler</p><ul><li><p>dentro</p></li></ul></li></ol>"#,
    r#"<div data-type="extension" data-extension-key="toc" data-parameters='{"a":"b > c"}'></div>"#,
    r#"<table data-local-id="t1"><tbody><tr><th data-colwidth="120"><p>Fila</p></th><th data-colwidth="80"><p>Dono</p></th></tr><tr><td data-colwidth="120" data-background="green"><p data-local-id="c1">pix</p></td><td data-colwidth="80"><p data-local-id="c2"><strong>infra</strong></p></td></tr></tbody></table>"#,
    r#"<pre data-breakout="wide"><code class="language-sql">select 1 &lt; 2;</code></pre>"#,
    r#"<p data-local-id="p9">Falar com <span data-type="mention" data-user-id="1">@Ana</span> em <time datetime="2026-12-22">22 dez</time>.</p>"#,
);

#[test]
fn a_page_is_read_block_by_block_and_what_markdown_cannot_say_is_locked() {
    let all: Vec<(String, bool)> = read(PAGE)
        .into_iter()
        .map(|b| (b.text, b.editable))
        .collect();
    let said: Vec<(&str, bool)> = all.iter().map(|(t, e)| (t.as_str(), *e)).collect();
    assert_eq!(
        said,
        [
            ("## Contexto", true),
            ("Texto **forte** & simples.", true),
            ("", true),
            ("[media]", false),
            ("1. Abrir o `card`\n2. Ler\n  - dentro", true),
            ("", false),
            ("| Fila | Dono |\n| --- | --- |\n| pix | **infra** |", true),
            ("```sql\nselect 1 < 2;\n```", true),
            ("Falar com @Ana em 2026-12-22.", false),
        ]
    );
}

#[test]
fn only_the_line_you_changed_is_written_and_the_rest_goes_back_byte_for_byte() {
    for (at, new, was, now) in [
        (0, "## Contexto novo", ">Contexto<", ">Contexto novo<"),
        // Its own place and alignment stay.
        (
            1,
            "Outro *texto*.",
            r#"Texto <strong data-local-id="s1">forte</strong> &amp; simples."#,
            "Outro <em>texto</em>.",
        ),
        (
            2,
            "Agora com texto",
            r#"<p data-local-id="p2"></p>"#,
            r#"<p data-local-id="p2">Agora com texto</p>"#,
        ),
        // One item of a list: the others, their names and its first number stay.
        (
            4,
            "1. Abrir o `card`\n2. Ler tudo\n  - dentro",
            ">Ler<",
            ">Ler tudo<",
        ),
        (
            6,
            "| Fila | Dono |\n| --- | --- |\n| ted | **infra** |",
            ">pix<",
            ">ted<",
        ),
        (7, "```sql\nselect 1 < 3;\n```", "1 &lt; 2", "1 &lt; 3"),
    ] {
        assert_eq!(PAGE.matches(was).count(), 1, "{was}");
        assert_eq!(with(PAGE, at, new), PAGE.replace(was, now), "{new}");
    }
}

#[test]
fn a_block_removed_added_or_split_leaves_its_neighbours_as_they_were() {
    let was = texts_of(PAGE);
    let go = |texts: Vec<String>| edit(PAGE, &was, &texts, &common(&was, &texts)).unwrap();
    let mut texts = was.clone();
    texts.remove(0);
    let gone = r#"<h2 data-local-id="h1">Contexto</h2>"#;
    assert_eq!(go(texts), PAGE.replace(gone, ""));
    let mut texts = was.clone();
    texts.insert(0, "Primeiro".into());
    assert_eq!(go(texts), format!("<p>Primeiro</p>{PAGE}"));
    let mut texts = was.clone();
    texts.push("- fim".into());
    assert_eq!(go(texts), format!("{PAGE}<ul><li><p>fim</p></li></ul>"));
    let mut texts = was.clone();
    texts[0] = "## Contexto\n\nMais um.".into();
    let after = format!("<h2>Contexto</h2><p>Mais um.</p>{}", &PAGE[gone.len()..]);
    assert_eq!(go(texts), after);
    // Nothing changed: the same, every byte.
    assert_eq!(go(was.clone()), PAGE);
}

#[test]
fn a_table_with_a_row_more_keeps_its_columns_widths() {
    let table = "| Fila | Dono |\n| --- | --- |\n| pix | **infra** |\n| ted | ops |";
    let made = with(PAGE, 6, table);
    assert!(made.contains(r#"<td data-colwidth="80"><p>ops</p></td></tr></tbody></table>"#));
    assert_eq!(made.matches(r#"<table data-local-id="t1">"#).count(), 1);
    assert_eq!(texts_of(&made)[6], table);
    // The other rows are as they came, and no name is given twice.
    let end = "</tr></tbody></table>";
    assert!(made.contains(PAGE.split_once(end).unwrap().0));
    assert_eq!(made.matches("data-local-id=\"c1\"").count(), 1);
    // A column less: each row still has its own.
    let less = with(PAGE, 6, "| Fila |\n| --- |\n| pix |");
    assert!(less.contains(r#"<tr><td data-colwidth="120" data-background="green"><p data-local-id="c1">pix</p></td></tr>"#));
    // Words straight in a table, where none go: shown only.
    let odd = "<table>a<tbody>b<tr><td><p>c</p></td></tr></tbody></table>";
    assert!(!read(odd)[0].editable);
}

#[test]
fn a_list_with_an_item_more_or_less_keeps_the_others_as_they_came() {
    let item =
        |n: &str| format!(r#"<li data-local-id="{n}"><p style="text-align: right">{n}</p></li>"#);
    let html = format!(
        "<ol start=\"4\">{}{}{}</ol>",
        item("a"),
        item("b"),
        item("c")
    );
    for (text, now) in [
        (
            "1. a\n2. b\n3. novo\n4. c",
            html.replace(&item("c"), &format!("<li><p>novo</p></li>{}", item("c"))),
        ),
        ("1. a\n2. c", html.replace(&item("b"), "")),
        (
            "1. a\n2. b\n  - dentro\n3. c",
            html.replace(">b</p>", ">b</p><ul><li><p>dentro</p></li></ul>"),
        ),
    ] {
        assert_eq!(with(&html, 0, text), now);
    }
}

#[test]
fn a_smart_link_stays_one_when_the_words_around_it_change() {
    let card = r#"<a href="https://acme.atlassian.net/browse/A-1" data-card-appearance="inline">A-1: Fila</a>"#;
    let html = format!(r#"<p data-local-id="p">Veja {card} hoje.</p>"#);
    let text =
        "Veja [https://acme.atlassian.net/browse/A-1](https://acme.atlassian.net/browse/A-1) hoje.";
    assert_eq!(texts_of(&html), [text]);
    let made = with(&html, 0, &text.replace("hoje", "amanhã"));
    assert_eq!(
        made,
        r#"<p data-local-id="p">Veja <a href="https://acme.atlassian.net/browse/A-1" data-card-appearance="inline">https://acme.atlassian.net/browse/A-1</a> amanhã.</p>"#
    );
}

#[test]
fn what_you_write_goes_as_words_never_as_tags() {
    let made = with(
        "<p>a</p>",
        0,
        "<script>x</script> & [\"q\"](https://acme.atlassian.net/?a=\"><b>)",
    );
    assert_eq!(
        made,
        "<p>&lt;script&gt;x&lt;/script&gt; &amp; <a href=\"https://acme.atlassian.net/?a=&quot;&gt;&lt;b&gt;\">&quot;q&quot;</a></p>"
    );
}

#[test]
fn what_has_more_than_markdown_says_is_shown_and_locked() {
    for (what, html, shown) in [
        (
            "a mention",
            r#"<p>Oi <span data-type="mention">@Ana</span></p>"#,
            "@Ana",
        ),
        (
            "a colour",
            r#"<p>Oi <span style="color: red">urgente</span></p>"#,
            "urgente",
        ),
        ("underline", "<p>Oi <u>isso</u></p>", "isso"),
        ("strike", "<p>Oi <s>isso</s></p>", "isso"),
        (
            "a panel of two",
            r#"<div data-type="panel-info"><p>Um</p><p>Dois</p></div>"#,
            "Dois",
        ),
        (
            "an expand",
            "<details><summary>Mais</summary><p>Dentro</p></details>",
            "Dentro",
        ),
        (
            "a task",
            r#"<ul data-type="task-list"><li data-type="task-item"><input type="checkbox"> Fazer</li></ul>"#,
            "Fazer",
        ),
        (
            "a merged cell",
            r#"<table><tbody><tr><td colspan="2"><p>Oi</p></td></tr></tbody></table>"#,
            "Oi",
        ),
        (
            "two paragraphs in an item",
            "<ul><li><p>Um</p><p>Dois</p></li></ul>",
            "Dois",
        ),
        (
            "a picture in an item",
            r#"<ul><li><p>Um</p><figure><img src="x"/></figure></li></ul>"#,
            "Um",
        ),
        (
            "code in a list",
            "<ul><li><p>Um</p><pre><code>x</code></pre></li></ul>",
            "Um",
        ),
        (
            "a title on a link",
            r#"<p><a href="https://a.example" title="t">Oi</a></p>"#,
            "Oi",
        ),
        ("an entity it does not know", "<p>&copy; Acme</p>", "Acme"),
        ("a tag it does not know", "<x-new><p>Oi</p></x-new>", "Oi"),
        (
            "an emoji of the site's own",
            r#"<p>Oi <span data-type="emoji" data-emoji-text=":acme:">:acme:</span></p>"#,
            ":acme:",
        ),
    ] {
        let all = read(html);
        assert_eq!((all.len(), all[0].editable), (1, false), "{what}");
        assert!(all[0].text.contains(shown), "{what}: {}", all[0].text);
        // Beside one that changes, it goes back as it came.
        let made = with(&format!("{html}<p>a</p>"), 1, "b");
        assert_eq!(made, format!("{html}<p>b</p>"), "{what}");
    }
    // A panel of one paragraph is one the editor writes.
    let panel = r#"<div data-type="panel-info" data-local-id="1"><p>Um</p></div>"#;
    assert_eq!(with(panel, 0, "[info] Dois"), panel.replace("Um", "Dois"));
}

#[test]
fn a_layouts_columns_stay_around_their_blocks() {
    let html = r#"<section data-type="layout-section"><div data-type="column" data-width="50"><p>a</p></div><div data-type="column" data-width="50"><p>b</p><p>c</p></div></section><p>d</p>"#;
    assert_eq!(texts_of(html), ["a", "b", "c", "d"]);
    for (at, was) in ["a", "b", "c", "d"].into_iter().enumerate() {
        let now = html.replace(&format!("<p>{was}</p>"), "<p>novo</p>");
        assert_eq!(with(html, at, "novo"), now, "{was}");
    }
}

#[test]
fn html_that_is_not_whole_or_too_deep_is_not_read_and_never_overflows() {
    let deep = 200_000;
    for html in [
        "<p>Oi",
        "<p>Oi</p><p",
        "<p>Oi</p></p>",
        "<p><strong>Oi</p></strong>",
        "<p>Oi</p><!-- nota -->",
        "<p a=b>Oi</p>",
        "Solto<p>Oi</p>",
        "<strong>Oi</strong>",
        &"<strong>".repeat(deep),
        &format!("<p>{}x{}</p>", "<em>".repeat(deep), "</em>".repeat(deep)),
        &"<p>a</p>".repeat(MAX_HTML / 8 + 1),
    ] {
        assert!(blocks(html, &BTreeSet::new()).is_none(), "{:.40}", html);
    }
    assert_eq!(read("").len(), 0);
}

#[test]
fn a_text_in_many_pieces_is_read_in_time() {
    let started = std::time::Instant::now();
    let html = format!("<p>{}</p>", "a<b></b>".repeat(200_000));
    assert_eq!(read(&html).len(), 1);
    assert!(started.elapsed() < std::time::Duration::from_secs(30));
}

#[test]
fn words_that_look_like_markdown_are_words_and_change_as_any() {
    for (said, text) in [
        ("2 * 3 * 4", "2 \\* 3 \\* 4"),
        ("a **forte** b", "a \\*\\*forte\\*\\* b"),
        ("[a](https://a.example)", "\\[a](https://a.example)"),
        ("1. Um", "1\\. Um"),
        ("- Um", "\\- Um"),
        ("# Um", "\\# Um"),
        ("---", "\\---"),
        ("[info] Um", "\\[info] Um"),
        // Nothing to escape: as it is.
        (
            "*.acme.example, C:\\Users e a [b]",
            "*.acme.example, C:\\Users e a [b]",
        ),
        ("#1 e 10 de 20", "#1 e 10 de 20"),
    ] {
        let html = format!("<p data-local-id=\"1\">{said}</p>");
        let all = read(&html);
        assert_eq!((all[0].text.as_str(), all[0].editable), (text, true));
        assert_eq!(
            with(&html, 0, &format!("{text} fim")),
            format!("<p data-local-id=\"1\">{said} fim</p>")
        );
    }
    let emoji = r#"<h2><span data-type="emoji" data-emoji-text="🔍">🔍</span> Início</h2>"#;
    assert_eq!(with(emoji, 0, "## 🔍 Fim"), "<h2>🔍 Fim</h2>");
    // A line's end in Jira's text is one.
    assert_eq!(texts_of("<p>Objetivo:\nMapear</p>"), ["Objetivo:\nMapear"]);
}

/// The rewrite the JiraBot makes of the page, read by it as Markdown.
fn rewrite(html: &str, md: &str) -> (Vec<String>, bool) {
    let was = read(html);
    let texts = fit(html, &was, super::super::md_blocks(md));
    let before: Vec<String> = was.iter().map(|b| b.text.clone()).collect();
    let kept = common(&before, &texts);
    let whole = (0..was.len()).all(|i| was[i].editable || kept.iter().any(|(a, _)| *a == i));
    (texts, whole)
}

#[test]
fn a_rewrite_in_markdown_keeps_what_markdown_leaves_out() {
    // As the connector's Markdown has it: no picture, no macro, no date.
    let md = "## Contexto\n\nTexto **novo**.\n\n1. Abrir o `card`\n2. Ler\n   - dentro\n\n| Fila | Dono |\n| --- | --- |\n| pix | **infra** |\n\n```sql\nselect 1 < 2;\n```\n\nFalar com @Ana em .\n\nNo fim.";
    let (texts, whole) = rewrite(PAGE, md);
    assert!(whole, "{texts:#?}");
    let was = texts_of(PAGE);
    let made = edit(PAGE, &was, &texts, &common(&was, &texts)).unwrap();
    assert!(made.contains("Texto <strong>novo</strong>.") && made.ends_with("<p>No fim.</p>"));
    for kept in ["<figure", "data-extension-key=\"toc\"", "<time datetime"] {
        assert!(made.contains(kept), "{kept}");
    }
    // Other words where there was a mention: refused, never lost.
    let (_, whole) = rewrite(
        PAGE,
        &md.replace("Falar com @Ana em .", "Falar com o time."),
    );
    assert!(!whole);
}

#[test]
fn a_rewrite_keeps_the_panels_the_empty_lines_and_the_codes_language() {
    let html = r#"<div data-type="panel-note"><p>Leia antes.</p></div><p></p><p>Um.</p><pre><code class="language-plaintext">a</code></pre><p></p><p>Dois.</p>"#;
    let go = |md: &str| {
        let was = texts_of(html);
        let (texts, whole) = rewrite(html, md);
        assert!(whole);
        edit(html, &was, &texts, &common(&was, &texts)).unwrap()
    };
    let md = "Leia antes.\n\nUm.\n\n```text\na\n```\n\nDois.";
    assert_eq!(go(md), html);
    assert_eq!(go(&md.replace("Um", "Outro")), html.replace("Um", "Outro"));
    assert_eq!(
        go(&md.replace("antes", "tudo")),
        html.replace("antes", "tudo")
    );
    assert_eq!(
        go(&format!("Antes de tudo.\n\n{md}")),
        format!("<p>Antes de tudo.</p>{html}")
    );
}

#[test]
fn a_rewrite_never_loses_what_the_robot_was_not_given() {
    let panel = r#"<div data-type="panel-note"><h2>Objetivo do manual</h2><p>Mostrar cada passo.</p></div>"#;
    let html = format!("<p>Um.</p>{panel}<h2>🔍 Início</h2><p>Dois.</p>");
    let go = |md: &str| {
        let was = texts_of(&html);
        let (texts, whole) = rewrite(&html, md);
        whole.then(|| edit(&html, &was, &texts, &common(&was, &texts)).unwrap())
    };
    // The panel and the emoji are not in the Markdown it reads.
    let new = go("Um.\n\n##  Início\n\nTrês.");
    assert_eq!(new, Some(html.replace("Dois", "Três")));
    // There, and its words changed: refused, never two of it nor none.
    let changed = "Um.\n\n## Objetivo do manual\n\nMostrar tudo.\n\n## Início\n\nDois.";
    assert_eq!(go(changed), None);
}

#[test]
fn a_nodes_names_say_nothing_of_what_you_saw() {
    assert_eq!(
        without_ids(r#"<p data-local-id="1" class="x">a</p><p data-local-id="2">b</p>"#),
        r#"<p class="x">a</p><p>b</p>"#
    );
    assert_eq!(without_ids("<p data-local-id=\"1"), "<p data-local-id=\"1");
}

#[test]
fn what_has_nothing_to_show_still_locks_its_paragraph() {
    for html in [
        r#"<p>Antes <img src="e.png" alt="Erro"> depois</p>"#,
        "<p>Antes <u></u> depois</p>",
        r#"<p><img src="e.png"></p>"#,
        "<pre><code><br></code></pre>",
        "<pre><span></span></pre>",
    ] {
        assert!(!read(html)[0].editable, "{html}");
    }
}

#[test]
fn an_id_is_dropped_only_from_a_tag() {
    let html = r#"<p data-local-id="a">x data-local-id="b"</p>"#;
    assert_eq!(without_ids(html), r#"<p>x data-local-id="b"</p>"#);
    let macros = r#"<div data-parameters='é data-local-id="a"' data-local-id="b"></div>"#;
    assert_eq!(
        without_ids(macros),
        r#"<div data-parameters='é data-local-id="a"'></div>"#
    );
}

#[test]
fn of_two_same_texts_which_one_went_is_never_guessed() {
    let html = r#"<p style="text-align: center">Aviso</p><p style="text-align: right">Aviso</p>"#;
    let was = texts_of(html);
    let less = vec!["Aviso".to_owned()];
    assert!(edit(html, &was, &less, &common(&was, &less)).is_err());
    // One more somewhere else does not make it clear.
    let end = format!("{html}<p>Fim</p>");
    let was_end = texts_of(&end);
    let moved = ["Aviso", "Fim", "Novo"].map(str::to_owned);
    assert!(edit(&end, &was_end, &moved, &common(&was_end, &moved)).is_err());
    // Emptied in the panel, each is in its place.
    let gone = ["", "Aviso", "Fim"].map(str::to_owned);
    let made = edit(&end, &was_end, &gone, &common(&was_end, &gone)).unwrap();
    assert!(made.contains("right") && !made.contains("center"));
    let twin = "<p>Aviso</p><p>Aviso</p>";
    assert_eq!(
        edit(twin, &was, &less, &common(&was, &less)).unwrap(),
        "<p>Aviso</p>"
    );
}

#[test]
fn a_hostile_line_is_read_in_time() {
    let and = format!("<p>{}</p>", "&".repeat(2_000_000));
    assert!(!read(&and)[0].editable);
    let link = |long: usize, text: &str| {
        let to = "a".repeat(long);
        format!("<p><a href=\"https://example.test/{to}\">{text}</a></p>")
    };
    for html in [
        link(100_000, &"<b>x</b>y".repeat(10_000)),
        link(2_000, &"x\n".repeat(1_000_000)),
        format!(
            "<blockquote>{}</blockquote>",
            link(2_000, &"x\n".repeat(1_000)).repeat(1_000)
        ),
        format!(
            "<p>{}{}{}</p>",
            "<b>".repeat(50),
            "x\n".repeat(1_000_000),
            "</b>".repeat(50)
        ),
    ] {
        assert!(blocks(&html, &BTreeSet::new()).is_none());
    }
    // A link of the usual size, in a long text, is.
    assert!(read(&link(200, &"x\n".repeat(1_000)).repeat(100)).len() == 100);
}

#[test]
fn a_table_with_a_row_more_keeps_its_parts() {
    let head = "<table><thead><tr><th><p>Nome</p></th></tr></thead><tbody class=\"t\">";
    let html = format!("{head}<tr><td><p>A</p></td></tr></tbody></table>");
    let row = |n: &str| format!("<tr><td><p>{n}</p></td></tr>");
    for (text, rows) in [
        ("| Nome |\n| --- |\n| A |\n| B |", row("A") + &row("B")),
        ("| Nome |\n| --- |\n| B |\n| A |", row("B") + &row("A")),
    ] {
        assert_eq!(
            with(&html, 0, text),
            format!("{head}{rows}</tbody></table>")
        );
    }
}
