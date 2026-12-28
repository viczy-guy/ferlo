import { el } from "../../shared/dom";
import { type JiraItem, type IslandCutout, MASCOT_SIZE, type MascotSize, type SessionView } from "../../shared/ipc";
import { fromRust, t } from "../../shared/i18n";
import { atlantisSign } from "../atlantis/atlantis";
import { stateLabel } from "../cards/cards";
import { agentName, byStart, sessionKey } from "../notch";
import { botKid } from "../critter/critter";
import { botDoing } from "../jira/live";
import { attached } from "../attach/attach";
import { fieldText } from "../notices/field";
import { botBusy } from "../notes/bot";
import { root, isle } from "../state";
import { undoInTalk } from "../mode";
import { atlantisRuns, render, drawnMode } from "../draw";
import { openFirstRun } from "../github/now";
import { chatNumber } from "./floats";
import { sessionCritter } from "../open/agents";
import { setHovered } from "../window/pointer";
import { reducedMotion } from "../window/fit";

export let mascotSize: MascotSize = "small";
export let cutout: IslandCutout | null = null;

/** The small island's wings: the mascot and a little room, whatever the island's width. */
export const smallWing = (): number => Math.round((28 * MASCOT_SIZE[mascotSize].width) / 30);

/** The mascot's size on the island (#254); true when it changed. */
export function setMascotSize(size: MascotSize): boolean {
  const changed = size !== mascotSize;
  mascotSize = size;
  root.style.setProperty("--notch-height", `${MASCOT_SIZE[size].notch}px`);
  // The small island's wings: the mascot and a little room, whatever the island's width.
  root.style.setProperty("--small-wing", `${smallWing()}px`);
  return changed;
}

export function setCutout(value: IslandCutout | null): void {
  cutout = value;
  if (value) {
    root.style.setProperty("--cutout-width", `${value.width}px`);
    root.style.setProperty("--cutout-height", `${value.height}px`);
  }
}

export function splitAtCamera(node: HTMLElement, left: Element[], right: Element[]): void {
  const leftSide = el("div", "cutout-left");
  const rightSide = el("div", "cutout-right");
  leftSide.append(...left);
  rightSide.append(...right);
  node.classList.add("cutout-row");
  node.append(leftSide, rightSide);
}

/**
 * Who runs, beside the small island's mascot (20/12): each conversation's
 * critter, a pixel a point, and the bot's face; three at most, then "+N".
 */
export function tinyRunning(bot: JiraItem | null): Element[] {
  const was = tinyShown;
  tinyShown = new Set();
  // Each pops in once (P:758), not at every draw.
  const tiny = (key: string, node: Element): HTMLElement => {
    const box = el("span", was.has(key) ? "tiny-run" : "tiny-run tiny-run--in");
    tinyShown.add(key);
    box.dataset.run = key;
    box.append(node);
    return box;
  };
  const chats = byStart(isle.snapshot.sessions.filter((s) => s.state === "working" || s.state === "thinking"));
  const all: (() => Element)[] = [
    ...chats.map((s) => () => tiny(sessionKey(s), sessionCritter(s, chatNumber(s), undefined, 11))),
    // The bots show their filhote (P:4830).
    ...(bot ? [() => {
      const node = tiny(`jira ${bot.id}`, botKid("jira", bot.state === "changing" ? "edit" : "read", 11, bot.id));
      node.title = `${t("tabs.jira")} · ${botDoing(bot)}`;
      return node;
    }] : []),
    ...(botBusy() ? [() => {
      const node = tiny("obsidian", botKid("obs", "read", 11, 1));
      node.title = t("ag.obsidian");
      return node;
    }] : []),
  ];
  const shown = all.slice(0, MAX_TINY).map((draw) => draw());
  const more = all.length - shown.length;
  root.style.setProperty("--tiny-w", `${shown.length * TINY_W + (more > 0 ? 16 : 0)}px`);
  return more > 0 ? [...shown, el("span", "tiny-more", `+${more}`)] : shown;
}
const MAX_TINY = 3;
/** The tiny icons drawn last, by key: only a new one pops in. */
export let tinyShown = new Set<string>();
/** A tiny icon and the room beside it (tags.css). */
const TINY_W = 14;

/** Where the small island's mascot is, from the island's middle: the camera's. */
export function seatOffset(): number | null {
  const seatEl = root.querySelector(".mascot-seat");
  if (!seatEl) return null;
  const at = seatEl.getBoundingClientRect();
  const box = root.getBoundingClientRect();
  return at.left + at.width / 2 - (box.left + box.width / 2);
}

/** Moved (the island grew under the pointer, or who runs changed), the mascot walks there with a hop instead of jumping. */
export function slideSeat(was: number | null): void {
  const now = seatOffset();
  const seatEl = root.querySelector(".mascot-seat");
  if (was === null || now === null || !seatEl || Math.abs(now - was) < 4 || reducedMotion.matches) return;
  const dx = was - now;
  seatEl.animate([
    { transform: `translateX(${dx}px)` },
    { transform: `translate(${dx / 2}px, -3px) scale(1.06, .94)`, offset: 0.55 },
    { transform: "none" },
  ], { duration: 460, easing: "cubic-bezier(.32,1.35,.48,1)" });
}

/** The small island's mascot, with how many wait on it; the pointer on it puts the mini player away. */
export function seat(mascotEl: Element, badge: HTMLElement | null): HTMLElement {
  const node = el("span", "mascot-seat");
  node.append(mascotEl);
  if (badge) node.append(badge);
  node.addEventListener("pointerenter", hideMini);
  return node;
}

/** Under the small island's pointer: who runs, said in a line (their icons are up beside the mascot, 20/12), and Atlantis running. */
export function workRow(): HTMLElement | null {
  const chats = byStart(isle.snapshot.sessions.filter((s) => s.state === "working" || s.state === "thinking"));
  const names = chats.map((s) => `${s.cwd?.split(/[\\/]/).filter(Boolean).at(-1) ?? agentName(s.key.agent)} · ${sessionLabel(s)}`);
  const nodes: HTMLElement[] = [];
  if (names.length > 0) {
    const line = el("span", "peek-running", t("peek.running", names.slice(0, 2).join(", ")) + (names.length > 2 ? ` +${names.length - 2}` : ""));
    line.title = names.join(", ");
    nodes.push(line);
  }
  if (atlantisRuns > 0) nodes.push(atlantisSign(atlantisRuns, openFirstRun));
  if (nodes.length === 0) return null;
  const row = el("div", "peek-signs");
  row.append(...nodes);
  return row;
}

/** The pointer on the small island's cover: the mini player opens under it. */
export function showMini(): void {
  // Something written to Ferlo in the talk, or an Undo under it: the pointer passing over the cover leaves them where they are.
  if (isle.mini || undoInTalk() || (isle.talkOpen && (fieldText("talk").trim() !== "" || attached("talk").length > 0))) return;
  // From the talk, the island keeps its width: the cover stays under the pointer (21/12).
  isle.miniWide = isle.talkOpen;
  isle.mini = true;
  if (isle.hovered) render();
  else setHovered(true);
}

export function hideMini(): void {
  if (!isle.mini) return;
  isle.mini = isle.miniWide = false;
  if (drawnMode === "peek") render();
}

export function sessionLabel(session: SessionView): string {
  return session.current ?? fromRust(session.ticker.at(-1)?.label ?? stateLabel(session.state));
}
