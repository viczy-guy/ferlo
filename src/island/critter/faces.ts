/**
 * The faces (21/12), drawn as the prototype draws them: Claude Code's and the
 * Codex's (a tile, its dark screen, two eyes), the frame a bot's face sits in,
 * and a bot's conversations, its "filhotes". Ours, never a maker's mark. What
 * they do is a class: critter.css moves them.
 */

import { el, shape, sheets } from "../../shared/dom";
import type { CritterState } from "./shape";

const AT_WORK = new Set<CritterState>(["read", "run", "edit"]);

/** Its delay: they never blink together. */
export const frameSeed = (seed: number): string => `-${(Math.abs(Math.trunc(seed)) % 17) / 4}s`;

/** When each face was first drawn done, by whose it is. */
const doneAt = new Map<string, number>();

/**
 * Done, a face is glad once (critter.css `--yay`): drawn again with the
 * island (any event), it goes on from where it was instead of jumping again
 * (22/12). Back at work, waiting or failed, the next done is glad anew.
 */
function gladOnce(node: HTMLElement, whose: string, state: CritterState): void {
  if (state === "done") {
    const now = Date.now();
    const at = doneAt.get(whose) ?? now;
    doneAt.set(whose, at);
    node.style.setProperty("--yay", `${at - now}ms`);
  } else if (state !== "idle") doneAt.delete(whose);
}

/** The corner badge (P:4715): three dots at work, "!" waiting or failed, "✓" done. */
export function badge(state: CritterState): HTMLElement[] {
  let node: HTMLElement | null = null;
  if (AT_WORK.has(state)) {
    node = el("span", "av-dots");
    node.append(el("i"), el("i"), el("i"));
  } else if (state === "wait" || state === "fail" || state === "done") node = el("span", `av-badge av-badge--${state}`, state === "done" ? "✓" : "!");
  node?.setAttribute("aria-hidden", "true");
  return node ? [node] : [];
}

const eye = (tag: "rect" | "circle" | "path", attrs: Record<string, string | number>): SVGElement => shape(tag, { class: "model-eye", ...attrs });
const line = (d: string, width: number): SVGElement => shape("path", { class: "model-eye model-line", d, "stroke-width": width });
/** The eyes by state (P:4733): still ones that blink and peek; squinting at work, wide waiting, glad done, sad failed. */
const EYES: Partial<Record<CritterState, () => SVGElement[]>> = {
  run: () => [line("M7.6 12h2.8M13.6 12h2.8", 1.6)],
  wait: () => [eye("circle", { cx: 9, cy: 12, r: 1.8 }), eye("circle", { cx: 15, cy: 12, r: 1.8 })],
  done: () => [line("M7.6 13q1.4-2 2.8 0M13.6 13q1.4-2 2.8 0", 1.5)],
  fail: () => [
    eye("rect", { x: 8, y: 12, width: 2, height: 2.6, rx: 1 }),
    eye("rect", { x: 14, y: 12, width: 2, height: 2.6, rx: 1 }),
    shape("path", { class: "model-line", d: "M7.5 10.4l2.6-.9M16.5 10.4l-2.6-.9", "stroke-width": 1.1 }),
  ],
};
const STILL = (): SVGElement[] => [eye("rect", { x: 8, y: 10, width: 2, height: 4, rx: 1 }), eye("rect", { x: 14, y: 10, width: 2, height: 4, rx: 1 })];

/**
 * A model's face, `size` points wide: its tile and eyes in `--face-tile` and
 * `--face-eye` (set by whoever paints it), its look by `state`.
 */
export function modelFace(state: CritterState, size: number, seed = 0): HTMLElement {
  const node = el("span", `model-face model-face--${state}`);
  node.style.setProperty("--size", `${size}px`);
  node.style.setProperty("--d", frameSeed(seed));
  gladOnce(node, `model ${seed}`, state);
  node.append(
    sheets("model-body", "0 0 24 24", size,
      [
        shape("rect", { class: "model-tile", x: 0.5, y: 0.5, width: 23, height: 23, rx: 7 }),
        shape("rect", { class: "model-screen", x: 3.5, y: 5.5, width: 17, height: 13, rx: 4.5 }),
      ],
      ["model-look", ...(EYES[state] ?? STILL)()],
    ),
    ...badge(state),
  );
  return node;
}

/** A bot's face (the JiraBot's, the ObsidianBot's, a filhote) in its frame: what it does moves it, and its badge. */
export function botFrame(face: HTMLElement, state: CritterState, size: number, seed = 0): HTMLElement {
  const node = el("span", `bot-av bot-av--${state}`);
  node.style.setProperty("--size", `${size}px`);
  node.style.setProperty("--d", frameSeed(seed));
  gladOnce(node, `bot ${seed}`, state);
  node.append(face, ...badge(state));
  return node;
}

/** The bots' bodies, theirs and their filhotes': the JiraBot a ticket, the ObsidianBot a crystal (P:2823, 2989). */
export const TICKET = "M7 8.5h18a3 3 0 0 1 3 3v3.2a3.1 3.1 0 0 0 0 6.2v3.6a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3v-3.6a3.1 3.1 0 0 0 0-6.2v-3.2a3 3 0 0 1 3-3z";
export const TICKET_TOP = "M7 8.5h18a3 3 0 0 1 3 3v1.5H4v-1.5a3 3 0 0 1 3-3z";
export const CRYSTAL = "M16 7.5L26.5 13V23.5L16 29.5L5.5 23.5V13z";
export const CRYSTAL_TOP = "M16 7.2L26.6 12.8L16 18L5.4 12.8z";
export const CRYSTAL_SIDE = "M5.4 12.8L16 18V29.8L5.4 23.8z";

const paint = (fill: string, stroke?: string): string => `fill:${fill}${stroke ? `;stroke:${stroke}` : ""}`;

/**
 * A bot's conversation, a filhote of it (P:4757): its body in a tone of the
 * family; one antenna, two, or a cap; a pill, a strip or a one-eyed visor;
 * its eyes saying what it does. `seed` (its number, 1 on) picks which.
 */
export function botKid(bot: "jira" | "obs", state: CritterState, size: number, seed = 1): HTMLElement {
  const v = Math.max(1, Math.abs(Math.trunc(seed)));
  const k = (v - 1) % 3;
  const tile = `var(--fam-${bot}-${(v % 4) + 1})`;
  const lit = `var(--fam-${bot}-eye-${(v % 4) + 1})`;
  const light = `color-mix(in srgb, ${tile} 55%, var(--white))`;
  const dark = `color-mix(in srgb, ${tile} 70%, var(--black))`;
  const mast = (d: string, width: number): SVGElement => shape("path", { d, style: paint("none", light), "stroke-width": width, "stroke-linecap": "round" });
  const top = bot === "jira"
    ? [mast("M16 8.5L19.5 4.4", 1.6), mast("M10.5 8.5V5.2M21.5 8.5V5.2", 1.6), shape("path", { d: "M8 9.2Q16 2.6 24 9.2z", style: paint(light) })][k]!
    : [mast("M16 7.4V3.8", 1.5), mast("M12.5 9L9.5 4.6M19.5 9L22.5 4.6", 1.5), shape("path", { d: "M16 1.2L18.6 5.4L16 8.6L13.4 5.4z", style: paint(light) })][k]!;
  const dots: [number, number, number][] = bot === "jira"
    ? [[[20.2, 3.6, 2.1]], [[10.5, 4.4, 1.7], [21.5, 4.4, 1.7]], [[16, 4.6, 1.6]]][k]! as [number, number, number][]
    : [[[16, 3, 2.1]], [[9.2, 4, 1.8], [22.8, 4, 1.8]], []][k]! as [number, number, number][];
  const body = bot === "jira"
    ? [shape("path", { d: TICKET, style: paint(tile) }), shape("path", { d: TICKET_TOP, style: paint(light) })]
    : [shape("path", { d: CRYSTAL, style: paint(tile, tile), "stroke-width": 2, "stroke-linejoin": "round" }), shape("path", { d: CRYSTAL_TOP, style: paint(light) }), shape("path", { d: CRYSTAL_SIDE, style: paint(dark) })];
  const screen = paint(bot === "jira" ? "var(--navy-950)" : "var(--plum-950)");
  const visor = [
    shape("rect", { x: 8, y: 14.5, width: 16, height: 9.5, rx: 4.75, style: screen }),
    shape("rect", { x: 5.6, y: 15, width: 20.8, height: 8.4, rx: 2.2, style: screen }),
    shape("circle", { cx: 16, cy: 19.3, r: 5.4, style: screen }),
  ][k]!;
  const xs = k === 2 ? [16] : k === 1 ? [10.4, 18.7] : [11.5, 17.6];
  const pills = (y: number, h: number): SVGElement => shape("g", { style: paint(lit) }, ...xs.map((x) => shape("rect", { x: x - 1.45, y, width: 2.9, height: h, rx: 1.45 })));
  const arcs = (d: (x: number) => string, width: number): SVGElement => shape("g", { style: paint("none", lit), "stroke-width": width, "stroke-linecap": "round" }, ...xs.map((x) => shape("path", { d: d(x) })));
  // Glad or sad they keep still; else they blink and look around.
  const still = state === "done" ? [arcs((x) => `M${x - 1.7} 20.2q1.7-2.4 3.4 0`, 1.5)]
    : state === "fail" ? [arcs((x) => `M${x - 1.9} 17.2q1.9-1.8 3.8 0`, 1.2), pills(18.6, 3.4)]
    : [];
  const kid = sheets(`bot-face bot-kid${AT_WORK.has(state) ? " bot-thinks" : ""}`, "0 0 32 32", size, [top, ...body, visor, ...still],
    ...dots.map(([cx, cy, r]): [string, SVGElement] => ["bot-lights", shape("circle", { cx, cy, r, style: paint(lit) })]),
    ...(still.length > 0 ? [] : [["bot-eyes", state === "wait" ? pills(16, 6.4) : pills(16.7, 5.2)] as [string, SVGElement]]),
  );
  return botFrame(kid, state, size, v);
}
