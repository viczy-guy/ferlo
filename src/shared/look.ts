/**
 * The look picked in Personalization (#194), as the tokens every window
 * draws with. The island stays black and each notice keeps its color: only
 * the brand's color, the mascot at rest and the Sticker's body and bandana
 * change.
 */

import type { Dress, IslandPrefs, LookColor } from "./ipc";
import { wearHat } from "./mascot-cube";
import { type Mascot, MASCOTS } from "./mascots";

/** The mascots drawn in the brand's color (#193): they rest in it. The older ones rest in white. */
const IN_BRAND: ReadonlySet<string> = new Set(MASCOTS.slice(0, MASCOTS.indexOf("eyes")));

/** A picked main color paints every mascot at rest; the app's own, only the ones drawn with it. */
export const restsInBrand = (prefs: IslandPrefs, mascot: Mascot): boolean => prefs.main_picked || IN_BRAND.has(mascot);

/**
 * The ready-made colors of each row, after the app's own (`own_colors`, from
 * Rust); any other comes from the system's picker. Data for the user to pick
 * from, not colors the app draws itself with.
 */
export const PALETTES: Record<LookColor, readonly string[]> = {
  main: ["#60a5fa", "#a78bfa", "#f9a8d4", "#fb923c", "#fde047", "#86efac", "#f5f6fa"],
  body: ["#ffffff", "#1e293b", "#3b1d4a", "#134e4a"],
  bandana: ["#f5f6fa", "#fde047", "#a78bfa"],
};

/** The cube's own colors (the same values as `tokens.css`), and the ready-made ones of each piece. */
export const DRESS_OWN = { body: "#b9c3fb", screen: "#161c33", eyes: "#f5f6fa" } as const;
export const DRESS_PALETTES: Record<Exclude<keyof Dress, "hat">, readonly string[]> = {
  body: ["#cfe8f6", "#a7f0d8", "#fbcfe8", "#fed7aa", "#4b5262"],
  screen: ["#0b0d12", "#1f2937", "#3b0764", "#052e2b"],
  eyes: ["#5eead4", "#fde047", "#f9a8d4", "#93c5fd"],
  hat_color: ["#2563eb", "#dc2626", "#16a34a", "#fbbf24", "#8b5cf6", "#272b36"],
};

export function applyLook(prefs: IslandPrefs): void {
  // On the element that carries the theme (`[data-theme]`), whose tokens these replace.
  const style = document.body.style;
  // Without a pick, the tokens of `tokens.css` stand.
  if (prefs.main_picked) style.setProperty("--brand", prefs.color_main);
  else style.removeProperty("--brand");
  // Read by the mascot alone (island.css, splash.css): `--mascot` stays what else is drawn with.
  if (restsInBrand(prefs, prefs.mascot)) style.setProperty("--mascot-rest", "var(--brand)");
  else style.removeProperty("--mascot-rest");
  style.setProperty("--mascot-body", prefs.body_shown);
  style.setProperty("--mascot-bandana", prefs.color_bandana);
  // The cube's: without a pick, `tokens.css` stands.
  const { dress } = prefs;
  const eyes = prefs.dress_eyes === null ? dress.eyes : `var(--${prefs.dress_eyes === "white" ? "white" : "ink-950"})`;
  for (const [token, color] of [["--cube-body", dress.body], ["--cube-screen", dress.screen], ["--cube-screen-broken", dress.screen], ["--cube-eye", eyes], ["--cube-hat", dress.hat_color]] as const) {
    if (color === null) style.removeProperty(token);
    else style.setProperty(token, color);
  }
  wearHat(dress.hat);
}
