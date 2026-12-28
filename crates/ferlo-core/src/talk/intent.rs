use super::*;

/// Lower case, without the accents Portuguese has, words only.
pub(super) fn words(text: &str) -> Vec<String> {
    text.chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'Á' | 'À' | 'Â' | 'Ã' => 'a',
            'é' | 'ê' | 'É' | 'Ê' => 'e',
            'í' | 'Í' => 'i',
            'ó' | 'ô' | 'õ' | 'Ó' | 'Ô' | 'Õ' => 'o',
            'ú' | 'Ú' => 'u',
            'ç' | 'Ç' => 'c',
            c => c.to_ascii_lowercase(),
        })
        .collect::<String>()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
}

const HELP: [&str; 5] = [
    "sabe fazer",
    "o que voce faz",
    "o que voce pode fazer",
    "what can you do",
    "what do you do",
];
const NOTE: [&str; 4] = ["anota", "anote", "anotar", "note"];
const MAKE: [&str; 10] = [
    "me", "cria", "crie", "criar", "create", "add", "adiciona", "adicione", "nova", "new",
];
const TASK: [&str; 4] = ["tarefa", "task", "tarefas", "tasks"];
const NOTES: [&str; 11] = [
    "anotei",
    "anotou",
    "anotado",
    "anotacao",
    "anotacoes",
    "nota",
    "notas",
    "notes",
    "obsidian",
    "vault",
    "obsidianbot",
];
const ORGANIZE: [&str; 6] = [
    "organiza",
    "organize",
    "organizar",
    "tag",
    "tags",
    "taguear",
];
const JIRA: [&str; 11] = [
    "card",
    "cards",
    "jira",
    "jirabot",
    "confluence",
    "pagina",
    "paginas",
    "issue",
    "issues",
    "sprint",
    "board",
];
const COMMENT: [&str; 4] = ["comenta", "comente", "comentar", "comment"];
const CLEAN: [&str; 8] = [
    "disco",
    "disk",
    "espaco",
    "limpeza",
    "cleanup",
    "cache",
    "caches",
    "armazenamento",
];
const CLEAN_FIRST: [&str; 6] = ["limpa", "limpar", "libera", "liberar", "clean", "free"];
const APPROVE: [&str; 5] = ["aprova", "aprove", "aprovar", "aprovo", "approve"];
const OPEN: [&str; 7] = ["abre", "abra", "abrir", "open", "mostra", "mostre", "show"];
const PR: [&str; 5] = ["pr", "prs", "pull", "pulls", "pullrequest"];

/// Each word as written (split at spaces), folded as `words` folds it.
fn keys(text: &str) -> Vec<String> {
    text.split_whitespace().map(|w| words(w).concat()).collect()
}

/// What follows the first `n` words, as written, without the ":" after them.
fn after(text: &str, n: usize) -> &str {
    let mut rest = text.trim_start();
    for _ in 0..n {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        rest = rest[end..].trim_start();
    }
    rest.trim_start_matches(|c: char| c.is_whitespace() || ":,;-–—".contains(c))
}

/// "anota: …", "nota rápida: …": its words.
fn note(text: &str, keys: &[String]) -> Option<String> {
    let first = keys.first()?.as_str();
    let n = if NOTE.contains(&first) {
        1
    } else if first == "nota" && keys.get(1).is_some_and(|k| k == "rapida") {
        2
    } else {
        return None;
    };
    let rest = after(text, n).trim();
    (!rest.is_empty()).then(|| rest.to_owned())
}

/// "cria (uma) tarefa …", "tarefa: …": what goes to the tasks.
fn task(text: &str, keys: &[String]) -> Option<String> {
    let at = keys
        .iter()
        .take(4)
        .position(|k| TASK.contains(&k.as_str()))?;
    // Before it, only asking for one: "a tarefa do deploy falhou?" is not.
    let before = &keys[..at];
    let asks = before
        .iter()
        .all(|k| MAKE.contains(&k.as_str()) || ["uma", "um", "a", "an"].contains(&k.as_str()))
        && (at == 0
            || before
                .iter()
                .any(|k| MAKE.contains(&k.as_str()) && k != "me"));
    if !asks {
        return None;
    }
    let mut rest = after(text, at + 1);
    if keys
        .get(at + 1)
        .is_some_and(|k| ["para", "pra", "de", "to", "for"].contains(&k.as_str()))
    {
        rest = after(rest, 1);
    }
    let rest = rest.trim();
    (!rest.is_empty()).then(|| rest.to_owned())
}

/// Names written like a key that are not one: "UTF-8", "GPT-4", "SHA-256".
const NOT_JIRA: [&str; 14] = [
    "UTF", "SHA", "GPT", "HTTP", "TLS", "SSL", "AES", "ISO", "RFC", "CVE", "MD", "IPV", "ES", "RSA",
];

/// A Jira key as written: "PROJ-12".
fn jira_key(text: &str) -> bool {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .filter_map(|token| token.split_once('-'))
        .any(|(project, number)| {
            (2..=10).contains(&project.len())
                && project
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                && project.starts_with(|c: char| c.is_ascii_uppercase())
                && !NOT_JIRA.contains(&project)
                && !number.is_empty()
                && number.chars().all(|c| c.is_ascii_digit())
        })
}

/// A pull request's number: "#812", "PR 812".
fn pr_number(text: &str, words: &[String]) -> Option<u32> {
    let hashed = text.split('#').skip(1).find_map(|rest| {
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    });
    hashed.or_else(|| {
        words
            .windows(2)
            .find(|pair| PR.contains(&pair[0].as_str()))
            .and_then(|pair| pair[1].parse().ok())
    })
}

/// What it does besides the music, the reminder, a question and work (21/12), in this order.
fn does(text: &str, words: &[String], now: At) -> Option<Intent> {
    let keys = keys(text);
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    if let Some(text) = note(text, &keys) {
        return Some(Intent::Note { text });
    }
    if let Some(text) = task(text, &keys) {
        let draft = task_words::read(&text, now);
        return Some(Intent::Task {
            text,
            title: draft.title,
            priority: draft.priority,
            day: draft.day,
            time: draft.time,
        });
    }
    let said = format!(" {} ", words.join(" "));
    let first = words.first().map_or("", String::as_str);
    if HELP.iter().any(|p| said.contains(&format!(" {p} ")))
        || (["ajuda", "help"].contains(&first) && words.len() <= 2)
    {
        return Some(Intent::Help);
    }
    let pr = has(&PR) || pr_number(text, &[]).is_some();
    let approve = words.iter().any(|w| APPROVE.contains(&w.as_str()));
    // "aprova" alone is the PRs'; "aprova o card…" is someone else's.
    if (approve && (pr || words.len() == 1)) || (pr && OPEN.contains(&first)) {
        return Some(Intent::Pr {
            number: pr_number(text, words),
            approve,
        });
    }
    if has(&NOTES) {
        return Some(Intent::Notes {
            organize: has(&ORGANIZE),
        });
    }
    if has(&JIRA) || jira_key(text) || (has(&COMMENT) && !pr) {
        return Some(Intent::Jira);
    }
    if has(&CLEAN) || (CLEAN_FIRST.contains(&first) && words.len() <= 3) {
        return Some(Intent::Clean);
    }
    None
}

/// A word for the music: short, and nothing else in it.
fn music(words: &[String]) -> Option<Play> {
    let rest: Vec<&str> = words
        .iter()
        .map(String::as_str)
        .filter(|w| {
            ![
                "a", "o", "musica", "music", "song", "the", "essa", "esta", "this",
            ]
            .contains(w)
        })
        .collect();
    let said = rest.join(" ");
    let play = match said.as_str() {
        "toca" | "tocar" | "play" | "continua" | "volta a tocar" | "resume" => Play::Play,
        "pausa" | "pausar" | "pause" | "para" | "parar" | "stop" => Play::Pause,
        "proxima" | "pula" | "pular" | "next" | "skip" => Play::Next,
        "anterior" | "volta" | "voltar" | "previous" | "back" => Play::Previous,
        _ => return None,
    };
    // "para" alone is a stop; "para o deploy" is something else.
    (words.len() <= 3).then_some(play)
}

/// Cues of two different actions on one line ("lê o PROJ-12 e me lembra
/// amanhã às 9h"): a card or a page, a task or a reminder, the notes, the disk.
fn mixed(text: &str, words: &[String]) -> bool {
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    [
        has(&REMIND) || has(&TASK),
        has(&JIRA) || has(&COMMENT) || jira_key(text),
        has(&NOTES) || has(&NOTE),
        has(&CLEAN),
    ]
    .into_iter()
    .filter(|&cue| cue)
    .count()
        > 1
}

/// Words that point at what was said before. Not "este"/"esta": folded,
/// "está" is one of them.
const POINTS: [&str; 43] = [
    "ele", "ela", "eles", "elas", "dele", "dela", "deles", "delas", "nele", "nela", "isso", "isto",
    "disso", "disto", "nisso", "esse", "essa", "esses", "essas", "desse", "dessa", "nesse",
    "nessa", "aquele", "aquela", "outro", "outra", "outros", "outras", "mesmo", "mesma", "tambem",
    "it", "its", "that", "this", "these", "those", "them", "other", "same", "too", "also",
];

/// A line that only makes sense with the one before: a word that points
/// back, or one that starts with "e"/"and" ("e o PROJ-13?").
fn follows_up(words: &[String]) -> bool {
    words
        .first()
        .is_some_and(|first| first == "e" || first == "and")
        || words.iter().any(|w| POINTS.contains(&w.as_str()))
}

/// Starring something of yours, which no bot does.
pub(super) const STAR: [&str; 12] = [
    "favorita",
    "favorite",
    "favoritar",
    "favoritos",
    "favorites",
    "desfavorita",
    "desfavorite",
    "desfavoritar",
    "unfavorite",
    "estrela",
    "star",
    "unstar",
];
/// Ferlo's bots, by name; and what of them is Ferlo's own to change.
const BOTS: [&str; 4] = ["jirabot", "obsidianbot", "bot", "bots"];
const OF_BOTS: [&str; 14] = [
    "modelo",
    "model",
    "haiku",
    "sonnet",
    "opus",
    "liga",
    "ligue",
    "ligar",
    "desliga",
    "desligue",
    "desligar",
    "conversa",
    "conversas",
    "chats",
];

/// About Ferlo itself, though it names a card, a note or a bot (23/12):
/// a favorite, a bot's model or switch, their conversations.
fn of_ferlo(words: &[String]) -> bool {
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    has(&STAR) || (has(&BOTS) && has(&OF_BOTS))
}

/// Reads the line at `now`: a task is read as the tasks will read it. `ai`,
/// Ferlo's AI is on: a line of several things is the model's to split.
/// `follows`, the conversation has earlier turns: a line that points back
/// is the model's too, which reads it with them; music stays the rules'.
pub fn intent(text: &str, now: At, ai: bool, follows: bool) -> Intent {
    let words = words(text);
    if let Some(play) = music(&words) {
        return Intent::Music { play };
    }
    if ai && follows && follows_up(&words) {
        return Intent::Follow;
    }
    if ai && (mixed(text, &words) || of_ferlo(&words)) {
        return Intent::Many;
    }
    // The reminder's word comes first: "me lembra…", "lembrete:…".
    if words.iter().take(2).any(|w| REMIND.contains(&w.as_str())) {
        return Intent::Remind;
    }
    if let Some(found) = does(text, &words, now) {
        return found;
    }
    let asks = text.trim_end().ends_with('?')
        || words
            .first()
            .is_some_and(|w| ASKING.contains(&w.as_str()) && w != "o")
        || words.starts_with(&["o".into(), "que".into()]);
    if asks {
        Intent::Question
    } else {
        Intent::Work
    }
}
