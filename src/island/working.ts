/**
 * Agents at work on the closed island (#226): the mascot works (the small
 * island draws the icons of who runs beside it, closed/closed.ts). The island hands in its sessions, their colors and the notices
 * standing, and redraws when a ✓ is due to go.
 */

import { el } from "../shared/dom";
import type { SessionView } from "../shared/ipc";
import type { Mascot } from "../shared/mascots";
import { requestsView } from "./conversations/conversations";
import { agentColorClass, byStart, sessionKey, type Tone } from "./notch";

interface WorkHooks {
  sessions: () => SessionView[];
  tone: (session: SessionView) => Tone;
  /** The reviewer's notice on this request still stands. */
  reviewStands: (request: string) => boolean;
  redraw: () => void;
  /** The mascot picked: its helpers' stickers are drawn with it (#257). */
  mascot: () => Mascot;
}

let hooks: WorkHooks = { sessions: () => [], tone: () => "gray", reviewStands: () => false, redraw: () => {}, mascot: () => "none" };

export function setWorkHooks(next: WorkHooks): void {
  hooks = next;
}

/** A finished agent's sign shows this long, then goes behind the mascot. */
const DONE_SHOWN_MS = 5000;
type SignState = "working" | "reviewing" | "done" | "found" | "waiting" | "failed";
interface Sign {
  key: string;
  agent: string;
  state: SignState;
}
const SIGN_ORDER: Record<SignState, number> = { failed: 0, waiting: 1, found: 2, done: 3, reviewing: 4, working: 5 };
let signsNow: Sign[] = [];
let signTimer: number | undefined;

/** Who works, and the notices their own icons tell (#226), the most urgent first: a session working, waiting for you, failed or just done; the reviewer reading, or what it found until you see it. */
function workSigns(now: number): Sign[] {
  const signs: Sign[] = [];
  let doneUntil = Infinity;
  for (const session of byStart(hooks.sessions())) {
    const key = sessionKey(session);
    const agent = session.key.agent;
    const shade = hooks.tone(session);
    if (session.state === "working" || session.state === "thinking") signs.push({ key, agent, state: "working" });
    else if (shade === "amber") signs.push({ key, agent, state: "waiting" });
    else if (shade === "red") signs.push({ key, agent, state: "failed" });
    else if (shade === "green" && now - session.last_event_ms < DONE_SHOWN_MS) {
      signs.push({ key, agent, state: "done" });
      doneUntil = Math.min(doneUntil, session.last_event_ms + DONE_SHOWN_MS);
    }
  }
  for (const record of requestsView()?.records ?? []) {
    const review = record.review;
    if (!review || review.dismissed) continue;
    const key = `review:${record.id}`;
    if (review.state === "running") signs.push({ key, agent: record.agent, state: "reviewing" });
    else if (review.state === "done" && review.points.length > 0 && hooks.reviewStands(record.id)) signs.push({ key, agent: record.agent, state: "found" });
  }
  // A ✓ goes after a while: drawn again then.
  window.clearTimeout(signTimer);
  if (doneUntil !== Infinity) signTimer = window.setTimeout(hooks.redraw, doneUntil - now + 50);
  return signs.sort((a, b) => SIGN_ORDER[a.state] - SIGN_ORDER[b.state]);
}

/** An agent or the reviewer at work: the mascot shows only this. */
const atWork = (signs: Sign[]): Sign[] => signs.filter((s) => s.state === "working" || s.state === "reviewing");
/** The mascot reads while one works. */
export const readingNow = (): boolean => atWork(signsNow).length > 0;

/** The color of a sign: the agent's, or the reviewer's while it reads or after it found something. */
function signColor(sign: Sign): string {
  if (sign.state === "reviewing" || sign.state === "found") return requestsView()?.reviewer.color ?? "var(--brand)";
  const kind = agentColorClass(sign.agent);
  const palette = /^agent-c(\d)$/.exec(kind);
  return palette ? `var(--agent-${Number(palette[1]) + 1})` : `var(--${kind})`;
}

/** What the closed island (not the small one) draws for the agents at work: the mascot's dots. */
export function workNodes(signs: Sign[] = signsNow): Element[] {
  const busy = atWork(signs);
  if (busy.length === 0) return [];
  const dots = el("span", "work-dots");
  for (let i = 0; i < 3; i++) {
    const dot = el("i");
    dot.style.setProperty("--c", signColor(busy[i % busy.length] ?? busy[0]!));
    dots.append(dot);
  }
  return [dots];
}

/** Worked out once per draw of the closed island. */
export function refreshSigns(now: number): void {
  signsNow = workSigns(now);
}

/** What is drawn, for the closed island's key: the colors of who works. */
export function signsKey(): string {
  return atWork(signsNow).map(signColor).join();
}
