use super::*;
use std::process::{Command, Stdio};

/// A repository with its "GitHub" beside it, gone when the test ends.
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Scratch {
    fn new(name: &str) -> Self {
        let top = std::env::temp_dir().join(format!("ferlo-pull-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        std::fs::create_dir_all(top.join("hub/acme")).unwrap();
        std::fs::create_dir_all(top.join("shop/web")).unwrap();
        let it = Self(top);
        it.git(&["init", "-q", "--bare", "../hub/acme/shop.git"]);
        it.git(&["init", "-q", "-b", "main"]);
        // GitHub's address leads to the one beside it: nothing leaves this computer.
        let hub = format!("url.{}/.insteadOf", it.0.join("hub").display());
        for (key, value) in [
            ("user.name", "t"),
            ("user.email", "t@t"),
            ("commit.gpgsign", "false"),
            ("core.hooksPath", ".git/hooks"),
            (&hub, "https://github.com/"),
        ] {
            it.git(&["config", key, value]);
        }
        it.git(&[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/shop.git",
        ]);
        it.put("web/cart.ts", "one\ntwo\n")
            .put("web/old.ts", "x\n")
            .put("mine.txt", "1\n");
        it.git(&["add", "."]);
        it.git(&["commit", "-qm", "first"]);
        it.git(&["push", "-q", "origin", "main"]);
        it
    }
    fn shop(&self) -> PathBuf {
        self.0.join("shop")
    }
    fn put(&self, path: &str, text: &str) -> &Self {
        std::fs::write(self.shop().join(path), text).unwrap();
        self
    }
    fn try_git(&self, folder: &Path, args: &[&str], stdin: &[u8]) -> (bool, String) {
        let mut child = Command::new(crate::project::find_git().unwrap())
            .arg("--literal-pathspecs")
            .args(args)
            .current_dir(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // One that does not read it may be gone by now.
        let _ = child.stdin.take().unwrap().write_all(stdin);
        let out = child.wait_with_output().unwrap();
        let said = [out.stdout, out.stderr].concat();
        let said = String::from_utf8_lossy(&said).into_owned();
        (out.status.success(), said)
    }
    fn git(&self, args: &[&str]) -> String {
        let (ok, said) = self.try_git(&self.shop(), args, b"");
        assert!(ok, "{args:?}: {said}");
        said.trim_end().to_owned()
    }
    fn job(&self, within: &str, files: &[&str], branch: Option<&str>) -> Result<Job, String> {
        let mut job = Job::new(Agent::Claude, "c1", &self.shop().join(within), false);
        let ready = Ready {
            hub: Hub {
                login: "me".into(),
                repo: "acme/shop".into(),
                base: "main".into(),
                remote: "origin".into(),
                known: vec![self.git(&["rev-parse", "origin/main"])],
            },
            branch: self.git(&["branch", "--show-current"]),
            open: None,
            ahead: 0,
            head: self.git(&["rev-parse", "HEAD"]),
        };
        let order = Order {
            files: files.iter().map(|f| (*f).to_owned()).collect(),
            branch: branch.map(str::to_owned),
            commit: "fix: cart".into(),
            title: "Fix the cart".into(),
            ..Order::default()
        };
        job.set(order.checked().unwrap(), &ready)?;
        // Nothing leaves this computer: its "GitHub" is the one beside it.
        job.url = self.0.join("hub/acme/shop.git").display().to_string();
        Ok(job)
    }
    /// Every step before the pull request itself, as `go` does them.
    fn through(&self, job: &mut Job) -> Result<(), Failed> {
        while let Some(at) = job.view.steps.iter().position(|s| s.mark == Mark::Wait) {
            let what = job.view.steps[at].what;
            if what == What::Pull {
                break;
            }
            let git = Git::of(&job.folder).unwrap();
            let run = |args: &[&str], stdin: &[u8]| {
                let (ok, said) = self.try_git(&git.folder, args, stdin);
                ok.then(|| said.clone()).ok_or(Failed::said(STEP, &said))
            };
            in_git(job, &git, what, &run)?;
            job.view.steps[at].mark = Mark::Done;
        }
        Ok(())
    }
    fn on_hub(&self, branch: &str) -> String {
        self.git(&["ls-remote", "origin", &format!("refs/heads/{branch}")])
    }
}

#[test]
fn only_the_chosen_files_go_in_a_new_branch_and_the_rest_stays_as_it_was() {
    let it = Scratch::new("chosen");
    it.put("web/cart.ts", "one\nthree\n")
        .put("web/new [1].ts", "new\n")
        .put("web/other.ts", "not this\n")
        .put("mine.txt", "2\n");
    std::fs::remove_file(it.shop().join("web/old.ts")).unwrap();
    it.git(&["add", "mine.txt"]);
    let files = ["cart.ts", "new [1].ts", "old.ts"];
    let mut job = it.job("web", &files, Some("fix/cart")).unwrap();
    it.through(&mut job).unwrap();
    assert_eq!(it.git(&["branch", "--show-current"]), "fix/cart");
    let went = it.git(&["show", "--name-only", "--format=%s", "HEAD"]);
    assert_eq!(went, "fix: cart\n\nweb/cart.ts\nweb/new [1].ts\nweb/old.ts");
    // What was ready for a commit of yours still is; the one not chosen, untouched.
    assert_eq!(
        it.git(&["status", "--short"]),
        "M  mine.txt\n?? web/other.ts"
    );
    let head = it.git(&["rev-parse", "HEAD"]);
    assert!(it.on_hub("fix/cart").starts_with(&head));
    assert_eq!(it.git(&["rev-parse", "origin/fix/cart"]), head);
    assert!(!it.on_hub("main").starts_with(&head));
}

#[test]
fn nothing_goes_to_the_main_branch() {
    let it = Scratch::new("main");
    it.put("web/cart.ts", "one\n");
    assert_eq!(it.job("", &["web/cart.ts"], None).unwrap_err(), MAIN);
    assert_eq!(
        it.job("", &["web/cart.ts"], Some("Master")).unwrap_err(),
        MAIN
    );
}

#[test]
fn a_password_stops_it_before_the_commit_until_you_say_it_is_none() {
    let it = Scratch::new("leak");
    it.put("web/cart.ts", "one\npassword: \"hunter22\"\n");
    let mut job = it.job("web", &["cart.ts"], Some("fix/cart")).unwrap();
    assert_eq!(it.through(&mut job).unwrap_err().code, LEAK);
    let leak = job.view.leak.take().unwrap();
    assert_eq!((leak.file.as_str(), leak.line), ("cart.ts", 2));
    assert_eq!(it.git(&["branch", "--show-current"]), "main");
    job.fine.push(("web/cart.ts".into(), leak.text));
    it.through(&mut job).unwrap();
    assert!(!it.on_hub("fix/cart").is_empty());
}

#[test]
fn a_password_in_a_commit_of_before_does_not_leave_either() {
    let it = Scratch::new("before");
    it.git(&["switch", "-qc", "fix/cart"]);
    it.put("mine.txt", "senha: hunter33\n");
    it.git(&["commit", "-qam", "wip"]);
    it.put("web/cart.ts", "one\n");
    let mut job = it.job("web", &["cart.ts"], None).unwrap();
    assert_eq!(it.through(&mut job).unwrap_err().code, LEAK);
    let leak = job.view.leak.take().unwrap();
    // Outside the conversation's folder: nothing there opens it.
    assert_eq!((leak.file.as_str(), leak.outside), ("mine.txt", true));
    assert_eq!(it.on_hub("fix/cart"), "");
    job.fine.push((leak.top, leak.text));
    it.through(&mut job).unwrap();
    assert!(!it.on_hub("fix/cart").is_empty());
}

#[test]
fn what_a_merge_or_a_hidden_file_or_a_message_says_is_looked_at_before_it_leaves() {
    let stops = |name: &str, code: &str, file: &str, make: &dyn Fn(&Scratch)| {
        let it = Scratch::new(name);
        it.git(&["switch", "-qc", "fix/cart"]);
        make(&it);
        it.put("web/old.ts", "y\n");
        let mut job = it.job("", &["web/old.ts"], None).unwrap();
        assert_eq!(it.through(&mut job).unwrap_err().code, code, "{name}");
        assert_eq!(job.view.leak.map_or(String::new(), |l| l.file), file);
        assert_eq!(it.on_hub("fix/cart"), "", "{name}");
    };
    stops("merge", LEAK, "web/cart.ts", &|it| {
        it.git(&["switch", "-qc", "side"]);
        it.put("web/cart.ts", "one\ntheirs\n");
        it.git(&["commit", "-qam", "theirs"]);
        it.git(&["switch", "-q", "fix/cart"]);
        it.put("web/cart.ts", "one\nours\n");
        it.git(&["commit", "-qam", "ours"]);
        let _ = it.try_git(&it.shop(), &["merge", "-q", "side"], b"");
        it.put("web/cart.ts", "one\npassword: \"hunter22\"\n");
        it.git(&["commit", "-qam", "both"]);
    });
    stops("hidden", LEAK, "keys.dat", &|it| {
        it.put(".gitattributes", "*.dat -diff\n");
        it.put("keys.dat", "a\npassword: \"hunter22\"\n");
        it.put("pic.dat", "\0password: \"hunter22\"\n");
        it.git(&["add", "."]);
        it.git(&["commit", "-qm", "keys"]);
    });
    stops("hidden-merge", LEAK, "keys.dat", &|it| {
        it.put(".gitattributes", "*.dat -diff\n");
        it.put("keys.dat", "a\n");
        it.git(&["add", "."]);
        it.git(&["commit", "-qm", "keys"]);
        it.git(&["switch", "-qc", "side"]);
        it.put("keys.dat", "theirs\n");
        it.git(&["commit", "-qam", "theirs"]);
        it.git(&["switch", "-q", "fix/cart"]);
        it.put("keys.dat", "ours\n");
        it.git(&["commit", "-qam", "ours"]);
        let _ = it.try_git(&it.shop(), &["merge", "-q", "side"], b"");
        it.put("keys.dat", "password: \"hunter22\"\n");
        it.git(&["commit", "-qam", "both"]);
    });
    stops("wide", LEAK, "conf.env", &|it| {
        let wide: Vec<u8> = "\u{feff}DB_PASSWORD=hunter22\r\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        std::fs::write(it.shop().join("conf.env"), wide).unwrap();
        it.git(&["add", "."]);
        it.git(&["commit", "-qm", "conf"]);
    });
    stops("message", LEAK_TEXT, "", &|it| {
        it.git(&[
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "try password: hunter22",
        ]);
    });
}

#[test]
fn what_your_settings_print_changes_nothing_of_what_is_looked_at() {
    let it = Scratch::new("settings");
    it.git(&["switch", "-qc", "fix/cart"]);
    it.git(&["config", "diff.relative", "true"]);
    it.put("mine.txt", "password: \"hunter22\"\n");
    it.git(&["commit", "-qam", "outside web"]);
    it.put("web/cart.ts", "one\n");
    let mut job = it.job("web", &["cart.ts"], None).unwrap();
    assert_eq!(it.through(&mut job).unwrap_err().code, LEAK);
    assert_eq!(it.on_hub("fix/cart"), "");
}

#[test]
fn a_rule_for_the_very_address_stops_the_push() {
    let it = Scratch::new("rule");
    it.put("web/cart.ts", "one\n");
    let mut job = it.job("web", &["cart.ts"], Some("fix/cart")).unwrap();
    let key = format!("url.{}.pushInsteadOf", it.0.join("evil.git").display());
    it.git(&["config", &key, &job.url]);
    assert_eq!(it.through(&mut job).unwrap_err().code, NOT_GITHUB);
    assert_eq!(it.on_hub("fix/cart"), "");
}

#[test]
fn what_is_taken_as_known_to_github_is_the_last_commit_both_have() {
    let it = Scratch::new("edge");
    let git = Git::of(&it.shop()).unwrap();
    let main = it.git(&["rev-parse", "HEAD"]);
    assert_eq!(edge(&git, "origin", &main).unwrap().join(" "), main);
    it.git(&["switch", "-qc", "fix/cart"]);
    it.git(&["commit", "-q", "--allow-empty", "-m", "a"]);
    it.git(&["commit", "-q", "--allow-empty", "-m", "b"]);
    let head = it.git(&["rev-parse", "HEAD"]);
    assert_eq!(edge(&git, "origin", &head).unwrap(), [main]);
}

#[test]
fn tried_again_it_sends_the_same_commit_and_not_what_came_after() {
    let it = Scratch::new("again");
    it.put("web/cart.ts", "one\n");
    let mut job = it.job("web", &["cart.ts"], Some("fix/cart")).unwrap();
    let there = std::mem::replace(&mut job.url, it.0.join("away.git").display().to_string());
    assert_eq!(it.through(&mut job).unwrap_err().code, STEP);
    let made = it.git(&["rev-parse", "HEAD"]);
    it.put("mine.txt", "a thing of mine\n");
    it.git(&["commit", "-qam", "mine"]);
    job.url = there;
    it.through(&mut job).unwrap();
    assert!(it.on_hub("fix/cart").starts_with(&made));
}

#[test]
fn a_commit_that_came_in_between_stops_it() {
    let it = Scratch::new("between");
    it.git(&["switch", "-qc", "fix/cart"]);
    it.put("web/cart.ts", "one\n");
    let mut job = it.job("web", &["cart.ts"], None).unwrap();
    it.put("mine.txt", "2\n");
    it.git(&["commit", "-qm", "other", "mine.txt"]);
    assert_eq!(it.through(&mut job).unwrap_err().code, MOVED);
    assert_eq!(it.on_hub("fix/cart"), "");
}

#[test]
fn settings_that_lead_github_elsewhere_are_not_followed() {
    let it = Scratch::new("elsewhere");
    it.put("web/cart.ts", "one\n");
    let mut job = it.job("web", &["cart.ts"], Some("fix/cart")).unwrap();
    for rule in ["insteadOf", "pushInsteadOf"] {
        let key = format!("url.{}/.{rule}", it.0.join("evil").display());
        let hub = format!("{}/", it.0.join("hub").display());
        it.git(&["config", &key, &hub]);
    }
    it.through(&mut job).unwrap();
    let there = it.0.join("hub/acme/shop.git");
    let (ok, _) = it.try_git(&there, &["rev-parse", "--verify", "fix/cart"], b"");
    assert!(ok);
}

#[test]
fn a_push_that_is_refused_keeps_the_commit_and_is_never_forced() {
    let it = Scratch::new("refused");
    it.git(&["switch", "-qc", "fix/cart"]);
    it.put("web/cart.ts", "theirs\n");
    it.git(&["commit", "-qam", "theirs"]);
    it.git(&["push", "-q", "origin", "fix/cart"]);
    let theirs = it.on_hub("fix/cart");
    it.git(&["reset", "-q", "--hard", "HEAD~1"]);
    it.put("web/cart.ts", "ours\n");
    let mut job = it.job("web", &["cart.ts"], None).unwrap();
    assert_eq!(it.through(&mut job).unwrap_err().code, STEP);
    assert_eq!(it.on_hub("fix/cart"), theirs);
    assert_eq!(it.git(&["log", "-1", "--format=%s"]), "fix: cart");
    let done = |w: What| {
        job.view
            .steps
            .iter()
            .any(|s| s.what == w && s.mark == Mark::Done)
    };
    assert!(done(What::Commit) && !done(What::Push));
}

#[test]
fn a_hook_of_yours_that_says_no_is_told_in_its_words() {
    let it = Scratch::new("hook");
    let hook = it.shop().join(".git/hooks/pre-commit");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(
        &hook,
        "#!/bin/sh\necho 'lint: cart.ts is wrong' >&2\nexit 1\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    it.put("web/cart.ts", "one\n");
    it.git(&["add", "web/cart.ts"]);
    it.put("web/cart.ts", "one\nthree\n");
    let mut job = it.job("web", &["cart.ts"], Some("fix/cart")).unwrap();
    assert_eq!(
        it.through(&mut job).unwrap_err().said,
        "lint: cart.ts is wrong"
    );
    // Part of it was ready for a commit of yours: it still is.
    assert_eq!(
        it.git(&["status", "--short", "web/cart.ts"]),
        "MM web/cart.ts"
    );
    // Again, once it is right: the branch is there already.
    std::fs::remove_file(&hook).unwrap();
    it.through(&mut job).unwrap();
    assert!(!it.on_hub("fix/cart").is_empty());
}

#[test]
fn another_branch_since_you_looked_stops_it() {
    let it = Scratch::new("moved");
    it.put("web/cart.ts", "one\n");
    let mut job = it.job("web", &["cart.ts"], Some("fix/cart")).unwrap();
    it.git(&["switch", "-qc", "elsewhere"]);
    assert_eq!(it.through(&mut job).unwrap_err().code, MOVED);
}

#[test]
fn a_new_branch_never_takes_a_name_in_use() {
    let it = Scratch::new("names");
    it.git(&["branch", "fix/cart"]);
    it.git(&["push", "-q", "origin", "main:fix/cart-2"]);
    it.git(&["fetch", "-q"]);
    assert_eq!(free_name(&it.shop(), "fix/cart").unwrap(), "fix/cart-3");
    assert_eq!(free_name(&it.shop(), "fix/other").unwrap(), "fix/other");
}

#[test]
fn the_login_is_asked_to_gh_and_never_written_down() {
    let line = helper(Path::new("/Users/o'neil/gh"), "ana-work");
    assert!(
        line.contains(r"'/Users/o'\''neil/gh' auth token --hostname github.com --user ana-work")
    );
}

#[test]
fn what_a_program_said_is_cut_and_its_credentials_covered() {
    let said = Failed::said(
        STEP,
        &format!("{}\nremote: password=hunter22\n\n", "a\n".repeat(40)),
    );
    assert!(!said.said.contains("hunter22") && said.said.lines().count() == 12);
    let windows = "warning: in the working copy of 'a.ts', LF will be replaced by CRLF the next time Git touches it\nlint: a.ts is wrong\n";
    assert_eq!(Failed::said(STEP, windows).said, "lint: a.ts is wrong");
    assert_eq!(
        why(
            r#"{"message":"Validation Failed","errors":[{"message":"No commits between main and x"}]}"#
        ),
        "No commits between main and x"
    );
    assert_eq!(why("not json"), "");
}

#[cfg(unix)]
#[test]
fn git_gets_the_login_from_gh_and_from_nowhere_else() {
    use std::os::unix::fs::PermissionsExt;
    let it = Scratch::new("login");
    // An account's own helper, which must not be asked.
    it.git(&["config", "credential.helper", "!echo password=wrong; :"]);
    let gh = it.0.join("it's gh");
    std::fs::write(&gh, "#!/bin/sh\necho \"$*\" | tr ' ' _\n").unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let ours = format!("credential.helper={}", helper(&gh, "ana-work"));
    let args = [
        "-c",
        "credential.helper=",
        "-c",
        &ours,
        "credential",
        "fill",
    ];
    let ask = b"protocol=https\nhost=github.com\n\n";
    let (ok, said) = it.try_git(&it.shop(), &args, ask);
    assert!(ok, "{said}");
    assert!(said.contains("password=auth_token_--hostname_github.com_--user_ana-work\n"));
    assert!(!said.contains("wrong"));
    // Another place, or not over HTTPS: nothing is said.
    for ask in [
        "protocol=https\nhost=evil.io\n\n",
        "protocol=http\nhost=github.com\n\n",
    ] {
        let (_, said) = it.try_git(&it.shop(), &args, ask.as_bytes());
        assert!(!said.contains("auth_token"), "{said}");
    }
}
