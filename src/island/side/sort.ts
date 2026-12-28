/**
 * Press and hold a line of the sidebar, or press it and drag it up or down at
 * once (21/12), to another place (20/12); or ⌥↑ / ⌥↓ on it. Let go, the order is saved; Esc puts it back.
 * Only lines with `data-sort` move, and a `data-fixed` one stays put. Held,
 * it lifts; the others slide to open its room and a line marks it (21/12).
 */

import { api, type IslandPrefs, type OrderScope } from "../../shared/ipc";
import { moved } from "./order";

/** Held this long, a press becomes a drag. */
const HOLD_MS = 450;
/** Moved this far before that: up or down, it lifts at once; sideways, it was a click. */
const SLOP_PX = 6;

/** A line being dragged: the island is not drawn again under it. */
let sortingNow = false;
export const sorting = (): boolean => sortingNow;

/** As saved, or just dropped: drawn so before the preferences come back. */
const orders: Record<OrderScope, string[]> = { side: [], guides: [], bots: [], notes: [], jira: [] };
export const savedOrder = (scope: OrderScope): readonly string[] => orders[scope];

/** An order saved, drawn so at once; refused, as it was. */
export async function saveOrder(scope: OrderScope, order: string[]): Promise<void> {
  const was = orders[scope];
  orders[scope] = order;
  try {
    await api.islandSetOrder(scope, order);
  } catch (why) {
    if (orders[scope] === order) orders[scope] = was;
    throw why;
  }
}

/** The preferences came: true when an order changed. */
export function setOrders(prefs: IslandPrefs): boolean {
  const next: Record<OrderScope, string[]> = { side: prefs.side_order, guides: prefs.guide_order, bots: prefs.bot_order, notes: prefs.note_favs, jira: prefs.jira_favs.map((fav) => fav.url) };
  const changed = (Object.keys(next) as OrderScope[]).some((scope) => next[scope].join() !== orders[scope].join());
  Object.assign(orders, next);
  return changed;
}

export function sortable(list: HTMLElement, scope: OrderScope, done: () => void): void {
  const rows = (): HTMLElement[] => [...list.children].filter((n): n is HTMLElement => n instanceof HTMLElement && n.dataset.sort !== undefined);
  const save = (order: string[]): void => {
    void saveOrder(scope, order).catch(() => { /* As it was at the next drawing. */ });
  };
  let hold: { id: number; x: number; y: number; row: HTMLElement; timer: number } | null = null;
  /** `boxes` and `top`: where each line and the list were when it lifted; `room`, the height it leaves. */
  let drag: { id: number; y: number; row: HTMLElement; to: number; from: number; boxes: Map<HTMLElement, DOMRect>; top: number; room: number; line: HTMLElement } | null = null;
  const others = (row: HTMLElement): HTMLElement[] => rows().filter((r) => r !== row);
  /** The lines in sight: a title with nothing under it is hidden, and has no place. */
  const seen = (row: HTMLElement): HTMLElement[] => others(row).filter((r) => !r.hidden);
  const end = (keep: boolean): void => {
    if (hold) window.clearTimeout(hold.timer);
    hold = null;
    window.removeEventListener("pointerup", release, true);
    window.removeEventListener("pointercancel", release, true);
    window.removeEventListener("blur", lost);
    const was = drag;
    drag = null;
    if (!was) return;
    sortingNow = false;
    window.removeEventListener("keydown", escape, true);
    was.row.classList.remove("sorting");
    for (const r of rows()) {
      r.classList.remove("sort-moving");
      r.style.transform = "";
    }
    list.classList.remove("sort-on");
    was.line.remove();
    // The click that ends a drag opens nothing.
    const swallow = (event: Event): void => {
      event.stopPropagation();
      event.preventDefault();
    };
    window.addEventListener("click", swallow, { capture: true, once: true });
    window.setTimeout(() => window.removeEventListener("click", swallow, true));
    const names = rows().map((r) => r.dataset.sort ?? "");
    if (keep && was.to !== was.from) save(moved(names, was.row.dataset.sort ?? "", was.to));
    done();
  };
  // Let go anywhere, off the list too, or the island lost the keys: the press ends, never a drag left on.
  const release = (event: PointerEvent): void => {
    if (hold?.id === event.pointerId) end(false);
    if (drag?.id === event.pointerId) end(event.type === "pointerup");
  };
  const lost = (): void => end(false);
  const escape = (event: KeyboardEvent): void => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    end(false);
  };
  list.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 || drag || hold) return;
    const row = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-sort]") : null;
    if (!row || row.parentElement !== list || row.dataset.fixed !== undefined) return;
    const { pointerId: id, clientX: x, clientY: y } = event;
    window.addEventListener("pointerup", release, true);
    window.addEventListener("pointercancel", release, true);
    window.addEventListener("blur", lost);
    hold = { id, x, y, row, timer: window.setTimeout(lift, HOLD_MS) };
  });
  /** The pressed line lifts: held still long enough, or dragged up or down before that. */
  const lift = (): void => {
    if (!hold) return;
    const { id, y, row, timer } = hold;
    window.clearTimeout(timer);
    hold = null;
    // Drawn again meanwhile: no drag.
    if (!row.isConnected) return end(false);
    // A press on a button inside it: the drag follows the pointer anywhere. Let go already: no drag.
    try {
      row.setPointerCapture(id);
    } catch {
      return end(false);
    }
    const all = rows();
    const from = all.indexOf(row);
    const boxes = new Map(all.map((r) => [r, r.getBoundingClientRect()]));
    const box = boxes.get(row) ?? row.getBoundingClientRect();
    // Its own height and the gap after it (before it, when it is the last).
    const near = all.slice(from + 1).find((r) => !r.hidden) ?? all.slice(0, from).reverse().find((r) => !r.hidden);
    const nearBox = near && boxes.get(near);
    const room = box.height + (nearBox ? Math.max(0, nearBox.top >= box.bottom ? nearBox.top - box.bottom : box.top - nearBox.bottom) : 2);
    const line = document.createElement("div");
    line.className = "sort-line";
    line.setAttribute("aria-hidden", "true");
    list.append(line);
    drag = { id, y, row, to: from, from, boxes, top: list.getBoundingClientRect().top, room, line };
    sortingNow = true;
    row.classList.add("sorting");
    for (const r of others(row)) r.classList.add("sort-moving");
    list.classList.add("sort-on");
    window.addEventListener("keydown", escape, true);
    place(0);
  };
  /** Moved `dy` from where it lifted: its place among the others, theirs, and the line on it. */
  const place = (dy: number): void => {
    if (!drag) return;
    const { row, boxes, room, line, from } = drag;
    const at = (r: HTMLElement): DOMRect => boxes.get(r) ?? r.getBoundingClientRect();
    row.style.transform = `translateY(${dy}px)`;
    const own = at(row);
    const middle = own.top + own.height / 2 + dy;
    const rest = seen(row);
    // Its place: after every other line whose middle it passed.
    const j = rest.filter((r) => at(r).top + at(r).height / 2 < middle).length;
    const all = rows();
    rest.forEach((r, k) => {
      const before = all.indexOf(r) < from;
      r.style.transform = before && k >= j ? `translateY(${room}px)` : !before && k < j ? `translateY(${-room}px)` : "";
    });
    // Where it was among the lines in sight: there, it stays where it was (a hidden title after it is not crossed).
    const stays = j === rest.filter((r) => all.indexOf(r) < from).length;
    const prev = rest[j - 1];
    const top = prev ? at(prev).bottom - (all.indexOf(prev) > from ? room : 0) : Math.min(...[own, ...rest.map(at)].map((b) => b.top));
    line.style.top = `${top - drag.top}px`;
    // Among all the others, the hidden ones too: before the next line in sight, or after the last.
    const next = rest[j];
    const names = others(row);
    drag.to = stays ? from : next ? names.indexOf(next) : prev ? names.indexOf(prev) + 1 : 0;
  };
  list.addEventListener("pointermove", (event) => {
    if (hold && event.pointerId === hold.id) {
      const dx = Math.abs(event.clientX - hold.x);
      const dy = Math.abs(event.clientY - hold.y);
      if (Math.max(dx, dy) > SLOP_PX) {
        if (dy > dx) lift();
        else end(false);
      }
    }
    if (!drag || event.pointerId !== drag.id) return;
    place(event.clientY - drag.y);
  });
  // After its pointerup (seen above, on the window), or taken by another: a drag that never got its pointerup ends unsaved.
  list.addEventListener("lostpointercapture", (event) => {
    if (drag?.id === event.pointerId) end(false);
  });
  list.addEventListener("keydown", (event) => {
    if (!event.altKey || (event.key !== "ArrowUp" && event.key !== "ArrowDown")) return;
    const row = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-sort]") : null;
    if (!row || row.parentElement !== list || row.dataset.fixed !== undefined) return;
    event.preventDefault();
    const names = rows().map((r) => r.dataset.sort ?? "");
    const from = names.indexOf(row.dataset.sort ?? "");
    const to = from + (event.key === "ArrowUp" ? -1 : 1);
    if (to < 0 || to >= names.length) return;
    save(moved(names, row.dataset.sort ?? "", to));
    done();
  });
}
