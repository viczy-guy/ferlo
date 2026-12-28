/**
 * The mascot's screen (23/12), in Settings → Personalization → Appearance:
 * it, big and live, its eyes on the mouse; over it, as it looks on the closed
 * island; under it, its hat, its colors, its moods and the other mascots.
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type IslandPrefs } from "../../shared/ipc";
import { DRESS_OWN, DRESS_PALETTES, restsInBrand } from "../../shared/look";
import { FIXED_HATS, type Hat, HATS } from "../../shared/mascot-hats";
import { enter, momentMascot, type MascotState, setState, STATES } from "../../shared/mascot-moments";
import { type Mascot, mascotName, MASCOTS } from "../../shared/mascots";
import { choices, errorLine, group, segmented, setText } from "../../shared/ui/kit";
import { apply } from "../state";
import { colorControl } from "./colors";

/** The ones in front (#194): Ferlo's own, the Sticker and the Bolt. */
const MAIN_MASCOTS: readonly Mascot[] = ["cube", "sticker", "bolt"];
const GALLERY: readonly Mascot[] = [...MAIN_MASCOTS, ...MASCOTS.filter((m) => !MAIN_MASCOTS.includes(m))];
const TABS = ["hats", "colors", "moods", "who"] as const;
type Tab = (typeof TABS)[number];
const COLORS = ["body", "screen", "eyes", "hat_color"] as const;
const SNOWY: readonly (Hat | null)[] = ["santa", "tree", "snow"];

const any = <T>(list: readonly T[]): T => list[Math.floor(Math.random() * list.length)]!;
const hatName = (hat: Hat | null): string => t(`hat.${hat ?? "none"}`);

/** The snow that falls round it with a winter hat. */
function flakes(): HTMLElement {
  const box = el("div", "studio-flakes");
  box.append(...Array.from({ length: 14 }, (_, i) => {
    const flake = el("i");
    flake.style.cssText = `left:${(i * 37) % 100}%;top:${(i * 23) % 40}%;animation-duration:${3 + (i % 5)}s;animation-delay:${-(i % 7) * 0.6}s`;
    return flake;
  }));
  return box;
}

export function mascotStudio(redraw: () => void): { el: HTMLElement; draw: (prefs: IslandPrefs) => void } {
  const error = errorLine();
  let now: IslandPrefs | null = null;
  let last: string | null = null;
  const wear = (pieces: Record<string, string | null>): void => void apply(() => api.lookDress(pieces), error, redraw);
  const pickMascot = (mascot: Mascot): void => void apply(() => api.islandSetMascot(mascot), error, redraw);

  // The stage.
  const big = momentMascot("studio");
  const small = momentMascot("closed");
  const word = el("span", "studio-word");
  const pill = el("span", "pill wide");
  pill.append(small, word);
  const onIsland = el("div", "studio-mini");
  onIsland.append(pill, el("small", undefined, t("studio.onIsland")));
  const name = el("p", "studio-name");
  const step = (by: 1 | -1): void => {
    if (now) pickMascot(GALLERY[(GALLERY.indexOf(now.mascot) + by + GALLERY.length) % GALLERY.length]!);
  };
  const arrow = (by: 1 | -1, glyph: string, label: string): HTMLButtonElement => {
    const node = button(`studio-arrow ${by < 0 ? "before" : "after"}`, glyph, () => step(by));
    node.setAttribute("aria-label", label);
    node.title = label;
    return node;
  };
  const snow = flakes();
  const stage = el("div", "studio-stage");
  stage.append(onIsland, el("div", "studio-floor"), snow, big, arrow(-1, "‹", t("studio.before")), arrow(1, "›", t("studio.after")), name);

  // What is under it, one tab at a time.
  const flatNote = (): HTMLElement => el("p", "choice-about studio-flat", t("studio.flat"));
  const hats = choices(t("studio.hats"), [null, ...HATS].map((hat) => ({ value: hat, label: hatName(hat), preview: momentMascot("hat", "cube", null, hat) })), (hat) => wear({ hat }), "mascots studio-hats");
  const hatsPane = el("div");
  hatsPane.append(hats.el);
  const controls = new Map(COLORS.map((piece) => [piece, colorControl(t(`studio.${piece}`), "", DRESS_PALETTES[piece], (color) => wear({ [piece]: color }))]));
  const weak = el("p", "choice-about");
  const colorsPane = el("div");
  colorsPane.append(...[...controls.values()].map((c) => c.row), weak);
  const feel = (state: MascotState): void => {
    moods.set(state);
    word.textContent = t(`studio.say.${state}`);
    for (const host of [big, small]) setState(host, state);
  };
  const moods = choices(t("studio.moods"), STATES.map((value) => {
    const preview = momentMascot("mood");
    setState(preview, value);
    return { value, label: t(`studio.mood.${value}`), preview };
  }), feel, "mascots studio-hats");
  const gallery = choices(t("look.mascot"), GALLERY.map((value) => ({ value, label: mascotName(value), preview: momentMascot("gallery", value) })), pickMascot, "mascots");
  const galleryItems = [...gallery.el.children] as HTMLElement[];
  const notes = [flatNote(), flatNote()] as const;
  const panes: Record<Tab, HTMLElement> = { hats: el("div", "studio-pane"), colors: el("div", "studio-pane"), moods: el("div", "studio-pane"), who: el("div", "studio-pane") };
  panes.hats.append(hatsPane, notes[0]);
  panes.colors.append(colorsPane, notes[1]);
  panes.moods.append(moods.el);
  panes.who.append(gallery.el);
  const show = (tab: Tab): void => {
    tabs.set(tab);
    for (const one of TABS) panes[one].hidden = one !== tab;
  };
  const tabs = segmented(t("look.mascot"), TABS.map((tab) => [tab, t(`studio.${tab}`)] as const), show);

  // The cube, dressed whole: one change, stopped where it fails.
  const dressCube = (pieces: Record<string, string | null>): void => {
    for (const control of controls.values()) control.forget();
    void apply(async () => {
      if (now?.mascot !== "cube") await api.islandSetMascot("cube");
      await api.lookDress(pieces);
    }, error, redraw);
  };
  const surprise = button("btn-ghost", t("studio.surprise"), () => {
    dressCube({ hat: any([null, ...HATS]), ...Object.fromEntries(COLORS.map((piece) => [piece, any([null, ...DRESS_PALETTES[piece]])])) });
  });
  const reset = button("btn-ghost", t("studio.reset"), () => {
    dressCube({ hat: null, ...Object.fromEntries(COLORS.map((piece) => [piece, null])) });
  });
  const bar = el("div", "studio-bar");
  bar.append(tabs.el, surprise, reset);

  show("hats");
  feel("ok");
  return {
    el: group(stage, bar, ...TABS.map((tab) => panes[tab]), error),
    draw: (prefs) => {
      now = prefs;
      const { dress, mascot } = prefs;
      const cube = mascot === "cube";
      setText(name, cube ? `${mascotName(mascot)} · ${hatName(dress.hat)}` : mascotName(mascot));
      snow.hidden = !cube || !SNOWY.includes(dress.hat);
      hatsPane.hidden = colorsPane.hidden = !cube;
      for (const note of notes) note.hidden = cube;
      hats.set(dress.hat);
      gallery.set(mascot);
      GALLERY.forEach((one, i) => galleryItems[i]?.classList.toggle("in-brand", restsInBrand(prefs, one)));
      const hatOwn = dress.hat === null || FIXED_HATS.includes(dress.hat) ? null : getComputedStyle(document.body).getPropertyValue(`--hat-${dress.hat}`).trim();
      for (const [piece, control] of controls) {
        control.row.hidden = piece === "hat_color" && hatOwn === null;
        const own = piece === "hat_color" ? hatOwn ?? "" : DRESS_OWN[piece];
        if (!control.row.hidden) control.show(dress[piece] ?? own, own);
      }
      weak.hidden = prefs.dress_eyes === null;
      weak.textContent = prefs.dress_eyes === null ? "" : t(prefs.dress_eyes === "white" ? "studio.weakWhite" : "studio.weakBlack");
      const key = `${mascot} ${dress.hat ?? ""}`;
      if (last !== null && last !== key) enter(big);
      last = key;
    },
  };
}
