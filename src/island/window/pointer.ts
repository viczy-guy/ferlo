import { api } from "../../shared/ipc";
import { asking as askOpen, holdKeys } from "../box/ask";
import { musicWingKey } from "../music/music";
import { floatShown } from "../out/float";
import { isle, HIDE_DELAY_MS, root, smallNow } from "../state";
import { modeNow } from "../mode";
import { restSoon, render } from "../draw";
import { setPinned } from "../go";
import { showMini, hideMini } from "../closed/small";
import { press, droppedUntil } from "./drag";
import { resizing } from "./resize";
import { morph, asking, asked, resized } from "./fit";

/** The pointer is over the window now, whatever the island keeps open meanwhile. */
export let pointerIn = false;

export function setHovered(inside: boolean): void {
  if (!inside) isle.hoverTurn++;
  pointerIn = inside;
  restSoon();
  // Its grip held, it stays open though the pointer leaves it (#221).
  if (!inside && resizing) return;
  // Moved by hand, it opens once the pointer comes back to it (#184).
  if (inside && (press?.dragging || Date.now() < droppedUntil)) return;
  window.clearTimeout(isle.hideTimer);
  isle.hideTimer = undefined;
  if (inside) {
    // Come in over a balloon: the island breathes once the pointer is on it (21/12).
    if (!isle.hovered && (fitting() || floatShown())) void openWhenOver();
    else if (!isle.hovered) {
      isle.hovered = true;
      // Come in on the small island's cover: its mini player at once (21/12).
      if (pointerFresh() && pointerSeen && over(".notch .music-wing", pointerSeen)) showMini();
      render();
      void watchCover();
    }
    return;
  }
  if (!isle.hovered) return;
  // One short timer, only after the pointer left: brushing past the edge
  // must not fold the island, and a folded island runs no timers at all.
  const turn = isle.hoverTurn;
  const check = async (): Promise<void> => {
    // The system says "left" when the window changes size under a still pointer (21/12):
    // folded only once the pointer is really off what is drawn, looked at again until it is.
    const at = await api.islandPointer().catch(() => null);
    if (pointerIn || turn !== isle.hoverTurn || !isle.hovered) return;
    if (at && overDrawn(at)) {
      isle.hideTimer = window.setTimeout(() => void check(), HIDE_DELAY_MS);
      return;
    }
    isle.hideTimer = undefined;
    isle.hovered = false;
    isle.mini = false;
    // Opened by a click, it stays as it is.
    if (modeNow() !== "open") render();
  };
  isle.hideTimer = window.setTimeout(() => void check(), HIDE_DELAY_MS);
}

/** The window is on its way to another size: it may hold more than is drawn. */
const fitting = (): boolean => morph !== undefined || asking.length > 0;
/** About three seconds of looks after the window fits. */
const AFTER_LOOKS = 15;
/** Where the web view last saw the pointer, where it sees it (not in the macOS panel, never key): when the system cannot say. */
let pointerSeen: [number, number] | null = null;
let pointerSeenAt = 0;
/** Seen just now: where the pointer comes in, not where it was last time. */
const pointerFresh = (): boolean => Date.now() - pointerSeenAt < 400;
export function seePointer(at: [number, number]): void {
  pointerSeen = at;
  pointerSeenAt = Date.now();
}

/** The point is on what `selector` finds in the island. */
function over(selector: string, [x, y]: [number, number]): boolean {
  const box = root.querySelector(selector)?.getBoundingClientRect();
  return box !== undefined && x >= box.left && x <= box.right && y >= box.top && y <= box.bottom;
}

/** The look at the pointer for the cover under way: a newer one ends it. */
let coverTurn = 0;
/**
 * The macOS panel, never key, gives the page no pointer moves, so the
 * cover's and the mascot's own `pointerenter` wait for a click (21/12): while
 * the small island is under the pointer, a look now and then does it.
 */
export async function watchCover(): Promise<void> {
  const turn = ++coverTurn;
  let left = 0;
  while (turn === coverTurn && isle.hovered && smallNow() && musicWingKey() && modeNow() !== "open") {
    await new Promise((resolve) => setTimeout(resolve, COVER_LOOK_MS));
    const at = turn === coverTurn && isle.hovered ? await api.islandPointer().catch(() => null) : null;
    if (at === null || turn !== coverTurn || !isle.hovered) continue;
    const cover = over(".notch .music-wing", at);
    if (!isle.mini && cover) showMini();
    // On the rest of the pill for two looks: it goes. Passing by on the way to it, it stays.
    left = isle.mini && !cover && over(".notch", at) ? left + 1 : 0;
    if (left > 1) hideMini();
  }
}
const COVER_LOOK_MS = 150;
/**
 * The pointer came while the window holds more than the island (it shrinks,
 * and the window follows only at the end): it opens once over what is drawn,
 * looked at until the window fits again and the page has its size (20/12).
 * Then the window is the island, and the system tells when the pointer comes to it.
 */
async function openWhenOver(): Promise<void> {
  const turn = ++isle.watchTurn;
  const still = (): boolean => turn === isle.watchTurn && pointerIn && !isle.hovered && !press?.dragging && Date.now() >= droppedUntil;
  // Once the window fits, a few more slow looks: the system may not say the pointer left and came back.
  let after = -1;
  while (still() && after < AFTER_LOOKS) {
    const at = (await api.islandPointer().catch(() => null)) ?? pointerSeen;
    if (!still()) return;
    if (at === null || overDrawn(at)) {
      isle.hovered = true;
      render();
      void watchCover();
      return;
    }
    if (fitting()) await new Promise((resolve) => setTimeout(resolve, 60));
    else if (after++ < 0) {
      // The page takes the window's size a frame or so later.
      if (asked) await resized(asked);
    } else await new Promise((resolve) => setTimeout(resolve, 200));
  }
}

/** The point, in the window, is on the island. */
export function overDrawn([x, y]: [number, number]): boolean {
  const box = root.getBoundingClientRect();
  return x >= box.left && x <= box.right && y >= box.top && y <= box.bottom;
}

/** You write in the peek: it stays though the pointer leaves, until the keys go elsewhere. */
export const talkHeld = (): boolean => document.hasFocus() && document.activeElement instanceof Element && document.activeElement.closest(".peek-talk") !== null;

/** A click on the island keeps it open until a click outside, and takes the keys (#255); the box, open, keeps them. True when it took them. */
export function pinByClick(): boolean {
  if (isle.folded !== null || askOpen()) return false;
  setPinned(true);
  isle.pinnedByItself = false;
  holdKeys("click", true);
  return true;
}
