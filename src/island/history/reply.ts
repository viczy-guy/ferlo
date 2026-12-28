/**
 * The reply under the history of a conversation the island started (#263):
 * it goes on right there, in the conversation's own folder, with the box's
 * model and mode (picked here too, remembered for both); one message at a
 * time: one written while it answers waits its turn (20/12), until Ferlo
 * closes. One begun elsewhere (Cursor, the Claude app, a terminal) goes on
 * from here too (21/12): the same conversation, once it stopped there; a
 * message written while it runs there waits for it to stop.
 */

import { attached, attaches, attachReady, attachSent, withFiles } from "../attach/attach";
import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type ConversationListed, type Guide, type RequestAgent, type RequestChat, type RequestsView, type SessionView, type Attached } from "../../shared/ipc";
import { choicesFor, errorText, type Menu, replyOptions, reviewerBadge, shortFolder, useMode } from "../box/ask";
import { guideOn } from "../agents/agents";
import { chatOf, chatRecords, failureText, fixText, requestsView, reviewBlock } from "../conversations/conversations";
import { emptied, putIn, typedIn, wroteIt } from "../box/typed";
import { pullGoing } from "../code/pr";
import { dropField, fieldText, fillField, textField } from "../notices/field";

/** As the box's (`MAX_PROMPT_CHARS` in cortex-core). */
const MAX_PROMPT = 20_000;

/** The menu open in a reply, while its history is. */
let menu: { key: string; open: Menu } | null = null;
/** Why a reply's last send failed, by its conversation. */
const errors = new Map<string, string>();
/** The replies on their way. */
const sending = new Set<string>();
/** A menu's pick: the keys go back to the field. */
let refocus = false;
/** Messages in line in one conversation, at most; and in all of them: what waits is kept in memory. */
const MAX_QUEUED = 5;
const MAX_QUEUED_ALL = 20;
/** A message in line: it goes with the model, mode, effort and Ultracode picked when it was written, never ones picked since. */
interface Queued {
  prompt: string;
  /** What of it you wrote yourself. */
  typed: string;
  files: Attached[];
  choices: ReturnType<typeof choicesFor>;
}
/** Written while it answered: each goes, in turn, once it is done. By the reply's key. */
const queues = new Map<string, { chat: string; session: string; waiting: Queued[] }>();
/** "@" open in a reply: your helpers, and the files of its folder that fit what you typed. */
let mention: { key: string; files: string[] | null } | null = null;
/** Your helpers' names, for "@" (21/12): read once, when it first opens. */
let helpers: string[] | null = null;
/** A folder to trust before the message goes, by the reply's key: asked here, as the box asks. */
let trust: { key: string; folder: string; trusting: boolean } | null = null;
/** One begun elsewhere, its first message from here sent: its request, by "agent id", until the log names its conversation. */
const begun = new Map<string, string>();
/** Written while one begun elsewhere runs there: each goes once it stopped, by the reply's key. */
const outside = new Map<string, { agent: RequestAgent; id: string; folder: string; waiting: Queued[]; triedAt: number; stuck: boolean }>();
/** A try refused because it still ran: the next comes after this long. */
const RETRY_MS = 5_000;
/** The hooks' sessions as last heard: a try again later looks at them. */
let lastSessions: readonly SessionView[] = [];
/** A word over the section's foot: the model picked goes from the next message. */
let tell: (say: string) => void = () => undefined;
export function setReplyToast(toast: (say: string) => void): void {
  tell = toast;
}

/** The island's own conversation this one is, while its log keeps it: by its session. */
export function islandChat(conversation: ConversationListed): RequestChat | undefined {
  const agent = conversation.agent === "claude" ? "claude-code" : "codex";
  const record = requestsView()?.records.find((r) => r.agent === agent && r.session === conversation.id);
  if (record) return chatOf(record.id);
  // Begun elsewhere, and its first message from here waits to start: it is the island's from then.
  const sent = begun.get(`${conversation.agent} ${conversation.id}`);
  return sent ? chatOf(sent) : undefined;
}

const keyOf = (chat: RequestChat): string => `reply ${chat.id}`;

/** The history closed: a menu open in its reply goes with it. */
export function replyClosed(): void {
  menu = null;
  mention = null;
  trust = null;
}

/** Esc in a history: a menu open in its reply closes first. */
export function replyEscape(): boolean {
  if (!menu && !mention && !trust) return false;
  menu = null;
  mention = null;
  trust = null;
  return true;
}

/** Stopped: what waited for it does not go. */
function stop(chat: RequestChat, id: string): void {
  queues.delete(keyOf(chat));
  void api.requestsStop(id).catch(() => { /* It ends on its own, or with Ferlo. */ });
}

/** A conversation done answering: the first message waiting for it goes (`went` reads its history again). */
export function replyQueuesGo(went: (agent: ConversationListed["agent"], session: string) => void, redraw: () => void): void {
  for (const [key, queue] of queues) {
    const chat = chatOf(queue.chat);
    // Gone from the island's log (the view just came): nothing would send them.
    if (!chat) {
      queues.delete(key);
      continue;
    }
    // The conversation's own session: the one it had when the message was written, if it has none yet.
    const session = chat.session ?? queue.session;
    if (chat.busy || sending.has(key) || pullGoing(chat.agent, session)) continue;
    const [next, ...rest] = queue.waiting;
    if (next === undefined) continue;
    if (rest.length === 0) queues.delete(key);
    else queue.waiting = rest;
    void start(chat.agent, chat.folder, key, session, next).then((sent) => {
      if (!sent.startsWith("req ")) {
        // Not sent: it waits at the head again, with why.
        const back = queues.get(key);
        if (back) back.waiting.unshift(next);
        else queues.set(key, { ...queue, waiting: [next] });
        errors.set(key, sent.startsWith("untrusted:") ? "invalid" : sent);
      } else went(chat.agent === "claude-code" ? "claude" : "codex", session);
      redraw();
    });
  }
}

/**
 * What the island knows of its messages (why the last one failed, what the
 * reviewer found), and the reply. `busy`: it still answers, here or
 * elsewhere (a terminal going on with it); `keep`: a button keeps the keys
 * across redraws; `sent`: it went, and the history reads again.
 */
export function replyItems(chat: RequestChat, conversation: ConversationListed, busy: boolean, keep: (node: HTMLElement, key: string) => HTMLElement, dismiss: (id: string) => void, sent: () => void, redraw: () => void): HTMLElement[] {
  const view = requestsView();
  const key = keyOf(chat);
  // Said while it answered: once it is done, Enter sends.
  if (!busy && errors.get(key) === "chat-busy") errors.delete(key);
  const out: HTMLElement[] = [];
  const records = chatRecords(chat);
  const latest = records.at(-1);
  if (latest?.state === "failed") out.push(el("div", "req-error", failureText(latest)));
  // The reviewer on the last message, and on an earlier one whose points still wait (it reads after a message ends: the next may be out already).
  for (const record of records) {
    const review = record.review;
    if (record !== latest && !(review?.state === "done" && review.points.length > 0)) continue;
    const block = reviewBlock(record, {
      fix: (reviewed) => {
        fillReply(chat, fixText(reviewed));
        redraw();
      },
      dismiss,
    });
    if (block) out.push(block);
  }

  const go = (): void => void send(view, chat, conversation.id, busy, sent, redraw);
  const node = composer({ key, agent: chat.agent, folder: chat.folder, id: chat.id }, conversation, {
    busy,
    placeholder: busy ? t("convs.replyAfter") : t("convs.replyTo", shortFolder(chat.folder)),
    stop: latest && (latest.state === "waiting" || latest.state === "running") ? () => stop(chat, latest.id) : undefined,
    queued: (queues.get(key)?.waiting ?? []).map((q) => q.prompt),
    after: t("convs.queuedAfter"),
    unqueue: (i) => {
      const queue = queues.get(key);
      queue?.waiting.splice(i, 1);
      if (queue?.waiting.length === 0) queues.delete(key);
    },
    guide: guideOn(chat),
  }, keep, go, redraw);
  // The reviewer on, and nobody to run it: said here (what it is, in its button's own words, 25/12).
  if (chat.agent === "claude-code" && view?.reviewer.on && !view.agents.some((a) => a.id === "claude-code" && a.path !== null)) node.prepend(reviewerBadge(view));
  out.push(node);
  return out;
}

interface Where {
  /** The reply's field and what it keys. */
  key: string;
  agent: RequestAgent;
  folder: string;
  /** For the keys' places. */
  id: string;
}

interface Say {
  busy: boolean;
  placeholder: string;
  /** Under it: where else it goes on. */
  hint?: HTMLElement;
  /** One of the island's at work: "■" where "↑" is, until you write. */
  stop?: (() => void) | undefined;
  /** What waits to go. */
  queued: string[];
  /** "depois desta resposta", "quando ele parar no Cursor". */
  after: string;
  unqueue: (i: number) => void;
  /** Over the field: that it runs elsewhere now. */
  top?: HTMLElement;
  /** One of your agents: its own model, only reading. */
  guide?: Guide | undefined;
}

/** What you write, and under it, by name (25/12): a file, a helper, the mode, the model, the reviewer, ↑ (■ while it works); over it what waits, the folder to trust, why the last one did not go. */
function composer(where: Where, conversation: ConversationListed, say: Say, keep: (node: HTMLElement, key: string) => HTMLElement, go: () => void, redraw: () => void): HTMLElement {
  const view = requestsView();
  const { key, agent, folder } = where;
  const node = el("div", "hist-reply");
  node.dataset.who = agent;
  if (say.top) node.append(say.top);
  say.queued.forEach((waiting, i) => {
    const line = el("div", "hist-queue", `⏳ ${t("ag.queued", waiting.length > 60 ? `${waiting.slice(0, 60)}…` : waiting, say.after)} `);
    line.append(keep(button("hist-link", t("ag.unqueue"), () => {
      say.unqueue(i);
      redraw();
    }), `reply unqueue ${i}`));
    node.append(line);
  });
  const text = textField(key, {
    placeholder: say.placeholder,
    label: t("convs.replyLabel", conversation.title || t("convs.untitled")),
    max: MAX_PROMPT,
    onInput: () => {
      if (!errors.delete(key)) return;
      redraw();
    },
    onSubmit: go,
    // The keys go back where they were; what you wrote stays.
    onEscape: () => text.blur(),
    enterSends: true,
  }, refocus);
  refocus = false;
  if (text instanceof HTMLTextAreaElement) text.rows = 1;
  // On its way, what you write would stay and go again with the next Enter.
  text.readOnly = sending.has(key);
  const field = el("div", "ask-field hist-field");
  // A file (23/12), what an agent opens itself as its path (20/12); "@": a helper of yours, or a file of its folder.
  const files = attaches(text, key, (path) => addWords(key, path));
  files.plus.append(` ${t("att.word")}`);
  const at = keep(button(`ask-pick${mention?.key === key ? " on" : ""}`, `@ ${t(agent === "claude-code" ? "ag.helperWord" : "ag.fileWord")}`, () => {
    mention = mention?.key === key ? null : { key, files: null };
    if (mention) {
      void findFiles(folder, key, redraw);
      if (agent === "claude-code" && helpers === null) void readHelpers(redraw);
    }
    redraw();
  }), `reply at ${where.id}`);
  at.title = t(agent === "claude-code" ? "ag.mentionHelper" : "ag.mention");
  at.setAttribute("aria-label", at.title);
  at.setAttribute("aria-expanded", String(mention?.key === key));
  const enter = button("hist-send", "↑", go);
  enter.title = t("ask.send");
  enter.setAttribute("aria-label", t(say.busy ? "ag.sendAfter" : "ask.send"));
  enter.disabled = sending.has(key);
  const model = choicesFor(view, agent).model;
  const setMenu = (next: Menu | null, picked?: true): void => {
    menu = next ? { key, open: next } : null;
    if (picked) refocus = true;
    const now = choicesFor(requestsView(), agent).model;
    if (picked && now !== model) tell(t("ag.modelNext", now || t("ask.modelDefault")));
    else redraw();
  };
  const open = menu?.key === key ? menu.open : null;
  // Opened from the keys, a menu leaves them on its button.
  node.append(...files.strip);
  const options = replyOptions(view, agent, folder, open, setMenu, say.guide);
  for (const pick of options.picks) if (pick instanceof HTMLButtonElement) keep(pick, `reply ${pick.dataset.menu ?? "reviewer"}`);
  const tools = el("div", "hist-tools");
  tools.append(files.plus, at, ...options.picks, el("span", "hist-gap"));
  if (say.stop) {
    const end = keep(button("hist-stop", "■", say.stop), "hist stop");
    end.title = t("convs.stopIt");
    end.setAttribute("aria-label", end.title);
    tools.append(end);
  }
  tools.append(enter);
  field.append(text, tools);
  node.append(field, ...options.menus);
  if (mention?.key === key) node.append(mentionMenu(folder, agent, key, redraw));
  if (trust?.key === key) node.append(trustBox(trust, go, redraw));
  const error = errors.get(key);
  if (error) node.append(el("div", "ask-error", errorText(error, agent)));
  if (say.hint) node.append(say.hint);
  return node;
}

/** "Confiar nesta pasta?", as the box asks (ADR 0006): a folder Ferlo has not worked in yet. */
function trustBox(asked: NonNullable<typeof trust>, go: () => void, redraw: () => void): HTMLElement {
  const box = el("div", "ask-trust");
  box.append(el("b", undefined, t("ask.trust.title")), el("code", "ask-path", asked.folder), el("p", undefined, t("ask.trust.text")));
  const actions = el("div", "actions");
  const yes = button("btn-allow", t("ask.trust.yes"), () => {
    if (asked.trusting) return;
    asked.trusting = true;
    redraw();
    api.requestsTrust(asked.folder).then((resolved) => {
      if (trust !== asked) return;
      trust = null;
      if (resolved !== asked.folder) errors.set(asked.key, "invalid");
      else {
        // What waited for this folder goes too: the field is empty then, the line goes.
        const waiting = outside.get(asked.key);
        if (waiting && waiting.waiting.length > 0) {
          waiting.stuck = false;
          waiting.triedAt = 0;
          outsideQueuesGo(lastSessions, redraw);
        } else go();
      }
    }, (error: unknown) => {
      if (trust !== asked) return;
      trust = null;
      errors.set(asked.key, error === "folder-changed" ? "folder-moved" : "invalid");
    }).finally(() => {
      asked.trusting = false;
      redraw();
    });
  });
  yes.disabled = asked.trusting;
  actions.append(yes, button("btn-neutral", t("ask.trust.no"), () => {
    trust = null;
    redraw();
  }));
  box.append(actions);
  return box;
}

/**
 * One begun elsewhere (21/12): the same conversation, answered from here,
 * once it stopped there. `atWork`: its hooks say it runs; `where`: "Cursor",
 * "terminal", or null; `terminal`: on in Ferlo's terminal instead.
 */
export function outsideItems(conversation: ConversationListed, atWork: boolean, where: string | null, keep: (node: HTMLElement, key: string) => HTMLElement, sent: () => void, terminal: () => void, redraw: () => void): HTMLElement[] {
  const agent: RequestAgent = conversation.agent === "claude" ? "claude-code" : "codex";
  const key = `reply out ${conversation.agent} ${conversation.id}`;
  const hint = el("div", "hist-hint", `${where ? t("convs.outsideHint", where) : t("convs.outsideHintAny")} · `);
  // While it runs there, a terminal would run it twice; "hist go": where Cancel on "end the terminal?" puts the keys back.
  const link = button("hist-link", t("convs.inTerminalLink"), terminal);
  link.disabled = atWork;
  hint.append(keep(link, "hist go"));
  let top: HTMLElement | undefined;
  if (atWork) {
    top = el("div", "hist-elsewhere");
    top.append(el("span", "hist-dots", "•••"), where ? t("convs.runsThere", where) : t("convs.runsThereAny"));
  }
  const go = (): void => void sendOutside(conversation, agent, key, atWork, sent, redraw);
  return [composer({ key, agent, folder: conversation.folder, id: conversation.id }, conversation, {
    busy: atWork,
    placeholder: where ? t("convs.outsidePlaceholder", where) : t("convs.outsidePlaceholderAny"),
    hint,
    queued: (outside.get(key)?.waiting ?? []).map((q) => q.prompt),
    after: where ? t("convs.queuedThere", where) : t("convs.queuedThereAny"),
    unqueue: (i) => {
      const queue = outside.get(key);
      queue?.waiting.splice(i, 1);
      if (queue?.waiting.length === 0) outside.delete(key);
    },
    top,
  }, keep, go, redraw)];
}

async function sendOutside(conversation: ConversationListed, agent: RequestAgent, key: string, atWork: boolean, sent: () => void, redraw: () => void): Promise<void> {
  const words = fieldText(key).trim();
  const prompt = withFiles(key, words);
  if (sending.has(key) || !prompt || !attachReady(key, () => void sendOutside(conversation, agent, key, atWork, sent, redraw))) return;
  const files = attached(key);
  const asked: Queued = { prompt, typed: typedIn(key, words), files, choices: choicesFor(requestsView(), agent) };
  // Running there: it waits for it to stop.
  if (atWork || outside.has(key) || pullGoing(agent, conversation.id)) {
    const queue = outside.get(key) ?? { agent, id: conversation.id, folder: conversation.folder, waiting: [], triedAt: 0, stuck: false };
    // Sent again: the line tries again too.
    queue.stuck = false;
    if (queue.waiting.length >= MAX_QUEUED || queuedAll() >= MAX_QUEUED_ALL) {
      errors.set(key, "queue-full");
      redraw();
      return;
    }
    queue.waiting.push(asked);
    outside.set(key, queue);
    dropField(key);
    emptied(key);
    attachSent(key, files);
    redraw();
    return;
  }
  errors.delete(key);
  const went = await start(agent, conversation.folder, key, conversation.id, asked, () => redraw());
  if (went.startsWith("req ")) {
    begun.set(`${conversation.agent} ${conversation.id}`, went.slice(4));
    if (fieldText(key).trim() === words) {
      dropField(key);
      emptied(key);
    }
    attachSent(key, files);
    sent();
  } else if (went.startsWith("untrusted:")) {
    trust = { key, folder: went.slice("untrusted:".length), trusting: false };
  } else errors.set(key, went);
  redraw();
}

const queuedAll = (): number => [...queues.values(), ...outside.values()].reduce((n, q) => n + q.waiting.length, 0);

/**
 * The hooks changed: a message waiting for one begun elsewhere goes once its
 * hooks no longer say it runs; Rust looks again (its file written in the
 * last minute: not yet), and a "not yet" tries again a little later.
 */
export function outsideQueuesGo(sessions: readonly SessionView[], redraw: () => void): void {
  lastSessions = sessions;
  for (const [key, queue] of outside) {
    const hook = sessions.find((s) => s.key.session_id === queue.id && s.key.agent === queue.agent);
    const running = hook?.state === "working" || hook?.state === "thinking" || hook?.state === "waiting_approval";
    const [next] = queue.waiting;
    if (running || pullGoing(queue.agent, queue.id) || queue.stuck || next === undefined || sending.has(key) || Date.now() - queue.triedAt < RETRY_MS) continue;
    queue.triedAt = Date.now();
    void start(queue.agent, queue.folder, key, queue.id, next).then((went) => {
      const now = outside.get(key);
      if (went.startsWith("req ")) {
        const chat = went.slice(4);
        begun.set(`${queue.agent === "claude-code" ? "claude" : "codex"} ${queue.id}`, chat);
        // The rest go as the island's own conversation's, in turn: shown, and stopped with it, there.
        const rest = (now?.waiting ?? []).filter((q) => q !== next);
        outside.delete(key);
        if (rest.length > 0) queues.set(`reply ${chat}`, { chat, session: queue.id, waiting: rest });
      } else if (went === "chat-busy") {
        // Not yet (written to in the last minute, no hooks to say when it stops): a look again later.
        window.setTimeout(() => outsideQueuesGo(lastSessions, redraw), RETRY_MS);
      } else {
        // It stays at the head, with why, until you send again.
        if (now) now.stuck = true;
        if (went.startsWith("untrusted:")) trust = { key, folder: went.slice("untrusted:".length), trusting: false };
        else errors.set(key, went);
      }
      redraw();
    });
  }
}

/** "Run the plan" (#219): in Manual, which asks before each action. */
export function runPlan(chat: RequestChat): void {
  useMode(requestsView(), chat.agent, "manual");
  fillReply(chat, t("req.runPlan.text"));
}

/** Allowed once (21/12): the words to ask it to try again, in its box for you to send. */
export function fillRetry(conversation: ConversationListed): void {
  const chat = islandChat(conversation);
  fillAt(chat ? keyOf(chat) : `reply out ${conversation.agent} ${conversation.id}`, t("sec.chat.retryText"));
}

/** Words for you to send: above what you wrote, the caret after them; the keys in the field once drawn. */
function fillReply(chat: RequestChat, words: string): void {
  fillAt(keyOf(chat), words);
}

function fillAt(key: string, words: string): void {
  const had = fieldText(key);
  // Already there (a second click): left as it is.
  if (had.includes(words)) return;
  const kept = had.trim() ? `${words}\n\n${had}` : words;
  // Past the limit, what you wrote stays as it was: never dropped.
  if (kept.length > MAX_PROMPT) return;
  fillField(key, kept, words.length);
  putIn(key, words);
  errors.delete(key);
  // The keys go to the field: what had them ("‹ All", the button clicked) lets go, or it takes them back once drawn.
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
}

async function send(view: RequestsView | null, chat: RequestChat, session: string, busy: boolean, sent: () => void, redraw: () => void): Promise<void> {
  const key = keyOf(chat);
  const words = fieldText(key).trim();
  const prompt = withFiles(key, words);
  if (sending.has(key) || !prompt || !attachReady(key, () => void send(view, chat, session, busy, sent, redraw))) return;
  const files = attached(key);
  // Going on in a terminal: two would talk over each other, and the island cannot tell when it ends.
  if (busy && !chat.busy) {
    errors.set(key, "chat-busy");
    redraw();
    return;
  }
  const asked: Queued = { prompt, typed: typedIn(key, words), files, choices: choicesFor(view, chat.agent) };
  // One message at a time in a conversation: this one waits its turn (20/12), and for its pull request to go.
  if (busy || pullGoing(chat.agent, session)) {
    const queue = queues.get(key) ?? { chat: chat.id, session, waiting: [] };
    // The line is full: what you wrote stays in the field, and the box says so.
    if (queue.waiting.length >= MAX_QUEUED || queuedAll() >= MAX_QUEUED_ALL) {
      errors.set(key, "queue-full");
      redraw();
      return;
    }
    queue.waiting.push(asked);
    queues.set(key, queue);
    dropField(key);
    emptied(key);
    attachSent(key, files);
    redraw();
    return;
  }
  errors.delete(key);
  const went = await start(chat.agent, chat.folder, key, session, asked, () => redraw());
  if (went.startsWith("req ")) {
    if (fieldText(key).trim() === words) {
      dropField(key);
      emptied(key);
    }
    attachSent(key, files);
    sent();
  } else if (went.startsWith("untrusted:")) {
    trust = { key, folder: went.slice("untrusted:".length), trusting: false };
  } else errors.set(key, went);
  redraw();
}

/** One message to the conversation, with its own choices: "req <id>" once it went, else why not ("untrusted:<folder>" a folder to trust). */
async function start(agent: RequestAgent, folder: string, key: string, session: string, { prompt, typed, files, choices }: Queued, began = (): void => undefined): Promise<string> {
  sending.add(key);
  began();
  try {
    const id = await api.requestsStart({ agent, ...choices, folder, prompt, typed, resume: session, files });
    wroteIt(id, typed);
    return `req ${id}`;
  } catch (failure) {
    return typeof failure === "string" ? failure : String(failure);
  } finally {
    sending.delete(key);
  }
}

/** Words added after what you wrote, the keys after them. */
function addWords(key: string, words: string): void {
  const had = fieldText(key).trimEnd();
  const kept = had ? `${had} ${words}` : words;
  if (kept.length > MAX_PROMPT) return;
  fillField(key, kept, kept.length);
  putIn(key, words);
}

const MENTION = (key: string): string => `${key} mention`;

async function findFiles(folder: string, key: string, redraw: () => void): Promise<void> {
  const query = fieldText(MENTION(key));
  const files = await api.requestsFiles(folder, query).catch(() => []);
  // Closed, or typed on meanwhile: that answer is not this one's.
  if (mention?.key !== key || fieldText(MENTION(key)) !== query) return;
  mention.files = files;
  redraw();
}

async function readHelpers(redraw: () => void): Promise<void> {
  const found = await api.agentsExtensions(false).catch(() => null);
  if (!found) return;
  const mine = found.mine.map((h) => h.name);
  helpers = [...new Set([...mine, ...(found.claude?.agents ?? []).map((h) => h.name)])];
  redraw();
}

/** "@": a helper of yours (Claude Code's), as `@name`; or what you type finds a file of its folder, as `@path`. */
function mentionMenu(folder: string, agent: RequestAgent, key: string, redraw: () => void): HTMLElement {
  const menu = el("div", "ask-menu hist-mention");
  if (agent === "claude-code") {
    menu.append(el("div", "ask-hint", t("ag.mentionHelpers")));
    if (helpers === null) menu.append(el("div", "ask-hint", t("convs.reading")));
    else if (helpers.length === 0) menu.append(el("div", "ask-hint", t("ag.helpersNone")));
    for (const name of helpers ?? []) menu.append(button("ask-item", `@${name}`, () => pickFile(key, name, redraw)));
  }
  const search = textField(MENTION(key), {
    placeholder: t("ag.mentionFind", shortFolder(folder)),
    label: t("ag.mention"),
    max: 100,
    line: true,
    onInput: () => {
      // What the last words found is not what Enter takes for these.
      if (mention) mention.files = null;
      void findFiles(folder, key, redraw);
      redraw();
    },
    onSubmit: () => {
      const [first] = mention?.files ?? [];
      if (first) pickFile(key, first, redraw);
    },
    onEscape: () => {
      mention = null;
      refocus = true;
      redraw();
    },
  }, true);
  menu.append(search);
  const files = mention?.files;
  if (!files) menu.append(el("div", "ask-hint", t("convs.reading")));
  else if (files.length === 0) menu.append(el("div", "ask-hint", t("ag.noFiles")));
  for (const file of files ?? []) menu.append(button("ask-item", file, () => pickFile(key, file, redraw)));
  return menu;
}

function pickFile(key: string, file: string, redraw: () => void): void {
  addWords(key, `@${file}`);
  mention = null;
  dropField(MENTION(key));
  refocus = true;
  redraw();
}
