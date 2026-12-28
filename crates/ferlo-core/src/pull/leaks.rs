use super::*;

/// Something that looks like a credential in what would go: where, never its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Leak {
    /// From the repository's top until it is shown, then from the folder.
    pub file: String,
    pub line: usize,
    /// It is outside the conversation's folder: nothing there opens it.
    pub outside: bool,
    /// From the repository's top, whatever `file` shows.
    #[serde(skip)]
    pub top: String,
    /// The line as it is, to know the one you said is no password.
    #[serde(skip)]
    pub text: String,
}

/// The credentials on the lines a change adds (`git diff -U0`, `git log -p
/// --cc -U0`: a merge shows what neither side had), but those of `fine`, a
/// file and its line's text.
pub fn leaks(diff: &str, fine: &[(String, String)]) -> Vec<Leak> {
    let mut out = Vec::new();
    let mut file = String::new();
    // Lines still to come of the hunk, on each side it comes from and on the
    // new one: inside it, "+++ b/x" is an added line.
    let (mut old, mut new, mut at) = (Vec::<usize>::new(), 0usize, 0usize);
    for line in diff.split('\n') {
        if new > 0 || old.iter().any(|n| *n > 0) {
            if line.starts_with('\\') {
                continue;
            }
            let signs = line.as_bytes().get(..old.len()).unwrap_or_default();
            let gone = signs.contains(&b'-');
            for (left, sign) in old.iter_mut().zip(signs) {
                // Gone: from the sides it says. There: on those it does not call new.
                if (gone && *sign == b'-') || (!gone && *sign != b'+') {
                    *left = left.saturating_sub(1);
                }
            }
            if !gone {
                if signs.contains(&b'+') {
                    note(&mut out, &file, at, &line[signs.len()..], fine);
                }
                new = new.saturating_sub(1);
                at += 1;
            }
        } else if let Some(name) = line.strip_prefix("+++ ") {
            let name = name.trim_end_matches(['\t', '\r']).trim_matches('"');
            file = name.strip_prefix("b/").unwrap_or(name).to_owned();
        } else if let Some((was, now)) = hunk(line) {
            old = was;
            (at, new) = now;
        }
        if out.len() == MAX_LEAKS {
            break;
        }
    }
    out
}

/// The same in a file that is all new.
pub fn leaks_in(file: &str, text: &str, fine: &[(String, String)]) -> Vec<Leak> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        note(&mut out, file, i + 1, line, fine);
        if out.len() == MAX_LEAKS {
            break;
        }
    }
    out
}

fn note(out: &mut Vec<Leak>, file: &str, line: usize, text: &str, fine: &[(String, String)]) {
    let text = text.trim_end_matches('\r');
    if spans(text).iter().any(|s| written(file, text, s))
        && !fine.iter().any(|(f, t)| f == file && t == text)
    {
        out.push(Leak {
            file: file.to_owned(),
            line,
            outside: false,
            top: file.to_owned(),
            text: text.to_owned(),
        });
    }
}

/// Files that hold values and no code: there, `password: …` is one as it is.
const SETTINGS: [&str; 19] = [
    "sh",
    "bash",
    "zsh",
    "fish",
    "ps1",
    "bat",
    "cmd",
    "env",
    "yml",
    "yaml",
    "ini",
    "conf",
    "cfg",
    "properties",
    "toml",
    "tfvars",
    "json",
    "xml",
    "npmrc",
];
const PROSE: [&str; 4] = ["md", "mdx", "txt", "rst"];
/// A settings file that shows how one is filled in (".env.example").
const MODELS: [&str; 4] = ["example", "sample", "template", "dist"];

/// Whether a span is a value written there. A key is, by its shape. After
/// `password:` a program has mostly names (`token = read()`): one counts
/// only as a text in quotes, with a digit or a sign in it.
fn written(file: &str, text: &str, span: &Span) -> bool {
    let value = &text[span.start..span.end];
    // Where one goes, not one: `postgres://${user}:${pass}@…`, `:$PASS@`, `:<password>@`.
    if span.kind == Kind::UrlPassword {
        let inside = |from: &str, to: char| value.starts_with(from) && value.ends_with(to);
        let named = value.strip_prefix('$').is_some_and(|name| {
            name.chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        });
        return !(inside("<", '>')
            || inside("{", '}')
            || inside("${", '}')
            || inside("$(", ')')
            || matches!(value, "%s" | "***")
            || named);
    }
    if span.kind != Kind::Assigned {
        return true;
    }
    let name = file.rsplit('/').next().unwrap_or(file).to_ascii_lowercase();
    let ends = name.rsplit_once('.').map_or("", |(_, ends)| ends);
    let strong = value
        .chars()
        .any(|c| c.is_ascii_digit() || "!@#$%&*?+=".contains(c));
    let whole = !value.contains(char::is_whitespace);
    if MODELS.contains(&ends) {
        return strong && whole;
    }
    if SETTINGS.contains(&ends) || name.starts_with(".env") || !name.contains('.') {
        // A label in a table of texts: `"password": "Password"`.
        let bare = value.trim_matches(['"', '\'', '`', ',']);
        return strong
            || !(bare.starts_with(char::is_uppercase)
                && bare.chars().skip(1).all(char::is_lowercase));
    }
    let quoted = text[..span.start].ends_with(['"', '\'', '`']) || value.starts_with('`');
    (quoted || PROSE.contains(&ends)) && strong && whole
}

/// "@@ -3,2 +5 @@ …", a merge's "@@@ -1 -2,3 +4 @@@ …": lines taken from
/// each side; where the new ones start and how many.
fn hunk(line: &str) -> Option<(Vec<usize>, (usize, usize))> {
    let sides = line
        .bytes()
        .take_while(|b| *b == b'@')
        .count()
        .checked_sub(1)
        .filter(|n| *n > 0)?;
    let mut words = line.get(sides + 1..)?.strip_prefix(' ')?.split(' ');
    let pair = |word: &str| -> Option<(usize, usize)> {
        match word.split_once(',') {
            Some((at, n)) => Some((at.parse().ok()?, n.parse().ok()?)),
            None => Some((word.parse().ok()?, 1)),
        }
    };
    let old = (0..sides)
        .map(|_| Some(pair(words.next()?.strip_prefix('-')?)?.1))
        .collect::<Option<Vec<_>>>()?;
    Some((old, pair(words.next()?.strip_prefix('+')?)?))
}
