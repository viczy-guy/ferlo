import type { JiraItem, PendingApproval, SessionView } from "../../shared/ipc";
import { fromRust, t } from "../../shared/i18n";
import { playSound } from "../../shared/sounds";
import { cardTone, savedNote } from "../cards/cards";
import { agentColor, agentIcon, byUrgency, sessionKey, type Tone } from "../notch";
import { moveNow } from "../mascot/lively";
import { idleUntil } from "../mascot/idle";
import { critter, guideKind } from "../critter/critter";
import { musicMini, musicPlaying } from "../music/music";
import { cleanupWarned } from "../cleanup/cleanup";
import { foldJira, jiraSays, jiraTelling, jiraTold, jiraUp } from "../jira/jira";
import { botBalloon } from "../jira/live";
import { titleOf } from "../agents/page";
import { knownOf, listedOf } from "../history/list";
import { outCard } from "../out/out";
import { approvalOut, type ChatTells, chatOut, chatsOut, credOut, jiraOut, obsOut, type OutHooks, outLine, phraseOut, prOut, pullOut, reminderOut, warnedOut } from "../out/balloons";
import { type Found, siftSeen } from "../out/creds";
import { mascotAway, mascotHome, mascotOut, showMini as miniOut, showOut, speak, type Out, type Tell } from "../out/float";
import { stepSaid } from "../out/step";
import { type Phrase, sayLine, type ViewNotice } from "../notices/notices";
import { hold as holdSaid, skip } from "../notices/arrivals";
import { chatOf, failureText, firstLine, requestById } from "../conversations/conversations";
import { dueTasks } from "../tasks/store";
import { foldReminders, reminderUp } from "../tasks/reminder";
import { isle, root } from "../state";
import { modeNow, toneOf } from "../mode";
import { jiraActions } from "../actions";
import { render, dismissed } from "../draw";
import { foldNow, openOn, goToJira, goTo, goToCards, goToTask, goToCleanup, pick, goToMusic } from "../go";
import { undo, undoToast } from "../toast";
import { activeNotices, quiet, phraseNow } from "../notices/stand";
import { pullByUrl, prAsks } from "../github/now";
import { cutout } from "./small";
import { openPhrase, panel } from "../open/open";
import { seedOf, cardsInOrder, sessionCritter } from "../open/agents";

/** Memory and disk warnings put away for now (×): they stay in Início. */
const warnedAway = new Set<string>();

/** Credentials a bot found (21/12), not told yet, the critical first; the first one is out once drawn, a sensitive one for its seconds. */
let creds: Found[] = [];
let credShown: { key: string; until: number } | null = null;
const CRED_MS = 5000;

/** What the mascot may say by itself (20/12): what waits for you or you have not seen first (28/12), else some small talk, at its hour. */
export function idleNow(): string[] {
  const waits = isle.snapshot.sessions.find((s) => s.state === "waiting_input" || s.state === "waiting_approval");
  if (waits) return [t("idle.waits", chatName(waits))];
  const done = activeNotices().filter((n) => n.tone === "green").flatMap((n) => chatTells(n) ?? []);
  if (done[0]) return [t("idle.unseen", done[0].name)];
  const now = new Date();
  const working = isle.snapshot.sessions.filter((s) => s.state === "working" || s.state === "thinking").length;
  const song = musicPlaying();
  return [
    t("idle.calm"),
    t("idle.watching"),
    ...(now.getHours() >= 9 && now.getHours() < 19 ? [t("idle.water")] : []),
    ...(now.getDay() === 5 ? [t("idle.friday")] : []),
    ...(working > 0 ? [t("idle.working", working)] : []),
    ...(song ? [t("idle.song", song)] : []),
  ];
}
/** The JiraBot's balloon goes then (#313). */
export let botTimer: number | undefined;
let credTimer: number | undefined;

/** The JiraBot's balloon (#313), for its seconds from when it is drawn; under the pointer it stays. */
export function botEnded(item: JiraItem): HTMLElement {
  const { left, fresh } = jiraTelling();
  if (left > 0) botTimer = window.setTimeout(render, left + 20);
  return botBalloon(item, fresh, jiraActions, () => {
    jiraTold();
    foldNow();
    render();
  });
}

/** What comes out of the small island at the top (21/12), and how the mascot tells it when it is its own. */
interface FloatOut {
  out: Out;
  tell: Tell | null;
}
const CHAT_STATES: Partial<Record<Tone, ChatTells["state"]>> = { green: "done", amber: "wait", red: "fail" };

/** When each conversation last moved as its name was asked for. */
const namedAt = new Map<string, number>();
const MAX_NAMED = 200;
/** A conversation by its name: its title, or what you asked. The list is read again only once it moved, not at every draw. */
export function chatName(session: SessionView): string {
  const { agent, session_id: id } = session.key;
  const key = sessionKey(session);
  const moved = namedAt.get(key) !== session.last_event_ms;
  if (namedAt.size > MAX_NAMED) namedAt.clear();
  if (moved) namedAt.set(key, session.last_event_ms);
  return firstLine(titleOf(session, moved ? listedOf(agent, id, render) : knownOf(agent, id)), 80);
}

/** What a conversation tells in its own words (28/12): one outside Ferlo by its session, one asked here by its request; `null`, not a conversation's. */
export function chatTells(notice: ViewNotice): ChatTells | null {
  const state = CHAT_STATES[notice.tone];
  if (!state) return null;
  const { session } = notice;
  if (session) {
    const { receipt } = session;
    const step = state === "fail" && session.current ? stepSaid(fromRust(session.current)) : "";
    const sub = state === "wait" ? session.notification : step ? t("out.stoppedAt", step) : null;
    return { name: chatName(session), state, where: notice.detail, ...(sub ? { sub } : {}), ...(state === "done" && receipt ? { took: receipt.took_ms, files: receipt.files } : {}) };
  }
  const id = /^request:(.*)/.exec(notice.key)?.[1];
  const record = id === undefined ? undefined : requestById(id);
  if (!record) return null;
  return {
    name: chatOf(record.id)?.name ?? firstLine(record.prompt, 80),
    state,
    sub: state === "fail" ? failureText(record) : firstLine(record.answer, 120),
    where: notice.where ?? "",
    ...(record.ended_ms === null ? {} : { took: record.ended_ms - record.started_ms }),
    files: record.files.length,
  };
}

/** Its critter; its conversation gone from the list, its guide's. */
function tellerOf(notice: ViewNotice, state: ChatTells["state"]): HTMLElement {
  const session = notice.session ?? isle.snapshot.sessions.find((s) => s.key.agent === notice.agent && s.key.session_id === notice.conversation);
  const agent = notice.agent ?? "";
  return session ? critter(guideKind(agent), state, agentColor(agent), 22, chatNumber(session), seedOf(session.key.session_id)) : critter(guideKind(agent), state, agentColor(agent), 22, 0, seedOf(agent));
}
const TELL_OF: Partial<Record<Tone, Tell>> = { green: "done", blue: "rev", amber: "warn", red: "fail" };
const warnedKey = (w: { about: string; title: string }): string => `${w.about}:${w.title}`;
/** What is out besides the phrase, for the folded island's key. */
export const floatKey = (): string => `${cleanupWarned().filter((w) => !warnedAway.has(warnedKey(w))).map((w) => `${warnedKey(w)}:${w.small}:${w.rows ?? ""}`).join()}|${isle.obsSaid && Date.now() < isle.obsSaid.until ? isle.obsSaid.item.id : ""}|${isle.away ? "" : credNow()?.key ?? ""}`;

/** The credential out now: a sensitive one goes once its seconds pass; a critical one stays until answered. */
function credNow(): Found | null {
  while (creds[0] && credShown?.key === creds[0].key && Date.now() >= credShown.until) {
    creds.shift();
    credShown = null;
  }
  return creds[0] ?? null;
}

/** New ones a bot found: out of the small island, unless its own page is open on them. */
export function credsCame(bot: Found["bot"], found: Found[]): void {
  const fresh = siftSeen(bot, found);
  if (fresh.length === 0 || (modeNow() === "open" && isle.view === (bot === "obs" ? "notes" : "jira"))) return;
  creds = [...creds, ...fresh.filter((one) => !creds.some((c) => c.key === one.key))].sort((a, b) => Number(b.critical) - Number(a.critical));
  render();
}

/** Answered: "Ver ›" opens where it is listed; "Depois" leaves it there, said by the mascot. */
function credDone(found: Found, see: boolean): void {
  creds = creds.filter((one) => one.key !== found.key);
  credShown = null;
  if (!see) {
    isle.sayNext = t(found.bot === "obs" ? "cred.laterNotes" : "cred.laterJira");
    render();
    return;
  }
  if (found.bot === "obs") openOn("notes");
  else goToJira();
  window.dispatchEvent(new CustomEvent(found.bot === "obs" ? "ferlo:notes-view" : "ferlo:jira-view", { detail: found.bot === "obs" ? "health" : "alerts" }));
  render();
}

/** What a phrase says and who tells it: a conversation in its own words, several by their names, a pull request by its title. */
function phraseSaid(phrase: Phrase & { id: string; tone: Tone }): FloatOut {
  const ignore = (): void => {
    const keys = new Set(activeNotices().map((n) => n.key));
    isle.arrivals = skip(isle.arrivals, Date.now(), (key) => keys.has(key));
    render();
  };
  // Under the pointer it stays; let go, a little more (21/12).
  const hold = (on: boolean): void => {
    isle.arrivals = holdSaid(isle.arrivals, on, Date.now());
    if (!on) render();
  };
  const more = isle.arrivals.waiting.length;
  const go = (): void => openPhrase(phrase);
  const chats = phrase.many ? [] : phrase.notices.flatMap((n) => {
    const chat = chatTells(n);
    return chat ? [{ chat, who: tellerOf(n, chat.state), go: () => {
      quiet();
      goTo(n);
    } }] : [];
  });
  const [one] = chats;
  if (one && phrase.notices.length === 1) return { out: { ...chatOut(phrase.id, one.chat, more, go, ignore, hold), who: one.who, badge: one.chat.state }, tell: null };
  if (one && chats.length === phrase.notices.length) return { out: { ...chatsOut(phrase.id, chats, more, go, ignore, hold), who: "mascot" }, tell: "done" };
  const parts = sayLine(phrase, pullByUrl);
  const base = phraseOut(phrase.id, parts, `var(--tone-${phrase.tone})`, more, go, ignore, hold);
  const [first] = phrase.notices;
  // Approved is a joy, not a question.
  const joy = phrase.notices.every((n) => n.github?.kind === "approved");
  return { out: { ...(first && phrase.notices.length === 1 ? pullOut(base, first, parts) : base), who: "mascot" }, tell: joy ? "pr" : TELL_OF[phrase.tone] ?? "sent" };
}

/** The same on one line, for the bigger island and the side. */
export const lineSaid = (phrase: Phrase & { id: string; tone: Tone }, alone = false): HTMLElement[] => outLine(phraseSaid(phrase).out, sayLine(phrase, pullByUrl), alone);

/** Out of the small island at the top (21/12): a card first (an approval, the JiraBot, your new PR, a reminder); else the phrase on screen, the ObsidianBot's answer, a warning. */
export function floatNow(card: boolean, phrase: ReturnType<typeof phraseNow>): FloatOut | null {
  const hooks: OutHooks = {
    render,
    finish: (text) => {
      isle.sayNext = text;
    },
    fold: () => {
      // The talk open over it stays (23/12).
      if (!isle.talkOpen) foldNow();
      render();
    },
  };
  if (card) {
    const first = cardsInOrder().find((a) => !dismissed.has(a.request_id));
    if (first) {
      const { agent, session_id } = first.session;
      const session = isle.snapshot.sessions.find((s) => s.key.agent === agent && s.key.session_id === session_id);
      // No conversation of its own: its model's face (P:4716).
      const who = session ? sessionCritter(session, chatNumber(session)) : agentIcon(agent, undefined, "wait", 22);
      const more = isle.snapshot.approvals.filter((a) => !dismissed.has(a.request_id)).length - 1;
      // Not now: it keeps waiting, in Início and its conversation.
      const ignore = (): void => {
        dismissed.add(first.request_id);
        hooks.fold();
      };
      return { out: { ...approvalOut(first, session ? chatName(session) : "", more, () => goToCards(first.request_id), { ...hooks, fold: ignore }), who, badge: "wait", color: `var(--tone-${cardTone(first)})` }, tell: null };
    }
    const jira = jiraUp();
    if (jira) {
      return { out: jiraOut(jira, true, goToJira, { ...hooks, fold: () => {
        foldJira();
        hooks.fold();
      } }), tell: null };
    }
    const created = prAsks();
    if (created) return { out: { ...prOut(created.pull, created.login, hooks), who: "mascot" }, tell: "pr" };
    const said = jiraSays(isle.hovered);
    if (said) {
      const { left } = jiraTelling();
      window.clearTimeout(botTimer);
      if (left > 0) botTimer = window.setTimeout(render, left + 20);
      return { out: jiraOut(said, false, jiraActions.go, { ...hooks, fold: () => {
        jiraTold();
        hooks.fold();
      } }), tell: null };
    }
    const task = reminderUp();
    if (task) {
      return { out: { ...reminderOut(task, dueTasks().length - 1, () => goToTask(task), { ...hooks, fold: () => {
        foldReminders(render);
        hooks.fold();
      } }), who: "mascot" }, tell: "warn" };
    }
    return null;
  }
  // A question stays for as long as it takes: what else comes out goes over it, and it comes back after.
  return (phrase && !isle.arrivals.saying?.entry.stays ? null : warnNow(hooks)) ?? (phrase ? phraseSaid(phrase) : null);
}

/** A credential a bot found, the ObsidianBot's answer, memory or disk near the limit. */
function warnNow(hooks: OutHooks): FloatOut | null {
  const cred = isle.away ? null : credNow();
  if (cred) {
    if (credShown?.key !== cred.key) {
      credShown = { key: cred.key, until: cred.critical ? Infinity : Date.now() + CRED_MS };
      // Once, as it comes (the plan's 18/12 rule).
      if (isle.soundReady) playSound(cred.critical ? "red" : "amber");
    }
    if (Number.isFinite(credShown.until)) {
      window.clearTimeout(credTimer);
      credTimer = window.setTimeout(render, Math.max(0, credShown.until - Date.now()) + 30);
    }
    // Under the pointer a sensitive one stays; let go, its seconds again.
    const hold = (on: boolean): void => {
      if (!credShown || cred.critical || credShown.key !== cred.key) return;
      credShown.until = on ? Infinity : Date.now() + CRED_MS;
      if (!on) render();
    };
    return { out: credOut(cred, () => credDone(cred, true), () => credDone(cred, false), hold), tell: null };
  }
  if (isle.obsSaid && Date.now() < isle.obsSaid.until) {
    const { item } = isle.obsSaid;
    const go = (): void => {
      isle.obsSaid = null;
      openOn("notes");
    };
    return { out: obsOut(item, go, { ...hooks, fold: () => {
      isle.obsSaid = null;
      render();
    } }), tell: null };
  }
  const warned = cleanupWarned().find((w) => !warnedAway.has(warnedKey(w)));
  if (warned) {
    return { out: { ...warnedOut(warned, () => goToCleanup(warned.about), () => pick("agents"), { ...hooks, fold: () => {
      warnedAway.add(warnedKey(warned));
      render();
    } }), who: "mascot" }, tell: "warn" };
  }
  return null;
}

/** The small island at the top (21/12): what is out over the desktop, the mascot's own line, the mini player, and the camera kept in the middle. */
export function drawFloats(fl: FloatOut | null, mode: "folded" | "peek" | "card", node: HTMLElement, here: Element, mascotEl: Element, wasAt: DOMRect | null, idle: string | null, idleNew: boolean): void {
  const seatEl = node.querySelector(".mascot-seat");
  if (fl?.out.who === "mascot") mascotOut(mascotEl, wasAt, fl.tell);
  else if (mascotAway(mascotEl)) mascotHome(mascotEl, here);
  showOut(fl?.out ?? null, seatEl);
  miniOut(mode === "peek" && isle.mini ? musicMini(goToMusic) : null, node.querySelector(".music-wing"));
  const idleLeft = Math.max(0, (idleUntil() ?? 0) - Date.now());
  const seatNow = (): Element | null => root.querySelector(".mascot-seat");
  if (seatEl && isle.sayNext) speak(isle.sayNext, seatNow, true);
  else if (seatEl && idle && idleLeft > 0) {
    // Its line under it, in the island; a little hop as it says it.
    speak(idle, seatNow, false, idleLeft);
    if (idleNew) moveNow("pip");
    window.clearTimeout(isle.idleTimer);
    isle.idleTimer = window.setTimeout(render, idleLeft + 30);
  }
  isle.sayNext = null;
  // The camera stays in the middle (21/12): the island moves by half what its wings differ.
  const left = node.querySelector<HTMLElement>(".cutout-left")?.offsetWidth ?? 0;
  const right = node.querySelector<HTMLElement>(".cutout-right")?.offsetWidth ?? 0;
  const shift = cutout ? (right - left) / 2 : 0;
  root.style.translate = shift ? `${shift}px 0` : "";
  // It breathes round the camera, not round its own middle.
  root.style.transformOrigin = shift ? `calc(50% - ${shift}px) 0` : "";
}

/** A card on the small island at the top: only what is not out in a balloon (the rule saved, the undo). */
export function floatPanel(): HTMLElement | null {
  const note = savedNote();
  const items = [...(note ? [note] : []), ...(undo?.closed ? undoToast() : [])];
  return items.length > 0 ? panel(items) : null;
}

/** A conversation's number under its guide, as the sidebar counts it: its critter's shape. */
export function chatNumber(session: SessionView): number {
  return byUrgency(isle.snapshot.sessions, toneOf).filter((s) => s.key.agent === session.key.agent).findIndex((s) => sessionKey(s) === sessionKey(session)) + 1;
}

/** A conversation's card with its critter out beside it, once per card (19/12). */
export function cardTeller(approval: PendingApproval, card: HTMLElement): HTMLElement {
  const { agent, session_id } = approval.session;
  const session = isle.snapshot.sessions.find((s) => s.key.agent === agent && s.key.session_id === session_id);
  const who = session ? sessionCritter(session, chatNumber(session), undefined, 33) : critter(guideKind(agent), "wait", agentColor(agent), 33, 0, seedOf(agent));
  const fresh = isle.cardOut !== approval.request_id;
  isle.cardOut = approval.request_id;
  return outCard(who, card, fresh, () => {
    // Not now (20/12): it keeps waiting, in Início and its conversation; the pointer on the island brings it back.
    for (const pending of isle.snapshot.approvals) dismissed.add(pending.request_id);
    foldNow();
    render();
  });
}
