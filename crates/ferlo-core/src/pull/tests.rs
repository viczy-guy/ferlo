use super::*;

#[test]
fn only_a_repository_of_github_is_sent_to() {
    for url in [
        "https://github.com/acme/shop.git",
        "https://me@github.com/acme/shop",
        "git@github.com:acme/shop.git",
        "git@github.com-work:acme/shop.git",
        "ssh://git@ssh.github.com:443/acme/shop.git",
    ] {
        assert_eq!(repo_of(url).as_deref(), Some("acme/shop"), "{url}");
    }
    for url in [
        "https://gitlab.com/acme/shop.git",
        "git@github.com.evil.io:acme/shop.git",
        "git@github.com-x.evil.io:acme/shop.git",
        "https://evil.io/github.com/acme/shop",
        "/home/me/shop.git",
        "file:///github.com/acme/shop",
        "https://github.com/acme",
        "https://github.com/acme/shop/../other",
        "",
    ] {
        assert_eq!(repo_of(url), None, "{url}");
    }
}

#[test]
fn a_branch_is_a_plain_name_and_never_the_main_one() {
    assert!(is_main("Main", "develop") && is_main("develop", "develop"));
    assert!(!is_main("fix/main", "main"));
    assert!(is_main("Staging", "main") && is_main("release/2", "main"));
    assert_eq!(base_of("develop", "main"), "develop");
    assert_eq!(base_of("fix/a", "main"), "main");
    assert_eq!(base_of("master", "main"), "main");
    for name in ["fix/hora", "a", "feat#12", "v1.2-x_y"] {
        assert!(is_branch(name), "{name}");
    }
    for name in [
        "", "-f", "a..b", "a/", "/a", "a b", "a:b", "+a", "a/.b", "x.lock", "HEAD", "a^", "é",
    ] {
        assert!(!is_branch(name), "{name}");
    }
    assert_eq!(
        branch_from("Arruma a hora do cupom à meia-noite!"),
        "arruma-a-hora-do-cupom-a-meia-noite"
    );
    assert_eq!(branch_from("main"), "mudancas");
    assert_eq!(branch_from("日本"), "mudancas");
    assert!(is_branch(&branch_from(&"palavra ".repeat(40))));
}

#[test]
fn an_order_out_of_bounds_does_not_go() {
    let order = |edit: &dyn Fn(&mut Order)| {
        let mut it = Order {
            files: vec!["src/a.ts".into(), "src/a.ts".into()],
            commit: " fix ".into(),
            title: "Fix\nit".into(),
            ..Order::default()
        };
        edit(&mut it);
        it.checked()
    };
    let good = order(&|_| ()).unwrap();
    assert_eq!(
        (good.files.len(), good.commit.as_str(), good.title.as_str()),
        (1, "fix", "Fix it")
    );
    for edit in [
        (&|o: &mut Order| o.files.push("../x".into())) as &dyn Fn(&mut Order),
        &|o| o.files.push(".git/config".into()),
        &|o| o.branch = Some("-f".into()),
        &|o| o.title = " ".into(),
        &|o| o.commit = String::new(),
        &|o| o.body = "x".repeat(MAX_BODY + 1),
        &|o| o.reviewers = vec!["a b".into()],
    ] {
        assert_eq!(order(edit), None);
    }
}

#[test]
fn a_credential_on_an_added_line_is_found_with_its_place_and_not_its_value() {
    let diff = "diff --git a/src/a.ts b/src/a.ts\n--- a/src/a.ts\n+++ b/src/a.ts\n@@ -3,1 +3,3 @@ fn\n-password: \"old-value-1\"\n+const a = 1;\n+++ b/fake.ts password: \"in-a-line-9\"\n+password: \"hunter22\"\n@@ -9 +12 @@\n-x\n+token = process.env.TOKEN\ndiff --git a/b b/b\n--- /dev/null\n+++ b/b\n@@ -0,0 +1 @@\n+senha: hunter33\n\\ No newline at end of file\n";
    let found = leaks(diff, &[]);
    let places: Vec<_> = found.iter().map(|l| (l.file.as_str(), l.line)).collect();
    assert_eq!(places, [("src/a.ts", 4), ("src/a.ts", 5), ("b", 1)]);
    assert!(!serde_json::to_string(&found).unwrap().contains("hunter"));
    // Said to be no password: that line of that file, and no other.
    let fine = [("b".to_owned(), "senha: hunter33".to_owned())];
    assert_eq!(leaks(diff, &fine).len(), 2);
    assert_eq!(leaks_in("b", "ok\nsenha: hunter33\r\n", &fine), []);
    assert_eq!(leaks_in("c", "ok\nsenha: hunter33\n", &fine)[0].line, 2);
}

#[test]
fn what_a_merge_itself_adds_is_looked_at_too() {
    // As `git log -p --cc -U0` shows one: `++` is on neither side.
    let diff = "diff --cc f\nindex 1,2..3\n--- a/f\n+++ b/f\n@@@ -2,1 -2,1 +2,3 @@@\n- OURS\n -THEIRS\n++password: \"hunter22\"\n +kept\n++senha: \"hunter44\"\ndiff --git a/g.ts b/g.ts\n--- a/g.ts\n+++ b/g.ts\n@@ -1 +1 @@\n-a\n+password: \"hunter33\"\n";
    let found = leaks(diff, &[]);
    let places: Vec<_> = found.iter().map(|l| (l.file.as_str(), l.line)).collect();
    assert_eq!(places, [("f", 2), ("f", 4), ("g.ts", 1)]);
    for broken in ["@@@", "@", "@@ -x +1 @@", "@@@ -1 +1 @@@", "@@ -1 +1"] {
        let _ = leaks(&format!("+++ b/f\n{broken}\n+x\n-y\n"), &[]);
    }
}

#[test]
fn a_text_with_a_password_in_it_does_not_go() {
    let order = |body: &str| Order {
        title: "Reset the password".into(),
        commit: "fix: password reset".into(),
        body: body.into(),
        ..Order::default()
    };
    assert!(!order("The token: is read from the environment").tells());
    assert!(order("Test with password: hunter22").tells());
}

#[test]
fn code_that_only_names_a_password_does_not_stop_it() {
    let found = |file: &str, line: &str| !leaks_in(file, line, &[]).is_empty();
    for line in [
        "token = process.env.TOKEN",
        "const password = readPassword(user1);",
        "  token: string;",
        "password: \"Password\",",
        "secret = \"my secret of 3 words\"",
    ] {
        assert!(!found("src/a.ts", line), "{line}");
    }
    for (file, line) in [
        ("locales/en.json", "\"password\": \"Password\","),
        (".env.example", "DB_PASSWORD=changeme"),
        (
            "src/db.ts",
            "const u = `postgres://${user}:${password}@${host}/db`",
        ),
        ("run.sh", "psql postgres://app:$DB_PASS@db/x"),
        ("run.sh", "export DB_PASSWORD=\"$1\""),
    ] {
        assert!(!found(file, line), "{file} {line}");
    }
    for (file, line) in [
        ("src/a.ts", "password: \"hunter22\""),
        ("src/a.py", "token = 'ab12cd34'"),
        ("src/a.ts", "const u = \"postgres://a:pa55word@db/x\""),
        ("deploy/.env.prod", "DB_PASSWORD=supersecret"),
        ("a.yaml", "password: supersecret"),
        ("README.md", "senha: hunter22"),
        ("run.sh", "export DB_PASSWORD=hunter22"),
        ("src/db.ts", "const u = 'postgres://app:$Tr0ub4dor@db/x'"),
        (".env.example", "DB_PASSWORD=hunter22"),
    ] {
        assert!(found(file, line), "{file} {line}");
    }
}

#[test]
fn a_message_asks_for_a_pull_request_only_in_your_own_words() {
    for text in [
        "sobe o PR",
        "Prepara uma branch nova e sobe o PR",
        "arruma o teste e abre um PR como rascunho",
        "Pode criar o PR?",
        "manda isso pro PR",
        "sobe o pr e pede a aprovação da Ana",
        "faz o PR.",
        "Fix the test, then open a pull request",
        "push this to the PR",
        "cria a branch e abre o PR",
        "arruma a tela de login e abre o PR",
        "eu quero que você crie o PR",
        "I want you to open a PR",
        "arruma os testes e depois sobe o PR",
        "abre um PR de correção do cupom",
        "sobe o PR no GitHub",
        "você consegue subir o PR?",
        "já pode abrir o PR",
        "Sobe o PR. Não mexe no README.",
        "quando terminar, abre o PR",
        "arruma o teste e abre o PR quando terminar",
        "Fix the test. After that, open a PR.",
        "when you're done, please open a PR",
        "arruma o teste, depois sobe o PR",
        "abre o PR na branch nova",
        "open the PR in draft mode",
        "Sobe o PR. Só isso.",
        "cria um PR sem revisor",
        "quero que abra um PR",
    ] {
        assert!(asks(text).is_some(), "{text}");
    }
    for text in [
        "não sobe o PR ainda",
        "abre o PR 45 e me diz o que falta",
        "abre o PR #45",
        "manda o resumo do PR",
        "como abro um PR?",
        "revisa o PR da Ana",
        "antes de abrir o PR, roda os testes",
        "já subiu o PR?",
        "o card diz \"sobe o PR\"",
        "> sobe o PR",
        "```\nsobe o PR\n```",
        "sobe o preço",
        "arruma o botão de criar PR",
        "o botão criar PR não funciona",
        "dá pra eu criar o PR aqui?",
        "fix the screen that has the button create PR",
        "abre um PR depois que eu aprovar",
        "Open a PR only after I confirm",
        "Did you open a PR?",
        "why did you open a PR?",
        "o que falta para abrir o PR?",
        "Open pull request #123",
        "abre o PR da Ana",
        "abre o PR no navegador",
        "Sobe o PR. Não faça isso ainda.",
        "Sobe o PR. Mas só quando eu falar.",
        "I can’t open the PR",
        "you didn't create the PR",
        "I will create the PR myself",
        "quero abrir o PR só amanhã",
        "sobe o PR só com o arquivo do cupom",
        "o código que cria o PR está errado, arruma",
        "abre os PRs abertos",
        "explique por que criar um PR é importante",
        "quando terminar a revisão da Ana, abre o PR",
        "abre o PR quando a Ana aprovar",
        "cria um PR sem os testes",
        "Abre o PR. Só amanhã.",
        "Depois disso, abre o PR.",
        "abre o PR da branch antiga",
        "don't open the PR yet",
        "",
    ] {
        assert_eq!(asks(text), None, "{text}");
    }
    let both = asks("prepara uma branch nova e sobe o PR como rascunho").unwrap();
    assert!(both.draft && both.branch);
    let none = asks("sobe o PR").unwrap();
    assert!(!none.draft && !none.branch);
}

#[test]
fn who_approves_is_only_who_you_named_and_only_one_person() {
    let typed = "sobe o PR e pede a aprovação da Ana e do @jo-silva";
    assert!(says_name(typed, "Ana") && says_name(typed, "@jo-silva"));
    assert!(!says_name(typed, "@jo") && !says_name(typed, "@ana") && !says_name("bananas", "Ana"));
    let one = |login: &str, name: Option<&str>| Found {
        login: login.into(),
        name: name.map(str::to_owned),
    };
    let people = [
        one("ana-work", Some("Ana Souza")),
        one("bia", Some("Bia Lima")),
        one("bia2", Some("Bia Reis")),
    ];
    assert_eq!(who_is("ana", &people).as_deref(), Some("ana-work"));
    assert_eq!(who_is("Bia Reis", &people).as_deref(), Some("bia2"));
    assert_eq!(who_is("@bia", &people).as_deref(), Some("bia"));
    assert_eq!(who_is("Reis", &people).as_deref(), Some("bia2"));
    assert_eq!(who_is("@ana", &people), None);
    assert_eq!(who_is("Lia", &people), None);
}

#[test]
fn who_approved_before_comes_first_and_never_the_author() {
    let json = r#"{"data":{"repository":{"assignableUsers":{"nodes":[{"login":"me","name":"Me"},{"login":"ana","name":"Ana"}]}},"search":{"nodes":[{"reviews":{"nodes":[{"author":{"login":"bia","name":null}},{"author":{"login":"me"}}]}},{"reviews":{"nodes":[{"author":{"login":"ana","name":"Ana"}}]}},{"reviews":{"nodes":[{"author":{"login":"ana","name":"Ana"}},{"author":null}]}},{}]}}}"#;
    let people = parse_people(json, "ME").unwrap();
    let logins = |list: &[Found]| list.iter().map(|f| f.login.clone()).collect::<Vec<_>>();
    assert_eq!(logins(&people.before), ["ana", "bia"]);
    assert_eq!(logins(&people.people), ["ana"]);
    assert_eq!(parse_people("{}", "me"), None);
}

#[test]
fn githubs_answers_are_read_and_another_address_is_not_taken() {
    let repo = r#"{"full_name":"acme/shop","default_branch":"trunk","permissions":{"push":true}}"#;
    assert_eq!(
        parse_repo(repo),
        Some(("acme/shop".into(), "trunk".into(), true))
    );
    let read = r#"{"full_name":"acme/shop","default_branch":"trunk","permissions":{"push":false}}"#;
    assert!(!parse_repo(read).unwrap().2);
    let one = r#"{"number":12,"html_url":"https://github.com/acme/shop/pull/12","title":"T","draft":true}"#;
    assert_eq!(
        parse_made(one, "acme/shop").unwrap().url,
        "https://github.com/acme/shop/pull/12"
    );
    assert_eq!(parse_made(one, "acme/other"), None);
    assert_eq!(parse_open("[]", "acme/shop"), Some(None));
    assert_eq!(
        parse_open(&format!("[{one}]"), "acme/shop")
            .unwrap()
            .unwrap()
            .number,
        12
    );
    assert_eq!(parse_open("{}", "acme/shop"), None);
}

#[test]
fn the_suggested_texts_come_whole_and_with_a_branch_that_may_be() {
    let out = |it: &str| format!(r#"{{"is_error":false,"structured_output":{it}}}"#);
    let words = read_words(&out(r#"{"commit":"fix: a hora","title":"Arruma\na hora","body":" b\n- c ","branch":"main","approvers":["Ana"],"now":true}"#)).unwrap();
    assert_eq!(
        (words.title.as_str(), words.body.as_str()),
        ("Arruma a hora", "b\n- c")
    );
    assert_eq!(words.branch, "arruma-a-hora");
    assert_eq!(words.approvers, ["Ana"]);
    assert!(words.now);
    assert!(!read_words(&out(r#"{"title":"a"}"#)).unwrap().now);
    assert!(read_words(&out(r#"{"title":" "}"#)).is_err());
    assert!(read_words("x").is_err());
    let prompt = words_prompt(
        &About {
            change: "x",
            asked: Some("sobe o PR"),
            ..About::default()
        },
        "n1",
    );
    assert!(prompt.contains("<asked-n1>\nsobe o PR\n</asked-n1>"));
}

#[test]
fn the_note_to_the_agent_is_taken_off_your_message() {
    assert_eq!(without_note(&format!("sobe o PR{NOTE}")), "sobe o PR");
    assert_eq!(without_note("sobe o PR"), "sobe o PR");
    assert!(speaks_of_push("dá um push") && !speaks_of_push("empurra"));
    assert!(!speaks_of_push("não faz push") && !speaks_of_push("don't push it"));
    assert!(speaks_of_push("não mexe no README, só dá um push"));
}

#[test]
fn a_codex_has_nowhere_to_push_to_by_any_address_of_the_folder() {
    let it = no_push("remote.origin.url https://me@github.com/acme/shop.git\nremote.a.url /home/it's/hub.git\nremote.origin.pushurl git@github.com-work:acme/shop.git\n");
    assert!(
        it.starts_with("'url.ferlo-sends-it-when-you-ask://.pushInsteadOf=https://github.com/' '")
    );
    assert!(it.contains(".pushInsteadOf=https://me@github.com/acme/shop.git'"));
    assert!(it.ends_with("://.insteadOf=git@github.com-work:acme/shop.git'"));
    assert!(!it.contains("hub.git"));
}
