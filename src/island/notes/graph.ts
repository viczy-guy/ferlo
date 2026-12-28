/**
 * Notas › Mapa (20/12): the vault's notes and their [[links]], as Obsidian's
 * graph, simply: a dot per note, a line per link, placed once by a few rounds
 * of push and pull and kept while the vault stays the same.
 */

import { el, shape } from "../../shared/dom";
import { t } from "../../shared/i18n";
import type { VaultView } from "../../shared/ipc";

/** Dots drawn at most: the most linked ones. */
const MAX_DOTS = 300;
const SIZE = 600;
const ROUNDS = 220;
/** Folder colors, by the folder's place (`.note-dot--N`). */
export const HUES = 6;

interface Placed {
  /** The notes and their links: placed again only when they change. */
  key: string;
  dots: { at: number; x: number; y: number; links: number }[];
  lines: [number, number][];
}

let placed: Placed | null = null;

const keyOf = (view: VaultView): string => view.notes.map((note) => `${note.path}>${note.links.join(",")}`).join("|");

function place(view: VaultView, key: string): Placed {
  const degree = view.notes.map((note) => note.links.length);
  view.notes.forEach((note) => note.links.forEach((to) => (degree[to] = (degree[to] ?? 0) + 1)));
  const shown = view.notes.map((_, at) => at).sort((a, b) => (degree[b] ?? 0) - (degree[a] ?? 0)).slice(0, MAX_DOTS);
  const index = new Map(shown.map((at, i) => [at, i]));
  const lines: [number, number][] = [];
  for (const at of shown) {
    for (const to of view.notes[at]?.links ?? []) {
      const j = index.get(to);
      const i = index.get(at);
      if (i !== undefined && j !== undefined && i !== j) lines.push([i, j]);
    }
  }
  // A spiral to start from: the same vault is placed the same way.
  const pos = shown.map((_, i) => {
    const angle = i * 2.399963;
    const r = 18 * Math.sqrt(i + 1);
    return { x: Math.cos(angle) * r, y: Math.sin(angle) * r };
  });
  const n = pos.length;
  for (let round = 0; round < ROUNDS; round += 1) {
    const heat = 1 - round / ROUNDS;
    const move = pos.map(() => ({ x: 0, y: 0 }));
    for (let i = 0; i < n; i += 1) {
      const a = pos[i]!;
      for (let j = i + 1; j < n; j += 1) {
        const b = pos[j]!;
        const dx = a.x - b.x;
        const dy = a.y - b.y;
        const d2 = Math.max(dx * dx + dy * dy, 1);
        const push = 900 / d2;
        move[i]!.x += dx * push;
        move[i]!.y += dy * push;
        move[j]!.x -= dx * push;
        move[j]!.y -= dy * push;
      }
      // Toward the middle, so what is alone stays in sight.
      move[i]!.x -= a.x * 0.02;
      move[i]!.y -= a.y * 0.02;
    }
    for (const [i, j] of lines) {
      const a = pos[i]!;
      const b = pos[j]!;
      const dx = b.x - a.x;
      const dy = b.y - a.y;
      move[i]!.x += dx * 0.04;
      move[i]!.y += dy * 0.04;
      move[j]!.x -= dx * 0.04;
      move[j]!.y -= dy * 0.04;
    }
    for (let i = 0; i < n; i += 1) {
      const m = move[i]!;
      const len = Math.hypot(m.x, m.y);
      const most = 12 * heat + 0.5;
      const k = len > most ? most / len : 1;
      pos[i]!.x += m.x * k;
      pos[i]!.y += m.y * k;
    }
  }
  // Fitted into the square, with room for the names.
  const xs = pos.map((p) => p.x);
  const ys = pos.map((p) => p.y);
  const [minX, maxX, minY, maxY] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const scale = (SIZE - 80) / Math.max(maxX - minX, maxY - minY, 1);
  const dots = shown.map((at, i) => ({
    at,
    x: 40 + (pos[i]!.x - minX) * scale,
    y: 40 + (pos[i]!.y - minY) * scale,
    links: degree[at] ?? 0,
  }));
  return { key, dots, lines };
}

/** The map; `lit`, the open note's path; a dot clicked opens its note. */
export function graph(view: VaultView, lit: string | null, go: (path: string) => void): HTMLElement {
  const key = keyOf(view);
  if (placed?.key !== key) placed = place(view, key);
  const { dots, lines } = placed;
  const node = el("div", "note-map");
  if (dots.length === 0) {
    node.append(el("p", "notes-empty", t("notes.none")));
    return node;
  }
  const folders = new Map(view.folders.map((folder, i) => [folder.name, i % HUES]));
  const svg = shape("svg", { class: "note-map-svg", viewBox: `0 0 ${SIZE} ${SIZE}`, role: "img", "aria-label": t("notes.map") });
  for (const [i, j] of lines) {
    const a = dots[i]!;
    const b = dots[j]!;
    svg.append(shape("line", { class: "note-map-line", x1: a.x, y1: a.y, x2: b.x, y2: b.y }));
  }
  const named = dots.length <= 40 ? 0 : 3;
  for (const dot of dots) {
    const note = view.notes[dot.at];
    if (!note) continue;
    const g = shape("g", { class: `note-map-node${note.path === lit ? " on" : ""}`, tabindex: 0, role: "button" });
    g.setAttribute("aria-label", note.title);
    const circle = shape("circle", { class: `note-dot note-dot--${folders.get(note.folder) ?? 0}`, cx: dot.x, cy: dot.y, r: 4 + Math.min(dot.links, 10) * 0.7 });
    const title = shape("title", {});
    title.textContent = note.title;
    circle.append(title);
    g.append(circle);
    if (dot.links >= named) {
      const label = shape("text", { class: "note-map-label", x: dot.x, y: dot.y + 16 });
      label.textContent = note.title;
      g.append(label);
    }
    g.addEventListener("click", (event) => {
      event.stopPropagation();
      go(note.path);
    });
    g.addEventListener("keydown", (event) => {
      if (event instanceof KeyboardEvent && (event.key === "Enter" || event.key === " ")) {
        event.preventDefault();
        event.stopPropagation();
        go(note.path);
      }
    });
    svg.append(g);
  }
  node.append(svg);
  if (view.notes.length > dots.length) node.append(el("small", "notes-foot", t("notes.mapMost", dots.length)));
  return node;
}
