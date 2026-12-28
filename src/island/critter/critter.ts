/**
 * The agents' pixel critters (19/12): one for each guide (Claude Code, Codex,
 * the JiraBot) and, in its color, one for each conversation. Ours, drawn on
 * an 11-column grid in the spirit of a pixel creature, never a maker's mark.
 * They move a pixel at a time, by CSS alone: what they do is a class.
 */

import { el, shape, sheets } from "../../shared/dom";
import { badge, frameSeed } from "./faces";
import { CHATS, type CritterState, FAMILY, type Kind, MAPS } from "./shape";

export { botFrame, botKid, modelFace } from "./faces";
export { type CritterState, critterState, guideKind, guideState } from "./shape";

type Cell = [number, number];
/** The eyes, from an eye's top cell: open, half shut, squeezed, wide, glad, crossed, shut. */
const EYES: Record<CritterState | "base", (x: number, y: number) => Cell[]> = {
  base: (x, y) => [[x, y], [x, y + 1]],
  idle: (x, y) => [[x, y], [x, y + 1]],
  read: (x, y) => [[x, y], [x, y + 1]],
  edit: (x, y) => [[x, y + 1], [x, y + 2]],
  run: (x, y) => [[x - 1, y + 1], [x, y + 1], [x + 1, y + 1]],
  wait: (x, y) => [[x, y - 1], [x, y], [x, y + 1]],
  done: (x, y) => [[x - 1, y + 1], [x - 1, y], [x, y], [x + 1, y], [x + 1, y + 1]],
  fail: (x, y) => [[x - 1, y], [x + 1, y], [x, y + 1], [x - 1, y + 2], [x + 1, y + 2]],
  old: (x, y) => [[x - 1, y + 1], [x, y + 1]],
};
const cells = (list: Cell[]): string => list.map(([x, y]) => `M${x} ${y}h1v1h-1z`).join("");

/**
 * The critter, `size` points wide (a whole number of points per pixel: 11,
 * 22 or 33), in `color`; `chat` > 0 draws a conversation's (its shape and shade by
 * that number), 0 the guide's own. `seed` spreads their blinks apart.
 */
export function critter(kind: Kind, state: CritterState, color: string, size: 11 | 22 | 33, chat = 0, seed = 0): HTMLElement {
  const map = MAPS[chat > 0 ? CHATS[(chat - 1) % CHATS.length]! : kind];
  // Each conversation another tone of its family (P:4682); a guide of no family, shades of its color, its lit eyes white.
  const tone = chat % 4;
  const family = Object.hasOwn(FAMILY, color) ? FAMILY[color] : undefined;
  const body = family ? `var(--fam-${family}-${tone + 1})` : [color, `color-mix(in srgb, ${color} 80%, var(--white))`, `color-mix(in srgb, ${color} 78%, var(--black))`, `color-mix(in srgb, ${color} 88%, var(--white))`][tone]!;
  const eye = !map.lit ? "var(--face-screen)" : family ? `var(--fam-${family}-eye-${tone + 1})` : "var(--white)";
  const open = EYES[state];
  const fill: Cell[] = [];
  const dark: Cell[] = [];
  const eyes: Cell[] = [];
  map.m.forEach((row, y) => [...row].forEach((ch, x) => {
    if (ch === "D" || (ch === "E" && row[x - 1] === "D")) dark.push([x, y]);
    else if (ch !== ".") fill.push([x, y]);
    if (ch === "E" && map.m[y - 1]?.[x] !== "E") eyes.push(...open(x, y));
  }));
  const legs = map.legs.map((x): Cell => [x, 9]);
  const node = el("span", `critter critter--${state}`);
  node.style.setProperty("--size", `${size}px`);
  node.style.setProperty("--d", frameSeed(seed));
  node.setAttribute("aria-hidden", "true");
  const path = (list: Cell[], paint: string): SVGElement => shape("path", { d: cells(list), style: `fill:${paint}` });
  node.append(
    sheets("crit-body", "0 -1 11 11", size,
      [path([...fill, ...map.legs.map((x): Cell => [x, 8])], body), path(dark, `color-mix(in srgb, ${body} 60%, var(--black))`)],
      ["crit-leg0", path(legs.filter((_, i) => i % 2 === 0), body)],
      ["crit-leg1", path(legs.filter((_, i) => i % 2 === 1), body)],
      ["crit-look", path(eyes, eye)],
    ),
    ...badge(state),
  );
  return node;
}
