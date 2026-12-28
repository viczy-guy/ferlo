/**
 * A conversation's history (#262), in the Agents tab, from a click in a
 * list: what you wrote and all it did for it, turn by turn (`turn.ts`), and
 * what the protection blocked. Rust reads its file only when it is opened,
 * the last messages first; while it runs, what it added since and what it
 * writes at this moment, a few times a second (25/12), drawn in place.
 * Nothing of it leaves the computer. It goes on from here (21/12), or in
 * the island's terminal.
 */

import { button, copy, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type ConversationHistory, type ConversationListed, type HistoryEntry, type RequestChat, type RequestRecord, type WritingNow } from "../../shared/ipc";
import { guideOn, openPage } from "../agents/agents";
import { whereOf } from "../agents/page";
import { continueInTerminal } from "../box/shell";
import { critter, guideKind } from "../critter/critter";
import { agentColor, agentName } from "../notch";
import { chatOf, requestById, requestsView } from "../conversations/conversations";
import { blockedIn, blockedLine, securityLine } from "../security/security";
import { hideListed, isListed, listedOf, type Live, staleAll, trashQuestion } from "./list";
import { fillRetry, islandChat, outsideItems, replyClosed, replyItems, runPlan } from "./reply";
import { onBeat } from "../beat";
import { codeEscape, codeGone, codeOpen, codeTick, hideTalk, leaveCode, openCode, openPull, pullShown, reopenDraft, type Source } from "../code/panel";
import { forgetCards, pullCard, pullWord } from "../code/pr";
import { forgetTurns, turnNodes, type TurnActs, type Work } from "./turn";

/** Messages read at first, and how many more each "Show the earlier ones" brings. */
const FIRST = 30;
const MORE = 100;
/** Rust keeps this many messages at most (`MAX_WANTED`): past it, no more come. */
const MOST = 10_000;
/** Read again, while shown and it runs, at most this often: only what was added is. */
const FRESH_MS = 1_000;
/** While it works: what it writes at this moment, and its clock. */
const LOOK_AT_MS = 250;
/** This near its end, it goes on showing its end. */
const NEAR_END = 40;

interface Open {
  conversation: ConversationListed;
  messages: number;
  history: ConversationHistory | null;
  reading: boolean;
  /** Why the last reading failed: a code from Rust. */
  failed: string | null;
  readAt: number;
  /** Readings asked: only the last one's answer is taken. */
  asked: number;
  /** The messages asked for by the reading shown. */
  got: number;
  /** Once drawn: to its end (it opened), or its start (the earlier ones came). */
  scroll: "end" | "start" | null;
  /** What the last click did, in words. */
  said: string | null;
  /** At its end when last seen: what comes next stays in sight. */
  atEnd: boolean;
  /** What it writes at this moment (25/12). */
  writing: WritingNow | null;
  /** At work when last drawn: once it stops, its last words are read. */
  busy: boolean;
  /** Sent from a box just now (21/12): its request, until its agent lists the conversation. */
  request: string | null;
}

/** The ⋯ open, and its "Mover para o Lixo" asking. */
let more: "menu" | "trash" | null = null;
/** What is at work, as the hooks last said. */
let nowLive: ReadonlyMap<string, Live> = new Map();
/** The next look at a conversation at work. */
let looking: number | undefined;
/** When All was last asked for a conversation just started (21/12). */
let lookedAt = 0;
const LOOK_MS = 2_000;

let open: Open | null = null;
/** A history open but not drawn (another tab, the box): back, it shows its end again. */
let away = false;
/** Where the keys go once drawn (a `data-focus` key): the history's "‹ All", or back to the conversation's title in the list. */
let focusNext: string | null = null;
/** And brought into view as it takes them: a row's actions or question, just opened under it. */
let scrollNext = false;

/** The keys on their way back to this one: drawn twice in a row, the second drawing keeps them too. */
let returning: string | null = null;

/**
 * A button the island draws anew on every redraw: when the one it replaces
 * had the keyboard's focus, it gets it, so the keys keep their place.
 */
export function keepFocus<T extends HTMLElement>(node: T, key: string): T {
  node.dataset.focus = key;
  const active = document.activeElement;
  const had = active instanceof HTMLElement && active !== node && active.dataset.focus === key;
  // A place asked for (`focusNext`, given in `historyDrawn`) wins over where the keys were.
  if (focusNext === null && (had || returning === key)) {
    returning = key;
    queueMicrotask(() => {
      returning = null;
      if (node.isConnected) node.focus({ preventScroll: true });
    });
  }
  return node;
}

/** Once drawn, the keys go to the button `key` (a `data-focus` key), in view when `scroll`. */
export function focusOnDraw(key: string, scroll = false): void {
  focusNext = key;
  scrollNext = scroll;
}

export const historyOpen = (): boolean => open !== null;
/** The conversation open, if one is. */
export const historyShown = (): ConversationListed | null => open?.conversation ?? null;

/** A click on a conversation in All. */
export function openHistory(conversation: ConversationListed, redraw: () => void): void {
  const opened: Open = { conversation, messages: FIRST, history: null, reading: false, failed: null, readAt: 0, asked: 0, got: 0, scroll: null, said: null, atEnd: true, writing: null, busy: false, request: null };
  codeGone();
  open = opened;
  more = null;
  forgetTurns();
  forgetCards();
  focusNext = "hist back";
  void read(opened, redraw);
  reopenDraft(sourceOf(opened), redraw);
}

/** What the code beside it needs to know of it (25/12). */
const sourceOf = (shown: Open) => (): Source | null => (open === shown
  ? { agent: shown.conversation.agent, id: shown.conversation.id, folder: shown.conversation.folder, entries: shown.history?.entries ?? [], writing: shown.writing?.step ?? null, busy: isBusy(shown) }
  : null);

/**
 * A message just sent from a box (21/12): its conversation opens at once,
 * what you wrote and "thinking" until its agent writes it; its history
 * comes once All lists it.
 */
export function openRequest(id: string): void {
  const record = requestById(id);
  if (!record) return;
  const conversation: ConversationListed = {
    agent: record.agent === "claude-code" ? "claude" : "codex",
    id: "",
    title: record.prompt.split("\n")[0]?.slice(0, 80) ?? "",
    folder: record.folder,
    origin: "island",
    started: new Date().toISOString(),
    updated: new Date().toISOString(),
    messages: 1,
    helpers: 0,
    pull: null,
    first: record.prompt,
    hidden: false,
  };
  codeGone();
  open = { conversation, messages: FIRST, history: null, reading: false, failed: null, readAt: 0, asked: 0, got: 0, scroll: "end", said: null, atEnd: true, writing: null, busy: false, request: id };
  more = null;
  forgetTurns();
  forgetCards();
  focusNext = "hist back";
}

/** "‹ All", or Esc: the keys go back to where it was in the list; `back` false, they stay for the box opening over it (#263). */
export function closeHistory(back = true): void {
  if (open && back) focusNext = `conv ${open.conversation.agent} ${open.conversation.id}`;
  open = null;
  more = null;
  codeGone();
  forgetTurns();
  forgetCards();
  replyClosed();
}

/** Esc in a conversation: its ⋯ closes first, then the code beside it. */
export function historyEscape(): boolean {
  if (!more) return codeEscape();
  more = null;
  focusNext = "hist more";
  return true;
}

/** A request of the conversation shown ended (#263): read again, its answer written by now. */
export function staleHistory(agent: ConversationListed["agent"], id: string): void {
  if (open?.conversation.agent === agent && open.conversation.id === id) open.readAt = 0;
}

/** The history drawn: its head, its messages, and what goes on with it. `now`: Now's, by their ids; `dismiss`: a reviewer's points set aside. */
export function historyItems(now: ReadonlyMap<string, Live>, dismiss: (id: string) => void, redraw: () => void): HTMLElement[] {
  const shown = open;
  if (!shown) return [];
  nowLive = now;
  if (shown.request) waitListed(shown, redraw);
  const live = liveOf(shown);
  const chat = chatOfOpen(shown);
  const latest = latestOf(shown);
  const answering = isAnswering(latest);
  const busy = isBusy(shown);
  const { conversation } = shown;
  // Read again while it is among Now's; and once marked stale (a reply sent, a request ended).
  if (conversation.id && (live || answering || shown.readAt === 0) && !shown.reading && Date.now() - shown.readAt > FRESH_MS) void read(shown, redraw);
  if (busy) lookOn(shown, redraw);
  // Stopped: its last words may come to its file a moment after.
  else if (shown.busy && conversation.id) window.setTimeout(() => void read(shown, redraw), FRESH_MS);
  shown.busy = busy;
  const agent = conversation.agent === "claude" ? "claude-code" : "codex";
  const old = document.querySelector<HTMLElement>(".hist-log");
  if (old && !away) shown.atEnd = isAtEnd(old);

  const log = el("div", "hist-log");
  log.setAttribute("role", "log");
  log.setAttribute("aria-label", t("convs.historyOf", conversation.title || t("convs.untitled")));
  log.dataset.scroll = `history ${conversation.agent} ${conversation.id}`;
  log.dataset.who = agent;
  const history = shown.history;
  if (history && history.earlier > 0 && shown.got >= MOST) {
    log.append(el("span", "hist-start", t("convs.notShown", history.earlier)));
  } else if (history && history.earlier > 0) {
    const more = Math.min(MORE, history.earlier);
    log.append(keepFocus(button("hist-link hist-earlier", t("convs.earlier", more), () => {
      shown.messages += MORE;
      shown.scroll = "start";
      void read(shown, redraw);
    }), "hist earlier"));
  } else if (history) {
    log.append(el("span", "hist-start", t("convs.start")));
  }
  const turns = el("div", "hist-turns");
  turns.append(...turnsNow(shown, redraw));
  log.append(turns);
  if (!history && !shown.request) log.append(el("p", "tab-none", shown.failed ? failure(shown.failed) : t("convs.readingOne")));
  else if (history?.entries.length === 0 && !busy) log.append(el("p", "tab-none", t("convs.emptyOne")));
  if (history && shown.failed) log.append(el("p", "hist-said", failure(shown.failed)));
  // What the protection blocked in it (G39): to let it through once, or see the rule.
  for (const b of conversation.id ? blockedIn(conversation.id) : []) log.append(blockedLine(b, redraw, () => toPage("security", redraw), () => {
    fillRetry(conversation);
    redraw();
  }));
  const head = chatHead(shown, live, latest, answering, agent, redraw);
  // Nothing read yet (or no longer there), nor on its way: nothing to go on with.
  if (!history && !live && !shown.request) return [head, log];
  return [head, log, foot(shown, live, chat, answering, dismiss, redraw)];
}

const liveOf = (shown: Open): Live | undefined => (shown.conversation.id ? nowLive.get(shown.conversation.id) : undefined);
/** The island's own: it answers before Now shows it, and after (#263). */
const chatOfOpen = (shown: Open): RequestChat | undefined => (shown.request ? chatOf(shown.request) : islandChat(shown.conversation));
const latestOf = (shown: Open): RequestRecord | undefined => requestById(chatOfOpen(shown)?.records.at(-1) ?? "");
const isAnswering = (latest: RequestRecord | undefined): boolean => latest?.state === "waiting" || latest?.state === "running";

/** Being answered: at work in the hooks, or a message of yours on its way. */
function isBusy(shown: Open): boolean {
  const live = liveOf(shown);
  return (live !== undefined && isAtWork(live)) || isAnswering(latestOf(shown));
}

/** The open conversation is being answered. */
export function historyBusy(now: ReadonlyMap<string, Live>): boolean {
  nowLive = now;
  return open !== null && isBusy(open);
}

const isAtEnd = (log: HTMLElement): boolean => log.scrollHeight - log.scrollTop - log.clientHeight < NEAR_END;

/** The conversation's turns; your message just sent is one of them before its agent writes it down. */
function turnsNow(shown: Open, redraw: () => void): HTMLElement[] {
  const latest = latestOf(shown);
  const busy = isBusy(shown);
  let entries: readonly HistoryEntry[] = shown.history?.entries ?? [];
  if (latest && (isAnswering(latest) || shown.request) && !hasAsked(entries, latest)) entries = withAsked(entries, latest);
  const { agent, id } = shown.conversation;
  const acts: TurnActs = {
    keep: keepFocus,
    redraw: () => {
      if (!drawTurns(shown, redraw)) redraw();
    },
    url: (url) => {
      api.conversationLink(agent, id, url).catch(() => {
        shown.said = t("convs.linkFailed");
        redraw();
      });
    },
    // The Terminal and Git need the conversation's own place: known once its agent listed it.
    ...(id && !shown.request ? {
      beside: (path: string) => openCode(path, sourceOf(shown), redraw),
      pull: { word: pullWord(agent, id), go: () => openPull(sourceOf(shown), redraw) },
    } : {}),
  };
  const nodes = turnNodes(entries, busy ? workOf(shown, entries, latest) : null, acts);
  const card = id ? pullCard(agent, id, pullShown(), { redraw, screen: () => openPull(sourceOf(shown), redraw), file: (path) => openCode(path, sourceOf(shown), redraw) }) : null;
  if (card) {
    // Where it was asked: under what was said before it, over what came after.
    const since = entries.filter((e) => e.kind === "you" && Date.parse(e.at ?? "") > card.at).length;
    nodes.splice(Math.max(0, nodes.length - since), 0, card.node);
  }
  return nodes;
}

/** Its last message is `asked`'s: written since it was sent. */
function hasAsked(entries: readonly HistoryEntry[], asked: RequestRecord): boolean {
  for (let i = entries.length - 1; i >= 0; i--) {
    const entry = entries[i];
    if (entry?.kind !== "you") continue;
    const at = Date.parse(entry.at ?? "");
    return Number.isNaN(at) ? entry.text === asked.prompt : at >= asked.started_ms - 1_000;
  }
  return false;
}

/** With your message at the end: one array while neither changes, so nothing is drawn for nothing. */
function withAsked(entries: readonly HistoryEntry[], asked: RequestRecord): readonly HistoryEntry[] {
  if (sent?.entries !== entries || sent.id !== asked.id) {
    sent = { entries, id: asked.id, all: [...entries, { kind: "you", text: asked.prompt, image: false, at: new Date(asked.started_ms).toISOString() }] };
  }
  return sent.all;
}
let sent: { entries: readonly HistoryEntry[]; id: string; all: readonly HistoryEntry[] } | null = null;

/** What it does now, in words, since when, and what it writes. */
function workOf(shown: Open, entries: readonly HistoryEntry[], latest: RequestRecord | undefined): Work {
  const live = liveOf(shown);
  const asked = [...entries].reverse().find((entry) => entry.kind === "you");
  const waits = latest?.state === "waiting";
  const card = live?.session.state === "waiting_approval";
  const agent = shown.conversation.agent === "claude" ? "claude-code" : "codex";
  // Its agent did not show up yet (the Codex's can take half a minute, 22/12): that it starts.
  const starts = !live && !shown.writing && entries.at(-1)?.kind === "you";
  return {
    doing: waits ? t("req.waiting") : card ? live.doing : starts ? t("convs.starting", agentName(agent)) : t("turn.thinking"),
    held: waits || card,
    since: Date.parse(asked?.at ?? ""),
    writing: shown.writing?.step ?? null,
    plan: shown.history?.plan ?? null,
  };
}

/** The turns drawn again where they are: nothing else of the island moves. `false` when they are not drawn. */
function drawTurns(shown: Open, redraw: () => void): boolean {
  const { agent, id } = shown.conversation;
  const log = [...document.querySelectorAll<HTMLElement>(".hist-log")].find((node) => node.dataset.scroll === `history ${agent} ${id}`);
  const turns = log?.querySelector(".hist-turns");
  if (open !== shown || !log || !turns) return false;
  const atEnd = isAtEnd(log);
  const nodes = turnsNow(shown, redraw);
  if (nodes.length !== turns.childNodes.length || nodes.some((node, i) => node !== turns.childNodes[i])) turns.replaceChildren(...nodes);
  if (atEnd) log.scrollTop = log.scrollHeight;
  onBeat(log);
  codeTick();
  return true;
}

/**
 * While it works, and only while it is in sight: what it writes a few times
 * a second, what its file says every second. Nothing is asked for a
 * conversation that is still, or behind another tab.
 */
function lookOn(shown: Open, redraw: () => void): void {
  if (looking !== undefined) return;
  looking = window.setTimeout(() => {
    void look(shown, redraw).finally(() => {
      looking = undefined;
      if (open && isBusy(open) && document.querySelector(".hist-log")) lookOn(open, redraw);
    });
  }, LOOK_AT_MS);
}

async function look(shown: Open, redraw: () => void): Promise<void> {
  if (open !== shown || document.hidden || !document.querySelector(".hist-log")) return;
  const latest = latestOf(shown);
  const had = shown.writing;
  shown.writing = latest?.state === "running" ? await api.requestsWriting(latest.id).catch(() => null) : null;
  if (open !== shown) return;
  // A piece just ended: its file says it now.
  const ended = shown.writing?.done === true && had?.done !== true;
  if (shown.conversation.id && !shown.reading && (ended || Date.now() - shown.readAt >= FRESH_MS)) await read(shown, redraw);
  else drawTurns(shown, redraw);
}

/** At work: its state, as the hooks say. */
const isAtWork = (live: Live): boolean => live.session.state === "working" || live.session.state === "thinking" || live.session.state === "waiting_approval";

/**
 * Only steps came (#316): the open conversation's last turn, its state and
 * its critter change where they are, and nothing else is drawn again.
 * `false` when that is not enough: none drawn, or one just sent.
 */
export function historyStepsInPlace(now: ReadonlyMap<string, Live>, root: ParentNode, redraw: () => void): boolean {
  const shown = open;
  nowLive = now;
  if (!shown || shown.request || !shown.conversation.id) return false;
  const live = liveOf(shown);
  const face = root.querySelector(".hist-title")?.firstElementChild;
  // It began or stopped: what goes on with it changes too.
  if (!live || !face || isBusy(shown) !== shown.busy || !drawTurns(shown, redraw)) return false;
  if (shown.busy) lookOn(shown, redraw);
  const state = root.querySelector(".hist-meta .hist-state");
  const says = isAtWork(live) ? live.doing : live.label;
  if (state && state.textContent !== says) state.textContent = says;
  const fresh = live.face();
  if (fresh.className !== face.className) face.replaceWith(fresh);
  else {
    face.setAttribute("title", fresh.title);
    face.setAttribute("aria-label", fresh.getAttribute("aria-label") ?? fresh.title);
  }
  return true;
}

/** Just sent: once its agent lists the conversation, the history reads from it. */
function waitListed(shown: Open, redraw: () => void): void {
  const record = shown.request ? requestById(shown.request) : undefined;
  const session = record?.session;
  if (!session) return;
  if (shown.conversation.id !== session) {
    shown.conversation = { ...shown.conversation, id: session };
    shown.readAt = 0;
  }
  if (isListed(session)) {
    shown.request = null;
    return;
  }
  // Not listed yet: All reads again, every few seconds while it is drawn (its list is not, under the history).
  if (Date.now() - lookedAt > LOOK_MS) {
    lookedAt = Date.now();
    staleAll();
    listedOf(record.agent, session, redraw);
    window.setTimeout(redraw, LOOK_MS);
  }
}

function toPage(page: "security", redraw: () => void): void {
  closeHistory(false);
  openPage(page);
  redraw();
}

/** "‹ Agentes", the critter, the title and what it is; ⋯; the rules it goes under. */
function chatHead(shown: Open, live: Live | undefined, latest: ReturnType<typeof requestById>, answering: boolean, agent: string, redraw: () => void): HTMLElement {
  const { conversation } = shown;
  const head = el("div", "hist-head");
  const back = keepFocus(button("hist-link hist-back", t("convs.backAgents"), () => leaveCode(() => {
    closeHistory();
    redraw();
  })), "hist back");
  const row = el("div", "hist-title");
  // Not at work in the hooks: no state of its own here, its critter at rest.
  const face = live ? live.face() : critter(guideKind(agent), "idle", agentColor(agent), 33, 0, 0);
  const words = el("div", "hist-words");
  words.append(el("b", undefined, conversation.title || t("convs.untitled")), meta(conversation, live, agent));
  row.append(face, words);
  const pick = el("span", "hist-pick");
  const dots = keepFocus(button(`hist-more${more ? " on" : ""}`, "⋯", () => {
    more = more ? null : "menu";
    redraw();
  }), "hist more");
  dots.title = t("convs.moreActions");
  dots.setAttribute("aria-label", t("convs.moreActions"));
  dots.setAttribute("aria-expanded", String(more !== null));
  pick.append(dots);
  if (more) pick.append(moreMenu(shown, live, latest, answering, redraw));
  row.append(pick);
  if (codeOpen()) {
    const hide = keepFocus(button("panel-icon", "‹", hideTalk), "hist hide");
    hide.title = t("code.talkHide");
    hide.setAttribute("aria-label", hide.title);
    row.append(hide);
  }
  head.append(back, row, securityLine(agent === "codex" ? "codex" : "claude-code", redraw, () => toPage("security", redraw)));
  return head;
}

/** "web · Claude Code · Cursor · editando src/app.ts". */
function meta(conversation: ConversationListed, live: Live | undefined, agent: string): HTMLElement {
  const line = el("small", "hist-meta");
  line.append([conversation.folder.split(/[\\/]/).filter(Boolean).at(-1) ?? "", agentName(agent)].filter(Boolean).join(" · "));
  const where = whereOf(conversation);
  if (where) line.append(" · ", el("span", "ag-where", where));
  if (live) {
    const waits = live.session.state === "waiting_approval" || live.session.state === "waiting_input";
    line.append(" · ", el("span", `hist-state hist-state--${isAtWork(live) ? "work" : waits ? "wait" : live.tone}`, isAtWork(live) ? live.doing : live.label));
  }
  return line;
}

/** The ⋯: the folder, the terminal, the Revisor, the id, out of the list, to the Trash. */
function moreMenu(shown: Open, live: Live | undefined, latest: ReturnType<typeof requestById>, answering: boolean, redraw: () => void): HTMLElement {
  const { conversation } = shown;
  const running = answering || (live ? isAtWork(live) : false);
  if (more === "trash") {
    return trashQuestion(conversation, running, () => {
      more = null;
      focusNext = "hist more";
    }, redraw);
  }
  const menu = el("div", "ask-menu hist-menu");
  const item = (key: string, label: string, act: () => void, off = false): void => {
    const node = keepFocus(button("ask-item", label, () => {
      more = null;
      act();
      redraw();
    }), `hist menu ${key}`);
    node.disabled = off;
    menu.append(node);
  };
  const said = (words: string | null): void => {
    shown.said = words;
    redraw();
  };
  if (conversation.id) {
    item("folder", t("convs.openFolderOut"), () => {
      api.conversationFolder(conversation.agent, conversation.id).then(() => said(null), (error: unknown) => said(failure(String(error))));
    });
    // Begun in Cursor (or VS Code) or the Claude app (20/12): it opens there too; the Codex's own app, Ferlo cannot open.
    const there = conversation.origin === "vscode" ? "editor" : conversation.origin === "app" && conversation.agent === "claude" ? "claude" : null;
    if (there) {
      item("open in", t(there === "editor" ? "ag.openEditor" : "ag.openApp"), () => {
        api.conversationOpenIn(conversation.agent, conversation.id, there).then(() => said(null), (error: unknown) => said(t(String(error) === "unsupported" ? "ag.openUnsupported" : "ag.openFailed")));
      });
    }
    // At work: two would talk over each other.
    item("terminal", t("convs.inTerminal"), () => {
      shown.said = null;
      continueInTerminal({ agent: conversation.agent, id: conversation.id }, conversation.title);
    }, running);
  }
  if (latest && !answering && requestsView()?.reviewable.includes(latest.id)) {
    // Its last message's changes, read by the reviewer on your click (20/12).
    item("review", t("ag.reviewNow"), () => {
      api.requestsReviewNow(latest.id).then(() => said(t("ag.reviewing")), () => said(t("ag.reviewGone")));
    });
  }
  if (conversation.id) {
    item("copy", t("convs.copyId"), () => {
      void copy(conversation.id).then((copied) => said(t(copied ? "convs.idCopied" : "convs.idNotCopied")));
    });
    item("hide", t("convs.hide"), () => {
      hideListed(conversation, redraw);
      closeHistory();
    });
    const trash = keepFocus(button("ask-item hist-menu-trash", running ? t("convs.trashStopFirst") : t("convs.trashOne"), () => {
      more = "trash";
      focusNext = "hist cancel";
      redraw();
    }), "hist menu trash");
    trash.disabled = running;
    menu.append(trash);
  }
  return menu;
}
/** Called once the island drew: a history just opened shows its end, and earlier ones brought, their start; the keys go where they belong. */
export function historyDrawn(): void {
  if (focusNext) {
    const key = focusNext;
    const scroll = scrollNext;
    focusNext = null;
    scrollNext = false;
    // Queued after the focus a redrawn tab or button gives back while drawn, so this one wins.
    queueMicrotask(() => [...document.querySelectorAll<HTMLElement>("[data-focus]")].find((node) => node.dataset.focus === key)?.focus({ preventScroll: !scroll }));
  }
  const log = document.querySelector<HTMLElement>(".hist-log");
  if (!log) {
    away = open !== null;
    return;
  }
  if (away && open) open.scroll ??= "end";
  away = false;
  if (!open) return;
  if (open.scroll === "start" && open.history) log.scrollTop = 0;
  else if (open.scroll === "end" || open.atEnd) log.scrollTop = log.scrollHeight;
  if (open.history) open.scroll = null;
}

async function read(shown: Open, redraw: () => void): Promise<void> {
  const asked = ++shown.asked;
  const messages = shown.messages;
  shown.reading = true;
  let history: ConversationHistory | null = null;
  let failed: string | null = null;
  try {
    history = await api.conversationHistory(shown.conversation.agent, shown.conversation.id, messages, shown.history && shown.got === messages ? shown.history.read : null);
  } catch (error) {
    failed = String(error);
  }
  // More were asked for meanwhile: that reading's answer is the one.
  if (asked !== shown.asked) return;
  shown.reading = false;
  shown.readAt = Date.now();
  const before = shown.history;
  const failedWas = shown.failed;
  shown.failed = failed;
  if (history) {
    if (!before) shown.scroll ??= "end";
    shown.history = history;
    shown.got = messages;
  } else if (failed !== null) shown.scroll = null;
  if (open !== shown) return;
  // More of the same conversation: only its turns change. What is over it, or that it failed: the whole.
  const same = before !== null && failed === failedWas && (!history || history.earlier === before.earlier);
  if (!same || !drawTurns(shown, redraw)) redraw();
}

function failure(code: string): string {
  if (code === "gone") return t("convs.gone");
  if (code === "no-folder") return t("convs.noFolder");
  return t("convs.failedOne");
}

/**
 * Under the history: one the island started goes on in its reply (#263);
 * one begun elsewhere, from here too, once it stops there (21/12). Only
 * Ferlo's terminal goes on with one past the island's log.
 */
function foot(shown: Open, live: Live | undefined, chat: RequestChat | undefined, answering: boolean, dismiss: (id: string) => void, redraw: () => void): HTMLElement {
  const node = el("div", "hist-foot");
  const { conversation } = shown;
  const atWork = live ? isAtWork(live) : false;
  const sent = (): void => {
    // Its new message shows as soon as the agent writes it, and each reading after, its end.
    shown.readAt = 0;
    shown.scroll = "end";
  };
  if (chat) {
    // At work in its hooks and not the island's own request: a terminal goes on with it, and two would talk over each other.
    node.append(...replyItems(chat, conversation, chat.busy || atWork, keepFocus, dismiss, sent, redraw));
  } else if (conversation.id) {
    node.append(...outsideItems(conversation, atWork, whereOf(conversation), keepFocus, sent, () => {
      shown.said = null;
      continueInTerminal({ agent: conversation.agent, id: conversation.id }, conversation.title);
      redraw();
    }, redraw));
  }
  const latest = chat ? requestById(chat.records.at(-1) ?? "") : undefined;
  if (chat && !answering && latest?.agent === "claude-code" && latest.mode === "plan" && latest.state === "done" && !guideOn(chat)?.read_only) {
    // A plan done: carrying it out is the next step (#219).
    const actions = el("div", "hist-actions");
    actions.append(keepFocus(button("btn-allow", t("req.runPlan"), () => {
      runPlan(chat);
      redraw();
    }), "hist plan"));
    node.append(actions);
  }
  if (shown.said) {
    const said = el("p", "hist-said", shown.said);
    said.setAttribute("role", "status");
    node.append(said);
  }
  return node;
}
