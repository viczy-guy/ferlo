//! PowerShell's lines (#319), read into the same kinds as a shell's: `\` is
//! a folder's separator, the backtick escapes, a name has no case, and a
//! cmdlet's arguments are told by name. What runs a text nobody can read
//! here (encoded, or held in a variable) is said so: [`Found::unread`].

use super::*;

/// What stands in a word for a `(…)` or `$(…)`, read apart: with its `$`, a
/// place that cannot be told.
const PART: &str = "$()";
/// What stands for a `{…}`, read apart.
const BLOCK: &str = "{}";
/// The comma between the values of one argument, outside quotes.
const COMMA: char = '\0';

/// One command of a pipeline.
#[derive(Default)]
struct Command {
    piped: bool,
    /// `& "program"`: what it runs is a value.
    call: bool,
    words: Vec<String>,
    /// The files its redirections write.
    outs: Vec<String>,
    /// What its `(…)`, `$(…)` and `{…}` hold.
    inner: Vec<Vec<Command>>,
}

#[derive(Default)]
struct Line {
    done: Vec<Command>,
    now: Command,
    word: Option<String>,
    /// The next word is a redirection's file.
    out: bool,
}

impl Line {
    fn push(&mut self, text: &str) {
        self.word.get_or_insert_with(String::new).push_str(text);
    }

    fn end_word(&mut self) {
        let Some(word) = self.word.take() else { return };
        if std::mem::take(&mut self.out) {
            self.now.outs.push(word);
        } else {
            self.now.words.push(word);
        }
    }

    fn end_command(&mut self, next_piped: bool) {
        self.end_word();
        self.out = false;
        let next = Command {
            piped: next_piped,
            ..Command::default()
        };
        let ended = std::mem::replace(&mut self.now, next);
        if !(ended.words.is_empty() && ended.outs.is_empty()) {
            self.done.push(ended);
        }
    }

    /// A list goes on after its comma, on the next line too.
    fn listing(&self) -> bool {
        let last = self.word.as_ref().or(self.now.words.last());
        last.is_some_and(|w| w.ends_with(COMMA))
    }

    /// `$x =`, `$x +=`, `[int]$x=`: what is assigned runs as a command of its own.
    fn assigns(&self) -> bool {
        let word = self.word.as_deref().unwrap_or_default();
        match self.now.words.as_slice() {
            [] => word.starts_with(['$', '[']),
            [variable] => {
                variable.starts_with(['$', '['])
                    && ["", "+", "-", "*", "/", "%", "??"].contains(&word)
            }
            _ => false,
        }
    }

    /// A `{…}` ends an `if`, a loop or a function: another command may follow it at once.
    fn in_statement(&self) -> bool {
        let words = [
            "if", "elseif", "else", "for", "foreach", "while", "switch", "do", "try", "catch",
            "finally", "function", "filter", "begin", "process", "end",
        ];
        self.now
            .words
            .first()
            .is_some_and(|w| words.iter().any(|s| w.eq_ignore_ascii_case(s)))
    }
}

struct Reader {
    chars: Vec<char>,
    at: usize,
    /// Nested past [`MAX_NEST`]: the rest was not read.
    deep: bool,
}

impl Reader {
    fn next(&mut self) -> Option<char> {
        let c = self.chars.get(self.at).copied();
        self.at += 1;
        c
    }

    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    fn take(&mut self, c: char) -> bool {
        let same = self.peek(0) == Some(c);
        self.at += usize::from(same);
        same
    }

    fn commands(&mut self, close: Option<char>, nest: usize) -> Vec<Command> {
        let mut line = Line::default();
        if nest > MAX_NEST {
            self.deep = true;
            self.at = self.chars.len();
            return line.done;
        }
        while let Some(c) = self.next() {
            match c {
                _ if Some(c) == close => break,
                // A pipeline goes on after a `|` at a line's end.
                '\n' if line.now.words.is_empty() && line.word.is_none() => {}
                '\n' if line.listing() => line.end_word(),
                '\n' | ';' | ')' | '}' => line.end_command(false),
                '|' => {
                    let or = self.take('|');
                    line.end_command(!or);
                }
                '&' if self.take('&') => line.end_command(false),
                '&' if line.now.words.is_empty() && line.word.is_none() => line.now.call = true,
                '&' => line.end_command(false),
                c if c.is_whitespace() => line.end_word(),
                '#' if line.word.is_none() => {
                    while self.peek(0).is_some_and(|n| n != '\n') {
                        self.at += 1;
                    }
                }
                '<' if self.take('#') => {
                    while self.next().is_some_and(|n| n != '#' || !self.take('>')) {}
                }
                '>' => {
                    // `2>`, `*>`: the stream, not a word.
                    let stream = line.word.as_deref().is_some_and(|w| {
                        w.len() == 1 && w.starts_with(|s: char| s.is_ascii_digit() || s == '*')
                    });
                    if stream {
                        line.word = None;
                    }
                    line.end_word();
                    self.take('>');
                    if self.take('&') {
                        self.at += 1;
                    } else {
                        line.out = true;
                    }
                }
                ',' => line.push(&COMMA.to_string()),
                '`' => match self.next() {
                    None | Some('\n') => {}
                    Some('\r') if self.take('\n') => {}
                    Some(n) => line.push(escaped(n).encode_utf8(&mut [0; 4])),
                },
                '@' if self.here() => self.quoted(&mut line, true, nest),
                '@' if matches!(self.peek(0), Some('(' | '{')) => {}
                // `@p`: arguments held in a variable.
                '@' if line.word.is_none() && self.peek(0).is_some_and(|n| n.is_alphabetic()) => {
                    line.push("$")
                }
                c if single(c) || double(c) => {
                    self.at -= 1;
                    self.quoted(&mut line, false, nest);
                }
                '(' => self.part(&mut line, nest),
                '$' if self.take('(') => self.part(&mut line, nest),
                '$' => {
                    let name = self.variable();
                    line.push(&name);
                }
                '{' => {
                    let inner = self.commands(Some('}'), nest + 1);
                    line.now.inner.push(inner);
                    line.push(BLOCK);
                    if line.in_statement() {
                        line.end_command(false);
                    }
                }
                '=' if line.assigns() => {
                    line.word = None;
                    line.now.words.clear();
                }
                '\\' => line.push("/"),
                c => line.push(c.encode_utf8(&mut [0; 4])),
            }
        }
        line.end_command(false);
        line.done
    }

    fn part(&mut self, line: &mut Line, nest: usize) {
        let inner = self.commands(Some(')'), nest + 1);
        line.now.inner.push(inner);
        line.push(PART);
    }

    /// After an `@`: a here-string, its text from the next line on.
    fn here(&self) -> bool {
        self.peek(0).is_some_and(|q| single(q) || double(q))
            && self.chars[self.at + 1..]
                .iter()
                .find(|c| !matches!(c, ' ' | '\t' | '\r'))
                == Some(&'\n')
    }

    /// A string, from its first quote on. Between double quotes, the
    /// variables and `$(…)` in it count; a here-string ends at a line that
    /// starts with its quote and an `@`.
    fn quoted(&mut self, line: &mut Line, here: bool, nest: usize) {
        let plain = self.next().is_some_and(single);
        let closes = |c: char| if plain { single(c) } else { double(c) };
        line.push("");
        while let Some(c) = self.next() {
            match c {
                '\n' if here && self.peek(0).is_some_and(closes) && self.peek(1) == Some('@') => {
                    self.at += 2;
                    return;
                }
                c if closes(c) && !here => {
                    // Twice, it is the quote itself.
                    if !self.peek(0).is_some_and(closes) {
                        return;
                    }
                    self.at += 1;
                    line.push(c.encode_utf8(&mut [0; 4]));
                }
                '`' if !plain => {
                    if let Some(n) = self.next() {
                        line.push(escaped(n).encode_utf8(&mut [0; 4]));
                    }
                }
                '$' if !plain && self.take('(') => self.part(line, nest),
                '$' if !plain => {
                    let name = self.variable();
                    line.push(&name);
                }
                '\\' => line.push("/"),
                c => line.push(c.encode_utf8(&mut [0; 4])),
            }
        }
    }

    /// A variable, past its `$`: the home and the folder it is in as the rest
    /// of the protection writes them.
    fn variable(&mut self) -> String {
        let mut name = String::new();
        if self.take('{') {
            while let Some(c) = self.next().filter(|c| *c != '}') {
                name.push(c);
            }
        } else {
            let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '?' | '$' | '^');
            while let Some(c) = self.peek(0) {
                // `$env:X`; not the colon of "$x: …".
                if !(part(c) || (c == ':' && self.peek(1).is_some_and(part))) {
                    break;
                }
                name.push(c);
                self.at += 1;
            }
        }
        match name.to_lowercase().as_str() {
            "home" | "env:home" | "env:userprofile" => "$HOME".into(),
            "pwd" => ".".into(),
            "null" => "$null".into(),
            _ => format!("${name}"),
        }
    }
}

/// PowerShell takes the curly quotes for the straight ones.
fn single(c: char) -> bool {
    matches!(c, '\'' | '‘' | '’' | '‚' | '‛')
}

fn double(c: char) -> bool {
    matches!(c, '"' | '“' | '”' | '„')
}

/// What a backtick and a letter stand for.
fn escaped(c: char) -> char {
    match c {
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        '0' | 'a' | 'b' | 'e' | 'f' | 'v' => ' ',
        c => c,
    }
}

/// The cmdlet a short name stands for; any other name as it is.
fn cmdlet(name: &str) -> &str {
    match name {
        "ri" | "rm" | "rmdir" | "rd" | "del" | "erase" => "remove-item",
        "rp" => "remove-itemproperty",
        "sc" => "set-content",
        "ac" => "add-content",
        "clc" => "clear-content",
        "si" => "set-item",
        "sp" => "set-itemproperty",
        "tee" => "tee-object",
        "cp" | "cpi" | "copy" => "copy-item",
        "mv" | "mi" | "move" => "move-item",
        "rni" | "ren" => "rename-item",
        "ni" | "md" | "mkdir" => "new-item",
        "epcsv" => "export-csv",
        "cd" | "chdir" | "sl" => "set-location",
        "pushd" => "push-location",
        "popd" => "pop-location",
        "iwr" | "curl" | "wget" => "invoke-webrequest",
        "irm" => "invoke-restmethod",
        "iex" => "invoke-expression",
        "gci" | "dir" | "ls" => "get-childitem",
        "saps" | "start" => "start-process",
        "echo" | "write" => "write-output",
        other => other,
    }
}

const PATH: &[&str] = &["path", "literalpath", "filepath", "pspath", "lp"];

/// A cmdlet's arguments: by name, and by place, each with its values.
#[derive(Default)]
struct Params {
    named: Vec<(String, Vec<String>)>,
    free: Vec<Vec<String>>,
}

/// Where the value just read went, for the rest of its list.
#[derive(Clone, Copy, PartialEq)]
enum Last {
    Named,
    Free,
}

impl Params {
    fn of(args: &[String]) -> Self {
        // Switches take no value; any name not known here is read as taking one.
        let switches = [
            "recurse",
            "force",
            "whatif",
            "confirm",
            "verbose",
            "debug",
            "nonewline",
            "noclobber",
            "notypeinformation",
            "append",
            "passthru",
            "asbytestream",
            "container",
            "usebasicparsing",
            "wait",
            "nonewwindow",
            "update",
            "resume",
        ];
        let valued = ["path", "destination", "value", "argumentlist"];
        let mut params = Self::default();
        // The next word is the last name's value, or goes on with a list.
        let (mut waits, mut goes_on, mut last) = (false, false, Last::Free);
        for arg in args {
            let values = || arg.split(COMMA).filter(|v| !v.is_empty()).map(String::from);
            let listed = goes_on || arg.starts_with(COMMA);
            goes_on = arg.ends_with(COMMA);
            // `-ArgumentList '-Command', …`: what it hands over starts with a dash too.
            let handed = waits
                && params
                    .named
                    .last()
                    .is_some_and(|(n, _)| n == "args" || "argumentlist".starts_with(n.as_str()));
            let name = arg
                .strip_prefix('-')
                .filter(|n| !listed && !handed && n.starts_with(|c: char| c.is_ascii_alphabetic()));
            if let Some(name) = name {
                let (name, value) = name.split_once(':').unwrap_or((name, ""));
                let name = name.to_lowercase();
                let starts = |full: &&str| full.starts_with(&name);
                waits = value.is_empty()
                    && (valued.iter().any(&starts) || !switches.iter().any(starts));
                let value = value.split(COMMA).filter(|v| !v.is_empty());
                let value = value.map(String::from).collect();
                params.named.push((name, value));
                last = Last::Named;
            } else if waits || (listed && last == Last::Named) {
                if let Some((_, known)) = params.named.last_mut() {
                    known.extend(values());
                }
                waits = false;
                last = Last::Named;
            } else if let Some(known) = params.free.last_mut().filter(|_| listed) {
                known.extend(values());
            } else {
                params.free.push(values().collect());
                last = Last::Free;
            }
        }
        params
    }

    /// The values of the argument a name starts one of `names`, else of the one at `place`.
    fn get(&self, names: &[&str], place: Option<usize>) -> Vec<String> {
        let named: Vec<String> = self
            .named
            .iter()
            .filter(|(name, _)| names.iter().any(|n| n.starts_with(name.as_str())))
            .flat_map(|(_, values)| values.iter().cloned())
            .collect();
        match place.and_then(|at| self.free.get(at)) {
            Some(free) if named.is_empty() => free.clone(),
            _ => named,
        }
    }

    /// What is first by place, once the path is given by name, is the next argument.
    fn after_path(&self) -> usize {
        let named = |(name, _): &(String, Vec<String>)| {
            PATH.iter().any(|n| n.starts_with(name.as_str())) || "source".starts_with(name.as_str())
        };
        usize::from(!self.named.iter().any(named))
    }

    /// `-WhatIf`: it only says what it would do.
    fn pretends(&self) -> bool {
        self.named.iter().any(|(name, values)| {
            name.len() > 1 && "whatif".starts_with(name.as_str()) && values != &["$false"]
        })
    }
}

/// Where a cmdlet writes or deletes: `None` for what is the session's own
/// (`Env:X`) or in Windows' temporary folder; the registry and the like are
/// out of the project.
fn target(word: &str) -> Option<&str> {
    let lower = word.to_lowercase();
    let temp = ["$env:temp", "$env:tmp"]
        .iter()
        .find_map(|t| lower.strip_prefix(t));
    if temp.is_some_and(|rest| {
        (rest.is_empty() || rest.starts_with('/')) && !rest.contains("..") && !rest.contains('$')
    }) {
        return None;
    }
    let drive = word.split_once(':').map_or("", |(d, _)| d).to_lowercase();
    match drive.as_str() {
        "env" | "variable" | "function" | "alias" | "temp" => None,
        _ if word == "$null" => None,
        // One letter is a disk.
        d if d.len() > 1 && d.chars().all(|c| c.is_ascii_alphabetic()) => Some(PART),
        _ => Some(word),
    }
}

impl Look<'_> {
    pub(super) fn pwsh(&mut self, line: &str, cwd: &mut Option<PathBuf>, depth: usize) {
        if !self.spend(line.len()) {
            return;
        }
        let mut reader = Reader {
            chars: line.chars().collect(),
            at: 0,
            deep: false,
        };
        let commands = reader.commands(None, 0);
        self.found.unread |= reader.deep;
        self.pipeline(&commands, cwd, depth);
    }

    /// `cwd` is the session's: a block that moves it moves what comes after.
    fn pipeline(&mut self, commands: &[Command], cwd: &mut Option<PathBuf>, depth: usize) {
        let mut fed_by_download = false;
        for command in commands {
            for inner in &command.inner {
                self.pipeline(inner, cwd, depth);
            }
            for out in command.outs.iter().filter_map(|out| target(out)) {
                self.path(out, cwd);
                self.write(out, cwd);
            }
            let fed = command.piped && fed_by_download;
            fed_by_download = self.cmdlet(command, cwd, depth, fed) || fed;
        }
    }

    /// One command; whether it downloads.
    fn cmdlet(
        &mut self,
        command: &Command,
        cwd: &mut Option<PathBuf>,
        depth: usize,
        fed_by_download: bool,
    ) -> bool {
        let cost = command_cost(command.words.iter().map(String::len));
        if !self.spend(cost.unwrap_or(usize::MAX)) {
            return false;
        }
        let (mut words, mut call) = (command.words.as_slice(), command.call);
        while let [first, rest @ ..] = words {
            match first.to_lowercase().as_str() {
                "." if !rest.is_empty() => call = true,
                "return" | "throw" | "exit" => {}
                _ => break,
            }
            words = rest;
        }
        // What .NET is asked for, in any word: `[IO.File]::Delete(…)`.
        for word in words.iter().filter(|w| w.contains(PART)) {
            let word = word.to_lowercase();
            if word.contains("delete$()") {
                self.kind(Kind::Delete);
            }
            self.fetch |= word.contains(".download");
            let writes = [
                "writeall",
                "appendall",
                "copy",
                "move",
                "create",
                "openwrite",
            ];
            if word.contains("io.") && writes.iter().any(|w| word.contains(&format!("]::{w}"))) {
                let values = command.inner.iter().flatten().flat_map(|c| &c.words);
                let places: Vec<&str> = values.flat_map(|w| w.split(COMMA)).collect();
                // The text written is no place; a copy's second value is.
                let second = word.contains("]::copy") || word.contains("]::move");
                for place in places
                    .iter()
                    .filter(|p| !p.is_empty())
                    .take(1 + usize::from(second))
                {
                    if let Some(place) = target(place) {
                        self.write(place, cwd);
                    }
                }
            }
            self.found.unread |= word.contains("[scriptblock]::create$()");
        }
        let Some((program, args)) = words.split_first() else {
            return false;
        };
        let name = program_name(program);
        if call && name.contains('$') {
            self.found.unread = true;
        }
        let exe = program.to_lowercase().ends_with(".exe");
        let known = if exe { &name } else { cmdlet(&name) };
        let params = Params::of(args);
        let (first, second) = (Some(0), Some(params.after_path()));
        // What it takes away, and where it writes.
        let (taken, written) = match known {
            "remove-item" | "remove-itemproperty" | "clear-item" => {
                let mut taken = params.get(PATH, None);
                taken.extend(params.free.iter().flatten().cloned());
                if taken.is_empty() {
                    // Fed by what comes before it: nobody knows here.
                    taken.push(PART.into());
                }
                (taken, Vec::new())
            }
            "set-content" | "add-content" | "clear-content" | "out-file" | "tee-object"
            | "new-item" | "set-item" | "set-itemproperty" | "new-itemproperty" | "set-acl"
            | "export-csv" | "export-clixml" | "start-transcript" => {
                (Vec::new(), params.get(PATH, first))
            }
            "copy-item" => (Vec::new(), params.get(&["destination"], second)),
            "move-item" => (
                params.get(PATH, first),
                params.get(&["destination"], second),
            ),
            "rename-item" => (params.get(PATH, first), params.get(PATH, first)),
            "compress-archive" | "expand-archive" => {
                (Vec::new(), params.get(&["destinationpath"], second))
            }
            "invoke-webrequest" | "invoke-restmethod" => {
                (Vec::new(), params.get(&["outfile"], None))
            }
            "start-bitstransfer" => (Vec::new(), params.get(&["destination"], second)),
            _ => {
                return self.other(known, words, &params, cwd, depth, fed_by_download);
            }
        };
        for (at, one) in params.free.iter().enumerate() {
            // `Add-Content .gitignore .env`: the text written names no file.
            if at < params.after_path() || !matches!(known, "set-content" | "add-content") {
                one.iter().for_each(|word| self.file(word, cwd));
            }
        }
        for (name, values) in &params.named {
            if !["value", "inputobject"].iter().any(|t| t.starts_with(name)) {
                values.iter().for_each(|word| self.file(word, cwd));
            }
        }
        self.says(known, args);
        if params.pretends() {
            return false;
        }
        for word in taken.iter().filter_map(|word| target(word)) {
            if known != "move-item" && known != "rename-item" && self.leaves(word, cwd) {
                self.kind(Kind::Delete);
            }
            self.takes(word, cwd);
        }
        for word in written.iter().filter_map(|word| target(word)) {
            self.write(word, cwd);
        }
        if name != known {
            // `rm`, `cp`, `curl`: on macOS and Linux, the system's own program.
            let mut own = plain(words);
            own.retain(|word| target(word).is_some());
            self.words(&own, &mut cwd.clone(), depth, fed_by_download);
        }
        let fetches = matches!(
            known,
            "invoke-webrequest" | "invoke-restmethod" | "start-bitstransfer"
        );
        self.fetch |= fetches;
        fetches
    }

    /// A command that neither deletes nor writes as a cmdlet: what runs
    /// another one, and any program.
    fn other(
        &mut self,
        known: &str,
        words: &[String],
        params: &Params,
        cwd: &mut Option<PathBuf>,
        depth: usize,
        fed_by_download: bool,
    ) -> bool {
        match known {
            // Only said, as `echo` is.
            "write-output" | "write-host" | "write-error" | "write-warning" | "write-verbose" => {
                self.says(known, &words[1..]);
                return false;
            }
            "pop-location" => {
                if let Some(before) = self.pushed.pop() {
                    *cwd = before;
                }
                return false;
            }
            "set-location" | "push-location" => {
                if known == "push-location" {
                    self.pushed.push(cwd.clone());
                }
                *cwd = match params.get(PATH, Some(0)).first() {
                    None => self.home.map(Path::to_path_buf),
                    Some(to) => {
                        self.path(to, cwd);
                        self.place(to, cwd).flatten()
                    }
                };
                self.says(known, &words[1..]);
                return false;
            }
            "invoke-expression" => {
                let line = [params.get(&["command"], None), params.free.concat()].concat();
                let line = line.join(" ");
                self.shell = true;
                if line.is_empty() || line.contains('$') || depth >= MAX_DEPTH {
                    self.found.unread = true;
                }
                if depth < MAX_DEPTH {
                    self.pwsh(&line, cwd, depth + 1);
                }
            }
            "start-process" => {
                for out in params.get(&["redirectstandardoutput", "redirectstandarderror"], None) {
                    if let Some(out) = target(&out) {
                        self.write(out, cwd);
                    }
                }
                let mut run = params.get(&["filepath"], Some(0));
                run.truncate(1);
                // An address is opened, not run.
                let opens = run.first().is_none_or(|p| p.contains("://"));
                for arg in params.get(&["argumentlist", "args"], Some(1)) {
                    run.extend(arg.split_whitespace().map(String::from));
                }
                if !opens && depth < MAX_DEPTH {
                    let run = Command {
                        call: true,
                        words: run,
                        ..Command::default()
                    };
                    self.cmdlet(&run, &mut cwd.clone(), depth + 1, false);
                }
            }
            "get-childitem" | "get-item" => {
                let env = |p: &String| p.to_lowercase().starts_with("env:");
                // All of them, as `printenv`; one by its name is not.
                if params
                    .get(PATH, Some(0))
                    .iter()
                    .any(|p| env(p) && p.len() <= 6)
                {
                    self.kind(Kind::Secrets);
                }
            }
            "get-secret" => self.kind(Kind::Secrets),
            "foreach-object" | "foreach" | "%"
                if words.iter().any(|w| w.eq_ignore_ascii_case("delete")) =>
            {
                self.kind(Kind::Delete)
            }
            // What the new name runs is not followed.
            "set-alias" | "new-alias" | "sal" | "nal" => self.found.unread = true,
            "format-volume" | "clear-disk" | "initialize-disk" | "remove-partition"
            | "clear-recyclebin" => self.kind(Kind::Delete),
            "install-module"
            | "install-script"
            | "install-package"
            | "install-psresource"
            | "update-module"
            | "add-appxpackage"
            | "install-windowsfeature"
            | "msiexec" => self.kind(Kind::Install),
            _ => {}
        }
        // `a,b` and `-Path:x`, which a program's words never are.
        for word in words {
            let value = word.strip_prefix('-').and_then(|w| w.split_once(':'));
            if word.contains(COMMA) || word.contains(PART) || value.is_some() {
                let word = value.map_or(word.as_str(), |(_, value)| value);
                word.split(COMMA).for_each(|one| self.file(one, cwd));
            }
        }
        self.words(&plain(words), &mut cwd.clone(), depth, fed_by_download)
    }

    /// [`Self::path`], of one a `$(…)` starts too: its place cannot be told, its name can.
    fn file(&mut self, word: &str, cwd: &Option<PathBuf>) {
        if !word.contains(PART) || word.contains('\n') {
            return self.path(word, cwd);
        }
        if secret(word) {
            self.kind(Kind::Secrets);
        }
        if self.spend(word.len()) {
            self.found.paths.push((word.to_owned(), None));
        }
    }

    /// Kept among the commands by its full name: a note on `Remove-Item` holds `ri` too.
    fn says(&mut self, known: &str, args: &[String]) {
        let mut said = vec![known.to_owned()];
        said.extend(plain(args));
        self.found.commands.push(said);
    }

    /// `powershell -Command "…"` and `pwsh`, from any shell.
    pub(super) fn powershell(&mut self, args: &[String], cwd: &mut Option<PathBuf>, depth: usize) {
        let valued = [
            "executionpolicy",
            "ep",
            "windowstyle",
            "workingdirectory",
            "wd",
            "version",
            "inputformat",
            "outputformat",
            "configurationname",
            "configurationfile",
            "settingsfile",
            "custompipename",
        ];
        let mut at = 0;
        let mut told = false;
        while let Some(option) = args.get(at).and_then(|a| a.strip_prefix('-')) {
            let option = option.to_lowercase();
            let starts = |full: &str| !option.is_empty() && full.starts_with(&option);
            at += 1;
            if option.is_empty() {
                at -= 1;
                break;
            } else if starts("commandwithargs") || option == "cwa" {
                told = true;
                break;
            } else if starts("encodedcommand") || option == "ec" {
                self.found.unread = true;
                return;
            } else if starts("file") {
                return;
            } else if valued.iter().any(|v| starts(v)) {
                at += 1;
            }
        }
        let script = args.get(at..).unwrap_or_default();
        let Some(first) = script.first() else {
            // What it runs comes from the pipe, if anything does.
            self.shell = true;
            return;
        };
        if !told && first.to_lowercase().ends_with(".ps1") {
            return;
        }
        if first == "-" {
            self.shell = true;
        }
        if first == "-" || first.starts_with('$') || depth >= MAX_DEPTH {
            self.found.unread = true;
        } else {
            self.pwsh(&script.join(" "), &mut cwd.clone(), depth + 1);
        }
    }

    /// `cmd /c …`: its `del`, `rmdir` and `copy` are PowerShell's short names
    /// too; `/s` and the like are its switches, `%X%` its variables.
    pub(super) fn cmd_exe(&mut self, args: &[String], cwd: &mut Option<PathBuf>, depth: usize) {
        let switch = |arg: &str| {
            let letters = arg.trim_start_matches('/');
            letters.len() < arg.len() && letters.len() == 1
        };
        let Some(at) = args.iter().position(|a| {
            switch(a)
                && ["c", "k", "r"].contains(&a.trim_start_matches('/').to_lowercase().as_str())
        }) else {
            return;
        };
        if depth >= MAX_DEPTH {
            self.found.unread = true;
            return;
        }
        let line = args[at + 1..].join(" ");
        let kept: Vec<&str> = line.split(' ').filter(|w| !switch(w)).collect();
        self.pwsh(
            &kept.join(" ").replace('%', "$"),
            &mut cwd.clone(),
            depth + 1,
        );
    }
}

/// A command's words as a program gets them.
fn plain(words: &[String]) -> Vec<String> {
    words.iter().map(|w| w.replace(COMMA, ",")).collect()
}
