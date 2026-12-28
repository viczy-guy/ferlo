/**
 * The mascot talks by itself now and then (20/12): out of the island, a
 * short line about what goes on, then back. Minutes apart, only with the
 * lively mascot, never the same line twice in a row. View state only.
 */

/** Between two lines, at least and at most. */
const EVERY_MS: [number, number] = [8 * 60_000, 15 * 60_000];
/** How long a line stays out. */
export const IDLE_SAY_MS = 3_400;

let next = Date.now() + EVERY_MS[0];
let said = "";
let saying: { text: string; until: number } | null = null;

const later = (now: number): number => now + EVERY_MS[0] + Math.random() * (EVERY_MS[1] - EVERY_MS[0]);

/** What it says now, if anything: a new line once its minutes came; `free`, nothing else is out or waits. */
export function idleSay(free: boolean, at: number, lines: () => string[]): string | null {
  if (saying && at < saying.until) return saying.text;
  saying = null;
  if (!free || at < next) return null;
  next = later(at);
  const fresh = lines().filter((line) => line !== said);
  said = fresh[Math.floor(Math.random() * fresh.length)] ?? "";
  if (!said) return null;
  saying = { text: said, until: at + IDLE_SAY_MS };
  return said;
}

/** When the line out goes back, for the island to draw then. */
export const idleUntil = (): number | null => saying?.until ?? null;

/** Its ×, a click, or something else to say: back in, the minutes count again. */
export function idleHush(at: number): void {
  saying = null;
  next = later(at);
}
