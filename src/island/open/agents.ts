import { button, el } from "../../shared/dom";
import { api, type PendingApproval, type SessionView } from "../../shared/ipc";
import { t } from "../../shared/i18n";
import { askBox, askHolds, asking as askOpen } from "../box/ask";
import { isTaken, type Kit } from "../agents/agents";
import { agentWords, approvalCard, questionCard, savedNote, stateLabel } from "../cards/cards";
import { agentColor, agentIcon, agentKnown, agentName, byUrgency, sessionKey } from "../notch";
import { botFrame, critter, type CritterState, critterState, guideKind } from "../critter/critter";
import { noticeBox } from "../notices/boxes";
import { askJira, MAX_ASK as MAX_JIRA_ASK, jiraBusy, jiraPuck, jiraWaits } from "../jira/jira";
import { face } from "../jira/face";
import { botRow } from "../jira/live";
import { historyItems, historyOpen, historyShown, keepFocus } from "../history/history";
import { agentsList, talkBox } from "../agents/page";
import { allItems, agentsView, type Live, openWaiting, viewSwitch } from "../history/list";
import { dropField, fieldText, textField } from "../notices/field";
import { settingsAt } from "../settings/settings";
import { pendingRecords, pendingRow, requestsView } from "../conversations/conversations";
import { notesBotOn } from "../notes/notes";
import { isle, unseen, requestNotices } from "../state";
import { toneOf } from "../mode";
import { boxActions, jiraActions } from "../actions";
import { render } from "../draw";
import { cardFirst, justSession, acknowledgeSession, showBox, goToJira, pick, openConversation, openOn } from "../go";
import { isLit, toast } from "../toast";
import { chatName, chatNumber } from "../closed/floats";
import { sessionLabel } from "../closed/small";
import { sessionFolders, talking } from "../talk/ferlo";

/** The cards as they came, the one a line led to first. */
export const cardsInOrder = (): PendingApproval[] => [...isle.snapshot.approvals].sort((a, b) => Number(b.request_id === cardFirst) - Number(a.request_id === cardFirst));

/** One card at a time; the ones after it wait in view below. "Rule saved" stays a moment on top (#256). */
export function cardsInView(): HTMLElement[] {
  const note = savedNote();
  const top = note ? [note] : [];
  const [first, ...rest] = cardsInOrder();
  if (!first) return top;
  const asker = isle.snapshot.sessions.find((s) => s.key.agent === first.session.agent && s.key.session_id === first.session.session_id);
  const card = first.questions.length > 0 ? questionCard(first, render) : approvalCard(first, isle.mascot, render, asker ? chatName(asker) : "");
  return rest.length === 0 ? [...top, card] : [...top, card, nextUp(rest)];
}

function nextUp(rest: PendingApproval[]): HTMLElement {
  const node = el("div", "next-up");
  for (const approval of rest.slice(0, 3)) {
    const row = el("div", "next-row");
    row.append(agentIcon(approval.session.agent));
    // The agents without a glyph of their own share one: here its name tells them apart.
    if (!agentKnown(approval.session.agent)) row.append(el("span", "next-name", approval.session.agent));
    row.append(el("span", "next-text", approval.questions.length > 0 ? t("island.asks") : t("island.wants", approval.tool_name, approval.detail)));
    node.append(row);
  }
  if (rest.length > 3) node.append(el("div", "next-row next-more", t("island.more", rest.length - 3)));
  return node;
}

/** Each conversation on the board, by its id, as Now and a conversation open draw it. */
export const liveNow = (): Map<string, Live> => new Map(isle.snapshot.sessions.map((s) => [s.key.session_id, { tone: toneOf(s), label: stateLabel(s.state), session: s, doing: agentWords(s).doing, face: () => sessionCritter(s, chatNumber(s), undefined, 33) }]));

/** Agents: the box to start a conversation (#263), over the ones at work now or every conversation on this computer (#262); a conversation open in place of both (21/12). */
export function agentItems(count: number, inChat: HTMLElement[]): HTMLElement[] {
  const just = justSession();
  // A message from the box with no conversation yet, at the top of either list until it has one.
  const pending = pendingRecords().map((record) => {
    const row = pendingRow(record, stopRequest);
    if (record.id === isle.justSent) row.classList.add("agent-just");
    return row;
  });
  const live = liveNow();
  // A conversation opened: its history, in place of the list ("‹ Agentes" goes back).
  openWaiting(render, askOpen());
  if (historyOpen()) {
    const items = historyItems(live, dismissReview, render);
    // After what it said, before your reply.
    items.splice(Math.min(2, items.length), 0, ...inChat);
    return items;
  }
  const kit = agentsKit();
  if (agentsView() === "all") return [...boxHeld(), talkBox(kit, null), viewSwitch(count, render), ...pending, ...allItems(live, render, just)];
  const top = [...boxHeld(), talkBox(kit, null), viewSwitch(count, render), ...pending];
  // Failed, and its conversation is over: it has no row, only what it had to say.
  const here = new Set(isle.snapshot.sessions.map(sessionKey));
  top.push(...[...unseen.values()].filter((n) => n.tone === "red" && !here.has(n.key)).map((n) => noticeBox(n, boxActions, isLit(n.key))));
  // What waits for you, then each guide's conversations, three each (21/12); the rules last.
  return [...top, ...agentsList(kit)];
}

/** The card of the conversation open (20/12): in the conversation, when the first card is its. */
export function chatCards(): HTMLElement[] {
  const open = historyShown();
  const [first] = cardsInOrder();
  // A session is its agent and its id together: another agent's may have the same id.
  const agent = first?.session.agent === "claude-code" ? "claude" : first?.session.agent;
  return open && agent === open.agent && first?.session.session_id === open.id ? cardsInView() : [];
}

/** What Agents' box and pages draw with (20/12). */
export function agentsKit(): Kit {
  const bot = jiraBusy();
  return {
    sessions: byUrgency(isle.snapshot.sessions.filter((s) => !isTaken(s)), toneOf),
    face: (session, i, size) => sessionCritter(session, i, undefined, size),
    tone: toneOf,
    // Its words change in place (#316): the click takes the session as it is then.
    seen: (session) => acknowledgeSession(isle.snapshot.sessions.find((s) => sessionKey(s) === sessionKey(session)) ?? session),
    folders: sessionFolders(),
    box: showBox,
    jira: {
      face: (size) => botFrame(face(size, bot ? "thinks" : undefined), jiraLook(), size, seedOf("jira")),
      talk: () => guideLine("jira", t("talk.ask", t("tabs.jira")), t("talk.label", t("tabs.jira")), MAX_JIRA_ASK, () => void talkToJira()),
      now: () => (bot ? botRow(bot, goToJira) : null),
      open: goToJira,
      runs: bot ? 1 : 0,
      waits: jiraWaits()?.state === "asking" ? 1 : 0,
    },
    notes: notesBotOn() ? () => pick("notes") : null,
    look: lookOf,
    chat: openConversation,
    settings: (page) => void settingsAt(page),
    toast,
    redraw: render,
    show: () => openOn("agents"),
  };
}

/** A guide's line: one field, kept through redraws, and its ↵. */
function guideLine(id: string, placeholder: string, label: string, max: number, go: () => void): HTMLElement {
  const node = el("div", "peek-talk guide-talk");
  const field = textField(`talk ${id}`, {
    placeholder,
    label,
    max,
    line: true,
    onInput: () => undefined,
    onSubmit: go,
    onEscape: () => {
      if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    },
  });
  const send = keepFocus(button("btn btn-neutral peek-send", "↵", go), `guide send ${id}`);
  send.title = t("ask.send");
  send.setAttribute("aria-label", t("ask.send"));
  send.disabled = talking;
  node.append(field, send);
  return node;
}

/** The JiraBot's line: the question goes, and its answer shows in the JiraBot; not sent (one still open, an error there), the line keeps it. */
async function talkToJira(): Promise<void> {
  const text = fieldText("talk jira").trim();
  if (!text) return;
  goToJira();
  const went = (await askJira(text, jiraActions)) !== null;
  if (went && fieldText("talk jira").trim() === text) dropField("talk jira");
  render();
}

/** The same number for the same name: the critters do not blink together. */
export function seedOf(name: string): number {
  let hash = 7;
  for (const char of name) hash = (hash * 31 + (char.codePointAt(0) ?? 0)) >>> 0;
  return hash;
}

/** What a conversation's critter shows: done or failed only until you saw it (P:1540). */
export const lookOf = (session: SessionView): CritterState => critterState(session, toneOf(session) === "gray");

/** The JiraBot as its face shows it: at work, asking you, or how it ended until you saw it. */
function jiraLook(): CritterState {
  const busy = jiraBusy();
  if (busy) return busy.state === "changing" ? "edit" : "read";
  const waits = jiraWaits();
  return waits?.state === "asking" ? "wait" : waits?.state === "done" ? "done" : waits?.state === "failed" ? "fail" : "idle";
}

/** A conversation's critter, the `chat`-th of its guide, named for a screen reader as the tag was. */
export function sessionCritter(session: SessionView, chat: number, color = agentColor(session.key.agent), size: 11 | 22 | 33 = 22): HTMLElement {
  const node = critter(guideKind(session.key.agent), lookOf(session), color, size, chat, seedOf(session.key.session_id));
  const label = `${agentName(session.key.agent)} · ${sessionLabel(session)}`;
  node.removeAttribute("aria-hidden");
  node.setAttribute("role", "img");
  node.setAttribute("aria-label", label);
  node.title = label;
  node.dataset.chat = String(chat);
  return node;
}

/** The box, with the folders the agents at work are in to pick from. */
function box(): HTMLElement {
  return askBox(requestsView(), sessionFolders(), [jiraPuck(goToJira)]);
}
/** Agents' box only while it holds something (19/12): each guide has its own line. */
const boxHeld = (): HTMLElement[] => (askHolds() ? [box()] : []);

/** Stop on a request: one waiting leaves the queue; one running ends. */
function stopRequest(id: string): void {
  void api.requestsStop(id).catch(() => { /* It ends on its own, or with Ferlo. */ });
}

/** A reviewer's points set aside: its notice goes too. */
function dismissReview(id: string): void {
  requestNotices.delete(`request-review:${id}`);
  void api.requestsDismissReview(id).catch(() => { /* It stays: a later click tries again. */ });
}
