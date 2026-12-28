import { api } from "../../shared/ipc";
import { floatRects } from "../out/float";
import { cornerMoves } from "../fit/fit";
import { isle, root, SPRING_MS, MORPH_MS, SPRING_OVER } from "../state";
import { drawnMode } from "../draw";
import { shownSize, heldInCorner } from "./resize";

export const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
type Size = { width: number; height: number };
/** The island easing between two sizes, and where it is going. */
export let morph: { animation: Animation; from: Size; to: Size; spring: boolean; between: boolean } | undefined;
/** Bumped by every fit: a newer one takes over a morph mid-way. */
let fitTurn = 0;
/** The size last fitted; none yet: the first fit shows the island at once. */
let lastFit: Size | undefined;
/** The size last asked of the window: the asks run in order, so it ends there. */
export let asked: Size | undefined;
/** Asks not answered yet: until then the window may still pass through each. */
export const asking: Size[] = [];
export async function fitWindow(size: Size): Promise<void> {
  // The size it has, nothing on the way (a redraw that kept it): no ask. Each one sets the window's frame
  // and redraws it on the main thread, four times a second with agents at work in the peek (22/12).
  if (asked && sameSize(asked, size) && asking.length === 0) return;
  asked = size;
  asking.push(size);
  try {
    if (WINDOWS) await placeInTurn(size);
    else await api.islandFit(size.width, size.height);
    // No resize reaches a page that keeps its size: who follows it (the mascot's eyes) is told.
    if (MAC) window.dispatchEvent(new Event("resize"));
  } catch (error) {
    // Not taken: the next fit asks again.
    if (asked === size) asked = undefined;
    throw error;
  } finally {
    asking.splice(asking.indexOf(size), 1);
  }
}

/**
 * WebView2 draws the page at a new window size some frames after the window
 * took it, and meanwhile the old page shows from the window's new top-left
 * corner (#301). In a bottom corner that corner moves up or left, and the
 * island hanging from the bottom would show out of its place: it is hidden
 * until the page has the new size. The grip held there changes the window
 * only when held and let go.
 */
const WINDOWS = /Windows/.test(navigator.userAgent);
/** On macOS the page keeps its width and its place on the screen, whatever the window's size (23/12, `page_origin` in ferlo-core): `innerWidth` is not the window's. */
export const MAC = /Mac/.test(navigator.userAgent);
/** On Windows the asks run one after the other: one that hides the island first is never overtaken. */
let fits: Promise<void> = Promise.resolve();
/** The size the window took last; none yet. */
let windowSize: Size | undefined;
/** Asks under way that hide the island: it shows again when the last ends. */
let hiding = 0;

/** A frame drawn, or a moment if frames have stopped (a hidden window). */
const frame = (): Promise<void> => new Promise((resolve) => {
  requestAnimationFrame(() => resolve());
  setTimeout(resolve, 50);
});

/** The page has the size asked, or long enough passed: the screen may have bounded the window. */
export function resized(to: Size): Promise<void> {
  // What it shows did not move with the window: nothing to wait for.
  if (MAC) return Promise.resolve();
  return new Promise((resolve) => {
    const done = (): void => {
      window.removeEventListener("resize", check);
      clearTimeout(timer);
      resolve();
    };
    // Within a point: a fractional scale rounds the window to whole pixels.
    const check = (): void => {
      if (Math.abs(window.innerWidth - to.width) <= 1 && Math.abs(window.innerHeight - to.height) <= 1) done();
    };
    const timer = setTimeout(done, 250);
    window.addEventListener("resize", check);
    check();
  });
}

function placeInTurn(to: Size): Promise<void> {
  const turn = fits.then(() => placeWindow(to));
  fits = turn.catch(() => { /* The next ask runs anyway. */ });
  return turn;
}

async function placeWindow(to: Size): Promise<void> {
  // A later ask came while this one waited: the window goes there instead.
  if (to !== asked) return;
  const from = windowSize;
  if (from === undefined || !cornerMoves(isle.position, from, to)) {
    await api.islandFit(to.width, to.height);
    windowSize = to;
    return;
  }
  if (hiding++ === 0) root.style.opacity = "0";
  try {
    // Hidden on screen before the window moves; shown once the page is drawn at its new size.
    await frame();
    await frame();
    await api.islandFit(to.width, to.height);
    windowSize = to;
    await resized(to);
    await frame();
    await frame();
  } finally {
    if (--hiding === 0) root.style.opacity = "";
  }
}

/** Under the pointer the closed island only breathes (23/12): base.css scales it by 1.07, a little past it on the way; the window holds this much, for this long after it ends. */
const BREATH_ROOM = 1.1;
const BREATH_MS = 420;
/** It breathes in now; and the window holds that. */
export let breathing = false;
let breathRoom = false;
let breathTimer: number | undefined;
export function breathe(): void {
  const grown = drawnMode === "open" || isle.miniWide || root.querySelector(".closed--grown, .side-grown") !== null;
  // WebView2 blinks when a bottom corner's window grows (#301).
  const on = isle.hovered && !grown && !isle.away && !reducedMotion.matches && !(WINDOWS && isle.position.startsWith("bottom"));
  if (on === breathing) return;
  breathing = on;
  window.clearTimeout(breathTimer);
  if (!on) {
    root.classList.remove("island--near");
    breathTimer = window.setTimeout(() => {
      breathRoom = false;
      if (drawnMode !== "open") void fitWindowToContent(sizeBefore());
    }, BREATH_MS);
    return;
  }
  breathRoom = true;
  void fitWindowToContent(sizeBefore());
  // The window first, then the island in it.
  breathTimer = window.setTimeout(() => root.classList.add("island--near"), BREATH_AFTER_MS);
}
const BREATH_AFTER_MS = 40;
/** A size whatever the island breathes. */
function unscaled(node: Element = root): Size {
  const { width, height } = getComputedStyle(node);
  return { width: Number.parseFloat(width), height: Number.parseFloat(height) };
}
/** Where the island is, with the room it breathes in. */
function islandBox(): DOMRect {
  const now = root.getBoundingClientRect();
  if (!breathRoom) return now;
  const { width, height } = unscaled();
  // Opening, it breathes out: its own size, no room.
  if (root.classList.contains("island--open")) return new DOMRect(now.left, now.top, width, height);
  const [x = 0, y = 0] = getComputedStyle(root).transformOrigin.split(" ").map((at) => Number.parseFloat(at));
  const more = now.width / width - BREATH_ROOM;
  return new DOMRect(now.left + x * more, now.top + y * more, width * BREATH_ROOM, height * BREATH_ROOM);
}

const fitSize = (rect: { width: number; height: number }): Size => ({
  width: Math.ceil(rect.width),
  height: Math.min(shownSize()[1], Math.ceil(rect.height)),
});
/** Room kept round what is out over the desktop (21/12): its shadow. */
const FLOAT_SLACK = 12;
/** What the window holds: the island, and what is out of it. */
function drawnRect(): { width: number; height: number } {
  const island = islandBox();
  const floats = floatRects();
  if (floats.length > 0 || root.style.translate) {
    // Out over the desktop, or the island moved off the window's middle (21/12): the window stays centered on the camera, as wide each side.
    const all = [island, ...floats.map((r) => ({ left: r.left - FLOAT_SLACK, right: r.right + FLOAT_SLACK, bottom: r.bottom + 2 * FLOAT_SLACK }))];
    const mid = window.innerWidth / 2;
    return { width: 2 * Math.max(...all.map((r) => Math.max(mid - r.left, r.right - mid))), height: Math.max(...all.map((r) => r.bottom)) };
  }
  return island;
}
export const sameSize = (a: Size, b: Size): boolean => a.width === b.width && a.height === b.height;
const holds = (a: Size, b: Size): boolean => a.width >= b.width && a.height >= b.height;
/** The island's own size, without what is out of it (21/12). */
const islandSize = (): Size => fitSize(breathRoom ? unscaled() : root.getBoundingClientRect());
/** The island's size at the last fit: an ease starts from it. */
let lastIsland: Size | undefined;
/** What the island shows before a redraw: measured only while it eases. */
export const sizeBefore = (): Size | undefined => (morph ? islandSize() : lastIsland);

/** An ease under way stops where it is, and does not fit the window when it would have ended. */
export function stopMorph(): void {
  fitTurn++;
  morph?.animation.cancel();
  morph = undefined;
  root.classList.remove("island--morphing");
}

/**
 * Size the window to what is drawn, so no invisible area eats clicks. A
 * change of size eases (#118): the window first grows to hold both sizes,
 * the island eases from `before` to its new size (its content already laid
 * out at the final width, so nothing rewraps), and the window then shrinks
 * to fit. A redraw that keeps the destination (an agent event mid-way)
 * carries on from where the ease was. Nothing animates at rest.
 */
export async function fitWindowToContent(before: Size | undefined, fromOpen = false): Promise<void> {
  if (heldInCorner()) {
    // The size held shows at once.
    stopMorph();
    // The let-go eases from the size shown.
    lastFit = fitSize(drawnRect());
    lastIsland = islandSize();
    return;
  }
  const turn = ++fitTurn;
  const running = morph;
  const elapsed = running?.animation.currentTime;
  const started = running?.animation.startTime;
  running?.animation.cancel();
  morph = undefined;
  root.classList.remove("island--morphing");
  // The island eases between its own sizes; the window holds it and what is out over the desktop (21/12).
  const to = fitSize(drawnRect());
  const isl = islandSize();
  const carryOn = running !== undefined && sameSize(running.to, isl) && typeof elapsed === "number";
  const from = carryOn ? running.from : before;
  if (from === undefined || reducedMotion.matches || sameSize(from, isl)) {
    lastFit = to;
    lastIsland = isl;
    await fitWindow(to);
    return;
  }
  const inner = root.firstElementChild ? unscaled(root.firstElementChild).width : isl.width;
  root.style.setProperty("--morph-inner", `${inner}px`);
  root.classList.add("island--morphing");
  // The closed island grows and shrinks with a spring (21/12): past its size a little, then back.
  // Not from the open island: its whole height would take the pill far past its size (21/12).
  // A redraw mid-way keeps the ease it carries on.
  const open = root.classList.contains("island--open");
  const spring = carryOn ? running.spring : !open && !fromOpen;
  // Open and staying open (a panel comes or goes, 23/12): the sidebar goes with the island's edge, not at once to where it ends.
  const between = carryOn ? running.between : open && drawnMode === "open";
  root.classList.toggle("island--between", between);
  const animation = root.animate(
    [{ width: `${from.width}px`, height: `${from.height}px` }, { width: `${isl.width}px`, height: `${isl.height}px` }],
    spring ? { duration: SPRING_MS, easing: "cubic-bezier(0.32, 1.25, 0.48, 1)", fill: "both" } : { duration: MORPH_MS, easing: "cubic-bezier(0.32, 0.72, 0, 1)", fill: "both" },
  );
  const over = (a: number, b: number): number => (spring ? Math.ceil(Math.abs(a - b) * SPRING_OVER) : 0);
  const grown = {
    width: Math.max(from.width, to.width, isl.width + over(isl.width, from.width)),
    height: Math.max(from.height, to.height, isl.height + over(isl.height, from.height)),
  };
  // Held where it is until the window can show the new size. A window that
  // holds it already (a fold, a redraw mid-way), and is not on its way to a
  // smaller size, lets it run on: every hold costs a frame, and busy agents
  // redraw many times in one ease (#171).
  const ready =
    asked !== undefined &&
    holds(asked, grown) &&
    asking.every((size) => holds(size, grown)) &&
    holds({ width: window.innerWidth, height: window.innerHeight }, grown);
  if (!ready) animation.pause();
  // A new ease stands still for a frame before it moves: on the same start
  // it goes on as if it had never stopped.
  if (carryOn && ready && typeof started === "number") animation.startTime = started;
  else if (carryOn) animation.currentTime = elapsed;
  morph = { animation, from, to: isl, spring, between };
  try {
    if (!ready) {
      await fitWindow(grown);
      // The page learns its new size a frame or so after the window: easing
      // before that would push the island off its edge for a frame.
      for (let i = 0; i < 3 && (window.innerWidth < grown.width || window.innerHeight < grown.height); i++) {
        await new Promise(requestAnimationFrame);
      }
      if (turn !== fitTurn) return;
      animation.play();
    }
    await animation.finished;
  } catch {
    // Cancelled by a newer change, which then owns the window; or the IPC
    // failed, and the island must not stay held at its old size.
    if (turn !== fitTurn) return;
  }
  if (turn !== fitTurn) return;
  animation.cancel();
  morph = undefined;
  root.classList.remove("island--morphing");
  // What is out may have come or gone meanwhile.
  lastFit = fitSize(drawnRect());
  lastIsland = isl;
  await fitWindow(lastFit).catch(() => { /* The next redraw fits it again. */ });
}
