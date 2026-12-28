//! The look the user picks in Personalization (#194): the main color, the
//! mascot's body and the bandana. The island stays black and each notice
//! keeps its color: those have a meaning.

/// The app's own colors, shown until the user picks others: the brand's
/// turquoise, the Sticker's dark body and its coral bandana (never red,
/// which means an error). The same values as `src/theme/tokens.css`.
pub const MAIN: &str = "#5eead4";
pub const BODY: &str = "#0b0d11";
pub const BANDANA: &str = "#fb7a59";
const BLACK: &str = "#0b0d11";
const WHITE: &str = "#ffffff";
/// The island's own black (`--notch`), which never changes.
const ISLAND: &str = "#000000";
/// Below this contrast (WCAG's ratio) the eyes vanish into the body.
const MIN_CONTRAST: f64 = 2.2;

/// The cube's hats (23/12); without one it wears its antenna.
pub const HATS: [&str; 9] = [
    "cap", "top", "crown", "helmet", "party", "phones", "santa", "tree", "snow",
];
/// The cube's own screen and eyes: the same values as `src/theme/tokens.css`.
const SCREEN: &str = "#161c33";
const EYES: &str = "#f5f6fa";

/// What the cube wears (23/12): its hat and its colors; `None` is its own.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Dress {
    pub hat: Option<String>,
    pub hat_color: Option<String>,
    pub body: Option<String>,
    pub screen: Option<String>,
    pub eyes: Option<String>,
}

impl Dress {
    /// One piece changed, `None` for the cube's own; `false`, and nothing
    /// changed, for a piece or a value it does not know.
    #[must_use]
    pub fn wear(&mut self, piece: &str, value: Option<&str>) -> bool {
        let known = |v: &str| {
            if piece == "hat" {
                HATS.contains(&v)
            } else {
                is_color(v)
            }
        };
        if value.is_some_and(|v| !known(v)) {
            return false;
        }
        let slot = match piece {
            "hat" => &mut self.hat,
            "hat_color" => &mut self.hat_color,
            "body" => &mut self.body,
            "screen" => &mut self.screen,
            "eyes" => &mut self.eyes,
            _ => return false,
        };
        *slot = value.map(str::to_ascii_lowercase);
        true
    }

    /// From the preferences file: each piece it can read, the others its own.
    pub fn read(value: &serde_json::Value) -> Self {
        let mut dress = Self::default();
        for piece in ["hat", "hat_color", "body", "screen", "eyes"] {
            // A broken piece is left as the cube's own.
            let _ = dress.wear(piece, value[piece].as_str());
        }
        dress
    }

    /// "black" or "white" for the eyes when, as picked, they would vanish
    /// into the screen.
    pub fn eyes_fallback(&self) -> Option<&'static str> {
        let eyes = self.eyes.as_deref().unwrap_or(EYES);
        let screen = self.screen.as_deref().unwrap_or(SCREEN);
        if contrast(eyes, screen) >= MIN_CONTRAST {
            None
        } else if contrast(WHITE, screen) >= contrast(BLACK, screen) {
            Some("white")
        } else {
            Some("black")
        }
    }
}

/// What the windows draw with: each color as picked, or the app's own.
#[derive(Debug, Clone, PartialEq)]
pub struct Colors {
    pub main: String,
    pub body: String,
    pub bandana: String,
    /// The body as drawn: `body`, or black or white when the eyes would
    /// vanish into it.
    pub body_shown: String,
    /// The user picked the main color: it then paints every mascot at rest,
    /// not only the ones drawn with it.
    pub main_picked: bool,
    /// "black" or "white" when `body_shown` is not the pick.
    pub body_fallback: Option<&'static str>,
}

/// A main color the black island would hide (black itself, a very dark
/// blue) is not taken: the mascot at rest is drawn in it.
pub fn shows_on_island(color: &str) -> bool {
    is_color(color) && contrast(color, ISLAND) >= MIN_CONTRAST
}

pub fn colors(main: Option<&str>, body: Option<&str>, bandana: Option<&str>) -> Colors {
    let pick =
        |color: Option<&str>, own: &str| color.filter(|c| is_color(c)).unwrap_or(own).to_owned();
    let main = main.filter(|c| shows_on_island(c));
    let (shown_main, picked_body) = (pick(main, MAIN), pick(body, BODY));
    let body_shown = shown_body(&shown_main, &picked_body);
    Colors {
        body_fallback: match body_shown {
            _ if body_shown == picked_body => None,
            WHITE => Some("white"),
            _ => Some("black"),
        },
        body_shown: body_shown.to_owned(),
        main_picked: main.is_some(),
        main: shown_main,
        body: picked_body,
        bandana: pick(bandana, BANDANA),
    }
}

/// "#rrggbb", as `<input type="color">` gives it.
pub fn is_color(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// WCAG's relative luminance, 0 (black) to 1 (white); 0 for what is not a color.
fn luminance(color: &str) -> f64 {
    if !is_color(color) {
        return 0.0;
    }
    let channel = |at: usize| {
        let v = f64::from(u8::from_str_radix(&color[at..at + 2], 16).unwrap_or(0)) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
}

fn contrast(a: &str, b: &str) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The body as drawn: the pick, or black or white when the eyes, in the
/// main color, would vanish into it.
pub fn shown_body<'a>(main: &str, body: &'a str) -> &'a str {
    if contrast(main, body) >= MIN_CONTRAST {
        body
    } else if luminance(main) > 0.3 {
        BLACK
    } else {
        WHITE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_six_hex_digits_after_a_hash_are_a_color() {
        for good in ["#5eead4", "#FFFFFF", "#000000"] {
            assert!(is_color(good), "{good}");
        }
        // "#aé123" is seven bytes long: refused before any slicing.
        for bad in [
            "#aé123",
            "5eead4",
            "#fff",
            "#5eead4ff",
            "#5eeadg",
            "red",
            "",
            "#5eead4;x",
            "#çç",
        ] {
            assert!(!is_color(bad), "{bad}");
        }
    }

    #[test]
    fn the_cube_wears_only_what_it_knows() {
        let mut dress = Dress::default();
        for hat in HATS {
            assert!(dress.wear("hat", Some(hat)), "{hat}");
        }
        assert!(dress.wear("body", Some("#FBCFE8")));
        assert_eq!(dress.body.as_deref(), Some("#fbcfe8"));
        let before = dress.clone();
        assert!(!dress.wear("hat", Some("#fbcfe8")));
        assert!(!dress.wear("eyes", Some("cap")));
        assert!(!dress.wear("shoes", None));
        assert_eq!(dress, before);
        assert!(dress.wear("hat", None));
        assert_eq!(dress.hat, None);
        let read = Dress::read(
            &serde_json::json!({"hat": "sombrero", "eyes": 7, "screen": "#0b0d12", "shoes": "x"}),
        );
        assert_eq!(read.screen.as_deref(), Some("#0b0d12"));
        assert_eq!((read.hat, read.eyes), (None, None));
        assert_eq!(Dress::read(&serde_json::json!([])), Dress::default());
    }

    #[test]
    fn eyes_the_screen_would_hide_turn_black_or_white() {
        let dress = |screen: Option<&str>, eyes: Option<&str>| Dress {
            screen: screen.map(str::to_owned),
            eyes: eyes.map(str::to_owned),
            ..Dress::default()
        };
        assert_eq!(dress(None, None).eyes_fallback(), None);
        assert_eq!(dress(None, Some("#1e293b")).eyes_fallback(), Some("white"));
        assert_eq!(dress(Some("#ffffff"), None).eyes_fallback(), Some("black"));
    }

    #[test]
    fn colors_are_the_picks_or_the_apps_own() {
        let own = colors(None, None, None);
        assert_eq!(
            (own.main.as_str(), own.body.as_str(), own.bandana.as_str()),
            (MAIN, BODY, BANDANA)
        );
        assert_eq!(own.body_shown, BODY);
        assert!(!own.main_picked);
        let picked = colors(Some("#fde047"), Some("#ffffff"), Some("not a color"));
        assert!(picked.main_picked);
        assert_eq!(picked.body, "#ffffff");
        assert_eq!(picked.body_shown, BLACK);
        assert_eq!(picked.body_fallback, Some("black"));
        assert_eq!(picked.bandana, BANDANA);
        assert_eq!(own.body_fallback, None);
        // Dark eyes, yet seen on the island: the dark body would hide them.
        let dark = colors(Some("#474747"), None, None);
        assert!(dark.main_picked);
        assert_eq!(dark.body_fallback, Some("white"));
    }

    #[test]
    fn a_main_color_the_black_island_would_hide_is_not_taken() {
        for dark in ["#000000", "#0b0d11", "#1e293b"] {
            assert!(!shows_on_island(dark), "{dark}");
            let shown = colors(Some(dark), None, None);
            assert_eq!(shown.main, MAIN, "{dark}");
            assert!(!shown.main_picked, "{dark}");
        }
        for seen in [MAIN, "#f5f6fa", "#a78bfa", "#fb923c"] {
            assert!(shows_on_island(seen), "{seen}");
        }
        assert!(!shows_on_island("blue"));
    }

    #[test]
    fn the_apps_own_colors_keep_the_picked_body() {
        assert_eq!(shown_body(MAIN, BODY), BODY);
        assert_eq!(shown_body(MAIN, "#1e293b"), "#1e293b");
        assert_eq!(shown_body("#f9a8d4", "#ffffff"), BLACK);
    }

    #[test]
    fn eyes_that_would_vanish_get_a_black_or_a_white_body() {
        // Light eyes on a light body: black. Dark eyes on a dark body: white.
        assert_eq!(shown_body("#fde047", "#ffffff"), BLACK);
        assert_eq!(shown_body("#5eead4", "#5eead4"), BLACK);
        assert_eq!(shown_body("#1e293b", "#0b0d11"), WHITE);
        assert_eq!(shown_body("#000000", "#000000"), WHITE);
        // What it falls back to is itself readable.
        for main in ["#fde047", "#1e293b", "#808080", "#5eead4"] {
            assert!(
                contrast(main, shown_body(main, main)) >= MIN_CONTRAST,
                "{main}"
            );
        }
    }
}
