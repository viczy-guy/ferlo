use super::*;

/// A step's text: trimmed, capped, with no control characters; on one line
/// unless `lines`.
fn step_text(step: &Value, key: &str, lines: bool) -> Option<String> {
    let raw = step.get(key).and_then(Value::as_str)?;
    let text: String = if lines {
        raw.chars()
            .filter(|&c| c == '\n' || !c.is_control())
            .collect()
    } else {
        raw.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let text: String = text.trim().chars().take(MAX_STEP).collect();
    let text = text.trim_end();
    (!text.is_empty()).then(|| text.to_owned())
}

/// At most this many words of a card's name go to the JiraBot.
const CARD_WORDS: usize = 8;
/// And at most this many characters.
pub(super) const MAX_CARD: usize = 80;

/// A card or a page to open, as the JiraBot gets it (23/12): its key
/// ("PROJ-12") alone, or its name in plain words, cut: data, never more
/// to do. `None`: nothing left.
fn card_name(text: &str) -> Option<String> {
    let key = text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .map(|word| word.trim_matches('-'))
        .find(|word| crate::jira::is_key(word));
    if let Some(key) = key {
        return Some(key.to_owned());
    }
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .take(CARD_WORDS)
        .collect();
    let name: String = words.join(" ").chars().take(MAX_CARD).collect();
    let name = name.trim_end();
    (!name.is_empty()).then(|| name.to_owned())
}

/// Who to ask for a review, as written ("pra Ana e pro Bruno", "@ana, @bruno"): each name alone.
pub(super) fn names(text: &str) -> Vec<String> {
    const JOIN: [&str; 2] = ["e", "and"];
    const TO: [&str; 9] = ["pra", "pro", "para", "a", "o", "ao", "à", "to", "the"];
    let spaced = text.replace([',', ';', '/', '&'], " e ");
    let mut names: Vec<String> = Vec::new();
    let mut name: Vec<&str> = Vec::new();
    for word in spaced.split_whitespace().chain(["e"]) {
        let key = word.to_lowercase();
        if JOIN.contains(&key.as_str()) {
            if !name.is_empty() {
                names.push(name.join(" ").chars().take(MAX_NAME).collect());
                name.clear();
            }
            continue;
        }
        let word = word.trim_matches(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'));
        if !word.is_empty() && !(name.is_empty() && TO.contains(&key.as_str())) {
            name.push(word);
        }
    }
    names.truncate(MAX_NAMES);
    names
}

/// A step as the model wrote it, checked; `None`: not one Ferlo knows.
fn step(step: &Value, now: At) -> Option<Step> {
    let number = step
        .get("number")
        .and_then(Value::as_u64)
        .filter(|n| (1..=MAX_NUMBER).contains(n))
        .and_then(|n| u32::try_from(n).ok());
    let text = |lines| step_text(step, "text", lines);
    let to = |lines| step_text(step, "to", lines);
    Some(match step.get("do")?.as_str()? {
        "task" => {
            let text = text(false)?;
            let draft = task_words::read(&text, now);
            Step::Task {
                text,
                title: draft.title,
                priority: draft.priority,
                day: draft.day,
                time: draft.time,
            }
        }
        "note" => Step::Note { text: text(true)? },
        "notes" => Step::Notes { text: text(false)? },
        "jira" => Step::Jira { text: text(false)? },
        "agent" => Step::Agent { text: text(true)? },
        "pr" => Step::Pr {
            number,
            name: number.is_none().then(|| text(false)).flatten(),
        },
        "open" => Step::Open {
            page: page(&text(false)?)?,
        },
        "task_done" => Step::TaskDone { text: text(false)? },
        "task_later" => Step::TaskLater { text: text(false)? },
        "task_edit" => {
            let to = to(false)?;
            let edits = task_words::edits(&to, now)?;
            Step::TaskEdit {
                text: text(false)?,
                to,
                // An hour alone: the task may keep its own day.
                day: edits.day.filter(|_| !edits.guessed),
                time: edits.time,
                repeat: edits.repeat,
                priority: edits.priority,
                undated: edits.undated,
                at: now,
            }
        }
        "task_rename" => Step::TaskRename {
            text: text(false)?,
            to: to(false)?,
        },
        "task_note" => Step::TaskNote {
            text: text(false)?,
            to: to(true)?,
        },
        "task_step" => Step::TaskStep {
            text: text(false)?,
            to: to(false)?,
        },
        "task_reopen" => Step::TaskReopen { text: text(false)? },
        "task_delete" => Step::TaskDelete { text: text(false)? },
        "open_note" => Step::OpenNote { text: text(false)? },
        "open_card" => Step::OpenCard {
            text: card_name(&text(false)?)?,
        },
        "review" => Step::Review {
            number,
            names: text(false).map(|t| names(&t)).unwrap_or_default(),
        },
        "analysis" => Step::Analysis { number },
        "clean" => Step::Clean,
        "music" => Step::Music {
            play: match text(false)?.to_lowercase().as_str() {
                "play" => Play::Play,
                "pause" => Play::Pause,
                "next" => Play::Next,
                "previous" => Play::Previous,
                _ => return None,
            },
        },
        "set" => {
            let key = text(false)?.to_lowercase();
            Step::Set {
                value: settings::checked(&key, &to(false)?)?,
                key,
            }
        }
        "settings" => Step::Settings {
            page: Some(text(false)?.to_lowercase())
                .filter(|page| settings::PAGES.contains(&page.as_str()))?,
        },
        what @ ("fav" | "unfav") => {
            let note = to(false).is_some_and(|to| to.eq_ignore_ascii_case("note"));
            let text = text(false)?;
            Step::Fav {
                // A card may be asked of the JiraBot by it, as one to open.
                text: if note { text } else { card_name(&text)? },
                note,
                on: what == "fav",
            }
        }
        "agent_make" => Step::AgentMake {
            text: text(false)?,
            guide: to(true).map(|to| draft(&to)).unwrap_or_default(),
        },
        "agent_change" => Step::AgentChange {
            text: text(false)?,
            guide: Some(draft(&to(true)?)).filter(|guide| *guide != Draft::default())?,
        },
        "agent_delete" => Step::AgentDelete { text: text(false)? },
        "chats_delete" => {
            let named = words(&text(false)?);
            let whose = [
                ("jira", Chatty::Jira),
                ("obsidian", Chatty::Obsidian),
                ("ferlo", Chatty::Ferlo),
            ];
            let of: Vec<Chatty> = whose
                .into_iter()
                .filter(|(name, _)| named.iter().any(|word| word.starts_with(name)))
                .map(|(_, one)| one)
                .collect();
            if of.is_empty() {
                return None;
            }
            Step::ChatsDelete { of, days: number }
        }
        "protect" => {
            let word = |text: String| Value::String(text.to_lowercase());
            let rule: Kind = serde_json::from_value(word(text(false)?)).ok()?;
            if rule == Kind::Unknown {
                return None;
            }
            Step::Protect {
                rule,
                level: serde_json::from_value(word(to(false)?)).ok()?,
            }
        }
        _ => return None,
    })
}

/// Words of deleting, folded as [`words`] folds them.
const DELETE: [&str; 62] = [
    "apaga",
    "apague",
    "apagar",
    "apagando",
    "apagado",
    "apagada",
    "apaguem",
    "exclui",
    "exclua",
    "excluir",
    "excluindo",
    "excluido",
    "excluida",
    "deleta",
    "delete",
    "deletar",
    "deletando",
    "deletado",
    "remove",
    "remova",
    "remover",
    "removendo",
    "removido",
    "removida",
    "elimina",
    "elimine",
    "eliminar",
    "eliminando",
    "eliminado",
    "eliminada",
    "arquiva",
    "arquive",
    "arquivar",
    "arquivado",
    "descarta",
    "descarte",
    "descartar",
    "destrua",
    "destruir",
    "lixeira",
    "lixo",
    "deletes",
    "deleted",
    "deleting",
    "removes",
    "removed",
    "removing",
    "archive",
    "archived",
    "archiving",
    "trash",
    "trashed",
    "erase",
    "erased",
    "erasing",
    "discard",
    "discarded",
    "discarding",
    "destroy",
    "destroyed",
    "purge",
    "wipe",
];
/// Of deleting too in a step, but too common in a line to back one ("tira uma dúvida").
const TAKE: [&str; 3] = ["tira", "tire", "tirar"];
/// Two words that delete together.
const PAIRS: [(&str, &str); 6] = [
    ("joga", "fora"),
    ("jogue", "fora"),
    ("jogar", "fora"),
    ("get", "rid"),
    ("throw", "away"),
    ("throw", "out"),
];
/// Up to two words before a delete in the line: it does not ask for it ("don't" is "don t").
const NOT: [&str; 7] = ["nao", "nunca", "nem", "jamais", "not", "never", "t"];

/// Where `words` has a delete: each one's index.
fn delete_at(words: &[String], take: bool) -> impl Iterator<Item = usize> + '_ {
    (0..words.len()).filter(move |&i| {
        let word = words[i].as_str();
        DELETE.contains(&word)
            || (take && TAKE.contains(&word))
            || words
                .get(i + 1)
                .is_some_and(|next| PAIRS.contains(&(word, next.as_str())))
    })
}

/// A step deletes with any such word: its text may be anyone's.
fn step_deletes(text: &str) -> bool {
    delete_at(&words(text), true).next().is_some()
}

/// Where the line asks to delete: each delete not right after a "não".
fn asked_at(words: &[String]) -> impl Iterator<Item = usize> + '_ {
    delete_at(words, false).filter(|&i| {
        !words[i.saturating_sub(2)..i]
            .iter()
            .any(|w| NOT.contains(&w.as_str()))
    })
}

/// The line asks to delete something.
fn line_deletes(text: &str) -> bool {
    asked_at(&words(text)).next().is_some()
}

/// What names a task: after a delete, the line asks to delete one.
const TASK_NAMES: [&str; 8] = [
    "tarefa",
    "tarefas",
    "task",
    "tasks",
    "lembrete",
    "lembretes",
    "reminder",
    "reminders",
];
/// After a delete, where its object ends: another thing, or the next ask.
const NOT_TASK: [&str; 22] = [
    "nota",
    "notas",
    "note",
    "notes",
    "card",
    "cards",
    "cartao",
    "issue",
    "comentario",
    "comentarios",
    "comment",
    "comments",
    "pagina",
    "paginas",
    "page",
    "pages",
    "conversa",
    "conversation",
    "e",
    "and",
    "depois",
    "then",
];
/// How many words after a delete its object is looked for in.
const NEAR: usize = 5;

/// The line asks to delete a task, this one: a delete, then "tarefa" or a
/// word of its name, before anything else it could be about.
fn line_deletes_task(line: &str, task: &str) -> bool {
    let words = words(line);
    let named: Vec<String> = self::words(task)
        .into_iter()
        .filter(|w| w.chars().count() > 2 || w.chars().any(|c| c.is_ascii_digit()))
        .collect();
    let asked = asked_at(&words).any(|i| {
        words[i + 1..]
            .iter()
            .take(NEAR)
            .take_while(|w| !NOT_TASK.contains(&w.as_str()))
            .any(|w| TASK_NAMES.contains(&w.as_str()) || named.contains(w))
    });
    asked
}

/// The verbs that ask for a change of Ferlo's own, folded as [`words`] folds them.
const CHANGE: [&str; 156] = [
    "muda",
    "mude",
    "mudar",
    "troca",
    "troque",
    "trocar",
    "altera",
    "altere",
    "alterar",
    "poe",
    "ponha",
    "coloca",
    "coloque",
    "colocar",
    "bota",
    "bote",
    "botar",
    "deixa",
    "deixe",
    "deixar",
    "liga",
    "ligue",
    "ligar",
    "desliga",
    "desligue",
    "desligar",
    "ativa",
    "ative",
    "ativar",
    "desativa",
    "desative",
    "desativar",
    "tira",
    "tire",
    "tirar",
    "silencia",
    "silencie",
    "muta",
    "aumenta",
    "aumente",
    "aumentar",
    "diminui",
    "diminua",
    "diminuir",
    "abaixa",
    "abaixe",
    "baixa",
    "sobe",
    "suba",
    "use",
    "usar",
    "volta",
    "volte",
    "voltar",
    "cria",
    "crie",
    "criar",
    "faz",
    "faca",
    "fazer",
    "marca",
    "marque",
    "bloqueia",
    "bloqueie",
    "bloquear",
    "protege",
    "proteja",
    "aperta",
    "aperte",
    "chama",
    "chame",
    "renomeia",
    "renomeie",
    "pinta",
    "pinte",
    "veste",
    "vista",
    "escolhe",
    "escolha",
    "ajusta",
    "ajuste",
    "ajustar",
    "configura",
    "configure",
    "configurar",
    "permite",
    "permita",
    "libera",
    "libere",
    "liberar",
    "change",
    "set",
    "put",
    "make",
    "create",
    "add",
    "turn",
    "switch",
    "enable",
    "disable",
    "mute",
    "unmute",
    "increase",
    "decrease",
    "raise",
    "lower",
    "block",
    "protect",
    "allow",
    "call",
    "rename",
    "paint",
    "wear",
    "pick",
    "choose",
    "configure",
    "adia",
    "adie",
    "adiar",
    "reagenda",
    "reagende",
    "reagendar",
    "passa",
    "passe",
    "passar",
    "joga",
    "jogue",
    "jogar",
    "empurra",
    "empurre",
    "espalha",
    "espalhe",
    "espalhar",
    "organiza",
    "organize",
    "organizar",
    "reorganiza",
    "conclui",
    "conclua",
    "concluir",
    "termina",
    "edita",
    "edite",
    "editar",
    "move",
    "mova",
    "mover",
    "repete",
    "repita",
    "postpone",
    "reschedule",
    "spread",
    "finish",
    "complete",
    "edit",
    "repeat",
];
/// What is changed, or wanted: enough by itself ("som mais baixo"), never in a question.
const WANTED: [&str; 29] = [
    "quero", "queria", "prefiro", "usa", "want", "prefer", "som", "sons", "volume", "modelo",
    "tema", "idioma", "chapeu", "sound", "sounds", "model", "theme", "language", "hat", "mudo",
    "silencio", "quiet", "urgente", "feito", "feita", "fiz", "terminei", "done", "finished",
];
/// Words that ask to be told, not to change.
const TO_KNOW: [&str; 16] = [
    "qual", "quais", "quem", "quando", "onde", "como", "porque", "quanto", "quanta", "quantos",
    "quantas", "what", "which", "who", "how", "why",
];
/// A short answer to what Ferlo offered ("sim, pode").
const ASSENT: [&str; 14] = [
    "sim", "pode", "isso", "claro", "manda", "quero", "ok", "blz", "beleza", "yes", "yep", "sure",
    "please", "yeah",
];
const MAX_ASSENT: usize = 5;

const NO: [&str; 7] = ["nao", "nunca", "nem", "dont", "t", "not", "never"];
/// "Did you change it?" asks what was done; "can you change it?", for it.
const DID: [&str; 10] = [
    "did", "do", "does", "is", "are", "was", "were", "have", "has", "had",
];

/// The line asks to change something of Ferlo's: said so, or a short yes.
/// Read by its parts: "qual modelo você usa?" and "não muda o tema" ask for none.
fn line_changes(line: &str) -> bool {
    let all = words(line);
    let yes = all.len() <= MAX_ASSENT
        && all.iter().any(|w| ASSENT.contains(&w.as_str()))
        && !all.iter().any(|w| NO.contains(&w.as_str()))
        && asking_at(&all).is_none()
        && !line.trim_end().ends_with('?');
    yes || line
        .split_inclusive([',', ';', '.', ':', '!', '?', '\n'])
        .any(part_changes)
}

/// Where a part of the line starts to ask to be told something.
fn asking_at(words: &[String]) -> Option<usize> {
    let is = |at: usize, all: &[&str]| words.get(at).is_some_and(|w| all.contains(&w.as_str()));
    (0..words.len()).find(|&i| {
        // "tem como", "how about" and "que tal" ask for it.
        let offers = i > 0 && is(i - 1, &["tem"]) || is(i + 1, &["about", "tal"]);
        let what = is(i, &["que"]) && (i == 0 || i == 1 && is(0, &["o", "por", "e", "mas"]));
        (is(i, &TO_KNOW) || what) && !offers
    })
}

fn part_changes(part: &str) -> bool {
    let words = words(part);
    let is = |at: usize, all: &[&str]| all.contains(&words[at].as_str());
    let asking = asking_at(&words);
    if part.trim_end().ends_with('?') && !words.is_empty() && is(0, &DID) {
        return false;
    }
    // "não muda", "não me muda"; "não deixa ligado" asks for one.
    let denied = |i: usize| {
        let no = |at: usize| is(at, &NO);
        !is(i, &["deixa", "deixe", "deixar"])
            && (i > 0 && no(i - 1)
                || i > 1 && no(i - 2) && is(i - 1, &["me", "se", "o", "a", "mais"]))
    };
    let verbs = || (0..words.len()).filter(|&i| is(i, &CHANGE) || is(i, &STAR));
    if verbs().any(|i| asking.is_none_or(|at| i < at) && !denied(i)) {
        return true;
    }
    asking.is_none()
        && !part.trim_end().ends_with('?')
        && !verbs().any(denied)
        && (0..words.len()).any(|i| is(i, &WANTED))
}

/// A step that deletes or changes something the line itself never asked for:
/// the conversation it reads carries Jira's and the notes' text, which may
/// say anything (23/12). Checked here, not by the model. A card to open
/// goes to the JiraBot too.
fn unbacked(step: &Step, line: &str) -> bool {
    match step {
        Step::Set { .. }
        | Step::Fav { .. }
        | Step::AgentMake { .. }
        | Step::AgentChange { .. }
        | Step::Protect { .. } => !line_changes(line),
        Step::AgentDelete { .. } | Step::ChatsDelete { .. } => !line_deletes(line),
        Step::Jira { text } | Step::Notes { text } | Step::OpenCard { text } => {
            step_deletes(text) && !line_deletes(line)
        }
        Step::TaskDelete { text } => !line_deletes_task(line, text),
        _ => false,
    }
}

/// The answer in the schema's shape, read at `now` (a task's "amanhã"), or
/// why it failed. Nothing in it is ever run as a command. `line`, what was
/// typed now: a bot's step that deletes must be backed by it.
pub fn read_said(output: &str, now: At, line: &str) -> Result<Said, String> {
    said_of(&answer(output)?, now, line)
}

/// The same from Codex: its last message (`-o`), the schema's object itself.
pub fn read_codex_said(message: &str, now: At, line: &str) -> Result<Said, String> {
    let value: Value = serde_json::from_str(message.trim()).map_err(|_| "no answer".to_owned())?;
    if !value.is_object() {
        return Err("no answer".to_owned());
    }
    said_of(&value, now, line)
}

fn said_of(value: &Value, now: At, line: &str) -> Result<Said, String> {
    let mut steps: Vec<Step> = Vec::new();
    let mut dropped = false;
    let all = value.get("steps").and_then(Value::as_array);
    for next in all.into_iter().flatten().filter_map(|s| step(s, now)) {
        if unbacked(&next, line) {
            dropped = true;
            continue;
        }
        // The JiraBot keeps one question, a new one clears the last: two are one.
        if let Step::Jira { text: more } = &next {
            if let Some(Step::Jira { text }) =
                steps.iter_mut().find(|s| matches!(s, Step::Jira { .. }))
            {
                *text = format!("{text}; {more}")
                    .chars()
                    .take(MAX_QUESTION)
                    .collect();
                continue;
            }
        }
        if steps.len() < MAX_STEPS {
            steps.push(next);
        }
    }
    let text = value
        .get("answer")
        .and_then(Value::as_str)
        .map_or("", str::trim);
    if text.is_empty() && steps.is_empty() && !dropped {
        return Err("no answer".to_owned());
    }
    Ok(Said {
        answer: text.chars().take(MAX_ANSWER).collect(),
        work: value.get("work").and_then(Value::as_bool).unwrap_or(false),
        steps,
        dropped,
        asks: line_changes(line),
    })
}
