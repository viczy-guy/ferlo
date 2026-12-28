import { api } from "../../shared/ipc";
import { jiraUp } from "../jira/jira";
import { reminderUp } from "../tasks/reminder";
import { isle, root, DRAG_POINTS } from "../state";
import { dismissed, drawnMode, render, pointer } from "../draw";
import { foldNow } from "../go";
import { prAsks } from "../github/now";

/** A press on the island's edge part; past `DRAG_POINTS` it is a drag along the edge (#184). */
export let press: { x: number; y: number; id: number; dragging: boolean } | null = null;
/** Just dropped: the pointer passing over it as it lands does not open it. */
export let droppedUntil = 0;
/** The latest move of a drag, sent once a frame. */
let dragTo = { dx: 0, dy: 0 };
let dragFrame: number | undefined;

/**
 * Press and drag the island along its edge (#184): sideways on top, up and
 * down at the sides. It folds while it moves and Rust moves the window; a
 * short press stays a click.
 */
export function listenForDrags(): void {
  const cardInView = (): boolean => isle.snapshot.approvals.some((a) => !dismissed.has(a.request_id)) || (drawnMode === "card" && (jiraUp() ?? prAsks() ?? reminderUp()) !== null);
  /** The drag ends where the pointer is: Rust moves the window there and saves it. */
  const finish = (): void => {
    const moved = press?.dragging === true;
    press = null;
    if (dragFrame !== undefined) cancelAnimationFrame(dragFrame);
    dragFrame = undefined;
    if (!moved) return;
    void api.islandDrag("end", dragTo.dx, dragTo.dy).catch(() => { /* Unsaved: back where it was next launch. */ });
    isle.swallowClick = true;
    droppedUntil = Date.now() + 1000;
    render();
  };
  root.addEventListener("pointerdown", (event) => {
    isle.swallowClick = false;
    press = null;
    // By its pill and its peek, or open, by the sidebar's top: in a section, a press selects text.
    const grip = event.target instanceof Element && event.target.closest(".closed, .side-row, .side-head") !== null && event.target.closest(".peek-talk") === null;
    if (event.button !== 0 || !grip || cardInView() || !isle.draggable) return;
    press = { x: event.screenX, y: event.screenY, id: event.pointerId, dragging: false };
    dragTo = { dx: 0, dy: 0 };
  });
  root.addEventListener("pointermove", (event) => {
    if (!press || event.pointerId !== press.id) return;
    // Released where the island did not hear it, or a card came to answer.
    if ((event.buttons & 1) === 0 || cardInView()) {
      finish();
      return;
    }
    dragTo = { dx: event.screenX - press.x, dy: event.screenY - press.y };
    if (!press.dragging) {
      // Only along the edge: across it, the press stays a click.
      if (Math.abs(isle.position === "top" ? dragTo.dx : dragTo.dy) < DRAG_POINTS) return;
      press.dragging = true;
      pointer.over();
      root.setPointerCapture(event.pointerId);
      void api.islandDrag("start", 0, 0).catch(() => { /* It stays where it was. */ });
      foldNow();
      render();
    }
    dragFrame ??= requestAnimationFrame(() => {
      dragFrame = undefined;
      void api.islandDrag("move", dragTo.dx, dragTo.dy).catch(() => { /* The next move tries again. */ });
    });
  });
  const release = (event: PointerEvent): void => {
    if (!press || event.pointerId !== press.id) return;
    if (event.type === "pointerup") dragTo = { dx: event.screenX - press.x, dy: event.screenY - press.y };
    finish();
  };
  root.addEventListener("pointerup", release);
  root.addEventListener("pointercancel", release);
  root.addEventListener("lostpointercapture", release);
  window.addEventListener("blur", () => finish());
  root.addEventListener("click", (event) => {
    if (!isle.swallowClick) return;
    isle.swallowClick = false;
    event.stopImmediatePropagation();
    event.preventDefault();
  }, { capture: true });
}
