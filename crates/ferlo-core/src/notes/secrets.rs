//! The credential check (18/12, 20/12): a note with something shaped like
//! a credential shows a warning at its top and never goes to an AI. Two
//! levels, as decided in the Obsidian session: critical (a private key, an
//! AWS, GitHub or Slack key, a JWT, an address with its password) and
//! sensitive (a password word followed by its value; the word alone does
//! not count). Only where and what kind is said, never the value.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    PrivateKey,
    Aws,
    Github,
    Slack,
    Jwt,
    UrlPassword,
    Bearer,
    /// `password: …`, `senha = …`, `token: …`, `secret: …`, `api_key: …`.
    Assigned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Secret {
    pub kind: Kind,
    /// A key itself, to be changed where it came from; else only sensitive.
    pub critical: bool,
    /// Its line in the note, from 0.
    pub line: usize,
}

/// Words that, followed by `:` or `=` and a value, are a credential.
const WORDS: [&str; 10] = [
    "password",
    "passwd",
    "senha",
    "token",
    "secret",
    "api_key",
    "apikey",
    "api-key",
    "access_key",
    "private_key",
];

/// The first credential of the note, a critical one before any other.
pub fn find(text: &str) -> Option<Secret> {
    let mut sensitive = None;
    for (line, content) in text.lines().enumerate() {
        let found = spans(content);
        if let Some(span) = found.iter().find(|s| s.kind.is_critical()) {
            return Some(Secret {
                kind: span.kind,
                critical: true,
                line,
            });
        }
        if sensitive.is_none() {
            sensitive = found.first().map(|span| Secret {
                kind: span.kind,
                critical: false,
                line,
            });
        }
    }
    sensitive
}

/// Each kind of credential in `text` once, at its first line: the key kinds
/// first (21/12, the JiraBot's alerts).
pub fn every(text: &str) -> Vec<Secret> {
    let mut out: Vec<Secret> = Vec::new();
    for (line, content) in text.lines().enumerate() {
        for span in spans(content) {
            if !out.iter().any(|s| s.kind == span.kind) {
                out.push(Secret {
                    kind: span.kind,
                    critical: span.kind.is_critical(),
                    line,
                });
            }
        }
    }
    out.sort_by_key(|s| !s.critical);
    out
}

/// The credential of a note, in its text or in its place in the vault
/// (`path`, its folders and file name, which go to an AI as its title); one
/// only in the name is said at its first line, where a quick note's name
/// comes from.
pub fn in_note(path: &str, text: &str) -> Option<Secret> {
    // The bot sees the title without `.md`: a token read with it may not match.
    find(text)
        .or_else(|| find(path))
        .or_else(|| path.strip_suffix(".md").and_then(find))
}

impl Kind {
    /// A key itself, to be changed where it came from.
    pub fn is_critical(self) -> bool {
        !matches!(self, Self::Bearer | Self::Assigned)
    }
}

/// A credential's value in one line: its bytes, and what kind it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
}

/// What [`mask`] shows in place of a value.
pub const MASK: &str = "••••••••";

/// `text` with each credential's value as [`MASK`], the word or prefix that
/// names it kept (`password: ••••••••`, `ghp_••••••••`); a private key's
/// lines whole, its first and last kept.
pub fn mask(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    hidden(lines.iter().copied())
        .iter()
        .zip(&lines)
        .map(|(ranges, line)| {
            let mut out = String::new();
            let mut at = 0;
            for &(start, end) in ranges {
                out.push_str(&line[at..start]);
                out.push_str(MASK);
                at = end;
            }
            out.push_str(&line[at..]);
            out
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// What [`mask`] hides in each line, in its bytes, in order and apart: the
/// values, and the lines between a private key's first and last.
pub fn hidden<'a>(lines: impl IntoIterator<Item = &'a str>) -> Vec<Vec<(usize, usize)>> {
    let mut in_key = false;
    lines
        .into_iter()
        .map(|line| {
            if in_key {
                let end = line.find("-----END ");
                in_key = end.is_none();
                return Vec::from_iter(Some((0, end.unwrap_or(line.len()))).filter(|r| r.1 > 0));
            }
            let found = spans(line);
            // Its first line alone: the key is in the ones after it.
            in_key =
                found.iter().any(|s| s.kind == Kind::PrivateKey) && !line.contains("-----END ");
            let mut ranges: Vec<(usize, usize)> = found
                .iter()
                .filter(|s| s.end > s.start)
                .map(|s| (s.start, s.end))
                .collect();
            ranges.sort_unstable();
            let mut out: Vec<(usize, usize)> = Vec::new();
            for (start, end) in ranges {
                match out.last_mut() {
                    Some(last) if start <= last.1 => last.1 = last.1.max(end),
                    _ => out.push((start, end)),
                }
            }
            out
        })
        .collect()
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

/// Right after each place `needle` starts in `line` with no letter or digit before it.
fn after<'a>(line: &'a str, needle: &'a str) -> impl Iterator<Item = usize> + 'a {
    line.match_indices(needle)
        .filter(move |(at, _)| line[..*at].chars().next_back().is_none_or(|c| !is_word(c)))
        .map(move |(at, _)| at + needle.len())
}

/// How many of `rest`'s first characters pass `ok`: ASCII ones, so its bytes too.
fn run(rest: &str, ok: impl Fn(char) -> bool) -> usize {
    rest.chars().take_while(|&c| ok(c)).count()
}

/// Each credential in `line`, where its value is: the key kinds first, in
/// the order of [`Kind`].
pub fn spans(line: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut add = |kind, start, end| out.push(Span { kind, start, end });
    if line.contains("-----BEGIN ") && line.contains("PRIVATE KEY") {
        // A key on one line: its body, between its first dashes and its last.
        const HEAD: &str = "PRIVATE KEY-----";
        let start = line.find(HEAD).map_or(line.len(), |at| at + HEAD.len());
        let end = line[start..]
            .find("-----END")
            .map_or(line.len(), |at| start + at);
        add(Kind::PrivateKey, start, end);
    }
    for prefix in ["AKIA", "ASIA"] {
        for at in after(line, prefix) {
            let rest = &line[at..];
            if run(rest, |c| c.is_ascii_uppercase() || c.is_ascii_digit()) == 16
                && rest[16..].chars().next().is_none_or(|c| !is_word(c))
            {
                add(Kind::Aws, at, at + 16);
            }
        }
    }
    for prefix in ["ghp_", "gho_", "ghu_", "ghs_", "ghr_"] {
        for at in after(line, prefix) {
            let n = run(&line[at..], is_word);
            if n >= 30 {
                add(Kind::Github, at, at + n);
            }
        }
    }
    for at in after(line, "github_pat_") {
        let n = run(&line[at..], |c| is_word(c) || c == '_');
        if n >= 20 {
            add(Kind::Github, at, at + n);
        }
    }
    for at in after(line, "xox") {
        let rest = &line[at..];
        let mut chars = rest.chars();
        if matches!(chars.next(), Some('a' | 'b' | 'p' | 'r' | 's')) && chars.next() == Some('-') {
            let n = run(&rest[2..], |c| is_word(c) || c == '-');
            if n >= 10 {
                add(Kind::Slack, at + 2, at + 2 + n);
            }
        }
    }
    for at in after(line, "eyJ") {
        let n = run(&line[at..], |c| is_word(c) || matches!(c, '-' | '_' | '.'));
        let parts: Vec<&str> = line[at..at + n].split('.').collect();
        if parts.len() == 3
            && parts[0].len() >= 7
            && parts[1].starts_with("eyJ")
            && parts[1].len() >= 10
            && parts[2].len() >= 10
        {
            add(Kind::Jwt, at, at + n);
        }
    }
    for (at, _) in line.match_indices("://") {
        let rest = &line[at + 3..];
        let host = &rest[..rest
            .find(|c: char| c.is_whitespace() || c == '/')
            .unwrap_or(rest.len())];
        let pair = host
            .rsplit_once('@')
            .and_then(|(who, _)| who.split_once(':'));
        if let Some((user, password)) = pair.filter(|(u, p)| !u.is_empty() && !p.is_empty()) {
            let start = at + 3 + user.len() + 1;
            add(Kind::UrlPassword, start, start + password.len());
        }
    }
    // Lowercase ASCII keeps every byte where it was.
    let lower = line.to_ascii_lowercase();
    for at in after(&lower, "bearer ") {
        let n = run(&lower[at..], |c| is_word(c) || "-._~+/=".contains(c));
        if n >= 20 {
            add(Kind::Bearer, at, at + n);
        }
    }
    for word in WORDS {
        for at in after(&lower, word) {
            if let Some((start, end)) = assigned(&line[at..]) {
                add(Kind::Assigned, at + start, at + end);
            }
        }
    }
    out
}

/// After the word: `:` or `=` (its quotes and spaces aside), then a value
/// that is no placeholder: six characters, or four with a digit or a sign.
/// A quoted value is the whole of it, spaces and all; one not quoted ends
/// at the first space. Where the value is in `rest`, in bytes.
fn assigned(rest: &str) -> Option<(usize, usize)> {
    let whole = rest.len();
    let rest = rest.trim_start_matches(['"', '\'', ' ', '\t']);
    let rest = rest.strip_prefix([':', '='])?;
    let rest = rest.trim_start_matches(['=', ' ', '\t']);
    let base = whole - rest.len();
    // In single quotes a shell reads it as written: `$NAME` there is no variable.
    let literal = rest.starts_with('\'');
    let (value, start) = match rest.chars().next() {
        Some(quote @ ('"' | '\'')) => (quoted(&rest[1..], quote), base + 1),
        _ => (
            rest.split(char::is_whitespace)
                .next()
                .unwrap_or_default()
                .trim_end_matches(['"', '\'', ',', ';']),
            base,
        ),
    };
    if (!literal && reference(value))
        || value.starts_with(['<', '{', '(', '['])
        || value.chars().all(|c| "*x•.-_".contains(c))
    {
        return None;
    }
    let length = value.chars().count();
    let real = length >= 6
        || (length >= 4
            && value
                .chars()
                .any(|c| !c.is_alphabetic() && !c.is_whitespace()));
    real.then_some((start, start + value.len()))
}

/// A quoted value up to its closing quote; one after a `\\` is part of it.
fn quoted(text: &str, quote: char) -> &str {
    let mut escaped = false;
    for (at, c) in text.char_indices() {
        if c == quote && !escaped {
            return &text[..at];
        }
        escaped = c == '\\' && !escaped;
    }
    text
}

/// A variable's value, not one written here: `${…}`, `$(…)` or `$NAME` in
/// capitals, as environment variables are named; any other `$…` is literal.
fn reference(value: &str) -> bool {
    value.strip_prefix('$').is_some_and(|name| {
        name.starts_with(['{', '('])
            || (!name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(text: &str) -> Option<(Kind, bool)> {
        find(text).map(|s| (s.kind, s.critical))
    }

    // Made up, shaped like the real ones; none of them works anywhere.
    #[test]
    fn each_kind_of_key_is_critical() {
        assert_eq!(
            kind("-----BEGIN OPENSSH PRIVATE KEY-----"),
            Some((Kind::PrivateKey, true))
        );
        assert_eq!(
            kind("aws: AKIAABCDEFGHIJKLMNOP fim"),
            Some((Kind::Aws, true))
        );
        assert_eq!(
            kind(&format!("ghp_{}", "a1".repeat(18))),
            Some((Kind::Github, true))
        );
        assert_eq!(
            kind(&format!("x github_pat_{}", "Ab1_".repeat(6))),
            Some((Kind::Github, true))
        );
        assert_eq!(
            kind("slack xoxb-1234567890-abcdef"),
            Some((Kind::Slack, true))
        );
        assert_eq!(
            kind("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N"),
            Some((Kind::Jwt, true))
        );
        assert_eq!(
            kind("postgres://app:pa55word@db.local:5432/x"),
            Some((Kind::UrlPassword, true))
        );
    }

    #[test]
    fn a_password_word_counts_only_with_its_value() {
        for (text, found) in [
            ("senha: hunter22", true),
            ("Password = \"s3cr3t!\"", true),
            ("client_secret: abcdefgh", true),
            ("TOKEN=ab12", true),
            ("Authorization: Bearer abcdefghijklmnopqrstuvwxyz", true),
            ("a senha está no Keeper", false),
            ("senha: (no Keeper)", false),
            ("token: ${{ secrets.X }}", false),
            ("password: ********", false),
            ("tokens: 5", false),
            ("secretary: Joe", false),
            ("senha: veja", false),
            // Quoted, the whole value counts, spaces and all.
            ("password: \"my private passphrase\"", true),
            ("senha = 'cavalo bateria grampo'", true),
            ("\"token\": \"ab cd\",", false),
            // Shell-style, and a literal value that starts with `$`.
            ("export DB_PASSWORD=\"correct horse battery\"", true),
            ("export PASSWORD=hunter22", true),
            ("password: $ecretPass9", true),
            ("PASSWORD='$Summer2024'", true),
            ("PASSWORD='$SECRET123'", true),
            ("export PASSWORD=$DB_PASSWORD", false),
            ("password: \"${DB_PASS}\"", false),
            ("token=$(cat /run/secrets/token)", false),
        ] {
            assert_eq!(kind(text).map(|k| k.1), found.then_some(false), "{text}");
        }
    }

    #[test]
    fn a_credential_in_a_notes_name_counts_too() {
        let token = format!("ghp_{}", "a1".repeat(18));
        let named = in_note(&format!("Inbox/{token}.md"), "Só um lembrete.\n");
        assert_eq!(named.map(|s| (s.kind, s.line)), Some((Kind::Github, 0)));
        assert_eq!(
            in_note("Infra/Acessos.md", "linha\nsenha: hunter22").map(|s| s.line),
            Some(1),
            "the text's own line first"
        );
        assert_eq!(in_note("Infra/Senhas do Wi-Fi.md", "no Keeper"), None);
        // A JWT as the name: read without `.md`, as the bot gets it.
        let jwt = format!("eyJ{0}.eyJ{0}.{0}", "abcdefghij");
        assert!(in_note(&format!("Inbox/{jwt}.md"), "nada").is_some());
    }

    #[test]
    fn the_critical_one_wins_and_its_line_is_said() {
        let text = "# Acessos\nsenha: hunter22\nchave AKIAABCDEFGHIJKLMNOP";
        assert_eq!(
            find(text),
            Some(Secret {
                kind: Kind::Aws,
                critical: true,
                line: 2
            })
        );
        assert_eq!(
            find("AKIA123 curta, ghp_curto, eyJ só, https://x.com/a@b"),
            None
        );
        assert_eq!(find(""), None);
    }

    #[test]
    fn each_value_is_masked_and_the_word_that_names_it_kept() {
        let token = format!("ghp_{}", "a1".repeat(18));
        for (text, shown) in [
            ("password: hunter22".to_owned(), "password: ••••••••"),
            (
                "senha = 'cavalo bateria grampo' ok".into(),
                "senha = '••••••••' ok",
            ),
            (format!("x {token} y"), "x ghp_•••••••• y"),
            (
                format!("GRAFANA_GH_TOKEN={token}"),
                "GRAFANA_GH_TOKEN=••••••••",
            ),
            (
                "postgres://app:pa55word@db.local:5432/x".into(),
                "postgres://app:••••••••@db.local:5432/x",
            ),
            (
                "Authorization: Bearer abcdefghijklmnopqrstuvwxyz".into(),
                "Authorization: Bearer ••••••••",
            ),
            (
                "aws AKIAABCDEFGHIJKLMNOP fim".into(),
                "aws AKIA•••••••• fim",
            ),
            ("slack xoxb-1234567890-abcdef".into(), "slack xoxb-••••••••"),
            ("a senha está no Keeper".into(), "a senha está no Keeper"),
        ] {
            assert_eq!(mask(&text), shown, "{text}");
        }
    }

    #[test]
    fn a_private_keys_lines_are_masked_whole_between_its_first_and_last() {
        let text =
            "a\n-----BEGIN RSA PRIVATE KEY-----\nMIIEow\nabc\n-----END RSA PRIVATE KEY-----\nb";
        assert_eq!(
            mask(text),
            "a\n-----BEGIN RSA PRIVATE KEY-----\n••••••••\n••••••••\n-----END RSA PRIVATE KEY-----\nb"
        );
        // On one line, its body; with no end, the rest.
        assert_eq!(
            mask("-----BEGIN PRIVATE KEY-----MIIEow-----END PRIVATE KEY-----"),
            "-----BEGIN PRIVATE KEY-----••••••••-----END PRIVATE KEY-----"
        );
        assert_eq!(
            mask("-----BEGIN OPENSSH PRIVATE KEY-----\nb3Blbn\nmais"),
            "-----BEGIN OPENSSH PRIVATE KEY-----\n••••••••\n••••••••"
        );
    }

    #[test]
    fn two_values_on_a_line_are_hidden_apart_and_one_inside_another_once() {
        let line = "senha: hunter22 e token=abc123";
        let hide = hidden([line]);
        assert_eq!(hide[0].len(), 2);
        assert_eq!(mask(line), "senha: •••••••• e token=••••••••");
        let token = format!("ghp_{}", "a1".repeat(18));
        assert_eq!(hidden([format!("token: {token}").as_str()])[0].len(), 1);
    }

    #[test]
    fn every_kind_is_found_once_at_its_first_line_the_keys_first() {
        let text = "# Acessos\nsenha: hunter22\nchave AKIAABCDEFGHIJKLMNOP\noutra senha: abcdef1";
        let found: Vec<(Kind, bool, usize)> = every(text)
            .iter()
            .map(|s| (s.kind, s.critical, s.line))
            .collect();
        assert_eq!(found, [(Kind::Aws, true, 2), (Kind::Assigned, false, 1)]);
        assert!(every("nada aqui").is_empty());
    }

    #[test]
    fn an_escaped_quote_inside_a_quoted_value_is_masked_with_it() {
        let shown = mask(r#"password="Ab3\"kZ9!rest-of-it""#);
        assert!(
            !shown.contains("kZ9") && !shown.contains("rest-of-it"),
            "{shown}"
        );
    }
}
