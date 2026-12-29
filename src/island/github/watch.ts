/**
 * What is asked of GitHub again while you look at it (#324): each thing on
 * its own beat, only while its page is drawn and you are there.
 */

import { isle } from "../state";

interface Watched {
  node: HTMLElement;
  ask: () => Promise<number | null>;
}
const going = new Map<string, Watched>();

export const SOON = 5_000;
/** After GitHub did not answer. */
export const LATER = 30_000;

/** Whether it waits for its next turn. */
export const watched = (key: string): boolean => going.has(key);

/** `ask` runs in `first` ms, then again after as many as it says; `null`, no more. Drawn again, the same one goes on. */
export function watch(key: string, node: HTMLElement, ask: () => Promise<number | null>, first = SOON): void {
  const known = going.get(key);
  if (known) {
    Object.assign(known, { node, ask });
    return;
  }
  const one: Watched = { node, ask };
  going.set(key, one);
  const next = (ms: number): void => {
    window.setTimeout(() => {
      // Gone from sight, or nobody looks: the next drawing starts it again.
      if (!one.node.isConnected || isle.away) {
        going.delete(key);
        return;
      }
      void one.ask().then((wait) => {
        if (wait === null) going.delete(key);
        else next(wait);
      });
    }, ms);
  };
  next(first);
}
