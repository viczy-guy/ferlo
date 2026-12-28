/**
 * The chat the island folded on (23/12), or any screen you minimized (27/12):
 * opened again within half an hour, it is back where you were, at the same
 * place; and whether a click outside folds a chat at all. No imports: `scripts/check-parked.mjs` runs it alone.
 */

export interface Parked {
  section: string;
  at: number;
  /** Where each of its lists was scrolled, by its key. */
  scroll: ReadonlyMap<string, number>;
}

export const PARK_MS = 30 * 60_000;

let parked: Parked | null = null;

/** The island folds: `section`, the one to come back to; none, the next open begins on Home. */
export function park(section: string | null, scroll: ReadonlyMap<string, number>, now: number): void {
  parked = section === null ? null : { section, at: now, scroll };
}

/** The section to open again, once; none past its half hour. */
export function unpark(now: number): Parked | null {
  const back = parked && now - parked.at <= PARK_MS ? parked : null;
  parked = null;
  return back;
}

/** A click outside leaves the chat open while an answer is on its way, or something you wrote was not sent; "Minimize" folds it. */
export const staysOpen = (chat: string | null, answering: boolean, written: boolean): boolean => chat !== null && (answering || written);
