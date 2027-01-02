/**
 * Agents' list (21/12, as the prototype draws it): one box to start a
 * conversation with who answers, the folder, the model and its effort; what
 * waits for you, each with Responder; then one group per guide, a line per
 * conversation (three, and "mostrar mais"); the Segurança and Revisor lines.
 * Every line opens its conversation. View state only.
 */

import { button, el, shape } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type Attached, type ConversationListed, type RequestAgent, type SessionView } from "../../shared/ipc";
import { askChoice, askNow, heldNode, heldOver, hold, MAX_PROMPT, pickedSay, state as picks, talkChips, talkPicked, trusting } from "../box/ask";
import { emptied, putIn, typedIn } from "../box/typed";
import { requestsView } from "../conversations/conversations";
import { type CritterState, guideState } from "../critter/critter";
import { waited } from "../github/reviews";
import { attached, attachError, attaches, attachFits, attachPut, attachReady, attachSent, withFiles } from "../attach/attach";
import { keepFocus } from "../history/history";
import { listedOf } from "../history/list";
import { agentName, sessionKey } from "../notch";
import { dropField, fieldText, fillField, putField, textField } from "../notices/field";
import { openBotChat } from "../notes/notes";
import { securityCount, shieldGlyph } from "../security/security";
import { guideIcon, guideIds, guideLead, guideOf, type Kit, myGuides, openPage } from "./agents";

/** The field of the box over the lists. */
export const ANY = "talk any";
/** Lines shown per guide before "mostrar mais". */
const SHOWN = 3;

/** Who the list's box talks to, once picked: a guide's id. */
let who: string | null = null;
/** The guides showing all their conversations. */
const more = new Set<string>();
let talking = false;

export const waits = (s: SessionView): boolean => s.state === "waiting_approval" || s.state === "waiting_input";
export const runs = (s: SessionView): boolean => s.state === "working" || s.state === "thinking";

/** The guides you can start a conversation with from Ferlo: the agents found, and yours. */
function talkable(): { id: string; name: string }[] {
  const found = (requestsView()?.agents ?? []).filter((a) => a.path !== null).map((a) => ({ id: a.id, name: agentName(a.id) }));
  return [...found, ...myGuides().map((g) => ({ id: g.id, name: g.name }))];
}

/** A guide's agent: one of yours runs on its base. */
const agentOf = (id: string): RequestAgent => myGuides().find((g) => g.id === id)?.base ?? (id === "codex" ? "codex" : "claude-code");
const nameOf = (id: string): string => myGuides().find((g) => g.id === id)?.name ?? agentName(id);

/** Who the box over the lists talks to: the one picked, else the last that answered. */
const whoNow = (folders: string[]): string => (who && talkable().some((g) => g.id === who) ? who : askChoice(requestsView(), folders).who);

/**
 * A message that did not go from elsewhere (Ferlo's chat, a notice) waits in
 * the box over the lists, above what you wrote there, with why. False when
 * they do not fit together, or what is there is for another agent or folder:
 * the box stays as it was and says so.
 */
export function waitInBox(message: { agent: RequestAgent; prompt: string; typed: string; files: Attached[]; folder?: string; why?: string }): boolean {
  const { agent, prompt, files } = message;
  const had = fieldText(ANY);
  // Already there (a second click): left as it is.
  const kept = had.includes(prompt) ? had : had.trim() ? `${prompt}\n\n${had}` : prompt;
  const other = (had.trim() !== "" || attached(ANY).length > 0) && (whoNow([]) !== agent || (message.folder ?? picks.folder) !== picks.folder);
  if (other || kept.length > MAX_PROMPT || !attachFits(ANY, files)) {
    hold(ANY, agent, "box-full");
    return false;
  }
  who = agent;
  if (message.folder) picks.folder = message.folder;
  putField(ANY, kept);
  putIn(ANY, prompt, message.typed);
  attachPut(ANY, files);
  if (message.why) hold(ANY, agent, message.why);
  return true;
}

/** The box to start a conversation (19/12): on the lists with who answers (`fixed` null), on a guide's page with that guide. */
export function talkBox(kit: Kit, fixed: string | null): HTMLElement {
  const view = requestsView();
  const id = fixed ?? whoNow(kit.folders);
  const name = nameOf(id);
  const key = fixed ? `talk ${fixed}` : ANY;
  const node = el("div", "ag-talk");
  const go = (): void => void send(kit, key, fixed);
  const field = textField(key, {
    placeholder: t("talk.placeholder", name),
    label: t("talk.label", name),
    max: MAX_PROMPT,
    enterSends: true,
    onInput: () => {
      if (heldOver(key)) kit.redraw();
    },
    onSubmit: go,
    onEscape: () => field.blur(),
  });
  if (field instanceof HTMLTextAreaElement) field.rows = 1;
  field.readOnly = talking || trusting(key);
  const box = el("div", "ag-talk-field");
  const files = attaches(field, key, (path) => {
    fillField(key, `${fieldText(key).trimEnd()} ${path}`.trim(), MAX_PROMPT);
    putIn(key, path);
  });
  box.append(files.plus, field);
  const whoChip = fixed ? null : { name, menu: () => whoMenu() };
  const row = el("div", "ag-talk-row");
  row.append(talkChips(view, kit.folders, agentOf(id), whoChip, myGuides().find((g) => g.id === id)), el("span", "ag-talk-hint", t("ag.talkHint")));
  node.append(...files.strip, box, ...heldNode(key, go, kit.redraw), row);
  return node;
}

function whoMenu(): HTMLElement {
  const menu = el("div", "ask-menu");
  const now = who ?? askChoice(requestsView(), []).who;
  for (const guide of talkable()) {
    const item = button(`ask-item${guide.id === now ? " on" : ""}`, guide.name, () => {
      who = guide.id;
      talkPicked();
    });
    item.setAttribute("aria-pressed", String(guide.id === now));
    menu.append(item);
  }
  return menu;
}

/** What you wrote goes to the guide, in the folder and with the model picked; the conversation opens at once (main's hook). Not sent, it stays, with why under it. */
async function send(kit: Kit, key: string, fixed: string | null): Promise<void> {
  const words = fieldText(key).trim();
  const prompt = withFiles(key, words);
  if (!prompt || talking || !attachReady(key, () => void send(kit, key, fixed))) return;
  const id = fixed ?? whoNow(kit.folders);
  const files = attached(key);
  talking = true;
  kit.redraw();
  const mine = myGuides().find((g) => g.id === id);
  // One of yours: its name and instructions open the message (20/12).
  const went = await askNow(key, mine ? `${guideLead(mine)}${prompt}` : prompt, requestsView(), kit.folders, agentOf(id), files, typedIn(key, words)).finally(() => {
    talking = false;
  });
  // What you wrote meanwhile stays for the next one.
  if (went) {
    attachSent(key, files);
    if (fieldText(key).trim() === words) {
      dropField(key);
      emptied(key);
    }
  }
  kit.redraw();
}

/** The list under the box and the switch: what waits for you, each guide's conversations, the rules. */
export function agentsList(kit: Kit): HTMLElement[] {
  const sessions = kit.sessions;
  const out: HTMLElement[] = [];
  const waiting = sessions.filter(waits);
  if (waiting.length > 0) {
    out.push(el("div", "ag-sec ag-sec--wait", t("ag.waitingN", waiting.length)));
    waiting.forEach((s, i) => out.push(convRow(s, i, kit, true)));
  }
  drawnShape = shapeOf(kit);
  for (const id of guideIds(sessions)) {
    const mine = sessions.filter((s) => guideOf(s) === id && !waits(s));
    out.push(groupHead(id, kit));
    const open = more.has(id);
    mine.slice(0, open ? undefined : SHOWN).forEach((s, i) => out.push(convRow(s, i, kit, false)));
    if (mine.length === 0) out.push(el("p", "ag-none", t("ag.noneNow")));
    if (mine.length > SHOWN) {
      out.push(keepFocus(button("hist-link ag-more", open ? t("ag.showLess") : t("ag.showMore", mine.length - SHOWN), () => {
        if (open) more.delete(id);
        else more.add(id);
        kit.redraw();
      }), `ag more ${id}`));
    }
  }
  const notes = securityCount();
  out.push(ruleLine(kit, "security", shieldGlyph(), t("ag.security"), notes === null ? t("ag.secSayNone") : t("ag.secSay", notes)));
  out.push(ruleLine(kit, "reviewer", reviewerGlyph(), t("ag.reviewer"), t("ag.revSay")));
  return out;
}

/** What the list shows but each line's time and critter: the same, a step only changes those in place (#316, decision 62). */
let drawnShape: string | null = null;

function shapeOf(kit: Kit): string {
  const sessions = kit.sessions;
  const parts = sessions.filter(waits).map((s) => `w ${rowOf(s, kit).join(" ")}`);
  for (const id of guideIds(sessions)) {
    const mine = sessions.filter((s) => guideOf(s) === id && !waits(s));
    // Not its face's look: a step changes that face in place (draw.ts).
    parts.push(`g ${id} ${more.has(id)}`, ...mine.slice(0, more.has(id) ? undefined : SHOWN).map((s) => rowOf(s, kit).join(" ")));
  }
  return parts.join("\n");
}

/** A step of an agent: the times and the critters change where they are, or false when more changed. */
export function listInPlace(kit: Kit, root: ParentNode): boolean {
  if (drawnShape === null || shapeOf(kit) !== drawnShape) return false;
  for (const row of root.querySelectorAll<HTMLElement>(".ag-conv[data-session]")) {
    const s = kit.sessions.find((one) => sessionKey(one) === row.dataset.session);
    const face = row.firstElementChild;
    if (!s || !face) return false;
    const time = row.querySelector<HTMLElement>(".ag-time");
    const ago = waited(new Date(s.last_event_ms).toISOString());
    if (time && time.textContent !== ago) time.textContent = ago;
    const fresh = kit.face(s, Number(row.dataset.i));
    if (fresh.className !== face.className) face.replaceWith(fresh);
    else {
      // Read then Grep: the same look, another step to say.
      face.setAttribute("title", fresh.title);
      face.setAttribute("aria-label", fresh.getAttribute("aria-label") ?? fresh.title);
    }
  }
  return true;
}

const guideLook = (id: string, kit: Kit): CritterState => guideState(kit.sessions.filter((s) => guideOf(s) === id).map(kit.look));

/** A line's words: its folder, its title (and helpers at work), where it began, and whether its reply is unread. */
function rowOf(s: SessionView, kit: Kit): [string, string, string, string, string] {
  const listed = listedOf(s.key.agent, s.key.session_id, kit.redraw);
  const folder = s.cwd?.split(/[\\/]/).filter(Boolean).at(-1) ?? agentName(s.key.agent);
  const busy = runs(s) ? s.helpers.filter((h) => h.finished_ms === null).length : 0;
  const title = titleOf(s, listed);
  return [sessionKey(s), folder, busy > 0 ? `${title} · ${t("convs.helpers", busy)}` : title, whereOf(listed) ?? "", String(kit.tone(s) === "green")];
}

/** A guide's head: its face, its name, its model and effort; a click opens its page. */
function groupHead(id: string, kit: Kit): HTMLElement {
  const mine = myGuides().find((g) => g.id === id);
  const head = keepFocus(button("ag-group", "", () => {
    openPage(`guide ${id}`);
    kit.redraw();
  }), `ag group ${id}`);
  const talks = mine?.base ?? (id === "claude-code" || id === "codex" ? id : null);
  const say = talks ? pickedSay(requestsView(), talks) : "";
  head.append(guideIcon(id, guideLook(id, kit), 22), el("b", undefined, nameOf(id)), el("span", "ag-why", say), el("span", "ag-end", t("ag.pageLink")));
  return head;
}

/** "Cursor", "terminal": where a conversation began, when not in Ferlo. */
export function whereOf(listed: ConversationListed | undefined): string | null {
  switch (listed?.origin) {
    case "vscode": return t("ag.where.vscode");
    case "app": return t(listed.agent === "codex" ? "ag.where.codexApp" : "ag.where.app");
    case "terminal": return t("ag.where.terminal");
    default: return null;
  }
}

/** A conversation's title: as its agent named it, else what you asked first. */
export const titleOf = (s: SessionView, listed: ConversationListed | undefined): string => listed?.title || s.prompt || agentName(s.key.agent);

/** One line per conversation: its critter, folder, title, where it began, and its time or Responder. */
function convRow(s: SessionView, i: number, kit: Kit, wait: boolean): HTMLElement {
  const [key, folder, why, where, unread] = rowOf(s, kit);
  const row = keepFocus(button(`ag-conv${unread === "true" ? " unread" : ""}`, "", () => openSession(s, kit)), `ag conv ${key}`);
  row.dataset.session = key;
  row.dataset.i = String(i);
  const title = titleOf(s, listedOf(s.key.agent, s.key.session_id, kit.redraw));
  row.append(kit.face(s, i), el("b", undefined, folder), el("span", "ag-why", why));
  if (where) {
    const chip = el("span", "ag-where", where);
    chip.title = t("ag.whereHint");
    row.append(chip);
  }
  row.append(wait ? el("span", "ag-answer", t("ag.answer")) : el("span", "ag-time", waited(new Date(s.last_event_ms).toISOString())));
  row.title = `${folder} · ${title}`;
  return row;
}

/** A conversation clicked: seen, and its chat opens (Claude Code's and the Codex's have one). */
export function openSession(s: SessionView, kit: Kit): void {
  kit.seen(s);
  if (s.key.agent === "claude-code" || s.key.agent === "codex") kit.chat(s.key.agent, s.key.session_id);
}

function ruleLine(kit: Kit, page: "security" | "reviewer", glyph: SVGElement, name: string, say: string): HTMLElement {
  const line = keepFocus(button("ag-rule", "", () => {
    openPage(page);
    kit.redraw();
  }), `ag rule ${page}`);
  line.append(glyph, el("b", undefined, name), el("span", "ag-why", say), el("span", "ag-end", "›"));
  return line;
}

/** The Revisor's mark: a magnifier with a check, as in the prototype. */
export function reviewerGlyph(): SVGElement {
  return shape("svg", { class: "ag-glyph", width: 16, height: 16, viewBox: "0 0 16 16", "aria-hidden": "true" },
    shape("path", { d: "M7 2.8a4.2 4.2 0 1 0 0 8.4a4.2 4.2 0 0 0 0-8.4zM10.1 10.1l3.4 3.4M5.2 7l1.3 1.3 2.4-2.6" }));
}

/** The ObsidianBot's box (21/12): the question goes to it, and its conversation is in Notas. */
export function botTalk(kit: Kit): HTMLElement {
  const key = "talk obsidian";
  const node = el("div", "ag-talk");
  const go = (): void => void askObsidian(kit, key);
  const field = textField(key, { placeholder: t("ag.askBot"), label: t("ag.askBot"), max: 4_000, line: true, onInput: () => undefined, onSubmit: go, onEscape: () => field.blur() });
  field.readOnly = talking;
  const box = el("div", "ag-talk-field");
  const files = attaches(field, key);
  box.append(files.plus, field);
  const row = el("div", "ag-talk-row");
  row.append(el("span", "ag-talk-hint", t("ag.botHint")));
  node.append(...files.strip, box, row);
  if (botError) node.append(el("p", "ask-error", botError));
  return node;
}

let botError: string | null = null;

async function askObsidian(kit: Kit, key: string): Promise<void> {
  const text = withFiles(key, fieldText(key));
  if (!text || talking || !attachReady(key, () => void askObsidian(kit, key))) return;
  const files = attached(key);
  talking = true;
  botError = null;
  kit.redraw();
  try {
    const conv = await api.obsbotAsk(text, null, "", null, files);
    attachSent(key, files);
    dropField(key);
    // Its answer shows in Notas' bot chat, on this conversation.
    openBotChat(conv);
    kit.notes?.();
  } catch (why) {
    botError = String(why) === "busy" ? t("obsbot.err.busy") : attachError(String(why)) ?? t("obsbot.err.invalid");
  } finally {
    talking = false;
    kit.redraw();
  }
}
