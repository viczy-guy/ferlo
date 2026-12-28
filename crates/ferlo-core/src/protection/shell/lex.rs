use super::*;

/// What reading a simple command of words this long costs; `None` past `usize`.
pub(super) fn command_cost(lengths: impl Iterator<Item = usize>) -> Option<usize> {
    lengths
        .into_iter()
        .try_fold(32usize, |sum, len| sum.checked_add(len)?.checked_add(32))
}

/// `NAME=value`.
fn assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        name.chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// Where the program starts, past `VAR=value`, the shell's own words (`if`,
/// `then`, `!`…), `sudo`, `env`, `xargs` and the like and their options;
/// whether `sudo` or `xargs` came before it.
pub(super) fn unwrap(words: &[String]) -> (usize, bool, bool) {
    let (mut at, mut sudo, mut xargs) = (0, false, false);
    // The options of each that take a value.
    let valued = |program: &str| -> &'static [&'static str] {
        match program {
            "sudo" | "doas" => &["-u", "-g", "-C", "-h", "-p", "-U", "-r", "-t", "-T", "-D"],
            "nice" => &["-n"],
            "xargs" => &["-I", "-n", "-P", "-L", "-s", "-d", "-E", "-J", "-R", "-S"],
            "timeout" => &["-s", "-k", "--signal", "--kill-after"],
            _ => &[],
        }
    };
    while let Some(word) = words.get(at) {
        let reserved = [
            "if", "then", "else", "elif", "fi", "do", "done", "while", "until", "!", "{", "}",
        ];
        if assignment(word) || reserved.contains(&word.as_str()) {
            at += 1;
            continue;
        }
        let name = program_name(word);
        if !matches!(
            name.as_str(),
            "sudo"
                | "doas"
                | "env"
                | "command"
                | "builtin"
                | "exec"
                | "nohup"
                | "time"
                | "noglob"
                | "nice"
                | "xargs"
                | "timeout"
                | "caffeinate"
                | "stdbuf"
        ) {
            break;
        }
        sudo |= name == "sudo" || name == "doas";
        xargs |= name == "xargs";
        let mut next = at + 1;
        if name == "env" {
            let (used, split) = env_options(&words[next..]);
            // `env -S "…"` runs the line it splits: `env` is the program.
            if split.is_some() {
                break;
            }
            next += used;
        }
        while let Some(option) = words.get(next).filter(|_| name != "env") {
            if option == "--" {
                next += 1;
                break;
            }
            if option.starts_with('-') {
                next += if valued(&name).contains(&option.as_str()) {
                    2
                } else {
                    1
                };
            } else {
                break;
            }
        }
        if name == "timeout" && next < words.len() {
            next += 1;
        }
        // A bare `env` prints the variables: it is the program.
        if next >= words.len() {
            break;
        }
        at = next;
    }
    (at, sudo, xargs)
}

/// `env`'s options, GNU's and BSD's: how many words they take, `NAME=value`
/// included, and with `-S`/`--split-string` the words env goes on with: its
/// operand split, then the words after it as they were.
pub(super) fn env_options(args: &[String]) -> (usize, Option<Vec<String>>) {
    let split = |value: &str, rest: &[String]| {
        let mut words = split_string(value);
        words.extend(rest.iter().cloned());
        Some(words)
    };
    let mut at = 0;
    while let Some(arg) = args.get(at) {
        if arg == "--" {
            return (at + 1, None);
        }
        at += 1;
        if let Some(long) = arg.strip_prefix("--") {
            let (name, value) = match long.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (long, None),
            };
            let value = match value {
                Some(value) => Some(value),
                None if matches!(name, "split-string" | "unset" | "chdir") => {
                    at += 1;
                    args.get(at - 1).map(String::as_str)
                }
                None => None,
            };
            if name == "split-string" {
                let at = at.min(args.len());
                return (at, split(value.unwrap_or_default(), &args[at..]));
            }
            continue;
        }
        match arg.strip_prefix('-') {
            Some(letters) => {
                // Short options together (`-iu NAME`): the first that takes a value takes the rest.
                if let Some((i, letter)) = letters
                    .char_indices()
                    .find(|(_, l)| matches!(l, 'u' | 'C' | 'S' | 'P'))
                {
                    let rest = &letters[i + letter.len_utf8()..];
                    let value = if rest.is_empty() {
                        at += 1;
                        args.get(at - 1).map_or("", String::as_str)
                    } else {
                        rest
                    };
                    if letter == 'S' {
                        let at = at.min(args.len());
                        return (at, split(value, &args[at..]));
                    }
                }
            }
            None if assignment(arg) => {}
            None => return (at - 1, None),
        }
    }
    (at.min(args.len()), None)
}

/// `env -S`'s operand as the words it gives: split at blanks, quotes and
/// backslashes taken away (GNU's other escapes are left as they are).
fn split_string(value: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote: Option<char> = None;
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, ' ' | '\t' | '\n') => words.extend(word.take()),
            (None, '\'' | '"') => {
                quote = Some(c);
                word.get_or_insert_with(String::new);
            }
            (Some(q), _) if c == q => quote = None,
            (Some('\''), _) => word.get_or_insert_with(String::new).push(c),
            (_, '\\') => {
                if let Some(next) = chars.next() {
                    word.get_or_insert_with(String::new).push(next);
                }
            }
            _ => word.get_or_insert_with(String::new).push(c),
        }
    }
    words.extend(word);
    words
}

/// The script a shell runs with `-c`: its first word that is not an option,
/// whether the options come before `-c` or after it (`bash -c -e "…"`).
pub(super) fn inline_script(args: &[String]) -> Option<&str> {
    let mut inline = false;
    let mut at = 0;
    while let Some(arg) = args.get(at) {
        if arg == "--" || arg == "-" {
            at += 1;
            break;
        }
        let Some(letters) = arg.strip_prefix(['-', '+']) else {
            break;
        };
        at += 1;
        if let Some(long) = letters.strip_prefix('-') {
            if matches!(long, "rcfile" | "init-file") {
                at += 1;
            }
            continue;
        }
        // One letter at a time: `o` and `O` take the next word, wherever they
        // sit in the group (`-oc pipefail "…"`).
        for letter in letters.chars() {
            match letter {
                'c' if arg.starts_with('-') => inline = true,
                'o' | 'O' => at += 1,
                _ => {}
            }
        }
    }
    args.get(at).filter(|_| inline).map(String::as_str)
}

/// The inside of each `$(…)` and backticks of a word, in turn; one not
/// closed runs to the end of the word (a `$(` to its last `)`, as before).
pub(super) fn substitutions(word: &str) -> Vec<String> {
    if !word.contains("$(") && !word.contains('`') {
        return Vec::new();
    }
    let work = &mut scan_allowance(word.len());
    let chars: Vec<char> = word.chars().collect();
    let mut found = Vec::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        let (start, end) = match (c, chars.get(i + 1)) {
            ('$', Some('(')) => (i + 2, close_paren(&chars, i + 2, 0, work)),
            ('`', _) => (i + 1, close_tick(&chars, i + 1, work)),
            _ => {
                i += 1;
                continue;
            }
        };
        let Some(end) = end else {
            let end = match c {
                '$' => chars
                    .iter()
                    .rposition(|c| *c == ')')
                    .filter(|e| *e >= start),
                _ => None,
            };
            found.push(chars[start..end.unwrap_or(chars.len())].iter().collect());
            break;
        };
        found.push(chars[start..end].iter().collect());
        i = end + 1;
    }
    found
}

/// The `)` that closes a `$(` whose inside starts at `i`: quotes, escapes,
/// parentheses and other substitutions in it skipped. `None` when it is not
/// closed, nested past [`MAX_NEST`], or past its [`scan_allowance`]: a scan
/// that fails may be started again further on.
fn close_paren(chars: &[char], mut i: usize, nest: usize, work: &mut usize) -> Option<usize> {
    if nest > MAX_NEST {
        return None;
    }
    let mut open = 0usize;
    while let Some(&c) = chars.get(i) {
        *work = work.checked_sub(1)?;
        match c {
            '\\' => i += 1,
            '\'' => {
                i += 1;
                while *chars.get(i)? != '\'' {
                    *work = work.checked_sub(1)?;
                    i += 1;
                }
            }
            '"' => i = close_quote(chars, i + 1, nest + 1, work)?,
            '`' => i = close_tick(chars, i + 1, work)?,
            '$' if chars.get(i + 1) == Some(&'(') => i = close_paren(chars, i + 2, nest + 1, work)?,
            '(' => open += 1,
            ')' if open == 0 => return Some(i),
            ')' => open -= 1,
            _ => {}
        }
        i += 1;
    }
    None
}

/// The `"` that closes a string whose inside starts at `i`.
fn close_quote(chars: &[char], mut i: usize, nest: usize, work: &mut usize) -> Option<usize> {
    while let Some(&c) = chars.get(i) {
        *work = work.checked_sub(1)?;
        match c {
            '\\' => i += 1,
            '"' => return Some(i),
            '`' => i = close_tick(chars, i + 1, work)?,
            '$' if chars.get(i + 1) == Some(&'(') => i = close_paren(chars, i + 2, nest + 1, work)?,
            _ => {}
        }
        i += 1;
    }
    None
}

/// The backtick that closes one whose inside starts at `i`.
fn close_tick(chars: &[char], mut i: usize, work: &mut usize) -> Option<usize> {
    while let Some(&c) = chars.get(i) {
        *work = work.checked_sub(1)?;
        match c {
            '\\' => i += 1,
            '`' => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}

/// The word `$'…'` gives, from its first character on, read as bash reads
/// it: escapes are bytes (UTF-8 after, a broken one replaced) and a NUL ends
/// the value (`$'git\0x'` is `git`); where it ends.
fn ansi_c(chars: &[char], mut i: usize, word: &mut String) -> usize {
    let mut bytes: Vec<u8> = Vec::new();
    let mut utf8 = [0u8; 4];
    while let Some(&c) = chars.get(i) {
        i += 1;
        if c == '\'' {
            break;
        }
        if c != '\\' {
            bytes.extend_from_slice(c.encode_utf8(&mut utf8).as_bytes());
            continue;
        }
        let Some(&e) = chars.get(i) else { break };
        i += 1;
        let (radix, most) = match e {
            'x' => (16, 2),
            'u' => (16, 4),
            'U' => (16, 8),
            '0'..='7' => (8, 3),
            _ => (0, 0),
        };
        if radix > 0 {
            // An octal escape's first digit is `e` itself.
            let mut j = if radix == 8 { i - 1 } else { i };
            let mut value = 0u32;
            while j < i + most - usize::from(radix == 8) {
                let Some(digit) = chars.get(j).and_then(|d| d.to_digit(radix)) else {
                    break;
                };
                value = value * radix + digit;
                j += 1;
            }
            if j > i || radix == 8 {
                if matches!(e, 'u' | 'U') {
                    let one = char::from_u32(value).unwrap_or(char::REPLACEMENT_CHARACTER);
                    bytes.extend_from_slice(one.encode_utf8(&mut utf8).as_bytes());
                } else {
                    // A byte, as bash keeps it: `\547` is `g`.
                    bytes.push(value as u8);
                }
                i = j;
                continue;
            }
        }
        let byte = match e {
            'a' => 0x07,
            'b' => 0x08,
            'e' | 'E' => 0x1b,
            'f' => 0x0c,
            'n' => b'\n',
            'r' => b'\r',
            't' => b'\t',
            'v' => 0x0b,
            '\\' => b'\\',
            '\'' => b'\'',
            '"' => b'"',
            '?' => b'?',
            _ => {
                bytes.push(b'\\');
                bytes.extend_from_slice(e.encode_utf8(&mut utf8).as_bytes());
                continue;
            }
        };
        bytes.push(byte);
    }
    let value = bytes.split(|b| *b == 0).next().unwrap_or_default();
    word.push_str(&String::from_utf8_lossy(value));
    i
}

#[derive(Default)]
struct Lexer {
    commands: Vec<Simple>,
    current: Vec<Piece>,
    piped: bool,
    word: String,
    started: bool,
    /// The next word is a redirection's file: true for one written.
    redirect: Option<bool>,
    /// The next word ends a here-document (`<<-`: its lines may start with tabs).
    delimiter: Option<bool>,
    heredocs: Vec<(String, bool)>,
}

impl Lexer {
    fn end_word(&mut self) {
        if !self.started {
            return;
        }
        self.started = false;
        let word = std::mem::take(&mut self.word);
        if let Some(tabs) = self.delimiter.take() {
            self.heredocs.push((word, tabs));
            return;
        }
        self.current.push(match self.redirect.take() {
            Some(true) => Piece::Out(word),
            Some(false) => Piece::In(word),
            None => Piece::Word(word),
        });
    }

    fn end_command(&mut self, next_piped: bool) {
        self.end_word();
        self.redirect = None;
        if !self.current.is_empty() {
            self.commands
                .push((self.piped, std::mem::take(&mut self.current)));
        }
        self.piped = next_piped;
    }
}

/// A shell line's simple commands: split at `;`, `&`, `|`, `&&`, `||`, new
/// lines, `(`, `)`, `$(` and backticks, quotes and escapes taken away; a
/// redirection's file apart; a here-document's lines are its data and a
/// comment is skipped.
pub(super) fn lex(line: &str) -> Vec<Simple> {
    let work = &mut scan_allowance(line.len());
    let chars: Vec<char> = line.chars().collect();
    let mut lx = Lexer::default();
    let mut i = 0;
    let at = |i: usize| chars.get(i).copied();
    while let Some(c) = at(i) {
        match c {
            '\\' => {
                if let Some(next) = at(i + 1).filter(|n| *n != '\n') {
                    lx.word.push(next);
                    lx.started = true;
                }
                i += 2;
            }
            '\'' => {
                lx.started = true;
                i += 1;
                while let Some(q) = at(i).filter(|q| *q != '\'') {
                    lx.word.push(q);
                    i += 1;
                }
                i += 1;
            }
            '$' if at(i + 1) == Some('\'') => {
                lx.started = true;
                i = ansi_c(&chars, i + 2, &mut lx.word);
            }
            // `$"…"`, a string to translate: read as "…".
            '$' if at(i + 1) == Some('"') => i += 1,
            '"' => {
                lx.started = true;
                i += 1;
                while let Some(q) = at(i).filter(|q| *q != '"') {
                    // A substitution is a line of its own: kept whole, its quotes too.
                    let end = match (q, at(i + 1)) {
                        ('$', Some('(')) => close_paren(&chars, i + 2, 0, work),
                        ('`', _) => close_tick(&chars, i + 1, work),
                        _ => None,
                    };
                    if let Some(end) = end {
                        lx.word.extend(&chars[i..=end]);
                        i = end + 1;
                        continue;
                    }
                    match (q, at(i + 1)) {
                        ('\\', Some(n @ ('"' | '\\' | '$' | '`'))) => {
                            lx.word.push(n);
                            i += 2;
                        }
                        ('\\', Some('\n')) => i += 2,
                        _ => {
                            lx.word.push(q);
                            i += 1;
                        }
                    }
                }
                i += 1;
            }
            ' ' | '\t' | '\r' => {
                lx.end_word();
                i += 1;
            }
            '\n' => {
                lx.end_command(false);
                i += 1;
                for (end, tabs) in std::mem::take(&mut lx.heredocs) {
                    while i < chars.len() {
                        let stop = chars[i..]
                            .iter()
                            .position(|c| *c == '\n')
                            .map_or(chars.len(), |p| i + p);
                        let text: String = chars[i..stop].iter().collect();
                        i = stop + 1;
                        let text = if tabs {
                            text.trim_start_matches('\t')
                        } else {
                            text.as_str()
                        };
                        if text == end {
                            break;
                        }
                    }
                }
            }
            ';' | '(' | ')' | '`' => {
                lx.end_command(false);
                i += 1;
            }
            '$' if at(i + 1) == Some('(') => {
                lx.end_command(false);
                i += 2;
            }
            '&' if at(i + 1) == Some('>') => {
                lx.end_word();
                lx.redirect = Some(true);
                i += if at(i + 2) == Some('>') { 3 } else { 2 };
            }
            '&' => {
                lx.end_command(false);
                i += if at(i + 1) == Some('&') { 2 } else { 1 };
            }
            '|' => {
                let pipe = !matches!(at(i + 1), Some('|'));
                lx.end_command(pipe);
                i += if matches!(at(i + 1), Some('|' | '&')) {
                    2
                } else {
                    1
                };
            }
            '>' | '<' => {
                // A number right before is the descriptor, not a word.
                if lx.started && !lx.word.is_empty() && lx.word.chars().all(|d| d.is_ascii_digit())
                {
                    lx.word.clear();
                    lx.started = false;
                } else {
                    lx.end_word();
                }
                let next = at(i + 1);
                if c == '<' && next == Some('<') {
                    if at(i + 2) == Some('<') {
                        i += 3;
                    } else {
                        let tabs = at(i + 2) == Some('-');
                        lx.delimiter = Some(tabs);
                        i += if tabs { 3 } else { 2 };
                    }
                    continue;
                }
                if next == Some('(') {
                    lx.end_command(false);
                    i += 2;
                    continue;
                }
                i += 1;
                if c == '>' && matches!(at(i), Some('>' | '|')) {
                    i += 1;
                }
                if at(i) == Some('&') {
                    i += 1;
                    while at(i).is_some_and(|d| d.is_ascii_digit() || d == '-') {
                        i += 1;
                    }
                    continue;
                }
                lx.redirect = Some(c == '>');
            }
            '#' if !lx.started => {
                while at(i).is_some_and(|n| n != '\n') {
                    i += 1;
                }
            }
            _ => {
                lx.word.push(c);
                lx.started = true;
                i += 1;
            }
        }
    }
    lx.end_command(false);
    lx.commands
}
