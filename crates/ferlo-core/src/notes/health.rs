//! The vault's health (21/12): which notes are empty and which have no
//! tag, the notes you starred, and the credentials you said you changed
//! where they came from: a note's path and the credential's kind, never
//! its value.

use serde::Serialize;

use super::markdown::{self, Style};
use super::{is_note_path, title_of};

/// Why a note counts as empty: nothing written, only its name as a
/// heading, only its properties, or only list lines with nothing in them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Empty {
    Blank,
    Title,
    Props,
    List,
}

/// The note at `path` empty, and why; `None` once anything else is
/// written in it.
pub fn emptiness(path: &str, text: &str) -> Option<Empty> {
    let lines: Vec<&str> = text.split('\n').collect();
    let props_to = markdown::front_matter(&lines);
    let title = title_of(path).trim().to_lowercase();
    let (mut titled, mut listed) = (false, false);
    for line in lines.iter().skip(props_to.map_or(0, |end| end + 1)) {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if markdown::is_empty_item(line) {
            listed = true;
            continue;
        }
        let words = line.trim_start_matches('#');
        let level = line.len() - words.len();
        if !titled
            && (1..=6).contains(&level)
            && words.starts_with(' ')
            && words.trim().to_lowercase() == title
        {
            titled = true;
            continue;
        }
        return None;
    }
    Some(if listed {
        Empty::List
    } else if titled {
        Empty::Title
    } else if props_to.is_some() {
        Empty::Props
    } else {
        Empty::Blank
    })
}

/// A note with tags: `tags:` (or `tag:`) with a value in its properties,
/// or a `#tag` in its text, outside code.
pub fn is_tagged(text: &str) -> bool {
    let lines: Vec<&str> = text.split('\n').collect();
    let props_to = markdown::front_matter(&lines);
    if let Some(end) = props_to {
        let tagged = markdown::props(&lines[1..end]).iter().any(|prop| {
            matches!(prop.name.to_lowercase().as_str(), "tags" | "tag")
                && prop.values.iter().any(|v| !v.trim().is_empty())
        });
        if tagged {
            return true;
        }
    }
    let mut fenced = false;
    for line in lines.iter().skip(props_to.map_or(0, |end| end + 1)) {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced || !line.contains('#') {
            continue;
        }
        if markdown::inline(line, &|_| None)
            .iter()
            .any(|span| span.style == Style::Tag)
        {
            return true;
        }
    }
    false
}

/// The favorites' paths in `prefs.json`, at most, as written there: the
/// rest of the settings keep their room.
pub const MAX_FAVS_BYTES: usize = 8 * 1024;

fn json_len<T: Serialize + ?Sized>(value: &T) -> usize {
    serde_json::to_string(value).map_or(usize::MAX, |json| json.len())
}

/// Your favorite notes in your order: notes' paths, each once, within
/// [`MAX_FAVS_BYTES`]. Empty or broken: `None`, none starred.
pub fn kept_favs(favs: &[String]) -> Option<Vec<String>> {
    let fits = !favs.is_empty()
        && favs.iter().all(|path| is_kept_path(path))
        && favs
            .iter()
            .enumerate()
            .all(|(i, path)| !favs[..i].contains(path))
        && json_len(favs) <= MAX_FAVS_BYTES;
    fits.then(|| favs.to_vec())
}

/// A credential you said you changed where it came from ("Já troquei"):
/// its note and its kind, never its value. The note with a credential of
/// another kind is shown again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Changed {
    pub path: String,
    pub kind: String,
}

/// The credentials changed, in `prefs.json`, at most, as written there.
pub const MAX_CHANGED_BYTES: usize = 16 * 1024;

/// [`super::secrets::Kind`]'s names, as the island gets them.
pub const KINDS: [&str; 8] = [
    "private_key",
    "aws",
    "github",
    "slack",
    "jwt",
    "url_password",
    "bearer",
    "assigned",
];

fn is_changed(one: &Changed) -> bool {
    is_kept_path(&one.path) && KINDS.contains(&one.kind.as_str())
}

/// A note's path that may go to the preferences, outside the vault: never
/// one whose folders or name hold a credential (it would be copied there).
pub fn is_kept_path(path: &str) -> bool {
    is_note_path(path) && super::secrets::find(path).is_none()
}

/// As saved: each a note's path and a known kind, a note once, within
/// [`MAX_CHANGED_BYTES`]. Empty or broken: `None`.
pub fn kept_changed(list: &[Changed]) -> Option<Vec<Changed>> {
    let fits = !list.is_empty()
        && list.iter().all(is_changed)
        && list
            .iter()
            .enumerate()
            .all(|(i, one)| list[..i].iter().all(|before| before.path != one.path))
        && json_len(list) <= MAX_CHANGED_BYTES;
    fits.then(|| list.to_vec())
}

/// "Já troquei" (`done`) on the credential of kind `kind` in the note at
/// `path`, or back to the list: what was said of that note before goes;
/// past [`MAX_CHANGED_BYTES`], the oldest go first. `None`: not a note's
/// path or not a kind.
pub fn mark_changed(list: &[Changed], path: &str, kind: &str, done: bool) -> Option<Vec<Changed>> {
    let one = Changed {
        path: path.to_owned(),
        kind: kind.to_owned(),
    };
    if !is_changed(&one) {
        return None;
    }
    let mut out: Vec<Changed> = list.iter().filter(|c| c.path != path).cloned().collect();
    if done {
        out.push(one);
    }
    while json_len(&out) > MAX_CHANGED_BYTES {
        out.remove(0);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notes::secrets::Kind;

    #[test]
    fn a_note_with_only_spaces_its_name_its_properties_or_empty_items_is_empty() {
        let cases = [
            ("Sem título.md", "", Some(Empty::Blank)),
            ("Sem título.md", "  \n\t\n\r\n", Some(Empty::Blank)),
            (
                "Rotina/Reunião 14-11.md",
                "# Reunião 14-11\n\n",
                Some(Empty::Title),
            ),
            (
                "Rotina/Reunião 14-11.md",
                "## reunião 14-11  \r\n",
                Some(Empty::Title),
            ),
            (
                "x.md",
                "---\ntags: [a]\ncriada: hoje\n---\n\n",
                Some(Empty::Props),
            ),
            (
                "Ideias.md",
                "# Ideias\n- \n- [ ]\n  * [x]\n1.\n",
                Some(Empty::List),
            ),
            ("Ideias.md", "---\na: 1\n---\n-\n", Some(Empty::List)),
        ];
        for (path, text, why) in cases {
            assert_eq!(emptiness(path, text), why, "{text:?}");
        }
    }

    #[test]
    fn a_note_with_anything_else_written_is_not_empty() {
        let cases = [
            ("Ideias.md", "oi"),
            ("Ideias.md", "# Outra coisa\n"),
            ("Ideias.md", "# Ideias\n# Ideias\n"),
            ("Ideias.md", "#Ideias\n"),
            ("Ideias.md", "- comprar pão\n"),
            ("Ideias.md", "- [ ] ligar\n"),
            ("Ideias.md", "---\n"),
            ("Ideias.md", "---\na: 1\n"),
            ("Ideias.md", "---\na: 1\n---\ntexto\n"),
            ("Ideias.md", "> \n"),
            ("Ideias.md", "```\n```\n"),
        ];
        for (path, text) in cases {
            assert_eq!(emptiness(path, text), None, "{text:?}");
        }
    }

    #[test]
    fn tags_in_the_properties_or_the_text_count_and_code_or_headings_do_not() {
        let tagged = [
            "---\ntags: [infra, aws]\n---\noi",
            "---\ntags:\n  - infra\n---\n",
            "---\nTag: rotina\n---\n",
            "Ver o #infra/aws hoje",
            "#estudo",
            "- [ ] fazer #rotina",
        ];
        for text in tagged {
            assert!(is_tagged(text), "{text:?}");
        }
        let untagged = [
            "",
            "# Título\n## Outro",
            "---\ntags: []\n---\ntexto",
            "---\ntags:\n---\n",
            "---\ntags: \"\"\n---\n",
            "Issue #123, a 2ª",
            "```\n#nao\n```\n",
            "`#nao` e https://x.com/#ancora e [[Nota#Seção]]",
        ];
        for text in untagged {
            assert!(!is_tagged(text), "{text:?}");
        }
    }

    #[test]
    fn favorites_are_notes_paths_each_once_within_their_room() {
        let favs = vec!["Infra/Runbook.md".to_owned(), "Alertas.md".to_owned()];
        assert_eq!(kept_favs(&favs), Some(favs.clone()));
        assert_eq!(kept_favs(&[]), None);
        for bad in [
            vec!["Alertas.md".to_owned(), "Alertas.md".to_owned()],
            vec!["../fora.md".to_owned()],
            vec![".obsidian/x.md".to_owned()],
            vec!["nota.txt".to_owned()],
        ] {
            assert_eq!(kept_favs(&bad), None, "{bad:?}");
        }
        let many: Vec<String> = (0..MAX_FAVS_BYTES / 10)
            .map(|i| format!("{i:0>6}.md"))
            .collect();
        assert_eq!(kept_favs(&many), None, "past its room");
    }

    #[test]
    fn a_credential_changed_is_kept_once_per_note_and_the_oldest_go_past_the_room() {
        let list = mark_changed(&[], "Acessos.md", "aws", true).unwrap();
        let list = mark_changed(&list, "Infra/Banco.md", "assigned", true).unwrap();
        // Said again of the same note: the newer answer only.
        let list = mark_changed(&list, "Acessos.md", "github", true).unwrap();
        let kinds: Vec<(&str, &str)> = list
            .iter()
            .map(|c| (c.path.as_str(), c.kind.as_str()))
            .collect();
        assert_eq!(
            kinds,
            [("Infra/Banco.md", "assigned"), ("Acessos.md", "github")]
        );
        assert_eq!(kept_changed(&list), Some(list.clone()));
        let back = mark_changed(&list, "Acessos.md", "github", false).unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(mark_changed(&list, "../x.md", "aws", true), None);
        assert_eq!(mark_changed(&list, "x.md", "senha", true), None);
        let mut full = Vec::new();
        for i in 0..MAX_CHANGED_BYTES / 20 {
            full = mark_changed(&full, &format!("{i:0>8}.md"), "jwt", true).unwrap();
        }
        assert!(json_len(&full) <= MAX_CHANGED_BYTES);
        assert_eq!(
            full.last().map(|c| c.path.as_str()),
            Some(format!("{:0>8}.md", MAX_CHANGED_BYTES / 20 - 1).as_str()),
            "the newest kept"
        );
        assert!(full.first().is_some_and(|c| c.path != "00000000.md"));
    }

    #[test]
    fn a_note_whose_name_holds_a_credential_never_goes_to_the_preferences() {
        let path = format!("Tokens/ghp_{}.md", "a1".repeat(18));
        assert!(!is_kept_path(&path));
        assert_eq!(mark_changed(&[], &path, "github", true), None);
        assert_eq!(kept_favs(std::slice::from_ref(&path)), None);
        assert_eq!(
            kept_changed(&[Changed {
                path,
                kind: "github".into()
            }]),
            None
        );
        assert!(is_kept_path("Infra/Banco.md"));
    }

    #[test]
    fn the_kinds_are_the_credential_checks_own_names() {
        let all = [
            Kind::PrivateKey,
            Kind::Aws,
            Kind::Github,
            Kind::Slack,
            Kind::Jwt,
            Kind::UrlPassword,
            Kind::Bearer,
            Kind::Assigned,
        ];
        let names: Vec<String> = all
            .iter()
            .map(|k| {
                serde_json::to_value(k)
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        assert_eq!(names, KINDS);
    }
}
