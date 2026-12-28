/**
 * The Jira bot (#309): you ask, it reads Jira and Confluence with your own
 * account and answers. A change waits on a card, here or on the closed
 * island grown into it, with exactly what would go to Jira; the conversation
 * is Rust's (`src-tauri/src/jira.rs`), only what you are looking at lives here.
 */

import { button, copy, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type IslandPrefs, type JiraAsked, type JiraChange, type JiraItem, type JiraLine, type JiraPast, type ModelInfo, type RequestsView, type SecNote, type Attached } from "../../shared/ipc";
import { icon } from "../../shared/ui/kit";
import { lightUp, notePresses, settled } from "../cards/cards";
import { waited } from "../github/reviews";
import { attached, attachedNode, attaches, attachReady, attachSent, withFiles } from "../attach/attach";
import { keepFocus } from "../history/history";
import { agentIcon } from "../notch";
import { docAsk, openDoc } from "./doc";
import { guideNodes, homeStrip, type JiraGuide, leaksAnswer } from "./home";
import { botFrame, botKid, type CritterState } from "../critter/critter";
import { face } from "./face";
import { dropField, fieldText, fillField, textField } from "../notices/field";
import { chatList } from "../talk/chats";
import { nowHere } from "../tasks/store";
import { tooLong } from "./long";
import { plain } from "./plain";
import { changeTitle, errorWords, fieldName, madeLine, stepLines } from "./words";

export interface JiraActions {
  redraw: () => void;
  /** Its section, open. */
  go: () => void;
  /** A note at the bottom, with an undo. */
  toast: (say: string, back?: () => void) => void;
}

const FIELD = "jira";
export const MAX_ASK = 4_000;
const MAX_COMMENT = 8_000;

let items: JiraItem[] = [];
/** The model picked, kept in the preferences (23/12): an id of Claude Code's menu, or "sonnet" as it comes. */
let model = "sonnet";
/** Whether it changed. */
export function setJiraModel({ jira_model }: Pick<IslandPrefs, "jira_model">): boolean {
  const other = jira_model !== model;
  model = jira_model;
  return other;
}
let menu = false;
let sending = false;
/** Why the last question, or your answer to its card, did not go. */
let error: string | null = null;
/** The comments you changed on the card that waits, and whether they are being changed. */
const edits = new Map<number, string>();
let editing = false;
/** "Edit" just pressed: the keys go to the comment, its card in view. */
let editNow = false;
/** The card put away to its line, by its question's id. */
let folded = 0;
/** The last answer you saw. */
let seen = 0;
/** What just ended, for its balloon: until when, once it was drawn (#313). */
let told: { id: number; until: number | null } | null = null;
const TOLD_MS = 12_000;
let wantKeys = false;
/** The message of yours being rewritten, by its id; `fixNow`, just opened: the keys go to it. */
let fixing: number | null = null;
let fixNow = false;
/** A new question stays at the top as its answer grows, until you scroll. */
let follow = false;
/** The start (21/12): asked for with "‹ Início do JiraBot", or no conversation yet. */
let home = false;
let guide: JiraGuide = "convs";
/** "tem credencial exposta no Jira?" asked here: answered with no AI, after the question with this id (null: before all). */
let leaksAsked: (number | null)[] = [];

const last = (): JiraItem | null => items.at(-1) ?? null;
const open = (item: JiraItem): boolean => item.state === "reading" || item.state === "asking" || item.state === "changing";
const editKey = (item: JiraItem, at: number): string => `jira ${item.id} ${at}`;
const fixKey = (id: number): string => `jira fix ${id}`;

/** Whether the Atlassian connector answered, as the last question that ended here said (27/12); `null`, none did since Ferlo started. Not read from the conversation shown: it may be an old one. */
let linked: boolean | null = null;
export const jiraLinked = (): boolean | null => linked;

/** What Rust says of the conversation; how the question ended, when it just did. */
export function setJira(view: JiraItem[]): "done" | "failed" | null {
  const before = last();
  items = view;
  if (before?.state === "asking" && jiraAsking()?.id !== before.id) {
    before.changes.forEach((_, at) => dropField(editKey(before, at)));
    edits.clear();
    editing = false;
    error = null;
  }
  const now = last();
  if (fixing !== null && !items.some((item) => item.id === fixing)) stopFixing();
  if (told && now?.id !== told.id) told = null;
  if (!before || now?.id !== before.id || !open(before) || (now.state !== "done" && now.state !== "failed")) return null;
  told = { id: now.id, until: null };
  if (now.state === "done") linked = true;
  else if (now.error === "not-connected") linked = false;
  return now.state;
}

function stopFixing(): void {
  if (fixing !== null) dropField(fixKey(fixing));
  fixing = null;
}

/** One of its conversation, by its id: the talk line's answers once newer ones came (23/12). */
export const jiraItem = (id: number): JiraItem | null => items.find((item) => item.id === id) ?? null;
/** Its changes wait for you. */
export const jiraAsking = (): JiraItem | null => (last()?.state === "asking" ? last() : null);
/** The same, its card not put away. */
export const jiraUp = (): JiraItem | null => (jiraAsking()?.id === folded ? null : jiraAsking());
/** A change that waits, or an answer not seen yet. */
export function jiraWaits(): JiraItem | null {
  const item = last();
  if (!item || item.state === "asking") return item;
  return (item.state === "done" || item.state === "failed") && item.id > seen ? item : null;
}

/** At work now: reading, or making the changes you allowed. */
export const jiraBusy = (): JiraItem | null => (last()?.state === "reading" || last()?.state === "changing" ? last() : null);

/** What its balloon says: for its seconds, and while the pointer is on it (`looking`). */
export function jiraSays(looking: boolean): JiraItem | null {
  const item = last();
  if (!told || !item || item.id <= seen || (told.until !== null && Date.now() >= told.until && !looking)) told = null;
  return told && item;
}

/** The balloon is drawn: how long it still has, and whether it is new to the eye. */
export function jiraTelling(): { left: number; fresh: boolean } {
  const fresh = told?.until === null;
  if (told && fresh) told.until = Date.now() + TOLD_MS;
  return { left: Math.max(0, (told?.until ?? 0) - Date.now()), fresh };
}

/** Put away, or told by the open island: its line stays until you see the answer; `id`, only if it tells that question (the talk line's own, 23/12). */
export function jiraTold(id?: number): void {
  if (id === undefined || told?.id === id) told = null;
}

export function foldJira(): void {
  folded = jiraAsking()?.id ?? 0;
}

export function sawJira(): void {
  const item = last();
  // Not one still on its way: its answer is yet to be seen.
  if (item && !open(item)) seen = item.id;
}

/** Its page opened (22/12): Claude Code starts ahead, so the next question does not wait for it. */
export function warmJira(): void {
  void api.jiraWarm(model).catch(() => { /* It starts with the question, then. */ });
}

/** A conversation is in sight in its section, not its start. */
export const jiraTalking = (): boolean => !home && items.length + leaksAsked.length > 0;

/** Its section opened by your click: the keys go to the question. */
export function jiraOpened(): void {
  wantKeys = !editNow;
  // Else the section's button, which had them, takes them back.
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  menu = false;
}

export const jiraCardId = (item: JiraItem): string => `jira ${item.id}`;
/** What its line says: the same, nothing to draw again. */
export const jiraKey = (item: JiraItem): string => `${jiraCardId(item)} ${item.state}`;

/** Its face among who answers in Agents' box: its name with the pointer on it, its section on a click. */
export function jiraPuck(go: () => void): HTMLButtonElement {
  const node = button("ask-puck ask-bot", "", go);
  node.dataset.who = "jira";
  node.append(face(20, jiraBusy() ? "thinks" : undefined));
  node.setAttribute("aria-label", t("tabs.jira"));
  return node;
}

/** A change that waits, or an answer that came, as a line: the pill's, the peek's and Home's. */
export function jiraLine(item: JiraItem): HTMLElement[] {
  const sign = el("span", "say-sign");
  sign.append(face(18));
  const words = el("span", "say-text");
  const asks = item.state === "asking";
  words.append(
    el("b", undefined, t(asks ? "jira.asks" : item.state === "failed" ? "jira.could" : "jira.answered")),
    el("small", undefined, asks ? item.changes.map(changeTitle).join(" · ") : item.ask),
  );
  return [sign, words];
}

/** A card or page of yours beside it (20/12); any other page of yours, in the browser. */
function link(url: string, text: string, className = "jira-link"): HTMLButtonElement {
  const node = button(className, text, () => void openDoc(url));
  node.title = url;
  return node;
}

/** What it wrote: lines of text, its links only to your sites (Rust's check, again on the click). Also the talk line's (23/12). */
export function lines(all: JiraLine[]): HTMLElement[] {
  const out: HTMLElement[] = [];
  for (const line of all) {
    const node = el(line.item ? "li" : "p");
    for (const piece of line.pieces) {
      const made = piece.url ? link(piece.url, piece.text) : el(piece.code ? "code" : piece.strong ? "b" : "span", undefined, piece.text);
      if (piece.url && piece.strong) made.classList.add("jira-strong");
      node.append(made);
    }
    const list = out.at(-1);
    if (!line.item) out.push(node);
    else if (list instanceof HTMLUListElement) list.append(node);
    else {
      const made = el("ul");
      made.append(node);
      out.push(made);
    }
  }
  return out;
}

/** "✓", a ring that turns, or "✗", and what it is about. */
export function did(all: { text: string; ok: boolean | null }[]): HTMLElement[] {
  if (all.length === 0) return [];
  const list = el("div", "jira-did");
  for (const { text, ok } of all) {
    const row = el("span", ok === false ? "no" : undefined);
    row.append(ok === null ? el("i", "hist-spin") : el("i", undefined, ok ? "✓" : "✗"), el("span", undefined, text));
    list.append(row);
  }
  return [list];
}

/** One change, whole: which card, and what would go there. */
function changeNode(item: JiraItem, change: JiraChange, at: number, named: boolean, pages: boolean): HTMLElement {
  const node = el("div", `jira-change${change.destructive ? " jira-change--danger" : ""}${change.kind === "other" ? " jira-change--other" : ""}`);
  const head = el("div", "jira-change-head");
  head.append(el("b", undefined, `${item.changes.length > 1 ? `${at + 1} · ` : ""}${changeTitle(change)}`));
  if (change.site) head.append(el("small", undefined, change.site));
  if (pages && change.url) head.append(link(change.url, "↗"));
  if (change.title && !named) head.append(el("span", undefined, change.title));
  node.append(head);
  if (change.destructive) node.append(el("p", "jira-danger", t("jira.cannotUndo")));
  for (const row of change.rows) {
    const line = el("div", "jira-row");
    if (row.name) line.append(el("small", undefined, fieldName(row.name)));
    if (row.before !== null) line.append(el("span", "jira-was", row.before || t("jira.empty")), el("i", undefined, "→"));
    line.append(el("span", "jira-will", row.after || t("jira.empty")));
    node.append(line);
  }
  if (change.text === null) return node;
  if (change.kind === "comment" && editing) {
    const text = textField(editKey(item, at), {
      placeholder: "",
      label: t("jira.comment"),
      max: MAX_COMMENT,
      value: edits.get(at) ?? change.text,
      onInput: () => undefined,
      onSubmit: () => undefined,
      onEscape: () => text.blur(),
    }, editNow && item.changes.findIndex((one) => one.kind === "comment") === at);
    if (text instanceof HTMLTextAreaElement) text.rows = Math.min(14, Math.max(3, text.value.split("\n").length + Math.floor(text.value.length / 80)));
    node.append(text);
  } else node.append(el("div", "jira-text", edits.get(at) ?? change.text));
  return node;
}

/** Your answer: the comments go as you left them. */
function answer(item: JiraItem, allow: boolean, actions: JiraActions): void {
  error = null;
  void api.jiraAnswer(item.id, allow, allow ? item.changes.map((_, at) => edits.get(at) ?? null) : []).catch(() => {
    // Late, its own view says so; else a comment it cannot take.
    if (jiraAsking()?.id !== item.id) return;
    error = "invalid";
    actions.redraw();
  });
}

/** The comments as you wrote them; one left empty is as it was. */
function keepEdits(item: JiraItem): void {
  item.changes.forEach((change, at) => {
    if (change.kind !== "comment") return;
    const text = fieldText(editKey(item, at)).trim();
    if (text && text !== change.text) edits.set(at, text);
    else edits.delete(at);
    dropField(editKey(item, at));
  });
  editing = false;
}

/** "Can I make these changes?": all of them at once; `fold`, on the closed island. */
export function jiraCard(item: JiraItem, actions: JiraActions, fold?: () => void): HTMLElement {
  const id = jiraCardId(item);
  // The look and the timing of an agent's permission: a click made for something else never allows it.
  const danger = item.changes.some((change) => change.destructive);
  const card = el("div", danger ? "card approval permission jira-card jira-card--danger" : "card approval permission jira-card");
  card.setAttribute("role", "group");
  card.setAttribute("aria-label", t("jira.can", item.changes.length));
  notePresses(card, id);
  lightUp(card, id);
  const head = el("div", "card-head");
  head.append(face(20), el("span", "title", t("jira.can", item.changes.length)));
  if (fold) {
    const away = button("task-x", "–", fold);
    away.title = t("tasks.fold");
    away.setAttribute("aria-label", t("tasks.fold"));
    head.append(away);
  }
  // Folded while you wrote: what you wrote is what it shows, and what goes.
  if (fold && editing && !editNow) keepEdits(item);
  const long = fold !== undefined && tooLong(item.changes.map((change, at) => ({ ...change, text: edits.get(at) ?? change.text })));
  const urls = [...new Set(item.changes.flatMap((change) => change.url ?? []))];
  const changes = el("div", "jira-changes");
  item.changes.forEach((change, at) => changes.append(changeNode(item, change, at, item.changes[at - 1]?.title === change.title, urls.length > 1)));
  if (long) changes.classList.add("jira-changes--cut");
  card.append(head, changes, el("p", "jira-note", t("jira.asYou")));
  if (error && !fold) card.append(el("div", "ask-error", t("jira.err.comment")));
  const acts = el("div", "actions");
  const [page] = urls;
  if (page && urls.length === 1) acts.append(link(page, `${t("jira.openCard")} ↗`, "btn-neutral card-always"));
  acts.append(button("btn-neutral card-deny", t("jira.no"), settled(id, () => answer(item, false, actions))));
  if (long) acts.append(button("btn-neutral", `${t("jira.seeAll")} ›`, actions.go));
  else if (editing && !fold) {
    acts.append(button("btn-neutral", t("jira.edited"), () => {
      keepEdits(item);
      actions.redraw();
    }));
  } else {
    if (item.changes.some((change) => change.kind === "comment")) {
      acts.append(button("btn-neutral", t("jira.edit"), () => {
        editing = true;
        editNow = true;
        if (fold) actions.go();
        else actions.redraw();
      }));
    }
    acts.append(button(danger ? "btn-allow jira-allow--danger" : "btn-allow", t(danger ? "jira.allowLoss" : "jira.allow"), settled(id, () => answer(item, true, actions))));
  }
  card.append(acts);
  return card;
}

const COPY = "M5.5 5.5V3.7a1.2 1.2 0 0 1 1.2-1.2h5.6a1.2 1.2 0 0 1 1.2 1.2v5.6a1.2 1.2 0 0 1-1.2 1.2h-1.8M3.7 5.5h5.6a1.2 1.2 0 0 1 1.2 1.2v5.6a1.2 1.2 0 0 1-1.2 1.2H3.7a1.2 1.2 0 0 1-1.2-1.2V6.7a1.2 1.2 0 0 1 1.2-1.2z";
const PENCIL = "M10.6 3.1l2.3 2.3M3 13l.6-2.9 7.3-7.3a1.1 1.1 0 0 1 1.6 0l.7.7a1.1 1.1 0 0 1 0 1.6l-7.3 7.3z";

/** A small icon under a message, in sight with the pointer on it. */
function tool(path: string, label: string, key: string, onClick: (node: HTMLButtonElement) => void): HTMLButtonElement {
  const node: HTMLButtonElement = keepFocus(button("jira-tool", "", () => onClick(node)), key);
  node.append(icon(path, "jira-tool-icon"));
  node.title = label;
  node.setAttribute("aria-label", label);
  return node;
}

function copyTool(key: string, text: () => string): HTMLButtonElement {
  return tool(COPY, t("req.review.copy"), key, (node) => {
    void copy(text()).then((went) => {
      const said = t(went ? "suggest.copied" : "suggest.copyFailed");
      node.textContent = went ? "✓" : "✗";
      node.title = said;
      node.setAttribute("aria-label", said);
      window.setTimeout(() => node.replaceWith(copyTool(key, text)), 1500);
    });
  });
}

/** What you asked; being rewritten, its field in its place. */
function yours(item: JiraItem, actions: JiraActions): HTMLElement {
  const now = last();
  const busy = sending || (now !== null && open(now));
  const tools = el("div", "jira-tools");
  if (fixing !== item.id) {
    tools.append(copyTool(`jira copy ${item.id}`, () => item.ask));
    // One at a time: another would drop what you are writing.
    if (!busy && fixing === null) {
      tools.append(tool(PENCIL, t("jira.edit"), `jira fix ${item.id}`, () => {
        fixing = item.id;
        fixNow = true;
        actions.redraw();
      }));
    }
    const node = el("div", "jira-mine");
    node.append(...attachedNode(item.files), el("div", "hist-you jira-you", item.ask), tools);
    return node;
  }
  const away = (): void => {
    stopFixing();
    actions.redraw();
  };
  const go = (): void => void send(fieldText(fixKey(item.id)), actions, item.id, null, item.files);
  const text = textField(fixKey(item.id), {
    placeholder: "",
    label: t("jira.edit"),
    max: MAX_ASK,
    value: item.ask,
    onInput: () => undefined,
    onSubmit: go,
    onEscape: away,
    enterSends: true,
  }, fixNow);
  fixNow = false;
  // On its way: what you would add now would be lost.
  text.readOnly = sending;
  if (text instanceof HTMLTextAreaElement) text.rows = Math.min(10, Math.max(2, text.value.split("\n").length + Math.floor(text.value.length / 70)));
  const again = button("btn-allow", t("suggest.send"), go);
  again.disabled = busy;
  tools.append(button("btn-neutral", t("common.cancel"), away), again);
  const node = el("div", "jira-mine jira-mine--fix");
  node.append(text, tools);
  return node;
}

/** Its answer, copied: the balloon's. */
export function jiraCopy(item: JiraItem): HTMLButtonElement {
  return copyTool(`jira copy answer ${item.id}`, () => plain([...item.answer, ...item.after]));
}

/** The same question again. */
export const jiraRetry = (item: JiraItem, actions: JiraActions): void => void send(item.ask, actions, null, null, item.files);

/** A question from under its guide in Agents (19/12): what it took, once it went; with one still open, or not sent, the line keeps it. It starts a conversation of its own (21/12): the one on screen is put away, as "+" does; `on`, the talk line's conversation (23/12), it goes on that one while it is the one on screen (Rust checks). */
export async function askJira(text: string, actions: JiraActions, on = 0, files: Attached[] = []): Promise<JiraAsked | null> {
  const asked = await send(text, actions, null, on, files);
  // A new conversation: the one on screen was put away.
  if (asked && asked.conv === asked.id) {
    leaksAsked = [];
    readPast();
  }
  return asked;
}

/** A question, what it did for it and what it said. */
function itemNode(item: JiraItem, actions: JiraActions): HTMLElement {
  const node = el("div", "jira-item");
  const said = el("div", "jira-said");
  const steps = stepLines(item.steps);
  // Between two steps, and before the first: it thinks.
  if (item.state === "reading" && item.answer.length === 0 && steps.every((step) => step.ok !== null)) steps.push({ text: t("jira.thinking"), ok: null });
  said.append(...did(steps), ...lines(item.answer));
  if (item.state === "asking") said.append(jiraCard(item, actions));
  // Refused, they were never sent: nothing to say of each.
  else if (item.state === "changing" || item.state === "done" || item.state === "failed") said.append(...did(item.changes.map((change) => madeLine(change, item.state))));
  said.append(...lines(item.after));
  if (item.state === "refused") said.append(el("p", undefined, t(item.error === "late" ? "jira.late" : "jira.refused")));
  if (item.state === "stopped") said.append(el("p", "jira-note", t("jira.stopped")));
  if (item.state === "failed") {
    said.append(el("div", "ask-error", errorWords(item.error ?? "")));
    if (item === last() && item.changes.length === 0) said.append(keepFocus(button("btn-neutral jira-again", t("jira.again"), () => void send(item.ask, actions, null, null, item.files)), "jira again"));
  }
  if (!open(item) && item.answer.length + item.after.length > 0) {
    const tools = el("div", "jira-tools");
    tools.append(jiraCopy(item));
    said.append(tools);
  }
  const bot = el("div", "jira-bot");
  bot.append(face(24, item.state === "reading" || item.state === "changing" ? "thinks" : undefined), said);
  node.append(yours(item, actions), bot);
  return node;
}

/** Questions to try, the start's first ones on it. */
const TRIES = ["jira.try.stuck", "jira.try.page", "jira.try.docs", "jira.try.leaks"] as const;

/** A question to try, asked at once; the credentials one is answered here, with no AI. */
function chip(example: (typeof TRIES)[number], actions: JiraActions): HTMLButtonElement {
  return button("jira-chip", t(example), () => {
    if (example !== "jira.try.leaks") {
      void send(t(example), actions);
      return;
    }
    home = false;
    follow = true;
    leaksAsked.push(last()?.id ?? null);
    actions.redraw();
  });
}

/** The answer to the credentials question: what passed through here, never a value. */
function leaksNode(actions: JiraActions): HTMLElement {
  const node = el("div", "jira-item");
  const mine = el("div", "jira-mine");
  mine.append(el("div", "hist-you jira-you", t("jira.try.leaks")));
  const said = el("div", "jira-said");
  said.append(...leaksAnswer(() => showJiraHome("alerts", actions)));
  const bot = el("div", "jira-bot");
  bot.append(face(24), said);
  node.append(mine, bot);
  return node;
}

/** The start, on a guide: from its tiles, the credentials answer, or another place of the island ("ferlo:jira-view"). */
export function showJiraHome(on: JiraGuide, actions: JiraActions): void {
  home = true;
  guide = on;
  actions.go();
  actions.redraw();
}

/** The start: the bot with its line and chips, the strip and a guide. */
function homeNodes(view: RequestsView | null, actions: JiraActions): HTMLElement[] {
  const now = last();
  const card = el("div", "jira-botcard");
  const words = el("p", "jira-hi");
  words.append(el("b", undefined, t("jira.hello")), el("span", undefined, t("jira.what")));
  const chips = el("div", "jira-chips jira-chips--ctx");
  const first = items[0];
  if (first) {
    chips.append(button("jira-chip on", t("jira.home.continue", first.ask), () => {
      home = false;
      follow = true;
      actions.redraw();
    }));
  }
  chips.append(...TRIES.slice(0, first ? 1 : 2).map((example) => chip(example, actions)));
  const side = el("div", "jira-botcard-words");
  side.append(words, composer(view, actions, true), chips);
  card.append(face(50, now?.state === "reading" ? "thinks" : undefined), side);
  const pick = (on: JiraGuide): void => {
    guide = on;
    actions.redraw();
  };
  return [headNode(actions, false), card, ...homeStrip(guide, pick), ...guideNodes(guide, actions.redraw, () => convsNode(actions))];
}

/** Its conversations (23/12), the one on screen first: each opened, starred or deleted, with Desfazer. */
function convsNode(actions: JiraActions): HTMLElement {
  if (!pastRead) readPast();
  const [first] = items;
  const now = last();
  const busy = now !== null && open(now);
  const all = [...(first ? [{ id: first.id, ask: first.ask, at_ms: Date.now(), star: shownStar }] : []), ...past];
  if (all.length === 0) return el("p", "jira-note", t("chats.none"));
  const show = (): void => {
    home = false;
    follow = true;
    actions.redraw();
  };
  return chatList("jira", all.map((one) => {
    const on = one.id === first?.id;
    return {
      ...one,
      title: one.ask,
      on,
      // One at a time: the one on screen still runs, and may be opened.
      stuck: busy && !on ? t("jira.err.busy") : undefined,
      open: () => {
        if (on) show();
        else void api.jiraReopen(one.id).then(() => {
          readPast();
          show();
        }, () => undefined);
      },
      setStar: (star) => void api.jiraStar(one.id, star).then(readPast),
      remove: () => void api.jiraDelete(one.id).then(() => {
        readPast();
        actions.toast(t("talk.chats.deleted"), () => void api.jiraUndelete().then(readPast));
      }, (why: unknown) => actions.toast(errorWords(String(why)))),
    };
  }));
}

let redraw = (): void => undefined;

/** `insteadOf`: the question it rewrites, which Rust takes out of the conversation unless Jira changed since; `on`, see `askJira`. */
async function send(text: string, actions: JiraActions, insteadOf: number | null = null, on: number | null = null, files: Attached[] = []): Promise<JiraAsked | null> {
  const now = last();
  if (sending || !text.trim() || (now && open(now))) return null;
  sending = true;
  error = null;
  menu = false;
  actions.redraw();
  let asked: JiraAsked | null = null;
  try {
    asked = await api.jiraAsk(text, model, nowHere().slice(0, 10), insteadOf, on, files);
    attachSent(FIELD, files);
    follow = true;
    home = false;
    if (insteadOf !== null) stopFixing();
    else if (fieldText(FIELD).trim() === text.trim()) fillField(FIELD, "", 0);
  } catch (why) {
    error = String(why);
  }
  sending = false;
  actions.redraw();
  return asked;
}

/** Claude Code's models, without "as it comes": here that is Sonnet. */
function modelsOf(view: RequestsView | null): { all: ModelInfo[]; chosen: ModelInfo | undefined } {
  const all = (view?.agents.find((agent) => agent.id === "claude-code")?.models ?? []).filter((one) => one.id !== "");
  return { all, chosen: all.find((one) => one.id === model) ?? all.find((one) => one.id.includes(model)) };
}

/** Its menu not read yet, or without it: its own name. */
const modelName = (): string => (model === "haiku" || model === "sonnet" || model === "opus" ? t(`ai.model.${model}`) : model);

function modelPick(view: RequestsView | null, actions: JiraActions): { pick: HTMLElement; list: HTMLElement | null } {
  const { all: models, chosen } = modelsOf(view);
  const pick = keepFocus(button(`ask-pick${models.length > 0 ? " ask-opt" : " ask-fixed"}${menu ? " on" : ""}`, "", () => {
    if (models.length === 0) return;
    menu = !menu;
    actions.redraw();
  }), "jira model");
  pick.append(agentIcon("claude-code"), el("b", undefined, chosen?.name || modelName()));
  pick.setAttribute("aria-expanded", String(menu));
  pick.title = t("jira.model");
  if (!menu || models.length === 0) return { pick, list: null };
  const list = el("div", "ask-menu");
  list.append(el("div", "ask-menu-title", t("jira.model")));
  for (const one of models) {
    const on = one === chosen;
    const row = keepFocus(button(`ask-item ask-rich${on ? " on" : ""}`, "", () => {
      model = one.id;
      void api.aiSetJiraModel(one.id).catch(() => { /* It stands until Ferlo closes. */ });
      menu = false;
      wantKeys = true;
      warmJira();
      actions.redraw();
    }), `jira model ${one.id}`);
    const text = el("span", "ask-rich-text");
    text.append(el("b", undefined, one.name), el("small", undefined, one.about));
    row.append(text, el("span", "ask-check", on ? "✓" : ""));
    row.setAttribute("aria-pressed", String(on));
    list.append(row);
  }
  return { pick, list };
}

/** Where you ask: ↵ sends, ■ stops it while it reads. `inline`: in the start's bot card, not at the bottom. */
function composer(view: RequestsView | null, actions: JiraActions, inline = false): HTMLElement {
  const node = el("div", inline ? "jira-compose jira-compose--card" : "jira-compose");
  const now = last();
  const go = (): void => {
    if (attachReady(FIELD, go)) void send(withFiles(FIELD, fieldText(FIELD)), actions, null, null, attached(FIELD));
  };
  const text = textField(FIELD, {
    placeholder: t("jira.placeholder"),
    label: t("jira.placeholder"),
    max: MAX_ASK,
    onSubmit: go,
    onEscape: () => text.blur(),
    onInput: () => {
      if (text instanceof HTMLTextAreaElement) text.rows = Math.min(6, Math.max(1, text.value.split("\n").length));
    },
    enterSends: true,
  }, wantKeys);
  wantKeys = false;
  if (text instanceof HTMLTextAreaElement) text.rows = Math.min(6, Math.max(1, text.value.split("\n").length));
  const { pick, list } = modelPick(view, actions);
  const reading = now?.state === "reading";
  const act = keepFocus(button("ask-send", reading ? "■" : "↑", () => (reading ? void api.jiraStop(now.id) : go())), "jira send");
  act.title = t(reading ? "jira.stop" : "ask.send");
  act.setAttribute("aria-label", act.title);
  act.disabled = sending || (now !== null && open(now) && !reading);
  const box = el("div", "jira-field");
  const files = attaches(text, FIELD);
  box.append(files.plus, text, pick, act);
  if (list) node.append(list);
  // The card or page beside: asked about at once.
  const about = docAsk();
  if (about && !sending && !(now && open(now))) {
    const chips = el("div", "jira-chips jira-chips--ctx");
    chips.append(button("jira-chip", about.chip, () => void send(about.ask, actions)));
    node.append(chips);
  }
  if (error && now?.state !== "asking") node.append(el("div", "ask-error", errorWords(error)));
  node.append(...files.strip, box);
  if (!inline) node.append(el("span", "jira-hint", now?.state === "asking" ? t("jira.first") : t("jira.hint")));
  return node;
}

/** The section: its name, the conversation, and where you ask. */
export function jiraItems(view: RequestsView | null, actions: JiraActions): HTMLElement[] {
  redraw = actions.redraw;
  if (home || (items.length === 0 && leaksAsked.length === 0)) return homeNodes(view, actions);
  const thread = el("div", "jira-thread");
  thread.setAttribute("role", "log");
  const answers = (after: number | null): HTMLElement[] => leaksAsked.filter((at) => at === after).map(() => leaksNode(actions));
  thread.append(...answers(null), ...items.flatMap((item) => [itemNode(item, actions), ...answers(item.id)]));
  return [headNode(actions, true), thread, composer(view, actions)];
}

/** Its name and lock; in the conversation, "‹ Início do JiraBot" and "+". */
function headNode(actions: JiraActions, talking: boolean): HTMLElement {
  const head = el("div", "jira-head");
  const words = el("div");
  words.append(el("h2", undefined, t("tabs.jira")), el("p", undefined, t("side.about.jira")));
  const now = last();
  const lock = el("span", "jira-lock", `🔒 ${t("jira.lock")}`);
  lock.title = t("jira.lockAbout");
  if (talking) {
    head.append(keepFocus(button("hist-link jira-home", t("jira.home.back"), () => {
      home = true;
      actions.redraw();
    }), "jira home"));
  }
  head.append(face(34, now?.state === "reading" ? "thinks" : undefined), words, lock);
  if (talking && !(now && open(now))) {
    const fresh = keepFocus(button("btn-neutral jira-new", "+", () => {
      error = null;
      wantKeys = true;
      leaksAsked = [];
      void api.jiraClear().then(readPast);
    }), "jira new");
    fresh.title = t("jira.new");
    fresh.setAttribute("aria-label", t("jira.new"));
    head.append(fresh);
  }
  return head;
}

/** Called once the open island drew it: a new question at the top, its answer under it. */
export function jiraDrawn(main: Element | null): void {
  if (editNow) {
    editNow = false;
    main?.querySelector(".jira-card")?.scrollIntoView({ block: "nearest" });
    return;
  }
  const item = main?.querySelector(".jira-item:last-child");
  if (!follow || !item) return;
  item.scrollIntoView({ block: "start" });
  const now = last();
  follow = now !== null && open(now);
  // Yours from your first scroll on.
  main?.addEventListener("wheel", () => { follow = false; }, { once: true, passive: true });
}

/** The conversations "+" put away (21/12), the newest first: read again when they change. */
let past: JiraPast[] = [];
/** Whether the one on screen is starred. */
let shownStar = false;
let pastRead = false;
/** Read again when next drawn. */
export const jiraPastChanged = (): void => {
  pastRead = false;
};
function readPast(): void {
  pastRead = true;
  void api.jiraPast().then((all) => {
    past = all.past;
    shownStar = all.star;
    redraw();
  }, () => undefined);
}

/** The protection's notes for its "Segurança" line, read again when its page opens after a while. */
let notes: SecNote[] = [];
let notesAt = 0;
const NOTES_AGAIN_MS = 10_000;
const SHIELD = "M8 2l5 1.8v3.9c0 3.1-2.1 5.2-5 6.3-2.9-1.1-5-3.2-5-6.3V3.8zM5.8 8l1.6 1.6 2.9-3.1";

function sayOf(state: JiraItem["state"]): string {
  switch (state) {
    case "reading":
    case "changing": return t("jira.kid.reading");
    case "asking": return t("jira.kid.asking");
    case "failed": return t("jira.kid.failed");
    case "stopped": return t("jira.kid.stopped");
    default: return t("jira.kid.done");
  }
}

/** How a conversation's filhote looks (P:4757). */
const kidLook = (state: JiraItem["state"]): CritterState => ({ reading: "read", changing: "edit", asking: "wait", failed: "fail", stopped: "old", done: "done", refused: "done" } as const)[state];

/** A conversation as a card: its filhote, its first question and how it stands. */
function kidCard(title: string, state: JiraItem["state"], say: string, variant: number, go: () => void): HTMLButtonElement {
  const node = button("jira-kid", "", go);
  const top = el("span", "jira-kid-top");
  const busy = state === "reading" || state === "changing";
  top.append(botKid("jira", kidLook(state), 40, variant), el("span", "jira-kid-title", title));
  const tone = busy ? "live" : state === "asking" ? "wait" : state === "failed" ? "fail" : state === "stopped" ? "stop" : "done";
  const sign = { live: "••• ", wait: "! ", fail: "✗ ", stop: "■ ", done: "✓ " }[tone];
  node.append(top, el("span", `jira-kid-say jira-kid-say--${tone}`, `${sign}${say}`));
  node.dataset.variant = String(variant);
  return node;
}

/** Past ones as cards; the others are in its "Conversas". */
const MAX_CARDS = 6;

/** Its conversations as cards: the one on screen opens its section, one put away comes back to it. */
export function jiraCards(go: () => void): HTMLElement[] {
  if (!pastRead) readPast();
  const now = last();
  const busy = now !== null && open(now);
  const first = items[0];
  const cards: HTMLElement[] = first && now ? [kidCard(first.ask, now.state, sayOf(now.state), 1, go)] : [];
  past.slice(0, MAX_CARDS).forEach((one, at) => {
    const card = kidCard(one.ask, one.state, t("jira.kid.ago", sayOf(one.state), waited(new Date(one.at_ms).toISOString())), cards.length + 1, () => {
      void api.jiraReopen(one.id).then(() => {
        readPast();
        go();
      }, () => undefined);
    });
    // One at a time: the one on screen still runs.
    card.disabled = busy;
    if (busy) card.title = t("jira.err.busy");
    card.dataset.past = String(at);
    cards.push(card);
  });
  return cards;
}

function securityLine(open: () => void): HTMLElement | null {
  if (Date.now() - notesAt > NOTES_AGAIN_MS) {
    notesAt = Date.now();
    void api.protectionNotes().then((all) => {
      notes = all.notes;
      redraw();
    }, () => undefined);
  }
  // The Base holds for everyone.
  const mine = notes.filter((note) => note.id === "base" || note.applies.includes("todos") || note.applies.includes("jira"));
  if (mine.length === 0) return null;
  const node = el("div", "jira-sec");
  node.append(icon(SHIELD, "jira-sec-icon"), el("span", undefined, t("ag.jiraSec")));
  mine.forEach((note, at) => {
    if (at > 0) node.append(el("span", undefined, "+"));
    node.append(keepFocus(button("hist-link jira-sec-note", note.name, open), `jira sec ${note.id}`));
  });
  return node;
}

/** The JiraBot's page in Agents (21/12): its conversations as cards, where to start another, and who protects it. */
export function jiraBotPage(talk: HTMLElement, go: () => void, security: () => void, view: RequestsView | null, again: () => void): HTMLElement[] {
  // What it reads (the conversations put away, the protection's notes) is drawn once it comes, not at some later redraw: the page jumped (23/12).
  redraw = again;
  const cards = jiraCards(go);
  const head = el("div", "jira-page-head");
  const words = el("div");
  words.append(el("b", undefined, t("tabs.jira")), el("span", undefined, t("ag.jiraSay", cards.length, modelsOf(view).chosen?.name || modelName())));
  const now = last();
  const look = now ? kidLook(now.state) : "idle";
  head.append(botFrame(face(48, jiraBusy() ? "thinks" : undefined), look === "done" || look === "old" ? "idle" : look, 48), words);
  const box = el("div", "jira-page-talk");
  box.append(talk, el("span", "jira-hint", t("ag.jiraTalk")));
  const grid = el("div", "jira-kids");
  grid.append(...cards);
  const foot = el("p", "ag-hint", `${t("ag.jiraHint")} `);
  foot.append(keepFocus(button("hist-link", t("ag.openJira"), go), "ag jira open"));
  const line = securityLine(security);
  return [head, box, ...(line ? [line] : []), cards.length > 0 ? grid : el("p", "ag-hint", t("ag.jiraNone")), foot];
}
