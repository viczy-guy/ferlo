import { api, type RequestsView, type Snapshot, type Watched } from "../shared/ipc";
import { hears, playSound } from "../shared/sounds";
import { onBeat } from "./beat";
import { askComposing } from "./box/ask";
import { agentsPage, guideIcon, guideOf, isTaken } from "./agents/agents";
import { agentWords, cardsOutOfSight, pruneSelections } from "./cards/cards";
import { byStart, sessionKey } from "./notch";
import { mouseNear, setBusy, setState } from "./mascot/lively";
import { guideState } from "./critter/critter";
import { readingNow } from "./working";
import { jiraBusy, sawJira } from "./jira/jira";
import { historyOpen, historyStepsInPlace } from "./history/history";
import { listInPlace } from "./agents/page";
import { agentsView } from "./history/list";
import { fieldComposing } from "./notices/field";
import { floatClear } from "./out/float";
import { atRest, restWhen } from "./rest";
import { turn } from "./pill/pill";
import { watchPress } from "./press";
import { botBusy } from "./notes/bot";
import { inSight } from "./tasks/reminder";
import { sideDragging } from "./side/side";
import { endMeet, meetDrawn, meeting } from "./tour/meet";
import { endTour, tourDrawn, touring } from "./tour/tour";
import { smallNow, isle, standing, root, type Mode, TURN_MS } from "./state";
import { cardIds, atWorkNow, modeNow, toneOf } from "./mode";
import { updateTone, activeNotices, waitingNow } from "./notices/stand";
import { watchedNow, runsForYou } from "./github/now";
import { remindersDrawn } from "./tasks/strip";
import { drawClosed } from "./closed/closed";
import { cutout } from "./closed/small";
import { drawOpen } from "./open/open";
import { liveNow, agentsKit, lookOf } from "./open/agents";
import { openByItself, updateAskable, updateAnswered } from "./updates/ask";
import { pointerIn } from "./window/pointer";
import { breathing, breathe } from "./window/fit";

/** Cards folded away by a click outside the island; a new card opens it again. */
export let dismissed = new Set<string>();

/** The opening screen went: the island is in sight. */
export let revealed = false;

/** The pill's lines take turns. */
let turnTimer: number | undefined;
/** The Atlantis section's pull requests, worked out once per render. */
export let atlantisNow: Watched[] = [];
/** How many of them run now: the sign's number. */
export let atlantisRuns = 0;

/** Touch the class only when it changes: any DOM change costs a repaint (#51). */
export function setClass(open: boolean): void {
  // Away, nothing turns (#51, #173): a turning ring repaints on every frame.
  // The small island at work shows only who runs beside the mascot (21/12).
  const work = open || smallNow() ? "" : readingNow() ? " island--reading" : "";
  const name = `island tone-${isle.tone}${open ? " island--open" : ""}${!open && standing() ? " island--standing" : ""}${cutout ? " island--cutout" : ""}${!open && smallNow() ? " island--small" : ""}${isle.away || atRest() ? " island--away" : ""}${breathing && root.classList.contains("island--near") ? " island--near" : ""}${work}`;
  if (root.className !== name) root.className = name;
  if (root.dataset.position !== isle.position) root.dataset.position = isle.position;
}

// ---------------------------------------------------------------------------
// Rendering

export function reveal(): void {
  // A new install: the island opens by itself, once, on Home with the first steps (#264). Not
  // while nobody looks: open, every event would redraw it (#51); it waits for them to be back.
  // Nor while it lands: measured mid-squash, its window would be fitted to a squashed island.
  // On macOS a click elsewhere folds it, as one opened by a click; elsewhere, without the
  // keyboard (ADR 0006: it never takes it by itself), it stays until a click in it.
  if (isle.stepsOwed && !isle.away && !document.body.classList.contains("arrive")) {
    isle.stepsOwed = false;
    isle.steps = true;
    openByItself();
  }
  if (revealed) return;
  revealed = true;
  document.body.classList.remove("waiting");
  // What came meanwhile rings now (#157).
  if (isle.welcomeOwed) queueMicrotask(render);
}

/** Each list that scrolls, by its key and its turn: the same pull request in two lists keeps each its own place. */
export function scrollKeys(root: HTMLElement): [HTMLElement, string][] {
  const seen = new Map<string, number>();
  return [...root.querySelectorAll<HTMLElement>("[data-scroll]")].map((n) => {
    const key = n.dataset.scroll ?? "";
    const nth = seen.get(key) ?? 0;
    seen.set(key, nth + 1);
    return [n, `${key} ${nth}`];
  });
}

export const pointer = watchPress(root, window, render);

export function render(): void {
  // A character being composed in the box or a notice's field: the island is drawn once it is done.
  if (askComposing() || fieldComposing()) return;
  // The sidebar's line being dragged: the island is drawn once it is let go.
  if (sideDragging()) return;
  // Nor under your click: the button you press would go before you let it go (#305).
  if (pointer.holds()) return;
  // Nothing to ask anymore (#265): what it named all ended, the update went, or a card came first.
  if (isle.updateAsk && !updateAskable()) updateAnswered();
  // A card waits on the user: it cannot wait for the opening screen.
  if (isle.snapshot.approvals.length > 0) reveal();
  const pending = new Set(isle.snapshot.approvals.map((a) => a.request_id));
  dismissed = new Set([...dismissed].filter((id) => pending.has(id)));
  pruneSelections(new Set(cardIds()));
  updateTone();
  const busy = atWorkNow() > 0 || jiraBusy() !== null;
  setBusy(busy);
  // The cube's look (22/12): broken for a failure, hopping for what waits for you, writing code while one works.
  setState(isle.tone, busy);
  atlantisNow = watchedNow();
  atlantisRuns = atlantisNow.filter(runsForYou).length;
  if (isle.welcomeOwed && revealed && isle.soundReady && !isle.away) {
    // Back, and something came (#157): one soft sound, once, and the mascot jumps.
    isle.welcomeOwed = false;
    isle.bounce = { tone: "pink" };
    ringWelcome();
  }

  const mode = modeNow();
  // A card seen again is new to the eye: it waits its moment anew (#256).
  if (!document.querySelector(".card.approval, .fl-balloon--card")) cardsOutOfSight();
  const stand = activeNotices();
  if (mode === "open" && isle.view === "jira") sawJira();
  const waiting = waitingNow(stand);
  if (mode === "open" && isle.view !== null) {
    isle.talkOpen = false;
    // Opened from the pill at once, not through the talk: back to the middle.
    root.style.translate = root.style.transformOrigin = "";
    floatClear();
    drawOpen(isle.view, waiting);
  }
  else drawClosed(mode === "open" ? "folded" : mode, stand, waiting);
  inSight(remindersDrawn(mode));
  drawnMode = mode;
  breathe();
  if (!isle.away) onBeat(root);
  restSoon();
  // The tour lies over the open island: closed, it counts as seen; a card that came goes first, and the tour waits for the next open.
  if (touring()) {
    if (mode !== "open") endTour(true, false);
    else if (cardIds().length > 0) endTour(false);
    else tourDrawn();
  }
  if (meeting()) {
    // Closed, it is over; a card that came goes first, and it waits for the next open.
    if (mode === "open" && cardIds().length === 0) meetDrawn();
    else {
      endMeet();
      if (mode !== "open") void api.youSet(null, null).catch(() => { /* Asked again at the next open. */ });
    }
  }
}

/** Closed, with no agent at work, nothing waiting for you, no Atlantis run and the mouse far, the island rests in a while. */
export function restSoon(anew = false): void {
  restWhen(drawnMode === "folded" && !isle.away && !pointerIn && !mouseNear() && isle.tone !== "amber" && cardIds().length === 0 && atlantisRuns === 0 && atWorkNow() === 0 && jiraBusy() === null && !botBusy() && !readingNow(), anew);
}

/** How it was last drawn: another way, its content comes in softly. */
export let drawnMode: Mode | null = null;

/** The soft sound of coming back; under a louder one it waits for that one to end. */
function ringWelcome(): void {
  if (!hears("pink") || playSound("pink")) return;
  window.setTimeout(() => {
    if (!isle.away) playSound("pink");
  }, 2500);
}

/** Where each list is scrolled, read before a redraw takes nodes it keeps (a note's pictures) out of the old one. */
export function scrollsNow(): Map<string, number> {
  const scrolled = new Map<string, number>();
  for (const [n, key] of scrollKeys(root)) scrolled.set(key, n.scrollTop);
  return scrolled;
}

/** A redraw (any agent event) must not scroll the user back to the top. */
export function keepScroll(draw: () => void, scrolled = scrollsNow()): void {
  draw();
  for (const [n, key] of scrollKeys(root)) {
    const top = scrolled.get(key);
    if (top) n.scrollTop = top;
  }
}

/** The pill's lines take turns only while one is in sight and somebody looks (#51). */
export function setTurning(on: boolean): void {
  if (on) turnTimer ??= window.setInterval(() => turn(root), TURN_MS);
  else {
    window.clearInterval(turnTimer);
    turnTimer = undefined;
  }
}

/** What a run's output changes in the requests' view and nothing draws while it runs: its answer so far, its step, its files (22/12). */
const OUTPUT: ReadonlySet<string> = new Set(["answer", "current", "files"]);
export const drawnView = (of: RequestsView | null): string => JSON.stringify(of, (key, value: unknown) => (OUTPUT.has(key) ? undefined : value));

/** What the agents' steps leave as it was: who they are and how they stand (one marked done that asks again, in its color), the cards, what they wait on. */
const STEPS: ReadonlySet<string> = new Set(["ticker", "current", "changes", "doing", "last_event_ms"]);
export const besidesSteps = (of: Snapshot): string => {
  // Rust puts the one that took the last step first: that order is no change (#316).
  const sessions = byStart(of.sessions);
  return sessions.map(toneOf).join() + JSON.stringify({ ...of, sessions }, (key, value: unknown) => (STEPS.has(key) ? undefined : value));
};

/** Home open, and only steps came: what each running one does changes in place (21/12). */
export function homeStepsInPlace(): boolean {
  for (const row of root.querySelectorAll<HTMLElement>(".home-run[data-run]")) {
    const session = isle.snapshot.sessions.find((s) => sessionKey(s) === row.dataset.run);
    const small = row.querySelector(".say-text > small");
    if (!session || !small) return false;
    const doing = agentWords(session).doing;
    if (small.textContent !== doing) small.textContent = doing;
  }
  return true;
}

/**
 * Agents open, and only steps came: in a guide's list its lines' times and
 * critters, in a conversation its "•••" line, change where they are, so
 * nothing blinks under the pointer (#316, 22/12). `false` when that is not
 * enough.
 */
export function stepsInPlace(): boolean {
  if (historyOpen()) return historyStepsInPlace(liveNow(), root, render);
  if (agentsPage() === null && agentsView() !== "all") return listInPlace(agentsKit(), root);
  return false;
}

/**
 * A guide's face shows the most urgent of its conversations, in the sidebar
 * and atop its list: a step that changes it (reading, then editing) changes
 * that face alone (22/12). Drawn again whole, every agent's step blinked the
 * open island and moved what was under the pointer.
 */
export function guideFacesInPlace(): void {
  for (const face of root.querySelectorAll<HTMLElement>(".model-face[data-guide]")) {
    const id = face.dataset.guide ?? "";
    const now = guideState(isle.snapshot.sessions.filter((s) => !isTaken(s) && guideOf(s) === id).map(lookOf));
    if (face.classList.contains(`model-face--${now}`)) continue;
    const fresh = guideIcon(id, now, Number.parseFloat(face.style.getPropertyValue("--size")) || undefined);
    if (face.hasAttribute("aria-hidden")) fresh.setAttribute("aria-hidden", "true");
    face.replaceWith(fresh);
  }
}
