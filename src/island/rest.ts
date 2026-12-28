/**
 * The closed island at rest (23/12): with nothing going on and the mouse far
 * for a while, it stops moving but for a blink, as when nobody looks (#51).
 * One endless motion, however small, has the app, WebKit and the screen draw
 * every frame; at rest they sleep. The mouse coming near, or anything new,
 * wakes it at once.
 */

const REST_MS = 30_000;

let resting = false;
let timer: number | undefined;
let hook: (on: boolean) => void = () => undefined;

export const atRest = (): boolean => resting;

/** `on` changed: the island's class and the mascot's timers follow. */
export function setRestHook(changed: (on: boolean) => void): void {
  hook = changed;
}

/** Whether nothing goes on now; `anew`, something just came and the wait starts again. */
export function restWhen(still: boolean, anew = false): void {
  if (still && !anew && (resting || timer !== undefined)) return;
  window.clearTimeout(timer);
  timer = still ? window.setTimeout(() => { timer = undefined; rest(true); }, REST_MS) : undefined;
  rest(false);
}

function rest(on: boolean): void {
  if (on === resting) return;
  resting = on;
  hook(on);
}
