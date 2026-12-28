/**
 * Agents (20/12): the box under Agents in the sidebar (every conversation
 * together, each guide with how many run and wait for you, the bots, the
 * rules) and the pages it opens. View state only: your guides are kept in
 * Ferlo's own file, the orders and the fold in the preferences. Taking a
 * conversation out takes it out of Ferlo's lists only: its file stays.
 */

import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, type ExtensionItem, type ExtensionsView, type Guide, GUIDE_COLORS, type GuideColor, type IslandPrefs, type RequestAgent, type RequestChat, type RequestRecord, type SessionView } from "../../shared/ipc";
import { agentWords } from "../cards/cards";
import { chatOf, firstLine, requestById, requestsView } from "../conversations/conversations";
import { botFrame, critter, type CritterState, guideKind, guideState } from "../critter/critter";
import { waited } from "../github/reviews";
import { keepFocus, openRequest } from "../history/history";
import { listedOf, markHidden } from "../history/list";
import { jiraBotPage, warmJira } from "../jira/jira";
import { agentColor, agentIcon, agentName, sessionKey, type Tone } from "../notch";
import { dropField, fieldText, fillField, textField } from "../notices/field";
import { botBusy, botFace, botItems } from "../notes/bot";
import { openBotChat } from "../notes/notes";
import { securityItems, securityLine, securityOpened } from "../security/security";
import { botTalk, openSession, talkBox, titleOf, whereOf } from "./page";
import { inOrder } from "../side/order";
import { glyph } from "../side/side";
import { savedOrder, setOrders, sortable } from "../side/sort";

export type AgentsPage = "all" | "new" | "reviewer" | "security" | "jira" | "obsidian" | `guide ${string}`;

/** What main draws for these pages: the conversations, their critters, the JiraBot's. */
export interface Kit {
  /** The conversations now, the most urgent first. */
  sessions: SessionView[];
  /** A conversation's critter, the `i`-th of its guide (21/12). */
  face: (session: SessionView, i: number, size?: 11 | 22 | 33) => HTMLElement;
  /** Its color: amber when it waits for you, green with something new. */
  tone: (session: SessionView) => Tone;
  /** Clicked: what it had to say is seen. */
  seen: (session: SessionView) => void;
  /** The folders the agents at work are in, for the talk box to offer. */
  folders: string[];
  /** The box, over the list: a message it could not send says why there. */
  box: () => void;
  jira: { face: (size: number) => HTMLElement; talk: () => HTMLElement; now: () => HTMLElement | null; open: () => void; runs: number; waits: number };
  /** What a conversation's critter shows: done or failed only until read. */
  look: (session: SessionView) => CritterState;
  /** ObsidianBot's section (Notes), when there is one. */
  notes: (() => void) | null;
  chat: (agent: RequestAgent, session: string) => void;
  settings: (page: "reviewer") => void;
  toast: (say: string, back?: () => void) => void;
  redraw: () => void;
  /** Agents opened, on the page set: a line of the box is clicked from another section too. */
  show: () => void;
}

let page: AgentsPage | null = null;
export const agentsPage = (): AgentsPage | null => page;
export function openPage(next: AgentsPage | null): void {
  // The protection's page read again each time it opens.
  if (next === "security" && page !== "security") securityOpened();
  if (next === "jira" && page !== "jira") warmJira();
  page = next;
  picked = null;
  if (next?.startsWith("guide ") || next === "new") void readHelpers();
}

let folded = false;
/** The preferences came: true when the box or an order changed. */
export function setAgentsPrefs(prefs: IslandPrefs): boolean {
  const changed = prefs.agents_folded !== folded;
  folded = prefs.agents_folded;
  return setOrders(prefs) || changed;
}
export const agentsFolded = (): boolean => folded;
export function foldAgents(redraw: () => void): void {
  folded = !folded;
  void api.islandSetAgentsFolded(folded).catch(() => { /* As it was at the next launch. */ });
  redraw();
}

/** Your guides, as Ferlo's file keeps them. */
let guides: Guide[] = [];
export const myGuides = (): readonly Guide[] => guides;
export async function readGuides(redraw: () => void): Promise<void> {
  guides = await api.guidesList().catch(() => guides);
  redraw();
}

/** One of yours kept, or taken away, from the talk (23/12): refused as the form's are. */
export async function keepGuide(guide: Guide): Promise<void> {
  guides = await api.guidesSave(guide);
}
export async function dropGuide(id: string): Promise<void> {
  guides = await api.guidesRemove(id);
}

const COLOR_CLASS: Record<GuideColor, string> = { cyan: "guide-cyan", violet: "guide-violet", emerald: "guide-emerald", amber: "guide-amber", pink: "guide-pink" };

/** A guide's face, the same wherever it shows: the agent's own, or one of yours on its color; `state`, the most urgent of its conversations. */
export function guideIcon(id: string, state?: CritterState, size?: number): HTMLElement {
  const mine = guides.find((g) => g.id === id);
  const node = mine ? agentIcon(mine.base, mine.name, state, size) : agentIcon(id, undefined, state, size);
  if (mine) node.classList.add(COLOR_CLASS[mine.color]);
  // Steps drawn in place check it still shows its conversations (main.ts).
  if (state) node.dataset.guide = id;
  return node;
}
const guideName = (id: string): string => guides.find((g) => g.id === id)?.name ?? agentName(id);

/** A message to one of your guides opens with its name and instructions: that is how its conversations are known again. */
export function guideLead(guide: Guide): string {
  const head = `(${guide.id} · ${guide.name})`;
  return guide.instructions ? `${head} ${t("ag.instructions")}: ${guide.instructions}\n\n` : `${head}\n\n`;
}
const LEAD = /^\((g-[a-z0-9_-]{1,22}) · /;

/** The guide a conversation is with: one of yours, by its first message, else its agent. */
export function guideOf(session: SessionView): string {
  return guideOfChat(session.request ? chatOf(session.request) : undefined, session.key.agent);
}

/** Yours that this conversation is with, for what it has of its own: its model, only reading. */
export function guideOn(chat: RequestChat): Guide | undefined {
  const mark = markOf(chat);
  if (!mark) return undefined;
  const mine = guides.find((g) => g.id === mark);
  if (mine) return mine;
  // Deleted since: one that only read still does (`own_way`, in Rust).
  if (!requestById(chat.records.at(-1) ?? "")?.only_reads) return undefined;
  return { id: mark, name: "", base: chat.agent, color: "cyan", instructions: "", model: "", read_only: true };
}

function markOf(chat: RequestChat | undefined): string | undefined {
  const first = chat?.records[0];
  return LEAD.exec((first && requestById(first)?.prompt) ?? "")?.[1];
}

function guideOfChat(chat: RequestChat | undefined, agent: string): string {
  const mark = markOf(chat);
  return mark && guides.some((g) => g.id === mark) ? mark : agent;
}

/**
 * A guide's conversations from Ferlo not on the board now (22/12): one
 * starting (the Codex's shows up only after half a minute), or one that
 * ended, as long as Ferlo's log keeps it; the newest first.
 */
function ownChats(id: string, kit: Kit): RequestChat[] {
  const here = new Set(kit.sessions.map((s) => s.key.session_id));
  return (requestsView()?.chats ?? []).filter((chat) => {
    if (guideOfChat(chat, chat.agent) !== id) return false;
    if (!chat.session) return true;
    return !here.has(chat.session) && !taken.has(`${chat.agent}/${chat.session}`) && !listedOf(chat.agent, chat.session, kit.redraw)?.hidden;
  });
}

/** One of them as a card: where, what, your last message and how it stands; a click opens it, your message at once while it starts. */
function chatCard(chat: RequestChat, kit: Kit): HTMLElement {
  const last = requestById(chat.records.at(-1) ?? "");
  const state = last?.state ?? "done";
  const starting = state === "waiting" || state === "running";
  const card = keepFocus(button("ag-card", "", () => {
    if (chat.session) kit.chat(chat.agent, chat.session);
    else if (last) {
      openRequest(last.id);
      openPage(null);
      kit.redraw();
    }
  }), `ag chat ${chat.id}`);
  const top = el("div", "ag-card-top");
  const words = el("div", "ag-card-title");
  words.append(el("b", undefined, `${chat.folder.split(/[\\/]/).filter(Boolean).at(-1) ?? chat.folder} · ${chat.name}`));
  top.append(critter(guideKind(chat.agent), starting ? "run" : state === "failed" ? "fail" : "idle", agentColor(chat.agent), 22), words);
  card.append(top);
  if (last) card.append(el("p", "ag-card-last", t("ag.youSaid", firstLine(last.prompt, 200))));
  const say = state === "waiting" ? t("req.waiting") : starting ? `••• ${t("convs.starting", agentName(chat.agent))}` : state === "failed" ? t("ag.cardFailed") : state === "stopped" ? t("ag.cardStopped") : t("ag.cardDone");
  const line = el("span", `ag-card-state tone-${starting ? "work" : state === "failed" ? "red" : "gray"}`, say);
  if (last) line.title = waited(new Date(last.ended_ms ?? last.started_ms).toISOString());
  card.append(line);
  const cell = el("div", "ag-cell");
  cell.append(card);
  return cell;
}

/** At work, or waiting for you: it cannot be taken out now. */
const busy = (s: SessionView): boolean => s.state === "working" || s.state === "thinking" || s.state === "waiting_approval" || s.state === "waiting_input";
const waits = (s: SessionView): boolean => s.state === "waiting_approval" || s.state === "waiting_input";
const runs = (s: SessionView): boolean => s.state === "working" || s.state === "thinking";
const URGENCY = (s: SessionView): number => (waits(s) ? 0 : runs(s) ? 1 : 2);

/** Out of Ferlo's lists (its file stays), by its key; brought back with Undo or "Bring back". */
const taken = new Map<string, { agent: string; id: string; say: string }>();
export const isTaken = (session: SessionView): boolean => taken.has(sessionKey(session));
/** "Select": the ones marked, by key; `null` when not selecting. */
let picked: Set<string> | null = null;

const listedAgent = (agent: string): "claude" | "codex" | null => (agent === "claude-code" ? "claude" : agent === "codex" ? "codex" : null);
const sayOf = (s: SessionView): string => [s.cwd?.split(/[\\/]/).filter(Boolean).at(-1), s.prompt?.slice(0, 60)].filter(Boolean).join(" · ") || agentName(s.key.agent);

/** The changes to Ferlo's file, one after the other in the order made: an Undo never lands before its hiding. */
let hiding: Promise<void> = Promise.resolve();

/** In Ferlo's own file too, for All: only Claude Code's and the Codex's are listed there. */
function hide(list: { agent: string; id: string }[], hidden: boolean, kit: Kit): void {
  const items = list.flatMap(({ agent, id }) => {
    const known = listedAgent(agent);
    return known ? [{ agent: known, id }] : [];
  });
  if (items.length === 0) return;
  hiding = hiding.then(() => api.conversationsHide(items, hidden)).then(() => {
    markHidden(items, hidden);
    kit.redraw();
  }, () => kit.toast(t("convs.notHidden")));
}

function takeOut(sessions: SessionView[], kit: Kit): void {
  const out = sessions.filter((s) => !busy(s)).map((s) => [sessionKey(s), { agent: s.key.agent, id: s.key.session_id, say: sayOf(s) }] as const);
  if (out.length === 0) return;
  for (const [key, one] of out) taken.set(key, one);
  hide(out.map(([, one]) => one), true, kit);
  picked = null;
  const [first] = out;
  kit.toast(out.length === 1 && first ? t("ag.takenOne", first[1].say) : t("ag.takenMany", out.length), () => bringBack(out.map(([key]) => key), kit));
}

function bringBack(keys: string[], kit: Kit): void {
  const back = keys.flatMap((key) => {
    const one = taken.get(key);
    taken.delete(key);
    return one ? [one] : [];
  });
  hide(back, false, kit);
  kit.redraw();
}

/** "N running · N wait for you", or that none runs. */
function sayRuns(list: SessionView[], more = { runs: 0, waits: 0 }): string {
  const r = list.filter(runs).length + more.runs;
  const w = list.filter(waits).length + more.waits;
  return [r > 0 ? t("side.running", r) : "", w > 0 ? t("side.waiting", w) : ""].filter(Boolean).join(" · ") || t("ag.idle");
}

/** The built-in guides found on this computer and the ones at work, then yours. */
export function guideIds(sessions: readonly SessionView[]): string[] {
  const installed = requestsView()?.agents.filter((a) => a.path !== null).map((a) => a.id) ?? [];
  const working = sessions.map((s) => s.key.agent);
  return inOrder([...new Set<string>([...installed, ...working]), ...guides.map((g) => g.id)], savedOrder("guides"));
}

/** Under Agents in the sidebar: every conversation, each guide, the bots and the rules; their lines move as dragged. */
export function agentsBox(kit: Kit, shown: boolean): HTMLElement {
  const node = el("div", "side-guides ag-box");
  const on = (p: AgentsPage): boolean => shown && page === p;
  /** A guide's or a bot's line: its face, its name, and how many run and wait for you under it. */
  const who = (key: string, act: () => void, current: boolean, icon: Element, name: string, say: string): HTMLButtonElement => {
    const row = keepFocus(button("side-guide", "", act), key);
    if (current) row.setAttribute("aria-current", "page");
    icon.setAttribute("aria-hidden", "true");
    const words = el("span", "side-guide-words");
    words.append(el("span", "side-label", name), ...(say ? [el("span", "side-guide-say", say)] : []));
    row.append(icon, words);
    row.title = say ? `${name} · ${say}` : name;
    row.setAttribute("aria-label", row.title);
    return row;
  };
  const line = (p: AgentsPage, icon: Element, name: string, say: string): HTMLButtonElement => who(`side ag ${p}`, () => go(p, kit), on(p), icon, name, say);
  // All of them, and the rules: one line, its icon plain, what it counts small at its end (21/12).
  const plain = (p: AgentsPage, icon: Element, name: string, end = ""): HTMLButtonElement => {
    const row = keepFocus(button("side-guide ag-line", "", () => go(p, kit)), `side ag ${p}`);
    if (on(p)) row.setAttribute("aria-current", "page");
    icon.setAttribute("aria-hidden", "true");
    row.append(icon, el("span", "side-label", name), ...(end ? [el("small", undefined, end)] : []));
    row.title = end ? `${name} · ${end}` : name;
    row.setAttribute("aria-label", row.title);
    return row;
  };
  const all = kit.sessions;
  node.append(plain("all", el("span", "ag-all-icon", "▦"), t("ag.all"), String(all.length)));
  const sorted = (scope: "guides" | "bots", rows: HTMLElement[]): HTMLElement => {
    const list = el("div", "ag-sort");
    for (const row of rows) row.title += ` · ${t("ag.hold")}`;
    list.append(...rows);
    sortable(list, scope, kit.redraw);
    return list;
  };
  node.append(sorted("guides", guideIds(all).map((id) => {
    const mine = all.filter((s) => guideOf(s) === id);
    const row = line(`guide ${id}`, guideIcon(id, guideState(mine.map(kit.look)), 22), guideName(id), sayRuns(mine, { runs: ownChats(id, kit).filter((c) => c.busy).length, waits: 0 }));
    row.dataset.sort = id;
    return row;
  })));
  const add = keepFocus(button("side-guide ag-new", t("ag.newGuide"), () => startForm(null, kit)), "side ag new");
  if (on("new")) add.setAttribute("aria-current", "page");
  node.append(add);
  const bots: HTMLElement[] = [];
  const jira = line("jira", kit.jira.face(22), t("tabs.jira"), sayRuns([], kit.jira));
  jira.dataset.sort = "jira";
  bots.push(jira);
  const notes = kit.notes;
  if (notes) {
    // Its own page inside Agents (P:1614), as the JiraBot's.
    const obsidian = line("obsidian", botFrame(botFace(22, botBusy()), botBusy() ? "read" : "idle", 22, 2), t("ag.obsidian"), sayRuns([], { runs: botBusy() ? 1 : 0, waits: 0 }));
    obsidian.dataset.sort = "obsidian";
    bots.push(obsidian);
  }
  const order = inOrder(bots.map((b) => b.dataset.sort ?? ""), savedOrder("bots"));
  bots.sort((a, b) => order.indexOf(a.dataset.sort ?? "") - order.indexOf(b.dataset.sort ?? ""));
  node.append(el("span", "ag-sub", t("ag.bots")), sorted("bots", bots));
  node.append(el("span", "ag-sub", t("ag.rules")), plain("reviewer", glyph(REVIEWER), t("ag.reviewer")), plain("security", glyph(SHIELD), t("ag.security")));
  return node;
}

/** The rules' icons: a magnifier with a check, a shield with one. */
const REVIEWER = "M7 2.8a4.2 4.2 0 1 0 0 8.4a4.2 4.2 0 0 0 0-8.4zM10.1 10.1l3.4 3.4M5.2 7l1.3 1.3 2.4-2.6";
const SHIELD = "M8 2l5 1.8v3.9c0 3.1-2.1 5.2-5 6.3-2.9-1.1-5-3.2-5-6.3V3.8zM5.8 8l1.6 1.6 2.9-3.1";

function go(p: AgentsPage | null, kit: Kit): void {
  openPage(p);
  kit.show();
}

/** A page of Agents, or `null` for its list. */
export function pageItems(kit: Kit): HTMLElement[] | null {
  if (!page) return null;
  if (page === "all") return allPage(kit);
  if (page === "new") return newGuidePage(kit);
  if (page === "reviewer") return reviewerPage(kit);
  if (page === "security") return [back(kit), ...securityItems(kit.redraw, () => go("reviewer", kit))];
  if (page === "jira") return jiraPage(kit);
  // Turned off in Settings: its page is gone with its line.
  if (page === "obsidian") return kit.notes ? obsidianPage(kit) : null;
  return guidePage(page.slice("guide ".length), kit);
}

const back = (kit: Kit, to: AgentsPage | null = null, label = t("tabs.agents")): HTMLElement =>
  keepFocus(button("hist-link hist-back", `‹ ${label}`, () => go(to, kit)), "ag back");

function head(icon: HTMLElement | null, title: string, say: string, ...right: HTMLElement[]): HTMLElement {
  const node = el("div", "main-head ag-head");
  icon?.classList.add("ag-big");
  const words = el("div");
  words.append(el("h2", undefined, title), el("p", undefined, say));
  if (icon) node.append(icon);
  node.append(words, ...right);
  return node;
}

/** Cards (21/12): the ones waiting for you first, then the ones at work; in "Select", each with its mark. */
function cards(sessions: SessionView[], kit: Kit): HTMLElement {
  const grid = el("div", "ag-grid");
  [...sessions].sort((a, b) => URGENCY(a) - URGENCY(b)).forEach((session, i) => {
    const key = sessionKey(session);
    const stuck = busy(session);
    const card = keepFocus(button(`ag-card${picked?.has(key) ? " on" : ""}`, "", () => {
      // In "Select" a click marks it instead of opening it.
      if (!picked) {
        openSession(session, kit);
        return;
      }
      if (stuck) return;
      if (picked.has(key)) picked.delete(key);
      else picked.add(key);
      kit.redraw();
    }), `ag card ${key}`);
    card.append(...cardBody(session, i, kit));
    if (picked) {
      const mark = el("span", `ag-check${picked.has(key) ? " on" : ""}`, picked.has(key) ? "✓" : "");
      mark.setAttribute("aria-hidden", "true");
      card.append(mark);
      card.setAttribute("aria-pressed", String(picked.has(key)));
      card.setAttribute("aria-label", t("convs.pickOne", sayOf(session)));
      card.disabled = stuck;
      if (stuck) card.title = t("ag.stopFirst");
    }
    const cell = el("div", "ag-cell");
    cell.append(card);
    if (!picked) {
      const trash = keepFocus(button("ag-trash", "🗑", () => takeOut([session], kit)), `ag trash ${key}`);
      trash.disabled = stuck;
      trash.title = t(stuck ? "ag.stopFirst" : "ag.takeOutHint");
      trash.setAttribute("aria-label", `${t("ag.takeOut")} · ${sayOf(session)}`);
      cell.append(trash);
    }
    grid.append(cell);
  });
  return grid;
}

/** "api · Fix the flaky test", where it began, what was said last, and what it does now. */
function cardBody(session: SessionView, i: number, kit: Kit): HTMLElement[] {
  const listed = listedOf(session.key.agent, session.key.session_id, kit.redraw);
  const folder = session.cwd?.split(/[\\/]/).filter(Boolean).at(-1) ?? agentName(session.key.agent);
  const top = el("div", "ag-card-top");
  const words = el("div", "ag-card-title");
  words.append(el("b", undefined, `${folder} · ${titleOf(session, listed)}`));
  const where = whereOf(listed);
  if (where) words.append(el("span", "ag-where", where));
  top.append(kit.face(session, i + 1), words);
  const tone = kit.tone(session);
  const last = session.notification ?? (session.prompt ? t("ag.youSaid", session.prompt) : "");
  const state = waits(session) ? t("ag.cardWaits") : runs(session) ? `••• ${agentWords(session).doing}` : tone === "green" ? t("ag.cardNew") : session.state === "error" ? t("ag.cardFailed") : t("ag.cardDone");
  const out: HTMLElement[] = [top];
  if (last) out.push(el("p", "ag-card-last", last));
  const line = el("span", `ag-card-state tone-${waits(session) ? "amber" : runs(session) ? "work" : tone}`, state);
  line.title = waited(new Date(session.last_event_ms).toISOString());
  out.push(line);
  return out;
}

function allPage(kit: Kit): HTMLElement[] {
  const all = kit.sessions;
  const right = el("div", "ag-actions");
  if (picked) {
    const chosen = all.filter((s) => picked?.has(sessionKey(s)));
    const out = keepFocus(button("btn-deny", t("ag.takeOutN", chosen.length), () => takeOut(chosen, kit)), "ag pick out");
    out.disabled = chosen.length === 0;
    right.append(keepFocus(button("btn-neutral", t("common.cancel"), () => {
      picked = null;
      kit.redraw();
    }), "ag pick cancel"), out);
  } else if (all.length > 0) {
    right.append(keepFocus(button("btn-neutral", t("convs.select"), () => {
      picked = new Set();
      kit.redraw();
    }), "ag select"));
  }
  const r = all.filter(runs).length + kit.jira.runs;
  const w = all.filter(waits).length + kit.jira.waits;
  const out: HTMLElement[] = [back(kit), head(null, t("ag.allTitle"), t("ag.allSay", r, w), right), talkBox(kit, null)];
  out.push(el("p", "ag-hint", t(picked ? "ag.pickHint" : "ag.trashHint")));
  const jira = kit.jira.now();
  if (all.length === 0 && !jira) out.push(el("p", "tab-none", t("agents.none")));
  const grid = cards(all, kit);
  if (jira) grid.append(jira);
  out.push(grid);
  if (taken.size > 0) {
    out.push(el("div", "tab-section", t("ag.taken", taken.size)));
    for (const [key, one] of taken) {
      const row = el("div", "ag-taken");
      row.append(el("b", undefined, one.say), el("span", "ag-hint", agentName(one.agent)), keepFocus(button("btn-neutral", t("ag.bringBack"), () => bringBack([key], kit)), `ag back ${key}`));
      out.push(row);
    }
  }
  return out;
}

function guidePage(id: string, kit: Kit): HTMLElement[] {
  helpersDrawn = kit.redraw;
  const mine = guides.find((g) => g.id === id);
  const agent: string = mine?.base ?? id;
  const sessions = kit.sessions.filter((s) => guideOf(s) === id);
  const say = mine ? t("ag.yoursOn", agentName(mine.base)) : t("ag.guideSay");
  // Its face at 48 px, with its conversations' most urgent state (P:1706).
  const out: HTMLElement[] = [back(kit), head(guideIcon(id, guideState(sessions.map(kit.look)), 48), guideName(id), say)];
  if (mine) {
    if (mine.read_only) out.push(el("p", "ag-hint", t("ag.readOnlySay")));
    if (mine.instructions) out.push(el("p", "ag-hint", `${t("ag.instructions")}: ${mine.instructions}`));
    const edit = el("div", "ag-actions");
    edit.append(keepFocus(button("hist-link", t("ag.edit"), () => startForm(mine, kit)), "ag edit"), keepFocus(button("hist-link", t("ag.remove"), () => void removeGuide(mine, kit)), "ag remove"));
    out.push(edit);
  }
  if (agent === "claude-code" || agent === "codex") out.push(talkBox(kit, id), securityLine(agent, kit.redraw, () => go("security", kit)));
  const own = ownChats(id, kit);
  const convs = el("div", "ag-sec");
  convs.append(el("span", undefined, t("ag.convs", sessions.length + own.length)), keepFocus(button("hist-link ag-sec-link", t("ag.allLink"), () => go("all", kit)), "ag all link"));
  const grid = cards(sessions, kit);
  grid.append(...own.map((chat) => chatCard(chat, kit)));
  out.push(convs, sessions.length + own.length > 0 ? grid : el("p", "ag-hint", t("ag.noneHere")));
  out.push(...helpersOn(agent, mine?.id ?? id));
  return out;
}

/** What `~/.claude/agents` and the agents said they have: read when a guide's page opens. */
let extensions: ExtensionsView | null = null;
async function readHelpers(): Promise<void> {
  extensions = await api.agentsExtensions(true).catch(() => extensions);
  helpersDrawn?.();
}
let helpersDrawn: (() => void) | null = null;

/** The helpers it calls (21/12), on its page: yours, then the ones that come with it; a click puts `@name` in its box. */
function helpersOn(agent: string, guide: string): HTMLElement[] {
  if (!extensions) return [el("div", "ag-sec", t("ag.helpers", agentName(agent))), el("p", "ag-hint", t("convs.reading"))];
  const use = (name: string): void => {
    const key = `talk ${guide}`;
    const had = fieldText(key).trim();
    if (!had.includes(`@${name}`)) fillField(key, had ? `@${name} ${had}` : `@${name} `, name.length + 2);
  };
  const rows = (items: ExtensionItem[]): HTMLElement[] => items.map((item) => {
    const row = keepFocus(button("ag-helper", "", () => use(item.name)), `ag helper ${item.name}`);
    row.append(el("b", undefined, item.name), el("span", "ag-why", item.about), el("span", "ag-end", t("ag.useHelper")));
    row.title = t("ag.useHelperHint", item.name);
    return row;
  });
  const out: HTMLElement[] = [];
  if (agent === "claude-code") {
    const mine = extensions.mine;
    out.push(el("div", "ag-sec", t("ag.helpersMine", mine.length)), ...(mine.length > 0 ? rows(mine) : [el("p", "ag-hint", t("ag.helpersNone"))]));
    const theirs = (extensions.claude?.agents ?? []).filter((a) => !mine.some((m) => m.name === a.name));
    if (theirs.length > 0) out.push(el("div", "ag-sec", t("ag.helpersBuiltin", agentName(agent))), ...rows(theirs));
  } else {
    const mine = extensions.codex.agents;
    out.push(el("div", "ag-sec", t("ag.helpers", agentName(agent))), ...(mine.length > 0 ? rows(mine) : [el("p", "ag-hint", t("ag.helpersNone"))]));
  }
  return out;
}

/** The ObsidianBot in Agents (21/12): its face, its box, its rules; its conversation goes on in Notas. */
function obsidianPage(kit: Kit): HTMLElement[] {
  const items = botItems();
  const face = el("span", "ag-face ag-big");
  face.append(botFace(48, items.at(-1)?.state === "reading"));
  const out: HTMLElement[] = [back(kit), head(face, t("ag.obsidian"), t("ag.botSay", items.length)), botTalk(kit), securityLine("obsidian", kit.redraw, () => go("security", kit))];
  if (items.length > 0) {
    const grid = el("div", "ag-grid");
    for (const item of items.slice(-6).reverse()) {
      const card = keepFocus(button("ag-card", "", () => {
        openBotChat(item.conv);
        kit.notes?.();
      }), `ag bot ${item.id}`);
      const top = el("div", "ag-card-top");
      const small = el("span", "ag-face");
      small.append(botFace(28, item.state === "reading"));
      top.append(small, el("div", "ag-card-title", item.ask));
      const state = item.state === "reading" ? t("ag.botReading") : item.state === "failed" ? t("ag.botFailed") : t("ag.botDone");
      card.append(top, el("span", `ag-card-state tone-${item.state === "failed" ? "red" : item.state === "reading" ? "work" : "green"}`, state));
      grid.append(card);
    }
    out.push(grid);
  }
  const hint = el("p", "ag-hint", `${t("ag.botOpens")} `);
  if (kit.notes) hint.append(keepFocus(button("hist-link", t("ag.openNotes"), kit.notes), "ag open notes"));
  out.push(hint);
  return out;
}

function jiraPage(kit: Kit): HTMLElement[] {
  return [back(kit), ...jiraBotPage(kit.jira.talk(), kit.jira.open, () => go("security", kit), requestsView(), kit.redraw)];
}

/** "New guide", or one of yours changed: what the form holds while open. */
let form: Guide | null = null;
const FORM_NAME = "ag guide name";
const FORM_TEXT = "ag guide text";
/** Why the form was not saved, as shown. */
let formError: string | null = null;

function startForm(guide: Guide | null, kit: Kit): void {
  form = guide && { ...guide };
  formError = null;
  dropField(FORM_NAME);
  dropField(FORM_TEXT);
  go("new", kit);
}

function newGuidePage(kit: Kit): HTMLElement[] {
  const editing = form !== null && guides.some((g) => g.id === form?.id);
  form ??= { id: `g-${Date.now().toString(36)}`, name: "", base: "claude-code", color: "violet", instructions: "", model: "", read_only: false };
  const now = form;
  const fields = el("div", "ag-form");
  const name = textField(FORM_NAME, { placeholder: t("ag.namePlaceholder"), label: t("ag.name"), max: 32, line: true, value: now.name, onInput: () => undefined, onSubmit: () => void saveGuide(kit), onEscape: () => go(null, kit) });
  const instructions = textField(FORM_TEXT, { placeholder: t("ag.instructionsPlaceholder"), label: t("ag.instructions"), max: 300, value: now.instructions, onInput: () => undefined, onSubmit: () => void saveGuide(kit), onEscape: () => go(null, kit) });
  const bases = el("div", "ag-choice");
  for (const base of ["claude-code", "codex"] as const) {
    const pick = keepFocus(button(`ag-chip${now.base === base ? " on" : ""}`, agentName(base), () => {
      if (now.base !== base) now.model = "";
      now.base = base;
      kit.redraw();
    }), `ag base ${base}`);
    pick.setAttribute("aria-pressed", String(now.base === base));
    bases.append(pick);
  }
  // Its model (23/12): the box's pick unless chosen; one its menu no longer lists stays, as its id.
  const models = el("div", "ag-choice");
  const listed = (requestsView()?.agents.find((a) => a.id === now.base)?.models ?? []).filter((m) => m.id !== "").map((m) => ({ id: m.id, name: m.name || m.id }));
  if (now.model && !listed.some((m) => m.id === now.model)) listed.push({ id: now.model, name: now.model });
  for (const model of [{ id: "", name: t("ag.modelBox") }, ...listed]) {
    const pick = keepFocus(button(`ag-chip${now.model === model.id ? " on" : ""}`, model.name, () => {
      now.model = model.id;
      kit.redraw();
    }), `ag model ${model.id}`);
    pick.setAttribute("aria-pressed", String(now.model === model.id));
    models.append(pick);
  }
  const reads = el("div", "ag-choice");
  for (const only of [false, true]) {
    const pick = keepFocus(button(`ag-chip${now.read_only === only ? " on" : ""}`, t(only ? "ag.readOnlyPick" : "ag.changes"), () => {
      now.read_only = only;
      kit.redraw();
    }), `ag reads ${only}`);
    pick.setAttribute("aria-pressed", String(now.read_only === only));
    reads.append(pick);
  }
  const colors = el("div", "ag-choice");
  for (const color of GUIDE_COLORS) {
    const pick = keepFocus(button(`ag-swatch ${COLOR_CLASS[color]}${now.color === color ? " on" : ""}`, "", () => {
      now.color = color;
      kit.redraw();
    }), `ag color ${color}`);
    pick.setAttribute("aria-pressed", String(now.color === color));
    pick.setAttribute("aria-label", t(`ag.color.${color}`));
    pick.title = t(`ag.color.${color}`);
    colors.append(pick);
  }
  fields.append(el("label", undefined, t("ag.name")), name, el("label", undefined, t("ag.base")), bases, el("label", undefined, t("ask.model.title")), models, el("label", undefined, t("ag.may")), reads, el("label", undefined, t("ag.color")), colors, el("label", undefined, t("ag.instructions")), instructions);
  // The face as it will be: its color picked, and its name's first letter.
  const face = agentIcon(now.base, now.name || t("ag.newTitle"));
  face.classList.add(COLOR_CLASS[now.color]);
  helpersDrawn = kit.redraw;
  const buttons = el("div", "ag-actions");
  buttons.append(keepFocus(button("btn-neutral", t("common.cancel"), () => go(null, kit)), "ag cancel"), keepFocus(button("btn-allow", t(editing ? "ag.save" : "ag.create"), () => void saveGuide(kit)), "ag create"));
  return [
    back(kit),
    head(face, t(editing ? "ag.editTitle" : "ag.newTitle"), t("ag.newSay")),
    fields,
    el("p", "ag-hint", t("ag.newHint", (extensions?.mine ?? []).slice(0, 3).map((h) => h.name).join(", "))),
    ...(formError ? [el("p", "ask-error", formError)] : []),
    buttons,
  ];
}

async function saveGuide(kit: Kit): Promise<void> {
  if (!form) return;
  const guide: Guide = { ...form, name: fieldText(FORM_NAME).trim(), instructions: fieldText(FORM_TEXT).trim() };
  try {
    guides = await api.guidesSave(guide);
  } catch (failure) {
    // "invalid": no name, or no room; else Ferlo's file could not be read, and it stays as it was.
    formError = failure === "invalid" ? t("ag.notSaved") : fromRust(String(failure));
    kit.redraw();
    return;
  }
  formError = null;
  form = null;
  dropField(FORM_NAME);
  dropField(FORM_TEXT);
  go(`guide ${guide.id}`, kit);
}

async function removeGuide(guide: Guide, kit: Kit): Promise<void> {
  const before = guides;
  try {
    guides = await api.guidesRemove(guide.id);
  } catch (failure) {
    kit.toast(fromRust(String(failure)));
    return;
  }
  go(null, kit);
  // Its conversations stay with its agent; Undo keeps it again as it was.
  kit.toast(t("ag.removed", guide.name), () => {
    guides = before;
    void api.guidesSave(guide).then((list) => {
      guides = list;
      kit.redraw();
    }).catch(() => { /* Gone: made again from New guide. */ });
  });
}

function reviewerPage(kit: Kit): HTMLElement[] {
  const view = requestsView();
  const reviewer = view?.reviewer;
  const on = reviewer?.on === true;
  const state = keepFocus(button(`ag-chip${on ? " on" : ""}`, t(on ? "ag.on" : "ag.off"), () => {
    void api.requestsReviewerOn(!on).catch(() => { /* Unchanged: the switch shows it. */ });
  }), "ag reviewer on");
  state.setAttribute("aria-pressed", String(on));
  const adjust = keepFocus(button("btn-neutral", t("ag.adjust"), () => kit.settings("reviewer")), "ag reviewer adjust");
  const out: HTMLElement[] = [back(kit), head(el("span", "ag-rule-icon", "✓"), t("ag.reviewer"), t("ag.reviewerSay"), state), el("p", "ag-hint", t("reviewer.note"))];
  const looks = el("div", "ag-chips");
  for (const look of reviewer?.looks ?? []) looks.append(el("span", "ag-chip on", t(`reviewer.look.${look}`)));
  out.push(el("div", "tab-section", t("reviewer.looks")), looks);
  const reviewed = (view?.records ?? []).filter((r): r is RequestRecord & { review: NonNullable<RequestRecord["review"]> } => r.review !== null && r.review.state !== "running").slice(0, 5);
  out.push(el("div", "tab-section", t("ag.lastReviews")));
  if (reviewed.length === 0) out.push(el("p", "ag-hint", t("ag.noReviews")));
  for (const record of reviewed) {
    const found = record.review.points.length;
    const row = keepFocus(button("rev-row ag-review", "", () => {
      const session = record.session ?? chatOf(record.id)?.session;
      if (session) kit.chat(record.agent, session);
    }), `ag review ${record.id}`);
    const mark = record.review.state === "failed" ? "✗" : found > 0 ? "!" : "✓";
    row.append(el("b", `ag-mark ag-mark--${mark === "✓" ? "ok" : "warn"}`, mark), el("span", "rev-title", record.folder.split(/[\\/]/).filter(Boolean).at(-1) ?? ""), el("span", "rev-sub", [record.prompt.slice(0, 60), found > 0 ? t("ag.points", found) : record.review.state === "failed" ? t("ag.reviewFailed") : t("ag.nothingFound")].join(" · ")));
    out.push(row);
  }
  out.push(adjust);
  return out;
}
