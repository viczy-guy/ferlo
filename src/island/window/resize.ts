import { el } from "../../shared/dom";
import { api } from "../../shared/ipc";
import { t } from "../../shared/i18n";
import { SIDE_MIN, SIDE_NORMAL } from "../side/width";
import { isle, OPEN_SIZE, root, standing, OPEN_PADDING, cornered, MAX_OPEN } from "../state";
import { render } from "../draw";
import { pageRoom, panelWide } from "../open/open";
import { stopMorph, fitWindow, MAC, asked, sameSize, fitWindowToContent, sizeBefore } from "./fit";

/** The size shown: the one kept, or what the section needs, within the screen the island is on now. */
export function shownSize(): [number, number] {
  const fit = (value: number, base: number, room: number): number => Math.round(Math.max(base, Math.min(value, room)));
  const [wide, tall] = [window.screen.availWidth, window.screen.availHeight];
  return [fit(isle.openSize[0], Math.max(OPEN_SIZE[0], Math.min(pageRoom[0], wide)), wide), fit(isle.openSize[1], Math.max(OPEN_SIZE[1], Math.min(pageRoom[1], tall)), tall)];
}

/** The open island's size as CSS lengths: its width, less at a side of the screen, where its sidebar is only icons, and the height of what it holds. Touched only when it changes (#51), on every draw: another screen may hold less. */
export function applySize(): void {
  const [width, height] = shownSize();
  const set = (name: string, value: string): void => {
    if (root.style.getPropertyValue(name) !== value) root.style.setProperty(name, value);
  };
  const wide = (standing() ? width - (SIDE_NORMAL - SIDE_MIN) : width) + panelWide;
  set("--open-w", `${Math.min(wide, window.screen.availWidth - 16)}px`);
  set("--open-h", `${height - OPEN_PADDING}px`);
}

/** Two presses this close on the grip put the size as it comes back (a double click: under pointer capture it may not reach the grip). */
const DOUBLE_PRESS_MS = 400;
let lastGripPress = 0;

/** The grip (#221): two strokes in the open island's corner away from its edge. */
export function gripNode(): HTMLElement {
  const grip = el("div", "island-grip");
  grip.title = t("island.grip");
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 12 12");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", "M10.5 4.5l-6 6M10.5 8l-2.5 2.5");
  svg.append(path);
  grip.append(svg);
  grip.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    // Not a drag along the edge, nor a poke.
    event.stopPropagation();
    event.preventDefault();
    const now = performance.now();
    if (now - lastGripPress < DOUBLE_PRESS_MS) {
      lastGripPress = 0;
      void api.islandSetSize(null).catch(() => { /* It keeps the size it has. */ });
      return;
    }
    lastGripPress = now;
    const from = shownSize();
    resizing = { x: event.screenX, y: event.screenY, id: event.pointerId, kept: isle.openSize, from, want: from, reached: false };
    root.setPointerCapture(event.pointerId);
    root.dataset.resizing = "";
    // Pressed while it still eases, held still: the ease must not fit the window under it (#301).
    if (cornered()) stopMorph();
  });
  return grip;
}

export let resizing: { x: number; y: number; id: number; kept: [number, number]; from: [number, number]; want: [number, number]; reached: boolean } | null = null;
let resizeFrame: number | undefined;

/** Held in a bottom corner, the window takes at once all the grip can reach, and fits the island again when let go (#301). */
export const heldInCorner = (): boolean => resizing !== null && cornered();

/** Growing, the window grows first, so the island never spills out of it for a frame; then the size shows and the window fits it. */
async function showResize(): Promise<void> {
  const [width, height] = shownSize();
  if (resizing && heldInCorner()) {
    // Asked once per hold: the window may come out a pixel off it, or bounded by the screen.
    if (!resizing.reached) {
      resizing.reached = true;
      // ISLAND_MAX_HEIGHT in src-tauri's island.rs.
      const reach = { width: Math.min(MAX_OPEN, window.screen.availWidth), height: Math.min(MAX_OPEN + 200, window.screen.availHeight) };
      await fitWindow(reach).catch(() => { /* Let go, it fits the island again. */ });
    }
  } else {
    // The open island is its width, and its height while the grip is held, give or take its bar.
    const has = MAC && asked ? asked : { width: window.innerWidth, height: window.innerHeight };
    const room = { width: Math.max(has.width, width), height: Math.max(has.height, height + 40) };
    if (!sameSize(room, has)) await fitWindow(room).catch(() => { /* The fit below tries again. */ });
  }
  applySize();
  await fitWindowToContent(undefined, false);
}

/**
 * Drag the grip and the open island grows with the pointer (#221). Where it
 * is centered (across the top, along a side) it grows on both sides, so it
 * grows twice the pointer's move and the grip stays under it; held against
 * the screen's edge, on one side only. Never under the size as it comes nor
 * over the screen. Let go, Rust keeps the size.
 */
export function listenForResizes(): void {
  root.addEventListener("pointermove", (event) => {
    if (!resizing || event.pointerId !== resizing.id) return;
    // Let go where the island did not hear it.
    if ((event.buttons & 1) === 0) {
      finish();
      return;
    }
    const dx = event.screenX - resizing.x;
    const dy = event.screenY - resizing.y;
    resizing.x = event.screenX;
    resizing.y = event.screenY;
    const area = window.screen as Screen & { availLeft?: number; availTop?: number };
    const free = (start: number, size: number, edge: number, length: number): boolean => start > edge + 1 && start + size < edge + length - 1;
    const both = isle.position === "top"
      ? free(window.screenX, window.outerWidth, area.availLeft ?? 0, area.availWidth)
      : free(window.screenY, window.outerHeight, area.availTop ?? 0, area.availHeight);
    const across = isle.position === "top" ? (both ? 2 : 1) : isle.position === "right" || isle.position === "bottom-right" ? -1 : 1;
    const along = isle.position === "left" || isle.position === "right" ? (both ? 2 : 1) : isle.position === "top" ? 1 : -1;
    resizing.want = [resizing.want[0] + across * dx, resizing.want[1] + along * dy];
    isle.openSize = [Math.min(resizing.want[0], MAX_OPEN), Math.min(resizing.want[1], MAX_OPEN)];
    const fitted = shownSize();
    // The room GitHub's page takes by itself is never the size kept for the other sections.
    const own = (axis: 0 | 1, screen: number): number => (resizing && resizing.want[axis] <= Math.min(pageRoom[axis], screen) ? Math.min(resizing.kept[axis], pageRoom[axis]) : fitted[axis]);
    isle.openSize = [own(0, window.screen.availWidth), own(1, window.screen.availHeight)];
    // At once, not eased: the island follows the pointer.
    resizeFrame ??= requestAnimationFrame(() => {
      resizeFrame = undefined;
      void showResize();
    });
  });
  const finish = (): void => {
    if (!resizing) return;
    const differs = (size: [number, number]): boolean => isle.openSize[0] !== size[0] || isle.openSize[1] !== size[1];
    const moved = differs(resizing.from) && differs(resizing.kept);
    const corner = heldInCorner();
    resizing = null;
    delete root.dataset.resizing;
    if (moved) {
      isle.swallowClick = true;
      const asItComes = isle.openSize[0] === OPEN_SIZE[0] && isle.openSize[1] === OPEN_SIZE[1];
      void api.islandSetSize(asItComes ? null : isle.openSize).catch(() => { /* As it comes again at the next launch. */ });
    }
    // Fitted again in any case: held, the list took all the height.
    render();
    // A redraw may not come (text being composed, a tab dragged, folded while held): the window must not stay as large as the reach.
    if (corner) void fitWindowToContent(sizeBefore(), false);
  };
  const release = (event: PointerEvent): void => {
    if (resizing && event.pointerId === resizing.id) finish();
  };
  window.addEventListener("blur", finish);
  root.addEventListener("pointerup", release);
  root.addEventListener("pointercancel", release);
  root.addEventListener("lostpointercapture", release);
}
