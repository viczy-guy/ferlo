use super::*;

/// What a message of yours asks of a pull request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asks {
    pub draft: bool,
    /// "branch nova": not on the one it is on.
    pub branch: bool,
}

const VERBS: [&str; 36] = [
    "sobe",
    "suba",
    "subir",
    "abre",
    "abra",
    "abrir",
    "cria",
    "crie",
    "criar",
    "manda",
    "mande",
    "mandar",
    "envia",
    "envie",
    "enviar",
    "faz",
    "faca",
    "fazer",
    "prepara",
    "prepare",
    "preparar",
    "atualiza",
    "atualize",
    "atualizar",
    "gera",
    "gere",
    "gerar",
    "open",
    "create",
    "make",
    "raise",
    "submit",
    "send",
    "push",
    "prepare",
    "update",
];
/// What may be between the verb and "PR": with any other word it is about
/// something of a pull request ("manda o resumo do PR"), not one.
const BETWEEN: [&str; 66] = [
    "o",
    "a",
    "os",
    "as",
    "um",
    "uma",
    "esse",
    "essa",
    "este",
    "esta",
    "isso",
    "isto",
    "tudo",
    "meu",
    "nova",
    "novo",
    "branch",
    "ramo",
    "e",
    "sobe",
    "suba",
    "abre",
    "abra",
    "cria",
    "crie",
    "subir",
    "abrir",
    "criar",
    "manda",
    "mudancas",
    "mudanca",
    "alteracoes",
    "alteracao",
    "arquivos",
    "codigo",
    "para",
    "pra",
    "pro",
    "no",
    "na",
    "num",
    "numa",
    "em",
    "ja",
    "aqui",
    "ai",
    "entao",
    "me",
    "de",
    "como",
    "rascunho",
    "draft",
    "the",
    "an",
    "this",
    "it",
    "my",
    "new",
    "changes",
    "to",
    "up",
    "as",
    "and",
    "open",
    "create",
    "code",
];
/// Before the verb, it is not asked, or not of Ferlo now.
const NOT_NOW: [&str; 38] = [
    "nao", "nunca", "sem", "antes", "se", "quando", "como", "devo", "posso", "vou", "quem",
    "amanha", "depois", "not", "don't", "dont", "didn't", "doesn't", "can't", "cannot", "won't",
    "couldn't", "never", "without", "before", "after", "if", "when", "how", "why", "what", "who",
    "did", "will", "should", "i'll", "tomorrow", "later",
];
/// After "PR", in the same sentence: it waits for something, or is not of
/// all that changed.
const LATER: [&str; 34] = [
    "depois", "apos", "quando", "se", "caso", "so", "somente", "apenas", "ate", "antes", "amanha",
    "ainda", "nao", "nunca", "sem", "menos", "exceto", "after", "when", "if", "once", "only",
    "until", "before", "tomorrow", "later", "yet", "not", "don't", "dont", "never", "without",
    "except", "unless",
];
/// After "sem": it goes with nobody to approve, all the same.
const NOBODY: [&str; 12] = [
    "reviewer",
    "reviewers",
    "revisor",
    "revisores",
    "revisao",
    "aprovador",
    "aprovadores",
    "aprovacao",
    "approver",
    "approvers",
    "ninguem",
    "pedir",
];
/// As soon as the agent is done is when it goes: said with nothing more, it waits for nothing else.
const WHEN_DONE: [&[&str]; 17] = [
    &["quando", "terminar"],
    &["quando", "terminar", "tudo"],
    &["quando", "acabar"],
    &["assim", "que", "terminar"],
    &["assim", "que", "acabar"],
    &["depois", "disso"],
    &["e", "depois"],
    &["when", "done"],
    &["when", "you're", "done"],
    &["when", "you", "are", "done"],
    &["when", "you", "finish"],
    &["when", "finished"],
    &["once", "done"],
    &["once", "you're", "done"],
    &["once", "you", "are", "done"],
    &["after", "that"],
    &["and", "then"],
];
const THEN: [&str; 6] = ["ja", "entao", "ai", "voce", "then", "you"];
/// Right after "PR", it is one that is there: "o PR da Ana", "abre o PR no navegador".
const OF_ONE: [&str; 15] = [
    "da", "do", "das", "dos", "de", "no", "na", "nesse", "neste", "of", "by", "from", "in", "on",
    "que",
];
/// But for how or where it is made: "o PR na branch nova", "the PR in draft".
const HOW: [&str; 7] = [
    "github", "branch", "ramo", "draft", "rascunho", "modo", "mode",
];
/// Said of the pull request before it, one that is new: then "de", "of"… say what it is about.
const NEW: [&str; 7] = ["um", "uma", "an", "a", "novo", "nova", "new"];
/// A question is an order only when it asks for the doing.
const PLEASE: [&str; 9] = [
    "pode", "poderia", "podia", "consegue", "can", "could", "would", "please", "favor",
];
/// A sentence after it that begins so takes it back, or waits.
const TAKES_BACK: [&str; 19] = [
    "mas", "so", "somente", "apenas", "espera", "espere", "aguarda", "aguarde", "cancela",
    "cancele", "esquece", "esqueca", "but", "only", "wait", "hold", "cancel", "forget", "actually",
];
/// "Não faça isso ainda": a no that is about it, not about a file.
const NO: [&str; 7] = ["nao", "nunca", "not", "don't", "dont", "never", "ainda"];
const ABOUT_IT: [&str; 11] = [
    "isso", "isto", "ainda", "agora", "pr", "it", "that", "yet", "now", "pull", "nada",
];
/// Right before the verb, it is what something is for, or what you do
/// ("o botão de criar PR", "dá para eu abrir o PR?"), not an order.
const ABOUT: [&str; 15] = [
    "de", "para", "pra", "eu", "botao", "tela", "opcao", "button", "screen", "option", "of", "i",
    "que", "that", "which",
];
/// "Quero que abra um PR": what you want of it.
const WANT: [&str; 5] = ["quero", "queria", "preciso", "gostaria", "favor"];

/// Whether `typed`, what you wrote yourself, asks for a pull request:
/// a verb of doing, then "PR", with nothing else between, and nothing after
/// that makes it wait. Quoted lines and code are not yours. When in doubt it
/// is no: the agent then asks. Whoever writes its texts reads the message
/// too, and has the last word ([`Words::now`]).
pub fn asks(typed: &str) -> Option<Asks> {
    let mut code = false;
    let mut found = false;
    let mut spoken = false;
    let folded = fold(typed).replace('’', "'");
    for line in folded.lines() {
        let line = line.trim();
        if line.starts_with("```") {
            code = !code;
        }
        if code || line.starts_with(['>', '`', '|', '<', '"', '“']) {
            continue;
        }
        for sentence in line.split_inclusive(['.', '!', ';', '?']) {
            // What is inside quotes is somebody's words.
            let own: String = sentence.split(['"', '“', '”', '`']).step_by(2).collect();
            let words: Vec<&str> = own
                .split(|c: char| !(c.is_alphanumeric() || matches!(c, '\'' | '#' | '-')))
                .filter(|w| !w.is_empty())
                .collect();
            let words = without_when_done(&words, spoken);
            spoken |= !words.is_empty();
            let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
            // "Só isso." takes nothing back.
            let short = matches!(
                words[..],
                ["so" | "somente" | "apenas", "isso"] | ["only" | "just", "that"]
            );
            if found
                && ((!short && words.first().is_some_and(|w| TAKES_BACK.contains(w)))
                    || (has(&NO) && has(&ABOUT_IT)))
            {
                return None;
            }
            if sentence.chars().count() <= MAX_SENTENCE
                && (!sentence.ends_with('?') || has(&PLEASE))
                && orders(&words)
            {
                found = true;
            }
        }
    }
    found.then(|| Asks {
        draft: folded.contains("rascunho") || has_word(&folded, "draft"),
        branch: [
            "branch nova",
            "nova branch",
            "new branch",
            "ramo novo",
            "novo ramo",
        ]
        .iter()
        .any(|w| folded.contains(w)),
    })
}

fn has_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric())
        .any(|w| w == word)
}

/// Without "quando terminar", "after that": the time it goes anyway. "Arruma,
/// depois sobe o PR" too, what comes next; `spoken`, there is something it
/// comes after.
fn without_when_done<'a>(words: &[&'a str], spoken: bool) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let rest = &words[at..];
        let ends = |n: usize| {
            rest.get(n)
                .is_none_or(|w| VERBS.contains(w) || PLEASE.contains(w) || THEN.contains(w))
        };
        let next = at > 0 && rest[0] == "depois" && rest.len() > 1 && ends(1);
        let said = WHEN_DONE
            .iter()
            .filter(|said| rest.starts_with(said) && ends(said.len()))
            .filter(|said| spoken || at > 0 || !matches!(said[0], "depois" | "after"))
            .map(|said| said.len())
            .max();
        match said {
            Some(n) => at += n,
            None if next => at += 1,
            None => {
                out.push(words[at]);
                at += 1;
            }
        }
    }
    out
}

fn orders(words: &[&str]) -> bool {
    words.iter().enumerate().any(|(i, word)| {
        let after = match (*word, words.get(i + 1)) {
            ("pr", _) => &words[i + 1..],
            ("pull", Some(next)) if next.starts_with("request") => &words[i + 2..],
            _ => return false,
        };
        // "abre o PR 45": one that exists.
        let named = after.first().is_some_and(|n| {
            n.trim_start_matches('#')
                .starts_with(|c: char| c.is_ascii_digit())
        });
        let new = i > 0 && NEW.contains(&words[i - 1]);
        let of_one = !new
            && after.first().is_some_and(|n| OF_ONE.contains(n))
            && !(matches!(after[0], "no" | "na" | "in" | "on" | "from")
                && after.iter().skip(1).take(2).any(|w| HOW.contains(w)));
        let later = after.iter().enumerate().any(|(n, w)| {
            let nobody = matches!(*w, "sem" | "without")
                && after.get(n + 1).is_some_and(|w| NOBODY.contains(w));
            LATER.contains(w) && !nobody
        });
        if named || of_one || later {
            return false;
        }
        let mut at = i;
        while at > 0 && BETWEEN.contains(&words[at - 1]) && !VERBS.contains(&words[at - 1]) {
            at -= 1;
        }
        let Some(verb) = at.checked_sub(1).filter(|v| VERBS.contains(&words[*v])) else {
            return false;
        };
        let wants = verb > 1 && words[verb - 1] == "que" && WANT.contains(&words[verb - 2]);
        let about = verb > 0 && ABOUT.contains(&words[verb - 1]) && !wants;
        !about && !words[..verb].iter().any(|w| NOT_NOW.contains(w))
    })
}

/// Said to the agent with that message: the sending is Ferlo's. Taken off
/// again wherever the message is shown ([`without_note`]).
pub const NOTE: &str = "\n\n<ferlo-note>The person asked for a pull request. Do everything else they ask. Do not create a branch, commit, push or open the pull request, and do not say it is done: Ferlo does it as soon as you finish, with the files changed in this conversation. End with one or two lines on what changed.</ferlo-note>";

/// Your message without Ferlo's own note at its end.
pub fn without_note(text: &str) -> &str {
    text.strip_suffix(NOTE).unwrap_or(text)
}

/// Whether your message speaks of sending code yourself ("dá um push"): a
/// push by the agent is then not one nobody asked for.
pub fn speaks_of_push(typed: &str) -> bool {
    let folded = fold(typed);
    folded.split(['.', '!', ';', '\n', ',']).any(|part| {
        has_word(part, "push")
            && !part
                .split_whitespace()
                .any(|w| NO.contains(&w) || matches!(w, "sem" | "without"))
    })
}

/// The variable [`no_push`] goes in.
pub const NO_PUSH: &str = "GIT_CONFIG_PARAMETERS";

/// For the environment of an agent that nobody at the screen can answer for
/// (Codex): a push to GitHub it was not asked for has nowhere to go, by the
/// addresses known and those of the folder's own `remotes`
/// (`git config --get-regexp`). Fetching stays as it is, but from a remote
/// with that same address written for pushing too. In the form every version
/// of Git reads.
pub fn no_push(remotes: &str) -> String {
    let mut to = vec![
        "https://github.com/",
        "https://www.github.com/",
        "git@github.com:",
        "ssh://git@github.com/",
        "ssh://git@ssh.github.com:443/",
    ];
    // An address of its own for pushing follows only the other rule.
    let mut own = Vec::new();
    for (key, url) in remotes.lines().filter_map(|l| l.split_once(' ')).take(200) {
        if repo_of(url).is_some() && !url.contains(char::is_control) {
            if key.ends_with(".pushurl") {
                own.push(url);
            } else {
                to.push(url);
            }
        }
    }
    let rules = |rule: &'static str, urls: Vec<&str>| {
        urls.iter()
            .map(|url| {
                let line = format!("url.ferlo-sends-it-when-you-ask://.{rule}={url}");
                format!("'{}'", line.replace('\'', r"'\''"))
            })
            .collect::<Vec<_>>()
    };
    [rules("pushInsteadOf", to), rules("insteadOf", own)]
        .concat()
        .join(" ")
}
