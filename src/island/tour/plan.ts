/**
 * The tour of what is new (22/12): its steps, when it shows, and where its
 * card goes. No imports but types: `scripts/check-tour.mjs` runs it in Node.
 */

import type { Section } from "../side/side";

/** One id per release line: a dev build of 0.13 does not show it again. */
export const NEWS_ID = "0.13";
/** Kept in its place on a new install: the same tour, told as a first look (28/12). */
export const FIRST_LOOK = "0";

export type StepId = "hello" | "mascot" | "side" | "home" | "tasks" | "notes" | "jira" | "prs" | "agents" | "music" | "settings" | "done";

export interface Step {
  id: StepId;
  /** The island moves there first, as a click on the sidebar would. */
  page?: Section;
  /** What lights up; none, the card in the middle. */
  target?: string;
}

export const STEPS: readonly Step[] = [
  { id: "hello" },
  { id: "mascot", target: ".side-head" },
  { id: "side", target: ".side" },
  { id: "home", page: "notices", target: ".main--notices" },
  { id: "tasks", page: "tasks", target: ".main--tasks" },
  { id: "notes", page: "notes", target: ".main--notes" },
  { id: "jira", page: "jira", target: ".main--jira" },
  { id: "prs", page: "prs", target: ".main--prs" },
  { id: "agents", page: "agents", target: ".main--agents" },
  { id: "music", page: "music", target: ".main--music" },
  { id: "settings", page: "settings", target: ".main--settings" },
  { id: "done" },
];

/** Shown on your open of the island, once per news id, and never while a card waits for you. */
export const tourDue = (seen: string | null, cardWaits: boolean): boolean => seen !== NEWS_ID && !cardWaits;

/** The first step from `from` on that is there; `null` past the last. */
export function nextStep(from: number, has: (step: Step) => boolean): number | null {
  for (let i = from; i < STEPS.length; i++) if (has(STEPS[i]!)) return i;
  return null;
}

/** "2 of 8": among the steps that are there, the last one ("All set!") not counted; `null` on it. */
export function stepCount(at: number, has: (step: Step) => boolean): { at: number; of: number } | null {
  const counted = STEPS.slice(0, -1).map((step, i) => (has(step) ? i : -1)).filter((i) => i >= 0);
  const place = counted.indexOf(at);
  return place < 0 ? null : { at: place + 1, of: counted.length };
}

export interface Box { x: number; y: number; w: number; h: number }

/** Room kept to the island's edge, and between what is lit and the card. */
const EDGE = 8;
const GAP = 12;

/**
 * Where the card goes in the island (`w` × `h`): beside what is lit, at its
 * right, left, under or over it, the first that holds the card whole; when
 * none does (a whole page lit), over its foot. Nothing lit: the middle.
 * Always inside the island, never cut.
 */
export function placeCard(lit: Box | null, w: number, h: number, card: { w: number; h: number }): { x: number; y: number } {
  const clamp = (v: number, low: number, high: number): number => Math.max(low, Math.min(v, high));
  const x = (v: number): number => clamp(v, EDGE, w - card.w - EDGE);
  const y = (v: number): number => clamp(v, EDGE, h - card.h - EDGE);
  if (!lit) return { x: x((w - card.w) / 2), y: y((h - card.h) / 2) };
  const fits = (p: { x: number; y: number }): boolean => p.x >= EDGE && p.y >= EDGE && p.x + card.w <= w - EDGE && p.y + card.h <= h - EDGE;
  const beside = [
    { x: lit.x + lit.w + GAP, y: y(lit.y) },
    { x: lit.x - GAP - card.w, y: y(lit.y) },
    { x: x(lit.x), y: lit.y + lit.h + GAP },
    { x: x(lit.x), y: lit.y - GAP - card.h },
  ];
  const spot = beside.find(fits);
  if (spot) return spot;
  return { x: x(lit.x + (lit.w - card.w) / 2), y: y(Math.min(lit.y + lit.h, h) - card.h - GAP) };
}
