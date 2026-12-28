//! Moving notes (21/12): "move as notas de Estudos para Infra AWS", "move a
//! nota Runbook para Infra", found here in the vault as listed, no AI. Only
//! your Permitir moves them (`src-tauri`), each file renamed inside the
//! vault; their [[links]] keep working, as Obsidian finds a note by name.

use std::collections::BTreeSet;

use super::{folder_of, in_hidden, is_vault_folder, title_of};
use crate::tasks::words::fold;

/// Notes moved at once, at most: the next question takes the rest.
pub const MAX_MOVE: usize = 200;
/// Characters a folder's name never has in Obsidian.
const NOT_IN_NAME: [char; 10] = ['*', '?', '"', '<', '>', '|', '#', '^', '[', ']'];

/// What was asked: the folder or note to move (`one`: a note), and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveAsk {
    pub what: String,
    pub one: bool,
    pub to: String,
}

/// The notes to move, by their place in the list, from where and to which
/// folder; `new`, a folder that is not there yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moving {
    pub notes: Vec<usize>,
    pub from: String,
    pub to: String,
    pub new: bool,
}

fn bare(word: &str) -> &str {
    word.trim_end_matches(['?', '!', '.', ','])
}

fn skip(folded: &[String], at: &mut usize, these: &[&str]) -> bool {
    let hit = folded.get(*at).is_some_and(|w| these.contains(&w.as_str()));
    *at += usize::from(hit);
    hit
}

/// The thing named in `words` ("as notas de Estudos", "a nota Runbook"):
/// its name, and whether it is one note.
fn thing(words: &[&str], folded: &[String]) -> (String, bool) {
    let mut at = 0;
    skip(
        folded,
        &mut at,
        &["a", "as", "o", "os", "the", "all", "todas", "minhas", "my"],
    );
    let one = skip(folded, &mut at, &["nota", "note"]);
    if !one {
        skip(folded, &mut at, &["notas", "notes"]);
        skip(
            folded,
            &mut at,
            &["de", "da", "do", "das", "dos", "of", "from", "in"],
        );
        skip(folded, &mut at, &["pasta", "folder"]);
    }
    let name = words.get(at..).unwrap_or_default().join(" ");
    (bare(name.trim()).trim().to_owned(), one)
}

fn split(text: &str) -> (Vec<&str>, Vec<String>) {
    let words: Vec<&str> = text.split_whitespace().collect();
    let folded = words.iter().map(|w| fold(bare(w))).collect();
    (words, folded)
}

/// "move as notas de X para Y", "move a nota X para Y" (and in English);
/// none when it is not a move, or says not what or where.
pub fn move_ask(text: &str) -> Option<MoveAsk> {
    let (words, folded) = split(text);
    let verb = folded.first()?;
    if !matches!(verb.as_str(), "move" | "mova" | "mover" | "movo" | "moves") {
        return None;
    }
    let to_at = folded
        .iter()
        .rposition(|w| matches!(w.as_str(), "para" | "pra" | "to" | "into"))?;
    let (what, one) = thing(&words[1..to_at], &folded[1..to_at]);
    let mut to = to_at + 1;
    while skip(&folded, &mut to, &["a", "o", "the", "pasta", "folder"]) {}
    let target = words.get(to..).unwrap_or_default().join(" ");
    let target = bare(target.trim()).trim().to_owned();
    (!what.is_empty() && !target.is_empty()).then_some(MoveAsk {
        what,
        one,
        to: target,
    })
}

/// Every folder of the vault with a note in it or below it.
fn folders<'a>(paths: &[&'a str]) -> Vec<&'a str> {
    let mut all = BTreeSet::new();
    for path in paths {
        let mut folder = folder_of(path);
        while !folder.is_empty() && all.insert(folder) {
            folder = folder_of(folder);
        }
    }
    all.into_iter().collect()
}

/// One of `all` that `wanted` names, the surest way first; none when none,
/// or when two could be.
fn one_of<'a>(all: &[&'a str], wanted: &str, name: impl Fn(&str) -> &str) -> Option<&'a str> {
    let want = fold(wanted.trim());
    let only = |hit: &dyn Fn(&str) -> bool| {
        let mut found = all.iter().filter(|one| hit(one));
        match (found.next(), found.next()) {
            (Some(one), None) => Some(*one),
            _ => None,
        }
    };
    let long = want.chars().count() >= 4;
    only(&|one| fold(one) == want)
        .or_else(|| only(&|one| fold(name(one)) == want))
        // "estudo" for Estudos: the start of the name, four letters at least.
        .or_else(|| {
            long.then(|| {
                only(&|one| {
                    let name = fold(name(one));
                    name.starts_with(&want)
                        || (name.chars().count() >= 4 && want.starts_with(&name))
                })
            })?
        })
}

fn last_part(folder: &str) -> &str {
    folder.rsplit('/').next().unwrap_or(folder)
}

/// The folder of the vault `wanted` names, by its path or its last part.
pub fn named_folder<'a>(wanted: &str, paths: &[&'a str]) -> Option<&'a str> {
    one_of(&folders(paths), wanted, last_part)
}

/// A folder Ferlo may make: a path inside the vault, no part hidden, no
/// character a name cannot have.
fn may_make(folder: &str) -> bool {
    is_vault_folder(folder) && !folder.contains(NOT_IN_NAME)
}

/// The move asked, in the vault's notes (`paths`, never a hidden one): the
/// folder named, else the note; to the folder named, else a new one of that
/// name at the top. None when nothing is found, when they are there
/// already, or when where is hidden or no folder's name.
pub fn resolve_move(ask: &MoveAsk, paths: &[&str], hidden: &[String]) -> Option<Moving> {
    let (to, new) = match named_folder(&ask.to, paths) {
        Some(folder) => (folder.to_owned(), false),
        None => (ask.to.clone(), true),
    };
    if (new && !may_make(&to)) || in_hidden(&to, hidden) {
        return None;
    }
    let from = (!ask.one).then(|| named_folder(&ask.what, paths)).flatten();
    let found: Vec<usize> = match from {
        Some(from) => (0..paths.len())
            .filter(|&at| folder_of(paths[at]) == from)
            .collect(),
        None => {
            let note = one_of(paths, &ask.what, title_of)?;
            paths.iter().position(|p| *p == note).into_iter().collect()
        }
    };
    let notes: Vec<usize> = found
        .into_iter()
        .filter(|&at| folder_of(paths[at]) != to)
        .take(MAX_MOVE)
        .collect();
    let first = *notes.first()?;
    Some(Moving {
        from: from.unwrap_or_else(|| folder_of(paths[first])).to_owned(),
        notes,
        to,
        new,
    })
}

/// "revisa as notas de DevOps": that folder's notes, by their place in the
/// list; none when it names no folder.
pub fn review_notes(text: &str, paths: &[&str]) -> Vec<usize> {
    let (words, folded) = split(text);
    if words.len() < 2 {
        return Vec::new();
    }
    let (what, one) = thing(&words[1..], &folded[1..]);
    match named_folder(&what, paths).filter(|_| !one) {
        Some(folder) => (0..paths.len())
            .filter(|&at| folder_of(paths[at]) == folder)
            .collect(),
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VAULT: [&str; 7] = [
        "Alertas.md",
        "DevOps/Atlantis.md",
        "DevOps/Terragrunt.md",
        "Estudos/AWS SAA.md",
        "Estudos/Kubernetes.md",
        "Infra AWS/Runbook EKS.md",
        "Projetos/Ferlo/Plano.md",
    ];

    fn ask(what: &str, one: bool, to: &str) -> MoveAsk {
        MoveAsk {
            what: what.into(),
            one,
            to: to.into(),
        }
    }

    #[test]
    fn a_move_is_read_from_what_was_asked() {
        assert_eq!(
            move_ask("move as notas de estudo para Infra AWS"),
            Some(ask("estudo", false, "Infra AWS"))
        );
        assert_eq!(
            move_ask("Mova a nota Runbook EKS para a pasta Arquivo."),
            Some(ask("Runbook EKS", true, "Arquivo"))
        );
        assert_eq!(
            move_ask("move the notes in Study to Infra"),
            Some(ask("Study", false, "Infra"))
        );
        for not in [
            "movimentações do mês para o banco?",
            "o que anotei para amanhã?",
            "move para Infra",
            "move as notas de Estudos",
            "move as notas de Estudos para",
        ] {
            assert_eq!(move_ask(not), None, "{not}");
        }
    }

    #[test]
    fn a_folder_is_found_by_its_name_its_start_or_not_at_all_when_two_could_be() {
        assert_eq!(named_folder("estudo", &VAULT), Some("Estudos"));
        assert_eq!(named_folder("DEVOPS", &VAULT), Some("DevOps"));
        assert_eq!(named_folder("ferlo", &VAULT), Some("Projetos/Ferlo"));
        assert_eq!(named_folder("projetos", &VAULT), Some("Projetos"));
        assert_eq!(named_folder("infra aws", &VAULT), Some("Infra AWS"));
        assert_eq!(named_folder("Pessoal", &VAULT), None);
        assert_eq!(named_folder("e", &VAULT), None);
        let two = ["A/Infra/x.md", "B/Infra/y.md"];
        assert_eq!(named_folder("infra", &two), None);
        assert_eq!(named_folder("a/infra", &two), Some("A/Infra"));
    }

    #[test]
    fn a_folder_s_notes_move_to_one_found_or_to_a_new_one() {
        let moving = resolve_move(&ask("estudo", false, "Infra AWS"), &VAULT, &[]).unwrap();
        assert_eq!(
            moving,
            Moving {
                notes: vec![3, 4],
                from: "Estudos".into(),
                to: "Infra AWS".into(),
                new: false,
            }
        );
        let new = resolve_move(&ask("devops", false, "Arquivo 2025"), &VAULT, &[]).unwrap();
        assert_eq!(
            (new.notes, new.to.as_str(), new.new),
            (vec![1, 2], "Arquivo 2025", true)
        );
        let one = resolve_move(&ask("runbook eks", true, "estudos"), &VAULT, &[]).unwrap();
        assert_eq!(
            (one.notes, one.from.as_str(), one.to.as_str()),
            (vec![5], "Infra AWS", "Estudos")
        );
        // Not a folder: the note of that name.
        let note = resolve_move(&ask("Alertas", false, "DevOps"), &VAULT, &[]).unwrap();
        assert_eq!((note.notes, note.from.as_str()), (vec![0], ""));
    }

    #[test]
    fn a_move_into_a_hidden_folder_nowhere_or_where_they_are_is_none() {
        let hidden = vec!["Acessos".to_owned()];
        for (what, to) in [
            ("estudos", "Acessos"),
            ("estudos", "Acessos/AWS"),
            ("estudos", ".obsidian"),
            ("estudos", "../fora"),
            ("estudos", "Nome#ruim"),
            ("estudos", "estudos"),
            ("Pessoal", "Infra AWS"),
        ] {
            assert_eq!(
                resolve_move(&ask(what, false, to), &VAULT, &hidden),
                None,
                "{what} → {to}"
            );
        }
    }

    #[test]
    fn a_review_takes_the_notes_of_the_folder_it_names() {
        assert_eq!(review_notes("revisa as notas de DevOps", &VAULT), [1, 2]);
        assert_eq!(review_notes("review the notes in estudos", &VAULT), [3, 4]);
        assert!(review_notes("revisa a nota Atlantis", &VAULT).is_empty());
        assert!(review_notes("revisa", &VAULT).is_empty());
    }
}
