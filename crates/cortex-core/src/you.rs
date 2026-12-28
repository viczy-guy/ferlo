//! "Sobre você" (23/12): what Ferlo calls you and what helps it answer you,
//! in your words. Kept in Ferlo's own preferences on this computer; it goes
//! with each question to the AI you picked, so a credential in it is refused.

use crate::notes::secrets;

const MAX_NAME: usize = 40;
pub const MAX_ABOUT: usize = 1_000;

/// Refused: something in it is shaped like a password or a key.
pub const SECRET: &str =
    "That looks like a password or a key, so it was not kept. Take it out and save again.";

/// Your name as kept: on one line, cut; `None` when nothing is left, or it
/// is shaped like a credential.
pub fn name(text: &str) -> Option<String> {
    // Before the cut: half a key is no longer shaped like one.
    if secrets::find(text).is_some() {
        return None;
    }
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let name: String = line
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '<' | '>'))
        .take(MAX_NAME)
        .collect();
    let name = name.trim_end();
    (!name.is_empty() && secrets::find(name).is_none()).then(|| name.to_owned())
}

/// What you wrote about yourself, as kept: `Ok(None)` for nothing,
/// [`SECRET`] with a credential in it (looked for before it is cut).
pub fn about(text: &str) -> Result<Option<String>, &'static str> {
    if secrets::find(text).is_some() {
        return Err(SECRET);
    }
    let about: String = text
        .trim()
        .chars()
        .filter(|&c| c == '\n' || !c.is_control())
        .take(MAX_ABOUT)
        .collect();
    let about = about.trim_end();
    Ok((!about.is_empty()).then(|| about.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_short_line_and_nothing_is_no_name() {
        assert_eq!(name("  Ana\nMaria ").as_deref(), Some("Ana Maria"));
        assert_eq!(name(&"a".repeat(90)).map(|n| n.len()), Some(MAX_NAME));
        assert_eq!(name(" \n "), None);
        assert_eq!(name("senha: abc12345678"), None);
        let cut = format!("{} ghp_{}", "a".repeat(20), "b1".repeat(18));
        assert_eq!(name(&cut), None);
    }

    #[test]
    fn a_password_or_a_key_in_what_you_wrote_is_refused_even_past_the_cut() {
        assert_eq!(
            about(" Cuido do Atlantis.\nResposta curta. "),
            Ok(Some("Cuido do Atlantis.\nResposta curta.".into()))
        );
        assert_eq!(about("  "), Ok(None));
        let key = format!("{} AKIA{}", "a ".repeat(MAX_ABOUT), "ABCDEFGHIJKLMNOP");
        assert_eq!(about(&key), Err(SECRET));
        assert_eq!(about("minha senha: hunter2hunter2"), Err(SECRET));
        assert_eq!(
            about(&"x ".repeat(MAX_ABOUT)).map(|a| a.map(|a| a.chars().count() <= MAX_ABOUT)),
            Ok(Some(true))
        );
    }
}
