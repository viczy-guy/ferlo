/**
 * The lively mascot (#145): eyes on the mouse, blinks, a look around, a nap,
 * and a reaction to clicks and to the island's color. With volume (#254): its
 * face slides toward the mouse and it floats a point with the mouse near; a
 * click makes it happy, dizzy or angry (src/shared/mascot-ladder.ts), each
 * with its sound (#259). One
 * mascot lives across renders, so its eyes and moves survive the redraws. Nothing runs while the
 * mascot is not lively or naps, and nothing is touched while the screen is
 * locked: a repaint of a locked island keeps WebKit busy until unlock (#51).
 */

import { api, type Gaze } from "../../shared/ipc";
import { CUBE_STATES, type CubeState, cubeState, pickAct } from "../../shared/mascot-designs";
import { onClick } from "../../shared/mascot-ladder";
import { aim as aimAt, endReaction, fidget, keepPace, type Layered, layeredMascot, type Move, play, REACTION_MS, showReaction, still, sulking } from "../../shared/mascot-layers";
import type { Mascot } from "../../shared/mascots";
import { playSound } from "../../shared/sounds";

/** No agent at work, nothing new and no mouse for this long: a nap, even under a notice left standing. */
const NAP_MS = 10 * 60_000;
const NAP_CHECK_MS = 30_000;
const BLINK_MS = 120;

/** Its faces; sad and curious since 21/12, for what it tells out of the island. */
export type Mood = "happy" | "wide" | "dizzy" | "angry" | "sad" | "curious";
const MOODS: readonly Mood[] = ["happy", "wide", "dizzy", "angry", "sad", "curious"];

let mascotNow: Layered | null = null;
let node: HTMLDivElement | null = null;
let drawn: Mascot | null = null;
let drawnWidth = 0;
let lively = true;
/** The screen is unlocked. */
let awake = true;
let napping = false;
let mood: Mood | null = null;
/** The face kept while it tells something out of the island (21/12): over any mood until it is back. */
let held: Mood | null = null;
let aim: [number, number] = [0, 0];
/** An agent at work, shown by the mascot (#226): it reads, eyes down toward the dots beside it. */
let reading = false;
/** Toward the dots: beside the mascot, or under it at the side. */
let read: [number, number] = [0.6, 1];
const AHEAD: [number, number] = [0, 0];
/** Where the eyes go now: reading, unless the mouse comes near; at rest, ahead; else the mouse. */
const target = (): [number, number] => (reading && !near ? read : resting ? AHEAD : aim);
let near = false;
/** The closed island rests (rest.ts): it blinks, and does nothing else. */
let resting = false;
let lastMove = Date.now();
let lastBusy = Date.now();
/** An agent at work, as of the last render. */
let busyNow = false;
/** The cube's state (22/12): it shows what goes on, lively or not. */
let state: CubeState = "ok";
/** Something new came while the screen was locked: the mascot wakes once it is unlocked. */
let stirred = false;
let clicks: number[] = [];
let origin = "";
let moodTimer: number | undefined;
let blinkTimer: number | undefined;
let glanceTimer: number | undefined;
let napTimer: number | undefined;
let fidgetTimer: number | undefined;

const rand = (low: number, high: number): number => low + Math.random() * (high - low);
const live = (): boolean => lively && awake && node !== null;
const calm = (): boolean => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/** The mascot to draw, `width` px wide (its size on the island, #254): the same node until the user picks another. */
export function livelyMascot(mascot: Mascot, width: number): HTMLDivElement | null {
  if (mascot !== drawn || width !== drawnWidth) {
    if (mascotNow) endReaction(mascotNow);
    clicks = [];
    drawn = mascot;
    drawnWidth = width;
    // Upright and flat (21/12): it breathes, and only its eyes and eyebrows move.
    mascotNow = layeredMascot(mascot, { w: width, island: true, moods: true }, "mascot breathe");
    node = mascotNow?.root ?? null;
    if (node) dress(node);
    paint();
    schedule();
  }
  // The island takes it to its new parents now: what it plays goes on, not over.
  if (node) keepPace(node);
  // Once it is in place: Rust measures the eyes' direction from here.
  if (node) queueMicrotask(report);
  return node;
}

/** The mouse resting on it this long pets it (21/12). */
const PET_MS = 700;

function dress(root: HTMLDivElement): void {
  // A jump is played once: left on, a redraw that moves the node would play it again.
  root.addEventListener("animationend", (event) => {
    if (event.target === root) root.classList.remove("bounce");
  });
  let petTimer: number | undefined;
  root.addEventListener("pointerenter", () => {
    window.clearTimeout(petTimer);
    petTimer = window.setTimeout(pet, PET_MS);
  });
  root.addEventListener("pointerleave", () => window.clearTimeout(petTimer));
}

// The window grows and shrinks after a render, and folds back without one:
// the mascot's place is read again whenever its size changes.
window.addEventListener("resize", () => queueMicrotask(report));

/** The mascot's center in the island, sent when it moves. */
function report(): void {
  if (!node?.isConnected || !lively) return;
  const box = node.getBoundingClientRect();
  if (box.width === 0) return;
  const x = Math.round(box.left + box.width / 2);
  const y = Math.round(box.top + box.height / 2);
  const key = `${x},${y}`;
  if (key === origin) return;
  origin = key;
  void api.islandGazeOrigin(x, y).catch(() => { origin = ""; });
}

export function setLively(on: boolean): void {
  if (on === lively) return;
  lively = on;
  if (!on) {
    if (mascotNow) endReaction(mascotNow);
    clicks = [];
    napping = false;
    stirred = false;
    mood = null;
    held = null;
    aim = [0, 0];
    near = false;
  } else origin = "";
  paint();
  schedule();
}

/** From Rust: a new direction, a mouse still moving, or the screen locking or unlocking. */
export function onGaze(gaze: Gaze): void {
  if (!lively) return;
  if (!gaze.awake) {
    if (awake) {
      awake = false;
      window.clearTimeout(moodTimer);
      // A reaction's timers would change the locked island's classes for seconds (#51).
      if (mascotNow) endReaction(mascotNow);
      schedule();
    }
    return;
  }
  const unlocked = !awake;
  awake = true;
  lastMove = Date.now();
  aim = [gaze.x, gaze.y];
  near = gaze.near;
  if (unlocked) settle();
  node?.classList.toggle("near", near);
  if (napping && (near || busyNow || stirred)) wakeUp();
  else if (!napping && !resting && mood !== "dizzy") look(...target());
}

/** Back from a locked screen: what was cut short ends now. */
function settle(): void {
  mood = null;
  if (mascotNow) endReaction(mascotNow);
  node?.classList.remove("blink");
  paint();
  schedule();
}

/** The mouse near it, as Rust last told. */
export const mouseNear = (): boolean => near;

/** The island goes to rest, or wakes: the looks around and the little acts stop, or start again. */
export function setResting(on: boolean): void {
  resting = on;
  if (!live()) return;
  if (!napping && mood !== "dizzy") look(...target());
  schedule();
}

/** The lively mascot, as the user set it: it also talks by itself now and then (20/12). */
export const isLively = (): boolean => lively;

/** An agent at work: no nap, and a napping mascot wakes. */
export function setBusy(on: boolean): void {
  // The ten minutes count from when the last one stopped, not from the last check.
  if (busyNow && !on) lastBusy = Date.now();
  busyNow = on;
  if (on) stir();
}

/** Something new, a notice or a card: a napping mascot wakes, and the ten minutes start again. */
export function stir(): void {
  lastBusy = Date.now();
  if (!napping) return;
  if (live()) wakeUp();
  else if (!awake) stirred = true;
}

/** The island's color and whether it shows an agent at work: the cube's state (22/12). */
export function setState(tone: string, working: boolean): void {
  const next = cubeState(tone, working);
  if (next === state) return;
  state = next;
  paint();
}

/** It comes out beside the island to tell something (22/12): the cube jumps toward you; the others keep their own moves. */
export function comeTalk(): void {
  if (drawn !== "cube") return;
  move("come");
  // It talks smiling, as in the prototype, unless it already shows a face or something failed or waits.
  if (live() && !mood && !held && state !== "fail" && state !== "wait") feel("happy", COME_MS);
}

/** The cube's coming to talk (mascot.css's cq-come). */
const COME_MS = 3200;

/** "Mascot at work" (#226): while an agent works, the eyes read; the mouse near still draws them. Not lively, they read too, and go back ahead. */
export function setReading(on: boolean, under = false): void {
  const toward: [number, number] = under ? [0, 1] : [0.6, 1];
  if (reading === on && read[0] === toward[0]) return;
  reading = on;
  read = toward;
  if (!node || napping || mood === "dizzy") return;
  if (lively) {
    if (awake) look(...target());
  } else look(...(on ? read : AHEAD));
}

/** It placed itself somewhere else (out of the island and back): Rust measures the eyes' direction from there. */
export function placed(): void {
  queueMicrotask(report);
}

/**
 * The face it keeps while it tells something out of the island (21/12), and a
 * move: `null` gives the face back. Nothing while the screen is locked.
 */
export function hold(next: Mood | null, kind?: Move): void {
  if (!node || (lively && !awake)) return;
  if (next) stir();
  held = lively ? next : null;
  paint();
  if (kind) move(kind);
}

/** A move of its own (the jump out of the island, the wave back); `null` stops the call. */
export function moveNow(kind: Move | null): void {
  if (!mascotNow) return;
  if (kind === null) still(mascotNow);
  else move(kind);
}

/** The mouse rested on it (21/12): happy, a hop. */
export function pet(): void {
  if (!live() || napping || held) return;
  move("pip");
  feel("happy", 1500);
}

/** A click on the island: happy; three quick ones, dizzy; going on, angry; asleep, startled (#254). */
export function poke(): void {
  if (!live() || !mascotNow) return;
  const layered = mascotNow;
  const next = onClick(clicks, Date.now(), { asleep: napping, dizzy: mood === "dizzy", sulking: sulking(layered) });
  clicks = next.clicks;
  const reaction = next.reaction;
  if (!reaction) return;
  if (reaction === "startle") wakeUp(false);
  showReaction(layered, reaction, calm(), () => { if (mascotNow === layered) clicks = []; });
  playSound(reaction);
  feel(reaction === "startle" ? "wide" : reaction, REACTION_MS[reaction]);
}

/** The opening landed here (#264): a heart, with no sound of its own (the opening's just played). */
export function greet(): void {
  if (!live() || !mascotNow || napping) return;
  showReaction(mascotNow, "happy", calm());
  feel("happy", REACTION_MS.happy);
}

/**
 * The island's color rose, or a phrase came (#258). Lively (#254): it turns
 * its face to the phrase and back, hops once only for what went well (green,
 * Atlantis's turquoise #173, an approved PR), smiles for the pink welcome
 * back (#157), and opens its eyes wide for the rest: never a jump for an
 * error. Not lively, the jump it always had. Nothing while the screen is
 * locked.
 */
export function react(tone: "green" | "atlantis" | "blue" | "amber" | "red" | "pink", good = tone === "green" || tone === "atlantis"): void {
  if (!node || (lively && !awake)) return;
  stir();
  if (!live()) {
    jump();
    return;
  }
  if (good) move("hop");
  feel(good || tone === "pink" ? "happy" : "wide", tone === "red" ? 1400 : 900);
  glance();
}

/** Toward the phrase beside it, once it is drawn, then back to the mouse. */
function glance(): void {
  window.requestAnimationFrame(() => {
    const phrase = document.querySelector(".say-text");
    if (!node || !phrase || napping) return;
    const from = node.getBoundingClientRect();
    const to = phrase.getBoundingClientRect();
    const dx = to.left + to.width / 2 - (from.left + from.width / 2);
    const dy = to.top + to.height / 2 - (from.top + from.height / 2);
    look(Math.sign(Math.round(dx)), Math.abs(dy) > from.height ? Math.sign(dy) : 0.3);
    window.setTimeout(() => { if (live() && !napping && mood !== "dizzy") look(...target()); }, 1400);
  });
}

function jump(): void {
  // The island's: one jump that squashes and stretches (21/12).
  if (mascotNow && !calm()) {
    play(mascotNow, "jump");
    return;
  }
  // Reduce motion: no jump, and no class left on that would play one later.
  if (!node || calm()) return;
  node.classList.remove("bounce");
  void node.getBoundingClientRect();
  node.classList.add("bounce");
}

/** Awake again, startled (21/12): wide eyes and a jump; `hop` false when a startle plays its own. */
function wakeUp(hop = true): void {
  napping = false;
  stirred = false;
  lastMove = Date.now();
  paint();
  if (hop) {
    feel("wide", 900);
    jump();
  }
  schedule();
}

function feel(next: Mood, ms: number): void {
  window.clearTimeout(moodTimer);
  mood = next;
  paint();
  moodTimer = window.setTimeout(() => {
    // Cleared even with no mascot drawn: the next one would wear it.
    mood = null;
    if (live()) paint();
  }, ms);
}

function move(kind: Move): void {
  if (!mascotNow || calm()) return;
  play(mascotNow, kind);
}

/** The eyes toward -1..1 each way: on the island the drawing stays flat, only the eyes and eyebrows go (21/12). */
function look(lx: number, ly: number): void {
  if (!mascotNow) return;
  aimAt(mascotNow, lx, ly, { turn: false, mood: (held ?? mood) !== null });
}

function blink(): void {
  if (!live() || napping || mood) return;
  node?.classList.add("blink");
  window.setTimeout(() => { if (awake) node?.classList.remove("blink"); }, BLINK_MS);
}

/** The classes for the mood, the nap and the eyes, on the node as it is now. */
function paint(): void {
  if (!node) return;
  const on = lively;
  const face = held ?? mood;
  for (const name of MOODS) node.classList.toggle(name, on && face === name);
  for (const name of CUBE_STATES) node.classList.toggle(`q-${name}`, name === state);
  node.classList.toggle("asleep", on && napping);
  node.classList.toggle("near", on && near);
  if (!on) node.classList.remove("blink");
  if (!on) look(...(reading ? read : AHEAD));
  else if (napping) look(0, 0.5);
  else if (mood !== "dizzy") look(...target());
}

/** Timers run only while the mascot is lively, the screen unlocked and the mascot awake. */
function schedule(): void {
  window.clearTimeout(blinkTimer);
  window.clearTimeout(glanceTimer);
  window.clearTimeout(napTimer);
  window.clearTimeout(fidgetTimer);
  if (!live() || napping) return;
  blinks();
  naps();
  if (resting) return;
  glances();
  fidgets();
}

function blinks(): void {
  blinkTimer = window.setTimeout(() => {
    blink();
    if (Math.random() < 0.22) window.setTimeout(blink, 280);
    blinks();
  }, rand(2500, 6000));
}

/** With the mouse at rest, a look to one side now and then. */
function glances(): void {
  glanceTimer = window.setTimeout(() => {
    if (live() && !napping && !mood && Date.now() - lastMove > 4000) {
      look(rand(-1, 1), rand(-0.6, 0.8));
      window.setTimeout(() => { if (live() && !mood && !napping) look(...target()); }, 1300);
    }
    glances();
  }, rand(5000, 10_000));
}

/** At rest, every 9 to 20 s, the cube does something of its own (22/12); the others keep to their blinks and glances. */
function fidgets(): void {
  fidgetTimer = window.setTimeout(() => {
    if (live() && !napping && !mood && !held && !near && state === "ok" && mascotNow && !calm()) fidget(mascotNow, pickAct(Math.random()));
    fidgets();
  }, rand(9000, 20_000));
}

function naps(): void {
  napTimer = window.setTimeout(() => {
    const now = Date.now();
    if (busyNow) lastBusy = now;
    if (now - lastMove >= NAP_MS && now - lastBusy >= NAP_MS) {
      napping = true;
      mood = null;
      paint();
      schedule();
      return;
    }
    naps();
  }, NAP_CHECK_MS);
}
