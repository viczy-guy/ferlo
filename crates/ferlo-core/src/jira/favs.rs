//! The JiraBot's favorites (21/12): the cards and pages you starred, in your
//! order. You chose them, so they are kept in the preferences, the one thing
//! of your Jira that Ferlo writes to disk: each one's address, key and title
//! only, never its text. Everything else of your Jira lives in memory.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::seen::host_of;
use super::words::is_page;
use crate::requests::cap;

/// Favorites kept, at most.
pub const MAX_FAVS: usize = 12;
const MAX_URL: usize = 300;
const MAX_KEY: usize = 64;
const MAX_TITLE: usize = 120;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fav {
    pub url: String,
    /// A card's key, or a page's id.
    pub key: String,
    pub title: String,
    pub page: bool,
}

impl Fav {
    /// As it may be kept: an https address with nothing odd in it, a key of
    /// plain letters and signs, and a title on one line, cut to fit; `None`
    /// otherwise.
    pub fn clean(self) -> Option<Self> {
        let one_line = |text: &str| -> String {
            text.chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .collect::<String>()
                .trim()
                .to_owned()
        };
        let shaped = host_of(&self.url)
            .is_some_and(|host| is_page(&self.url, &BTreeSet::from([host.to_owned()])));
        let key = (1..=MAX_KEY).contains(&self.key.len())
            && self.key.bytes().all(|b| b.is_ascii_graphic());
        (shaped && key && self.url.len() <= MAX_URL).then(|| Self {
            // Never a credential's value on disk.
            title: cap(
                &crate::notes::secrets::mask(&one_line(&self.title)),
                MAX_TITLE,
            ),
            ..self
        })
    }
}

/// The favorites as the preferences keep them; `None` when broken.
pub fn favs_from(value: &Value) -> Option<Vec<Fav>> {
    let all = value.as_array()?;
    if all.len() > MAX_FAVS {
        return None;
    }
    let mut out: Vec<Fav> = Vec::new();
    for one in all {
        let fav = serde_json::from_value::<Fav>(one.clone()).ok()?.clean()?;
        if out.iter().any(|f| f.url == fav.url) {
            return None;
        }
        out.push(fav);
    }
    Some(out)
}

/// `fav` starred (at the end) or not; `None` when there is no room for it.
pub fn star(favs: &[Fav], fav: Fav, on: bool) -> Option<Vec<Fav>> {
    let mut out: Vec<Fav> = favs.iter().filter(|f| f.url != fav.url).cloned().collect();
    if on {
        // Starred again: it stays where it was, its title as read now.
        match favs.iter().position(|f| f.url == fav.url) {
            Some(at) => out.insert(at, fav),
            None if out.len() < MAX_FAVS => out.push(fav),
            None => return None,
        }
    }
    Some(out)
}

/// The favorites in the order you dragged them to, by their addresses: each
/// one of them once; `None` otherwise.
pub fn reorder(favs: &[Fav], order: &[String]) -> Option<Vec<Fav>> {
    if order.len() != favs.len() {
        return None;
    }
    let mut out = Vec::new();
    for (at, url) in order.iter().enumerate() {
        if order[..at].contains(url) {
            return None;
        }
        out.push(favs.iter().find(|f| f.url == *url)?.clone());
    }
    Some(out)
}

/// The sites your favorites are on: yours, as they were when you starred
/// them, so a favorite still opens after Ferlo restarts.
pub fn sites_of(favs: &[Fav]) -> impl Iterator<Item = String> + '_ {
    favs.iter()
        .filter_map(|f| host_of(&f.url).map(str::to_owned))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fav(key: &str) -> Fav {
        Fav {
            url: format!("https://acme.atlassian.net/browse/{key}"),
            key: key.into(),
            title: format!("Card {key}"),
            page: false,
        }
    }

    #[test]
    fn a_favorite_is_kept_only_with_a_plain_address_and_its_title_on_one_line() {
        let odd = Fav {
            title: format!("  Linha\nnova{}  ", "x".repeat(200)),
            ..fav("PROJ-4")
        };
        let kept = odd.clean().unwrap();
        assert!(kept.title.starts_with("Linha nova") && kept.title.chars().count() == MAX_TITLE);
        for url in [
            "http://acme.atlassian.net/browse/PROJ-4",
            "https://acme.atlassian.net/browse/a b",
            "https://user:pass@acme.atlassian.net/x",
            "javascript:alert(1)",
        ] {
            let bad = Fav {
                url: url.into(),
                ..fav("PROJ-4")
            };
            assert_eq!(bad.clean(), None, "{url}");
        }
        assert_eq!(
            Fav {
                key: " ".into(),
                ..fav("A-1")
            }
            .clean(),
            None
        );
    }

    #[test]
    fn the_favorites_round_trip_and_a_broken_list_is_none() {
        let favs = vec![fav("A-1"), fav("B-2")];
        assert_eq!(favs_from(&json!(favs)), Some(favs.clone()));
        assert_eq!(favs_from(&json!([fav("A-1"), fav("A-1")])), None);
        assert_eq!(favs_from(&json!([{ "url": 1 }])), None);
        assert_eq!(favs_from(&json!("x")), None);
        let many: Vec<Fav> = (0..=MAX_FAVS).map(|n| fav(&format!("A-{n}"))).collect();
        assert_eq!(favs_from(&json!(many)), None);
    }

    #[test]
    fn a_star_adds_at_the_end_keeps_its_place_when_again_and_never_past_the_most() {
        let favs = vec![fav("A-1"), fav("B-2")];
        let added = star(&favs, fav("C-3"), true).unwrap();
        assert_eq!(added.last(), Some(&fav("C-3")));
        let renamed = Fav {
            title: "Novo".into(),
            ..fav("A-1")
        };
        assert_eq!(star(&added, renamed.clone(), true).unwrap()[0], renamed);
        assert_eq!(
            star(&added, fav("B-2"), false).unwrap(),
            [fav("A-1"), fav("C-3")]
        );
        let full: Vec<Fav> = (0..MAX_FAVS).map(|n| fav(&format!("A-{n}"))).collect();
        assert_eq!(star(&full, fav("Z-9"), true), None);
    }

    #[test]
    fn the_order_dragged_names_each_favorite_once() {
        let favs = vec![fav("A-1"), fav("B-2")];
        let urls = |f: &[Fav]| f.iter().map(|f| f.url.clone()).collect::<Vec<_>>();
        let back: Vec<String> = urls(&favs).into_iter().rev().collect();
        assert_eq!(reorder(&favs, &back), Some(vec![fav("B-2"), fav("A-1")]));
        assert_eq!(reorder(&favs, &[back[0].clone(), back[0].clone()]), None);
        assert_eq!(reorder(&favs, &back[..1]), None);
        assert_eq!(
            reorder(&favs, &[back[0].clone(), "https://x.y/z".into()]),
            None
        );
        assert_eq!(
            sites_of(&favs).collect::<Vec<_>>(),
            ["acme.atlassian.net"; 2]
        );
    }
}
