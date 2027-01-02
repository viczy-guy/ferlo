use super::*;

impl Look<'_> {
    pub(super) fn git(&mut self, args: &[String]) {
        let mut at = 0;
        while let Some(arg) = args.get(at) {
            match arg.as_str() {
                "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" => at += 2,
                a if a.starts_with('-') => at += 1,
                _ => break,
            }
        }
        let Some(sub) = args.get(at) else { return };
        let rest = &args[at + 1..];
        let has = |word: &str| rest.iter().any(|a| a == word);
        let short = |letter: char| {
            rest.iter()
                .any(|a| a.starts_with('-') && !a.starts_with("--") && a.contains(letter))
        };
        let positional = || rest.iter().filter(|a| !a.starts_with('-'));
        match sub.as_str() {
            "push" => {
                self.kind(Kind::Push);
                let forced = rest.iter().any(|a| {
                    a == "--force"
                        || a.starts_with("--force-with-lease")
                        || a == "--force-if-includes"
                        || a == "--mirror"
                });
                if forced || short('f') || positional().any(|p| p.starts_with('+')) {
                    self.kind(Kind::History);
                }
                if has("--delete") || short('d') || positional().any(|p| p.starts_with(':')) {
                    self.kind(Kind::Delete);
                }
            }
            "reset" if has("--hard") => self.kind(Kind::Delete),
            "clean" if has("--force") || short('f') => self.kind(Kind::Delete),
            "checkout" if has("--force") || has("-f") => self.kind(Kind::Delete),
            "restore" if !(has("--staged") || has("-S")) || has("--worktree") || has("-W") => {
                self.kind(Kind::Delete)
            }
            "stash" if rest.first().is_some_and(|a| a == "drop" || a == "clear") => {
                self.kind(Kind::Delete)
            }
            "branch"
                if has("-D")
                    || ((has("-d") || has("--delete")) && (has("-f") || has("--force"))) =>
            {
                self.kind(Kind::Delete)
            }
            "filter-branch" | "filter-repo" => self.kind(Kind::History),
            _ => {}
        }
    }

    pub(super) fn gh(&mut self, args: &[String], positional: &[&str]) {
        let writes: &[(&str, &[&str])] = &[
            (
                "pr",
                &[
                    "merge", "create", "close", "reopen", "comment", "review", "edit", "ready",
                    "lock", "unlock",
                ],
            ),
            (
                "issue",
                &[
                    "create", "close", "reopen", "comment", "edit", "delete", "transfer", "lock",
                    "unlock", "pin", "unpin",
                ],
            ),
            (
                "release",
                &["create", "upload", "edit", "delete", "delete-asset"],
            ),
            (
                "repo",
                &[
                    "create",
                    "delete",
                    "edit",
                    "rename",
                    "archive",
                    "unarchive",
                    "fork",
                    "sync",
                ],
            ),
        ];
        match (positional.first(), positional.get(1)) {
            (Some(&"auth"), Some(&"token")) => self.kind(Kind::Secrets),
            (Some(&"api"), _) => {
                let mut method = None;
                for (at, arg) in args.iter().enumerate() {
                    if arg == "-X" || arg == "--method" {
                        method = args.get(at + 1).map(|m| m.to_uppercase());
                    } else if let Some(m) = arg
                        .strip_prefix("--method=")
                        .or_else(|| arg.strip_prefix("-X"))
                    {
                        method = Some(m.to_uppercase());
                    }
                }
                let fields = args.iter().any(|a| {
                    ["-f", "-F", "--field", "--raw-field", "--input"].contains(&a.as_str())
                });
                let sends = match method.as_deref() {
                    Some("GET" | "HEAD") => false,
                    Some(_) => true,
                    None => fields,
                };
                if sends {
                    self.kind(Kind::Push);
                }
            }
            (Some(group), Some(verb))
                if writes
                    .iter()
                    .any(|(g, verbs)| g == group && verbs.contains(verb)) =>
            {
                self.kind(Kind::Push);
            }
            _ => {}
        }
    }

    /// `rm` and the like: gone for good when what goes is outside the project,
    /// or cannot be told (`xargs rm` takes its files from elsewhere).
    pub(super) fn remove(&mut self, args: &[String], cwd: &Option<PathBuf>, xargs: bool) {
        let mut options = true;
        let mut targets = Vec::new();
        for arg in args {
            if options && arg == "--" {
                options = false;
            } else if !(options && arg.starts_with('-')) {
                targets.push(arg.as_str());
            }
        }
        let mut gone = targets.is_empty() && xargs;
        for target in targets {
            gone |= self.leaves(target, cwd);
            self.takes(target, cwd);
        }
        if gone {
            self.kind(Kind::Delete);
        }
    }

    pub(super) fn find(&mut self, args: &[String], cwd: &mut Option<PathBuf>, depth: usize) {
        let mut starts: Vec<&str> = Vec::new();
        let mut at = 0;
        // Options before the start paths, GNU's and BSD's; BSD's `-f` names one.
        while let Some(option) = args.get(at) {
            match option.as_str() {
                "-H" | "-L" | "-P" | "-E" | "-X" | "-d" | "-s" | "-x" => at += 1,
                "-D" => at += 2,
                "-f" => {
                    starts.extend(args.get(at + 1).map(String::as_str));
                    at += 2;
                }
                o if o.starts_with("-O") => at += 1,
                _ => break,
            }
        }
        starts.extend(
            args.iter()
                .skip(at)
                .map(String::as_str)
                .take_while(|a| !a.starts_with('-') && *a != "(" && *a != "!"),
        );
        if starts.is_empty() {
            starts.push(".");
        }
        if args.iter().any(|a| a == "-delete") {
            let mut gone = false;
            for start in &starts {
                gone |= self.leaves(start, cwd);
                self.takes(start, cwd);
            }
            if gone {
                self.kind(Kind::Delete);
            }
        }
        let execs = ["-exec", "-execdir", "-ok", "-okdir"];
        for (at, _) in args
            .iter()
            .enumerate()
            .filter(|(_, a)| execs.contains(&a.as_str()))
        {
            let run: Vec<&String> = args[at + 1..]
                .iter()
                .take_while(|a| !matches!(a.as_str(), ";" | "+" | "\\;"))
                .collect();
            for start in starts.iter().filter(|_| depth < MAX_DEPTH) {
                // Paid for before it is built: a long start path in many `{}` is large.
                let cost = command_cost(run.iter().map(|w| match w.as_str() {
                    "{}" => start.len(),
                    _ => w.len(),
                }));
                if cost.is_none_or(|cost| cost > self.work) {
                    self.work = 0;
                    return;
                }
                let words: Vec<String> = run
                    .iter()
                    .map(|w| {
                        if w.as_str() == "{}" {
                            (*start).to_owned()
                        } else {
                            (*w).clone()
                        }
                    })
                    .collect();
                self.words(&words, cwd, depth + 1, false);
            }
        }
    }

    pub(super) fn kube(&mut self, args: &[String]) {
        let valued = [
            "-n",
            "--namespace",
            "--context",
            "--cluster",
            "--kubeconfig",
            "-s",
            "--server",
            "--user",
            "--token",
            "--as",
            "--as-group",
            "-l",
            "--selector",
            "--request-timeout",
            "--cache-dir",
            "--certificate-authority",
            "--client-certificate",
            "--client-key",
            "--tls-server-name",
            "--username",
            "--password",
            "--as-uid",
            "--kuberc",
            "--profile",
            "--profile-output",
            "-v",
            "--v",
            "--vmodule",
        ];
        let mut at = 0;
        while let Some(arg) = args.get(at) {
            match arg.as_str() {
                a if valued.contains(&a) => at += 2,
                a if a.starts_with('-') => at += 1,
                _ => break,
            }
        }
        let verb = args.get(at).map(String::as_str);
        let next = args[(at + 1).min(args.len())..]
            .iter()
            .find(|a| !a.starts_with('-'))
            .map(String::as_str);
        let writes = [
            "apply",
            "create",
            "delete",
            "replace",
            "patch",
            "scale",
            "edit",
            "set",
            "drain",
            "cordon",
            "uncordon",
            "taint",
            "label",
            "annotate",
            "autoscale",
            "expose",
            "run",
            "exec",
            "cp",
            "debug",
        ];
        let rollout = verb == Some("rollout")
            && next.is_some_and(|n| ["restart", "undo", "pause", "resume"].contains(&n));
        if verb.is_some_and(|v| writes.contains(&v)) || rollout {
            self.kind(Kind::Production);
        }
    }

    pub(super) fn aws(&mut self, args: &[String]) {
        let valued = [
            "--profile",
            "--region",
            "--output",
            "--endpoint-url",
            "--query",
            "--color",
            "--ca-bundle",
            "--cli-read-timeout",
            "--cli-connect-timeout",
            "--cli-binary-format",
        ];
        let mut positional = Vec::new();
        let mut at = 0;
        while let Some(arg) = args.get(at) {
            if valued.contains(&arg.as_str()) {
                at += 2;
                continue;
            }
            if !arg.starts_with('-') {
                positional.push(arg.as_str());
            }
            at += 1;
        }
        let (Some(service), op) = (positional.first().copied(), positional.get(1).copied()) else {
            return;
        };
        let reads = [
            "describe",
            "get",
            "list",
            "head",
            "batch-get",
            "scan",
            "query",
            "search",
            "lookup",
            "filter",
            "validate",
            "test",
            "wait",
            "help",
            "select",
            "estimate",
            "preview",
            "simulate",
            "check",
            "detect",
            "download",
            "view",
            "show",
            "ls",
            "tail",
        ];
        match (service, op) {
            ("s3", Some("rm" | "rb" | "mv")) => self.kind(Kind::Production),
            ("s3", Some("cp" | "sync"))
                if positional.last().is_some_and(|p| p.starts_with("s3://")) =>
            {
                self.kind(Kind::Production)
            }
            ("s3", _) => {}
            ("configure", Some("get" | "export-credentials")) => self.kind(Kind::Secrets),
            ("sso" | "configure" | "sts" | "help" | "history" | "cli", _) => {}
            (_, Some(op)) if !reads.iter().any(|r| op.starts_with(r)) => {
                self.kind(Kind::Production)
            }
            _ => {}
        }
    }
}
