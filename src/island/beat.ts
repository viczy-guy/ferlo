/** The island's endless motions (#316): in step across redraws, and cheap. */

/**
 * One bar. What moves without end on the island takes 3 s, or a part of it
 * that fits a whole number of times (1.5, 1, 0.75, 0.5, 0.25 s…).
 */
const BAR_MS = 3000;

/**
 * WebKit wakes the whole page at each turn of a CSS animation, to tell it
 * (`animationiteration`): a critter's legs, four times a second, cost more
 * than their drawing (23/12). Nobody here listens to it, so the turns of a
 * bar are written out as one: the same motion, and every one of them wakes
 * the page at the same time, once a bar.
 */
function oneBar(effect: KeyframeEffect, turn: number): void {
  const times = Math.round(BAR_MS / turn);
  if (times < 2 || Math.abs(times * turn - BAR_MS) > 1) return;
  const frames = effect.getKeyframes();
  effect.setKeyframes(Array.from({ length: times }, (_, nth) => frames.map(({ computedOffset, ...frame }): Keyframe => ({ ...frame, offset: (nth + computedOffset) / times }))).flat());
  effect.updateTiming({ duration: BAR_MS });
}

/**
 * A redraw makes nodes anew: what moves without end goes on from where it
 * was instead of from its start. A delay keeps its place in the beat (the
 * dots one after another); a negative one is a beat of its own already
 * (Music's `--beat`), and what is paused stays.
 */
export function onBeat(root: HTMLElement): void {
  for (const motion of root.getAnimations({ subtree: true })) {
    const { effect } = motion;
    const timing = effect?.getTiming();
    if (!(effect instanceof KeyframeEffect) || timing?.iterations !== Infinity) continue;
    if (timing.direction === "normal" && typeof timing.duration === "number" && timing.duration > 0) oneBar(effect, timing.duration);
    if ((timing.delay ?? 0) >= 0 && motion.playState === "running" && motion.startTime !== 0) motion.startTime = 0;
  }
}
