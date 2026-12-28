/**
 * Settings → Personalization → Appearance (#194): the mascot, the colors and
 * the opening.
 */

import { el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type LookColor, type OpeningSwitch } from "../../shared/ipc";
import { applyLook, PALETTES, restsInBrand } from "../../shared/look";
import { errorLine, group, pageTitle, row, section, sectionFoot, setText, stackRow, switchRow, type SwitchRow } from "../../shared/ui/kit";
import { momentMascot, setMascot } from "../../shared/mascot-moments";
import { apply, S } from "../state";
import { colorControl } from "./colors";
import { mascotStudio } from "./mascot";

const LOOK_COLORS: readonly LookColor[] = ["main", "body", "bandana"];
const OPENING_SWITCHES: readonly OpeningSwitch[] = ["animation", "sound"];

let draw: () => void = () => undefined;

export function lookPart(page: HTMLElement): void {
  const loadError = errorLine();
  const content = el("div", "page-body");

  // The mascot, on a screen of its own (23/12).
  const studio = mascotStudio(() => draw());
  const mascotSection = section(t("look.mascot"));
  mascotSection.append(studio.el, sectionFoot(t("island.note")));

  // The colors, and the closed island saying something, to see them together.
  const colorsError = errorLine();
  const controls = new Map(LOOK_COLORS.map((which) => [which, colorControl(t(`look.${which}`), which === "main" ? t("look.mainNote") : "", PALETTES[which], (color) => void apply(() => api.lookSetColor(which, color), colorsError, draw))]));
  const samples = (["sticker", "bandana"] as const).map((mascot) => {
    const sample = el("span", "pill wide");
    sample.append(momentMascot("pill", mascot), el("span", "say", t("opening.work")));
    return sample;
  });
  const sampleRow = row(t("look.sample"), "", ...samples);
  const weak = el("p", "row-desc");
  const weakRow = stackRow(weak);
  const colorsSection = section(t("look.colors"));
  colorsSection.append(group(...[...controls.values()].map((c) => c.row), sampleRow.root, weakRow, colorsError), sectionFoot(t("look.colorsNote")));

  // The opening: its animation and its sound.
  const openingError = errorLine();
  const openings = new Map<OpeningSwitch, SwitchRow>(OPENING_SWITCHES.map((which) => [
    which,
    switchRow(t(`look.opening.${which}`), t(`look.opening.${which}Note`), (on) => void apply(() => api.lookSetOpening(which, on), openingError, draw)),
  ]));
  const openingSection = section(t("look.opening"));
  openingSection.append(group(...[...openings.values()].map((r) => r.root), openingError), sectionFoot(t("look.openingNote")));

  content.append(mascotSection, colorsSection, openingSection);
  page.append(pageTitle(t("nav.look"), t("page.look")), loadError, content);

  draw = () => {
    const prefs = S.island;
    setText(loadError, prefs ? "" : S.islandError ?? "");
    content.hidden = !prefs;
    if (!prefs) return;
    applyLook(prefs);
    setMascot(prefs.mascot);
    document.body.classList.toggle("mascot-plain", !restsInBrand(prefs, prefs.mascot));
    studio.draw(prefs);
    for (const [which, control] of controls) control.show(prefs[`color_${which}`], prefs.own_colors[which]);
    // The bandana's color, only for who wears it; the sample is the mascot those colors dress.
    controls.get("bandana")!.row.hidden = prefs.mascot !== "bandana";
    samples[0]!.hidden = prefs.mascot === "bandana";
    samples[1]!.hidden = prefs.mascot !== "bandana";
    weakRow.hidden = prefs.body_fallback === null;
    weak.textContent = prefs.body_fallback === null ? "" : t(prefs.body_fallback === "white" ? "look.weakWhite" : "look.weakBlack");
    for (const [which, line] of openings) line.control.set(which === "animation" ? prefs.opening : prefs[`opening_${which}`]);
  };
  draw();
}

export const drawLook = (): void => draw();
