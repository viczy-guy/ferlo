//! The language of every text (#154): the one picked in Settings, else the
//! system's. The webviews translate their own texts; Rust only draws the
//! menu-bar item, a suggestion's kind (its issue's title),
//! the line a review from the island ends with (#91) and the questions the
//! system asks (#311).

use crate::question::Question;
use ferlo_core::{
    prefs::{language, Prefs},
    suggestion::Kind,
};

/// The language shown now: "en" or "pt".
pub fn current(prefs: &Prefs) -> &'static str {
    language(prefs, &system_locale())
}

/// The menu-bar item's three entries (macOS).
#[cfg(target_os = "macos")]
pub fn menu_texts(lang: &str) -> (&'static str, &'static str, &'static str) {
    if lang == "pt" {
        ("Ajustes…", "Enviar sugestão…", "Encerrar o Ferlo")
    } else {
        ("Settings…", "Send a suggestion…", "Quit Ferlo")
    }
}

/// A suggestion's kind, first in its issue's title (#250): the page's words.
pub fn suggestion_kind(lang: &str, kind: Kind) -> &'static str {
    match (lang == "pt", kind) {
        (true, Kind::Idea) => "Ideia",
        (true, Kind::Broken) => "Algo não funciona",
        (true, Kind::Other) => "Outro",
        (false, Kind::Idea) => "Idea",
        (false, Kind::Broken) => "Something doesn't work",
        (false, Kind::Other) => "Other",
    }
}

/// What the browser shows once you answered on Spotify's page (#315).
pub fn back_to_ferlo(lang: &str) -> String {
    let (title, text) = if lang == "pt" {
        (
            "Pronto por aqui",
            "Volte para o Ferlo. Pode fechar esta aba.",
        )
    } else {
        ("Done here", "Go back to Ferlo. You may close this tab.")
    };
    format!("<!doctype html><html lang=\"{lang}\"><meta charset=\"utf-8\"><title>Ferlo</title><body style=\"margin:18vh auto;max-width:26em;padding:0 1em;font:17px/1.5 system-ui;text-align:center\"><h1>{title}</h1><p>{text}</p>")
}

/// Why the Store's copy did not open (#340).
#[cfg(windows)]
pub fn settings_left_behind(lang: &str, err: &str) -> String {
    let text = if lang == "pt" {
        "O Ferlo não conseguiu trazer seus ajustes e suas notas de segurança da outra cópia, por isso não abriu. Abra de novo para tentar outra vez."
    } else {
        "Ferlo could not bring your settings and security notes from the other copy, so it did not open. Open it again to retry."
    };
    format!("{text}\n\n{err}")
}

/// A tool, and the folder it runs in when there is one: "Bash in /work/app".
fn called(tool: &str, word: &str, folder: &str) -> String {
    if folder.is_empty() {
        tool.to_owned()
    } else {
        format!("{tool} {word} {folder}")
    }
}

pub struct Words {
    pub title: &'static str,
    pub text: String,
    pub yes: &'static str,
    pub no: &'static str,
}

/// What the system asks before you are less protected (#311).
pub fn question(lang: &str, question: Question) -> Words {
    let pt = lang == "pt";
    let (title, text, yes) = match (question, pt) {
        (Question::Unhook, true) => (
            "Desligar o Claude Code do Ferlo?",
            "Os pedidos dele deixam de aparecer na ilha: você volta a responder só no terminal. Uma cópia do arquivo é salva antes.".into(),
            "Desligar",
        ),
        (Question::Unhook, false) => (
            "Disconnect Claude Code from Ferlo?",
            "Its requests stop showing on the island: you answer them only in the terminal again. A copy of the file is saved first.".into(),
            "Disconnect",
        ),
        (Question::Quit, true) => (
            "Encerrar o Ferlo?",
            "As conversas e o terminal abertos por ele param, e os pedidos dos agentes deixam de aparecer na ilha.".into(),
            "Encerrar",
        ),
        (Question::Quit, false) => (
            "Quit Ferlo?",
            "The conversations and the terminal it opened stop, and the agents' requests no longer show on the island.".into(),
            "Quit",
        ),
        (Question::Look(folder), true) => (
            "Deixar a Limpeza olhar esta pasta?",
            format!("{folder}\n\nO que der para refazer nela volta a aparecer na lista. Nada sai sem você marcar e confirmar."),
            "Deixar",
        ),
        (Question::Look(folder), false) => (
            "Let Cleanup look into this folder?",
            format!("{folder}\n\nWhat can be made again in it shows on the list again. Nothing goes unless you mark it and confirm."),
            "Let it",
        ),
        (Question::ShowNotes(folder), true) => (
            "Mostrar esta pasta de novo?",
            format!("{folder}\n\nAs notas dela voltam a aparecer em Notas e podem ir para o ObsidianBot quando você perguntar."),
            "Mostrar",
        ),
        (Question::ShowNotes(folder), false) => (
            "Show this folder again?",
            format!("{folder}\n\nIts notes show in Notes again and may go to ObsidianBot when you ask."),
            "Show it",
        ),
        (Question::NoPassword { file, line }, true) => (
            "Não é uma senha?",
            format!("{file}, linha {line}\n\nO Ferlo parou porque esta linha parece ter uma senha ou uma chave. Se for mesmo uma, quem vê o repositório passa a ver ela, e apagar depois não tira do histórico.\n\nSó esta linha deste arquivo é liberada."),
            "Não é senha, mandar",
        ),
        (Question::NoPassword { file, line }, false) => (
            "Not a password?",
            format!("{file}, line {line}\n\nFerlo stopped because this line looks like it has a password or a key. If it is one, whoever sees the repository sees it, and deleting it later does not take it out of the history.\n\nOnly this line of this file is let through."),
            "Not one, send it",
        ),
        (Question::Release { tool, folder, what }, true) => (
            "Liberar uma vez?",
            format!("{}\n\n{what}\n\nSó isto, só nesta conversa, nos próximos 10 minutos. Peça ao agente para tentar de novo.", called(tool, "em", folder)),
            "Liberar uma vez",
        ),
        (Question::Release { tool, folder, what }, false) => (
            "Allow it once?",
            format!("{}\n\n{what}\n\nOnly this, only in this conversation, for the next 10 minutes. Ask the agent to try again.", called(tool, "in", folder)),
            "Allow once",
        ),
    };
    Words {
        title,
        text,
        yes,
        no: if pt { "Cancelar" } else { "Cancel" },
    }
}

/// The first of the user's preferred languages, as macOS lists them
/// ("pt-BR"); empty when it cannot be read.
#[cfg(target_os = "macos")]
fn system_locale() -> String {
    use std::ffi::{c_char, c_void, CStr};
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFLocaleCopyPreferredLanguages() -> *const c_void;
        fn CFArrayGetCount(array: *const c_void) -> isize;
        fn CFArrayGetValueAtIndex(array: *const c_void, index: isize) -> *const c_void;
        fn CFStringGetCString(
            string: *const c_void,
            buffer: *mut c_char,
            size: isize,
            encoding: u32,
        ) -> u8;
        fn CFRelease(cf: *const c_void);
    }
    const UTF8: u32 = 0x0800_0100;
    let mut buffer = [0 as c_char; 64];
    // SAFETY: the array comes from a Copy function and is released once; its
    // first value is borrowed from it while it lives; the buffer is ours, with
    // its size, and CFStringGetCString writes a terminated string or fails.
    unsafe {
        let languages = CFLocaleCopyPreferredLanguages();
        if languages.is_null() {
            return String::new();
        }
        let mut locale = String::new();
        if CFArrayGetCount(languages) > 0 {
            let first = CFArrayGetValueAtIndex(languages, 0);
            if !first.is_null()
                && CFStringGetCString(first, buffer.as_mut_ptr(), buffer.len() as isize, UTF8) != 0
            {
                locale = CStr::from_ptr(buffer.as_ptr())
                    .to_string_lossy()
                    .into_owned();
            }
        }
        CFRelease(languages);
        locale
    }
}

/// Windows' display language.
#[cfg(windows)]
fn system_locale() -> String {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // SAFETY: no arguments, a plain query.
    let id = unsafe { GetUserDefaultUILanguage() };
    ferlo_core::prefs::locale_of_langid(id).into()
}

/// The locale the desktop session runs in.
#[cfg(not(any(target_os = "macos", windows)))]
fn system_locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .unwrap_or_default()
}
