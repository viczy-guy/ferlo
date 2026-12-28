/**
 * "Fale com o Ferlo" (20/12, 21/12): what the line under the pointer
 * understood, under it. A reminder or a task (the tasks read it, no AI; made
 * only on your click), a word for the music, a quick note, a question the
 * fast model answers, a question for the JiraBot or the ObsidianBot with its
 * answer here, the list of what it does; Cleanup and PRs open. Work goes to
 * an agent, the caller's. Nothing here approves or deletes: a change in Jira
 * is the JiraBot's own card, with its Permitir. Since 22/12 what the rules do
 * not take goes to the model, which only chooses steps from Ferlo's closed
 * list: they run here one by one, reading and opening by themselves, and
 * what changes something waits on its card for your click. Since 23/12 it
 * is a conversation: the turns stay one under the other, the model gets the
 * last ones, the bots go on with theirs while it is the same one, and the
 * earlier ones are kept (Rust's file) for "Conversas". Since 23/12 it also
 * fills Ferlo's own page (`./page.ts`), the same conversation, and its steps
 * open any page, a note, a card or a pull request by name, and change a task.
 * Since 23/12 (decision 65) what you ask of Ferlo itself (`./own.ts`), and a
 * change to a task your line asks for, is done at once, with Desfazer on its
 * card; what deletes waits on a red one.
 */

import { attachedNode, attachError } from "../attach/attach";
import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, type BotItem, type JiraItem, type JiraFav, type NoteDoc, type NoteSpan, type PullRequest, type RequestAgent, type SecKind, type SettingsPage, type TalkChat, type TalkListed, type TalkPage, type TalkStep, type TalkTurn, type Task, type TaskChange, type Attached } from "../../shared/ipc";
import { dropGuide, keepGuide, myGuides } from "../agents/agents";
import { riskLine } from "../github/analysis";
import { openDoc, recentDocs } from "../jira/doc";
import { jiraFavs } from "../jira/favs";
import { favOf } from "../jira/home";
import { askJira, type JiraActions, jiraAsking, jiraBusy, jiraItem, jiraTold, lines as jiraLines } from "../jira/jira";
import { botDoing } from "../jira/live";
import { plain } from "../jira/plain";
import { errorWords as jiraError } from "../jira/words";
import { botItems, errorWords as botError } from "../notes/bot";
import { drawDoc } from "../notes/markdown";
import { vaultNotes } from "../notes/notes";
import { fillField } from "../notices/field";
import { pullWhere } from "../notices/notices";
import { savedOrder } from "../side/sort";
import { changeTasks, nowHere, plain as plainTask, taskOf, tasksNow } from "../tasks/store";
import { dayWords, metaWords } from "../tasks/words";
import { chatList } from "./chats";
import { named } from "./find";
import { changeAgent, type Did, favCard, favNote, guideSay, makeAgent, type Past, pastBots, pastCount, protect, setOwn, toldNow } from "./own";

export interface TalkActions {
  redraw: () => void;
  openTask: (id: string) => void;
  /** `typed`: those words when you wrote them, none when an answer did. */
  toAgent: (prompt: string, agent: RequestAgent, files?: Attached[], typed?: string) => Promise<boolean>;
  /** The mascot says it under itself and the peek goes (21/12): `false` where it cannot (not the small island at the top). */
  say?: (text: string) => boolean;
  /** The JiraBot: asked from here; `go`, its section on that conversation. */
  jira: JiraActions;
  /** Notas, on that conversation with the ObsidianBot. */
  openBot: (conv: number) => void;
  /** Notas, where the ObsidianBot is asked this (it asks how before it changes anything). */
  organize: (text: string) => void;
  /** Notas, with that note open. */
  openNote: (path: string) => void;
  clean: () => void;
  /** PRs, on that one when it is known; approving stays yours. */
  pr: (number: number | null, approve: boolean) => void;
  /** A pull request the app lists, by its number (22/12); `mine`, one of yours still open. */
  pull: (number: number) => { pull: PullRequest; login: string; mine: boolean } | null;
  /** A note at the bottom, with an undo: a conversation deleted (23/12). */
  toast: (say: string, back?: () => void) => void;
  /** A page of the island (23/12). */
  open: (page: TalkPage) => void;
  /** The test build is the one in use. */
  onTest: () => boolean;
  /** The pull requests the app lists: yours and those asked of you (23/12). */
  pulls: () => PullRequest[];
  /** That pull request, by its address: one found by its title. */
  openPull: (url: string) => void;
  /** Settings, on that page (23/12). */
  openSettings: (page: SettingsPage) => void;
  /** An agent of yours, on its page. */
  openAgent: (id: string) => void;
  /** Security, on that rule. */
  openRule: (rule: SecKind) => void;
  /** What each agent does now or did last, a line each, for the model. */
  around: () => string[];
}

/** A question to the JiraBot from here (23/12): on its conversation while that is this one's. */
interface JiraAsk {
  text: string;
  /** It took it; `null` while it is asked. */
  went: boolean | null;
  /** Not taken because it was on another question: it can be sent once that ends. */
  busy: boolean;
  /** Waiting for that one to end. */
  waiting: boolean;
  /** The id the JiraBot gave it: its answer is that question, never one matched by its words. */
  id: number | null;
  /** The answer, as last seen: still shown once a later question comes. */
  item: JiraItem | null;
}

/** A question to the ObsidianBot from here, on this conversation's own with it. */
interface ObsAsk {
  conv: number | null;
  /** Why it could not be asked. */
  error: string | null;
  /** Its last answer's id when this was asked. */
  after: number;
  item: BotItem | null;
}

/** What else it shows under the line (21/12). */
type Does =
  | { kind: "help" }
  | { kind: "jira"; jira: JiraAsk }
  | { kind: "obs"; obs: ObsAsk }
  | { kind: "organize" }
  | { kind: "note"; path: string }
  | { kind: "task"; text: string; title: string; priority: Task["priority"]; day: string | null; time: string | null }
  | { kind: "chain"; runs: Run[] };

/** A step the model chose, as it runs here (22/12). */
interface Run {
  step: TalkStep;
  /** `wait`, not reached; `run`, its turn ("•••"); `ran` ("✓"). */
  state: "wait" | "run" | "ran";
  /** Its line once it ran; the bots' is read live from them. */
  said: string;
  ok: boolean;
  jira: JiraAsk | null;
  obs: ObsAsk | null;
  /** A review: the pull request and who, found before your click. */
  ask: { pull: PullRequest; login: string; who: string[] } | null;
  /** What your click on its card did; `""` while it does it. */
  made: string | null;
  /** Its bot never said it ended (gone, or past the wait): said failed, no longer read live. */
  lost: boolean;
  /** What its words named among yours (23/12): one opens, or waits on its card; several are each a button, never guessed. */
  found: Found[] | null;
  /** Only one found, its words whole in its name: it opens, or its change is offered, with no "which?" first. */
  sure: boolean;
  /** What it did to Ferlo itself (23/12), on its card with Desfazer. */
  did: Did | null;
  /** The conversations it would delete, counted before your click. */
  past: Past | null;
  /** A task it changed, put back as it was. */
  back: (() => void) | null;
}

const fresher = (step: TalkStep): Run => ({ step, state: "wait", said: "", ok: true, jira: null, obs: null, ask: null, made: null, lost: false, found: null, sure: false, did: null, past: null, back: null });

/** A task, a note, a card or a pull request a step named: its id there (a path, an address), its name, and what tells it from others (its day, its repository). */
interface Found {
  id: string;
  label: string;
  about: string;
}

/** Found, at most: more say only the first ones. */
const PICKS = 5;
type TaskStep = Extract<TalkStep, { do: `task_${string}` }>;
const changesTask = (step: TalkStep): step is TaskStep => step.do.startsWith("task_");
/** A step on something of Ferlo's its words name: a favorite, an agent of yours. */
type PastStep = Extract<TalkStep, { do: "chats_delete" }>;
type NamedStep = Extract<TalkStep, { do: "fav" | "agent_change" | "agent_delete" }>;
const namesOwn = (step: TalkStep): step is NamedStep => step.do === "fav" || step.do === "agent_change" || step.do === "agent_delete";
/** A step that opens what it names, by itself once it is only one. */
const opensFound = (step: TalkStep): boolean => step.do === "open_note" || step.do === "open_card" || step.do === "pr";

/** One turn: what you said and what Ferlo answered. */
interface Heard {
  me: string;
  /** What was attached to it (23/12). */
  files: Attached[];
  /** `null` while the model thinks. */
  said: string | null;
  tag: string;
  work: boolean;
  task: string | null;
  /** A reminder understood, made only on your click (21/12). */
  remind?: boolean;
  does?: Does;
  /** A turn read back from the file (23/12): what it did, in words. */
  did?: string[];
  /** The conversation it was said in: what comes for it later goes there, whichever is open then. */
  owner: Talk;
}

/** A conversation (23/12): when it began, and its turns, oldest first. */
interface Talk {
  id: number;
  turns: Heard[];
  /** Its turns as last sent to the file, and as the file confirmed them: one that failed goes again on the next redraw. */
  sent: string;
  saved: string;
  /** Deleted: what was still on its way does not bring it back. */
  gone: boolean;
  /** What is on its way for it here: a line read, the model's answer, a chain, a wait. */
  busy: number;
}

/** The turns the model gets with a new line, as Rust keeps them (`cortex_core::talk::chats::HISTORY`). */
const HISTORY = 10;
/** The help's examples: a click puts one on the line. */
const TRY = ["talk.try.cards", "talk.try.task", "talk.try.notes", "talk.try.organize"] as const;
const HELP = [["talk.help.tasks", "talk.help.tasksDo"], ["talk.help.notes", "talk.help.notesDo"], ["talk.help.jira", "talk.help.jiraDo"], ["talk.help.agents", "talk.help.agentsDo"], ["talk.help.more", null]] as const;

const fresh = (): Talk => ({ id: Date.now(), turns: [], sent: "[]", saved: "[]", gone: false, busy: 0 });
/** The open conversation. */
let chat = fresh();
/** The open one, and those left with something on their way or not kept yet: what comes for them goes there, and they open again as they are. */
const held = new Map<number, Talk>([[chat.id, chat]]);
/** Being deleted: not opened, nor a read of it that started before. */
const deleting = new Set<number>();
/** The earlier ones, the newest first; `null` until read. */
let listed: TalkListed[] | null = null;
/** "Conversas" open in place of the thread. */
let listing = false;
/** The last save failed: said under the conversation. */
let failed = false;
let redraw = (): void => undefined;
/** The ObsidianBot's and the JiraBot's conversation of each of Ferlo's: another conversation starts them anew. In memory: Ferlo started again, they start anew. */
const obsConvs = new Map<number, number>();
const jiraConvs = new Map<number, number>();
/** The thread stays at its last message until you scroll up; then where you left it. */
let pinned = true;
let scrolled = 0;
/** The ObsidianBot's conversations the line asked on, with the turn and its last answer's id then. */
const lineConvs = new Map<number, { turn: Heard; after: number }>();
/** The same for the JiraBot's questions, by the id it gave them. */
const lineJira = new Map<number, Heard>();

/** Its conversation's newest: a newer line there stops its chain; another conversation opened does not (it goes on and saves there). */
const current = (turn: Heard): boolean => !turn.owner.gone && turn.owner.turns.at(-1) === turn;
/** The same, in the open conversation: only then what it names opens beside. */
const latest = (turn: Heard): boolean => turn.owner === chat && current(turn);
const alive = (turn: Heard): boolean => !turn.owner.gone && turn.owner.turns.includes(turn);

/** `job` counted as on its way for `talk`: it stays in memory until it ends. */
async function busy<T>(talk: Talk, job: () => Promise<T>): Promise<T> {
  talk.busy++;
  try {
    return await job();
  } finally {
    talk.busy--;
  }
}

function drop(turn: Heard): void {
  turn.owner.turns = turn.owner.turns.filter((one) => one !== turn);
}

/** Handled here: `true`; `false` only for the caller's old path, unused since work is asked first (21/12). */
export async function hear(prompt: string, actions: TalkActions, aiOff = false, files: Attached[] = []): Promise<boolean> {
  // The conversation it was said in, whichever is opened while it is read.
  const owner = chat;
  return busy(owner, () => hearIn(owner, prompt, actions, aiOff, files));
}

async function hearIn(owner: Talk, prompt: string, actions: TalkActions, aiOff: boolean, files: Attached[]): Promise<boolean> {
  const before = owner.turns.slice(-HISTORY).map(turnOf);
  // With files, only the model can tell what is asked.
  const intent = files.length > 0 ? { kind: "question" as const } : await api.talkRead(prompt, nowHere(), before.length > 0).catch(() => null);
  const noAi = t("talk.noAi");
  const now: Heard = { me: prompt, files, said: null, tag: noAi, work: false, task: null, owner };
  const set = (part: Partial<Heard>): void => {
    Object.assign(now, part);
  };
  owner.turns.push(now);
  listing = false;
  pinned = true;
  // Not understood, or with Ferlo's AI off work or a question: an agent's, asked first (21/12); Ferlo runs nothing.
  if (!intent || (aiOff && (intent.kind === "work" || intent.kind === "question" || intent.kind === "many" || intent.kind === "follow"))) {
    set({ said: t("talk.workAsk"), tag: t("talk.workTag"), work: true });
  } else if (intent.kind === "music") {
    const went = await api.musicDo({ do: intent.play }).then(() => true, () => false);
    const said = went ? t(`talk.play.${intent.play}`) : t("talk.failed");
    // Done, the mascot says it and the peek goes (21/12): not a turn.
    if (went && actions.say?.(said)) {
      drop(now);
      return true;
    }
    set({ said });
  } else if (intent.kind === "remind") {
    set({ said: `⏰ ${prompt}`, tag: t("talk.remindTag"), remind: true });
  } else if (intent.kind === "help") {
    set({ said: t("talk.help.intro"), tag: t("talk.help.tag"), does: { kind: "help" } });
  } else if (intent.kind === "task") {
    const { text, title, priority, day, time } = intent;
    set({ said: "", tag: t("talk.remindTag"), does: { kind: "task", text, title, priority, day, time } });
  } else if (intent.kind === "clean") {
    drop(now);
    actions.clean();
  } else if (intent.kind === "pr") {
    drop(now);
    actions.pr(intent.number, intent.approve);
  } else if (intent.kind === "note") {
    const note = await api.notesQuick(intent.text, nowHere().slice(0, 16)).catch((why: unknown) => String(why));
    set(typeof note === "string"
      ? { said: botError(note) }
      : { said: `✓ ${t("talk.noted", note.folder ? `${note.folder}/${note.title}` : note.title)}`, does: { kind: "note", path: note.path } });
  } else if (intent.kind === "notes" && intent.organize) {
    set({ said: t("talk.organize"), tag: t("talk.obsTag"), does: { kind: "organize" } });
  } else if (intent.kind === "notes") {
    const obs: ObsAsk = { conv: null, error: null, after: 0, item: null };
    set({ tag: t("talk.obsTag"), does: { kind: "obs", obs } });
    // Its answer comes with the bot's event.
    void askObs(prompt, obs, now).finally(() => actions.redraw());
  } else if (intent.kind === "jira") {
    const jira = jiraAsk(prompt);
    set({ tag: t("talk.jiraTag"), does: { kind: "jira", jira } });
    await askJiraHere(jira, now, actions);
  } else {
    // A question, work, several things or what points back (22/12, 23/12): the model reads it with the conversation and only chooses steps from Ferlo's list.
    set({ tag: t("talk.fast") });
    // Its answer comes when it comes: the line is free meanwhile.
    let failed: string | null = null;
    void busy(owner, async () => api.talkAnswer(prompt, nowHere(), before, files, await toldNow(actions.around()))).catch((why: unknown) => {
      failed = attachError(String(why));
      return null;
    }).then((said) => {
      // A delete or a change the line never asked for was left out by Rust: it says so.
      const answer = said ? [said.answer, said.dropped ? t("talk.deleteDropped") : ""].filter(Boolean).join(" ") : "";
      if (said && said.steps.length > 0) {
        // The catalog is only in the test build: on Main, where that is picked.
        const runs = said.steps.map((step) => fresher(step.do === "open" && step.page === "catalog" && !actions.onTest() ? { do: "settings", page: "general" } : step));
        set({ said: answer, tag: t("talk.chainTag"), does: { kind: "chain", runs } });
        // Asked again meanwhile: the newer line is the one that runs.
        if (current(now)) void runChain(runs, now, said.asks, actions);
      } else if (said) set({ said: answer, work: said.work });
      // Not answered: a question says so; work is asked first, as with the AI off.
      else if (failed !== null || intent.kind === "question" || intent.kind === "follow") set({ said: failed ?? t("talk.failed") });
      else set({ said: t("talk.workAsk"), tag: t("talk.workTag"), work: true });
      persist(owner);
      actions.redraw();
    });
  }
  persist(owner);
  return true;
}

const jiraAsk = (text: string): JiraAsk => ({ text, went: null, busy: false, waiting: false, id: null, item: null });

/** On this conversation's JiraBot conversation while that is the one on its screen (Rust checks, 23/12); else it starts a new one. */
async function askJiraHere(jira: JiraAsk, turn: Heard, actions: TalkActions): Promise<void> {
  const id = turn.owner.id;
  jira.busy = jiraBusy() !== null || jiraAsking() !== null;
  jira.went = null;
  const asked = await askJira(jira.text, actions.jira, jiraConvs.get(id) ?? 0, turn.files);
  jira.went = asked !== null;
  if (!asked) return;
  jira.id = asked.id;
  jiraConvs.set(id, asked.conv);
  lineJira.set(asked.id, turn);
}

/** "Mandar quando ele terminar": asked once the question it is on ends, at most `BOT_WAIT_MS` later. */
async function waitJira(jira: JiraAsk, turn: Heard, actions: TalkActions): Promise<void> {
  if (jira.waiting) return;
  jira.waiting = true;
  actions.redraw();
  await busy(turn.owner, async () => {
    const free = await until(() => jiraBusy() === null && jiraAsking() === null, () => alive(turn));
    jira.waiting = false;
    if (free && alive(turn)) await askJiraHere(jira, turn, actions);
  });
  persist(turn.owner);
  actions.redraw();
}

/** On this conversation's ObsidianBot conversation (23/12); the first one starts it. */
async function askObs(text: string, obs: ObsAsk, turn: Heard): Promise<void> {
  const id = turn.owner.id;
  obs.after = Math.max(0, ...botItems().map((one) => one.id));
  await busy(turn.owner, () => api.obsbotAsk(text, null, "", obsConvs.get(id) ?? null, turn.files)).then((conv) => {
    obs.conv = conv;
    obsConvs.set(id, conv);
    lineConvs.set(conv, { turn, after: obs.after });
  }, (why: unknown) => {
    obs.error = String(why);
  });
}

/** shortcut: polls the bots' stores (their events fill them); a waiter on those events if this ever weighs. */
const POLL_MS = 400;
/** A bot not done by then: the next step goes anyway. */
const BOT_WAIT_MS = 5 * 60_000;

/** `false` when it never ended: past the wait, or `still` stopped holding. */
async function until(done: () => boolean, still: () => boolean): Promise<boolean> {
  for (let waited = 0; still() && !done() && waited < BOT_WAIT_MS; waited += POLL_MS) {
    await new Promise((go) => window.setTimeout(go, POLL_MS));
  }
  return done();
}

function lost(run: Run): void {
  run.lost = true;
  run.ok = false;
  run.said = t("talk.failed");
}

/** Its answer: the first after it in that conversation, kept once seen (the conversation may be cleared in Notas). */
function obsOf(obs: ObsAsk): BotItem | null {
  const found = obs.conv === null ? undefined : botItems().find((one) => one.conv === obs.conv && one.id > obs.after);
  if (found) obs.item = found;
  return obs.item;
}

/** Its answer: the JiraBot's question with the id it gave; as last seen once its conversation was put away. */
function jiraOf(jira: JiraAsk): JiraItem | null {
  const now = jira.id === null ? null : jiraItem(jira.id);
  if (now) jira.item = now;
  // Ended: what it named already opened beside, or not; the line lets it go.
  if (jira.id !== null && jira.item && over(jira.item)) lineJira.delete(jira.id);
  return jira.item;
}

const over = (item: JiraItem): boolean => item.state === "done" || item.state === "failed" || item.state === "refused" || item.state === "stopped";

const obsEnded = (obs: ObsAsk): boolean => {
  const item = obsOf(obs);
  return item !== null && item.state !== "reading";
};

const jiraEnded = (jira: JiraAsk): boolean => {
  const item = jiraOf(jira);
  return item !== null && item.state !== "reading" && item.state !== "changing";
};

/** Still to come from the bot: its answer, or what your Permitir on its card makes. */
const jiraOpen = (jira: JiraAsk): boolean => {
  const item = jiraOf(jira);
  return jira.waiting || (jira.went === true && (item === null || !over(item)));
};
const obsOpen = (obs: ObsAsk): boolean => obs.conv !== null && obs.error === null && !obsEnded(obs);

/** Something of it still on its way: what this file runs for it, a bot's answer, a click on a step's card. */
function pending(talk: Talk): boolean {
  return talk.busy > 0 || talk.turns.some(({ does }) => {
    if (does?.kind === "jira") return jiraOpen(does.jira);
    if (does?.kind === "obs") return obsOpen(does.obs);
    return does?.kind === "chain" && does.runs.some((run) => run.made === "" || (!run.lost && ((run.jira !== null && jiraOpen(run.jira)) || (run.obs !== null && obsOpen(run.obs)))));
  });
}

/** The open conversation waits for an answer, Ferlo's or a bot's. */
export const talkPending = (): boolean => pending(chat);

/** The steps one by one; a newer line stops them where they are and nothing of them opens. `asks`: the line itself asks for a change, so its tasks change at once (23/12). */
async function runChain(runs: Run[], turn: Heard, asks: boolean, actions: TalkActions): Promise<void> {
  const ran = await busy(turn.owner, async () => {
    for (const run of runs) {
      run.state = "run";
      actions.redraw();
      await runStep(run, turn, actions).catch(() => {
        run.ok = false;
        run.said = t("talk.failed");
      });
      run.state = "ran";
      // Its bot, still at it, goes on showing live.
      if (!current(turn)) return false;
    }
    if (asks) await changeEach(runs.filter(together), actions);
    return true;
  });
  if (!ran) return;
  persist(turn.owner);
  actions.redraw();
  // Opening goes last, only in the conversation on screen and with no card waiting for your click: it would hide it.
  const open = runs.map(goes).filter((go) => go?.auto).at(-1);
  if (open && !runs.some(waits) && latest(turn)) open.go(actions);
}

/** What only reads or opens, run now; a task, a note and an agent's conversation are cards, made on your click. */
async function runStep(run: Run, turn: Heard, actions: TalkActions): Promise<void> {
  const step = run.step;
  const still = (): boolean => current(turn);
  if (step.do === "notes") {
    const obs: ObsAsk = { conv: null, error: null, after: 0, item: null };
    run.obs = obs;
    await askObs(step.text, obs, turn);
    if (!(await until(() => obs.error !== null || obsEnded(obs), still)) && still()) lost(run);
  } else if (step.do === "jira" || (step.do === "open_card" && !find(run, recentDocs().map(({ doc }) => ({ id: doc.url, label: [doc.key, doc.title].filter(Boolean).join(" "), about: "" })), step.text))) {
    // A card or a page not opened lately: the JiraBot finds it, and it opens beside. Its name came cleaned by Rust: a key or plain words.
    const jira = jiraAsk(step.do === "jira" ? step.text : t("talk.step.openAsk", step.text));
    run.jira = jira;
    await askJiraHere(jira, turn, actions);
    if (!(await until(() => !jira.went || jiraEnded(jira), still)) && still()) lost(run);
  } else if (step.do === "music") {
    run.ok = await api.musicDo({ do: step.play }).then(() => true, () => false);
    run.said = run.ok ? t(`talk.play.${step.play}`) : t("talk.failed");
  } else if (step.do === "pr" && step.number === null && step.name) {
    const name = step.name;
    run.said = find(run, actions.pulls().map((pull) => ({ id: pull.url, label: pull.title, about: pullWhere(pull) })), name) ? foundSaid(run, t("talk.step.prs")) : t("talk.step.noPr", name);
  } else if (step.do === "pr") run.said = step.number === null ? t("talk.step.prs") : t("talk.step.pr", step.number);
  else if (step.do === "open") run.said = t("talk.step.opening", pageName(step.page));
  else if (step.do === "open_note") {
    run.ok = find(run, vaultNotes().map((note) => ({ id: note.path, label: note.title, about: note.path })), step.text);
    run.said = run.ok ? foundSaid(run, "") : t("talk.step.noNote", step.text);
  } else if (step.do === "open_card") run.said = foundSaid(run, "");
  else if (changesTask(step)) {
    const all = tasksNow().tasks.filter((task) => step.do === "task_delete" || (task.when === "done") === (step.do === "task_reopen"));
    run.ok = find(run, all.map((task) => ({ id: task.id, label: task.title, about: metaWords(task, nowHere()) })), step.text);
    if (!run.ok) run.said = t("talk.step.noTask", step.text);
  } else if (step.do === "clean") run.said = t("talk.step.clean");
  else if (step.do === "analysis") {
    const found = step.number === null ? null : actions.pull(step.number);
    const risk = found ? riskLine(found.pull.url) : "";
    run.said = found && risk ? `${pullWhere(found.pull)} · ${risk}` : step.number === null ? t("talk.step.prs") : t("talk.step.noAnalysis", step.number);
  } else if (step.do === "review") await findReview(run, step.number, step.names, actions);
  else if (step.do === "settings") run.said = t("talk.step.opening", settingsName(step.page));
  else if (step.do === "set") await doOwn(run, () => setOwn(step.key, step.value));
  else if (step.do === "protect") await doOwn(run, () => protect(step.rule, step.level));
  else if (step.do === "agent_make") await doOwn(run, () => makeAgent(step.text, step.guide));
  else if (step.do === "chats_delete") {
    run.past = await pastOf(step);
    run.ok = pastCount(run.past) > 0;
    if (!run.ok) run.said = t("own.noChats");
  } else if (step.do === "fav") {
    run.ok = find(run, step.note ? starNotes(step.on) : starCards(step.on), step.text);
    if (!run.ok && step.on && !step.note) await findCard(run, step.text, turn, actions);
    if (!run.ok) run.said = t(step.on ? "own.favNone" : "own.favNotThere", step.text);
    else if (run.sure) await changeNamed(run, step);
  } else if (namesOwn(step)) {
    run.ok = find(run, myGuides().map((guide) => ({ id: guide.id, label: guide.name, about: guideSay(guide) })), step.text);
    if (!run.ok) run.said = t("own.noAgent", step.text);
    else if (run.sure) await changeNamed(run, step);
  }
}

/** Changed at once, said on its card; refused, why on its line. */
async function doOwn(run: Run, job: () => Promise<Did>): Promise<void> {
  run.did = await job().catch((why: unknown) => {
    run.ok = false;
    run.said = whyNot(why instanceof Error ? why.message : String(why));
    return null;
  });
}

function whyNot(code: string): string {
  switch (code) {
    case "model": return t("own.noModel");
    case "taken": return t("own.agentTaken");
    case "invalid": return t("ag.notSaved");
    case "full": return t("jira.favs.full");
    default: return t("own.failed");
  }
}

/** What can be starred, or is. */
const starNotes = (on: boolean): Found[] => vaultNotes().filter((note) => on || savedOrder("notes").includes(note.path)).map((note) => ({ id: note.path, label: note.title, about: note.path }));
const cards = (): JiraFav[] => [...new Map([...recentDocs().map(({ doc }) => favOf(doc)), ...jiraFavs()].map((fav) => [fav.url, fav])).values()];
const cardFound = (fav: JiraFav): Found => ({ id: fav.url, label: [fav.key, fav.title].filter(Boolean).join(" "), about: "" });
const starCards = (on: boolean): Found[] => (on ? cards() : jiraFavs()).map(cardFound);

/** As long as a card takes to be read, once the JiraBot found it. */
const READ_MS = 20_000;
/** One not opened lately: the JiraBot opens it beside, and that is the one. */
async function findCard(run: Run, text: string, turn: Heard, actions: TalkActions): Promise<void> {
  const since = Date.now();
  const still = (): boolean => current(turn);
  const jira = jiraAsk(t("talk.step.openAsk", text));
  run.jira = jira;
  await askJiraHere(jira, turn, actions);
  await until(() => !jira.went || jiraEnded(jira), still);
  if (jiraOf(jira)?.state !== "done") return;
  const by = Date.now() + READ_MS;
  await until(() => (recentDocs()[0]?.at ?? 0) >= since, () => still() && Date.now() < by);
  const doc = recentDocs().find(({ at }) => at >= since)?.doc;
  if (!doc) return;
  run.jira = null;
  run.found = [cardFound(favOf(doc))];
  run.ok = run.sure = true;
}

/** The one its words name, changed; a delete waits on its red card. */
async function changeNamed(run: Run, step: NamedStep): Promise<void> {
  const it = run.found?.[0];
  if (!it || step.do === "agent_delete") return;
  if (step.do === "agent_change") return doOwn(run, () => changeAgent(it.id, step.guide));
  const fav = cards().find((one) => one.url === it.id);
  await doOwn(run, async () => {
    if (step.note) return favNote(it.id, it.label, step.on);
    if (!fav) throw new Error("gone");
    return favCard(fav, step.on);
  });
}

/** Desfazer on its card: once, back as it was. */
async function undoOwn(run: Run, actions: TalkActions): Promise<void> {
  const did = run.did;
  const undo = did?.undo;
  if (!did || !undo) return;
  run.did = { ...did, undo: null };
  actions.redraw();
  const back = await undo().then(() => true, () => false);
  run.did = back ? { mark: "↩", title: t("own.undone"), sub: did.title, undo: null } : { ...did, sub: t("own.undoFailed"), undo: null };
  persistAll();
  actions.redraw();
}

/** Ferlo's earlier conversations older than `days`, when given: never the open one, a starred one, nor one with something on its way. */
async function oldTalks(days: number | null): Promise<number[]> {
  const all = await queue(() => api.talkChats());
  return all.filter((one) => {
    const live = held.get(one.id);
    return one.id !== chat.id && !one.star && !(live && pending(live)) && (days === null || one.at_ms < Date.now() - days * 86_400_000);
  }).map((one) => one.id);
}

const pastOf = async (step: PastStep): Promise<Past> => ({ ...await pastBots(step.of, step.days), ferlo: step.of.includes("ferlo") ? await oldTalks(step.days) : [] });

/** Each deleted, one by one; how many went. One starred or opened since it was counted stays. */
async function deletePast(counted: Past, step: PastStep): Promise<number> {
  let gone = 0;
  const each = async (whose: keyof Past, drop: (id: number) => Promise<unknown>): Promise<void> => {
    for (const id of counted[whose]) {
      const now = await pastOf({ ...step, of: [whose] }).catch(() => null);
      if (now?.[whose].includes(id) && await drop(id).then(() => true, () => false)) gone++;
    }
  };
  await each("jira", api.jiraDelete);
  await each("obsidian", api.obsbotClear);
  await each("ferlo", async (id) => {
    // Opened since it was counted: it stays.
    if (id === chat.id) throw new Error("open");
    const live = held.get(id);
    if (live) live.gone = true;
    held.delete(id);
    await queue(() => api.talkChatDelete(id));
    listed = (listed ?? []).filter((one) => one.id !== id);
  });
  return gone;
}

/** What `words` name among `all`, the first `PICKS`: `false` for none. */
function find(run: Run, all: Found[], words: string): boolean {
  const { found, sure } = named(all, words, (one) => one.label);
  run.found = found.slice(0, PICKS);
  run.sure = sure && found.length === 1;
  return run.found.length > 0;
}

/** "Abrindo …" for the one surely found, "qual?" otherwise; `none` without any. */
function foundSaid(run: Run, none: string): string {
  const [one] = run.found ?? [];
  if (!one) return none;
  return run.sure ? t("talk.step.opening", one.label) : t("talk.step.which");
}

const settingsName = (page: SettingsPage): string => `${t("tabs.settings")} › ${t(`nav.${page}`)}`;

/** A page by the name the sidebar gives it. */
const pageName = (page: TalkPage): string => (page === "jira" ? t("side.jira") : page === "ferlo" ? "Ferlo" : t(`tabs.${page}`));

/** Opened: what a step found, on your click among several or by itself when only one. */
function openFound(step: TalkStep, id: string, actions: TalkActions): void {
  if (step.do === "open_note") actions.openNote(id);
  else if (step.do === "open_card") void openDoc(id);
  else if (step.do === "pr") actions.openPull(id);
}

/** One of several found, its name and what tells it from the others. */
function pickButton(one: Found, go: () => void): HTMLButtonElement {
  const pick = button("btn-neutral peek-pick", "", go);
  pick.append(el("span", undefined, one.label), ...(one.about ? [el("small", undefined, one.about)] : []));
  return pick;
}

/** Your pull request and who each name is, asked of GitHub as the PR card does; nothing is asked of them yet. */
async function findReview(run: Run, number: number | null, names: string[], actions: TalkActions): Promise<void> {
  run.ok = false;
  const found = number === null ? null : actions.pull(number);
  if (number === null || !found?.mine || !found.pull.node_id) {
    run.said = number === null ? t("talk.step.whichPr") : t("talk.step.notYours", number);
    return;
  }
  const { pull, login } = found;
  const id = found.pull.node_id;
  if (names.length === 0) {
    run.said = t("talk.step.whom", pullWhere(pull));
    return;
  }
  const who: string[] = [];
  const missing: string[] = [];
  for (const name of names) {
    const one = await api.githubReviewers(login, pull.url, id, name).then((all) => pick([...all.suggested, ...all.people], name), () => null);
    if (one) who.push(one);
    else missing.push(name);
  }
  if (missing.length > 0) {
    run.said = t("talk.step.nobody", missing.join(", "), pullWhere(pull));
    return;
  }
  run.ok = true;
  run.ask = { pull, login, who: [...new Set(who)] };
  run.said = t("talk.step.found", pullWhere(pull));
}

/** Who `name` is: the one whose login or name it is, else the only one with it in them. */
function pick(people: { login: string; name?: string }[], name: string): string | null {
  const key = name.replace(/^@/, "").toLowerCase();
  const exact = people.find((who) => who.login.toLowerCase() === key || who.name?.toLowerCase() === key);
  if (exact) return exact.login;
  const some = [...new Set(people.filter((who) => `${who.login} ${who.name ?? ""}`.toLowerCase().includes(key)).map((who) => who.login))];
  return some.length === 1 ? (some[0] ?? null) : null;
}

/** A card still waiting for your click: a change, or which one of several to open. */
const waits = (run: Run): boolean => run.made === null && (run.step.do === "task" || run.step.do === "note" || run.step.do === "agent" || run.ask !== null
  || (changesTask(run.step) && (run.found?.length ?? 0) > 0) || (opensFound(run.step) && (run.found?.length ?? 0) > 0 && !run.sure)
  || carded(run));
/** Something of Ferlo's named, or conversations counted, not done yet: on its card. */
const carded = (run: Run): boolean => !run.did && run.ok && ((namesOwn(run.step) && (run.found?.length ?? 0) > 0) || (run.past !== null && pastCount(run.past) > 0));
/** Shown as a line ("✓ …"); the rest are only cards: a task to change is a line only when none was found. */
const lined = (run: Run): boolean => run.step.do !== "task" && run.step.do !== "note" && run.step.do !== "agent" && !run.did && !carded(run) && !(changesTask(run.step) && (run.found?.length ?? 0) > 0);

/** Where a step leads, a button in the foot; `auto`, it opens there by itself once the steps ran. */
function goes(run: Run): { label: string; go: (actions: TalkActions) => void; auto: boolean } | null {
  const step = run.step;
  if (step.do === "clean") return { label: t("talk.inClean"), go: (actions) => actions.clean(), auto: true };
  if (step.do === "open") return { label: pageName(step.page), go: (actions) => actions.open(step.page), auto: true };
  if (step.do === "settings") return { label: settingsName(step.page), go: (actions) => actions.openSettings(step.page), auto: true };
  const [one, ...more] = run.found ?? [];
  if (one && more.length === 0 && run.sure && opensFound(step)) return { label: one.label, go: (actions) => openFound(step, one.id, actions), auto: true };
  if (step.do === "pr" || step.do === "analysis" || (step.do === "review" && !run.ask)) {
    const number = step.number;
    return { label: t(number === null ? "talk.inPrs" : "talk.inPr"), go: (actions) => actions.pr(number, false), auto: step.do !== "review" };
  }
  return null;
}

/** On your click, once: what it did, said on its card. */
async function make(run: Run, go: () => Promise<string>, actions: TalkActions): Promise<void> {
  if (run.made !== null) return;
  run.made = "";
  actions.redraw();
  run.made = await go();
  persistAll();
  actions.redraw();
}

async function addTask(text: string): Promise<string> {
  const view = await changeTasks({ do: "add", text }).catch(() => null);
  const task = view?.added ? taskOf(view.added.id) : undefined;
  return task ? `✓ ${t("talk.taskSet")} ${[task.title, metaWords(task, nowHere())].filter(Boolean).join(" · ")}` : t("talk.failed");
}

const addNote = (text: string): Promise<string> =>
  api.notesQuick(text, nowHere().slice(0, 16)).then((note) => `✓ ${t("talk.noted", note.folder ? `${note.folder}/${note.title}` : note.title)}`, (why: unknown) => botError(String(why)));

function askReview(ask: NonNullable<Run["ask"]>): Promise<string> {
  const who = handles(ask.who);
  const where = pullWhere(ask.pull);
  return api.githubAskReview(ask.login, ask.pull.url, ask.pull.node_id ?? "", ask.who).then(() => t("prs.ask.said", who, where), (error: unknown) => t("prs.ask.failed", fromRust(String(error))));
}

const handles = (list: string[]): string => list.map((login) => `@${login}`).join(", ");

/** What a step asks of the tasks, for this one. */
function taskChange(step: TaskStep, was: NonNullable<ReturnType<typeof taskOf>>): TaskChange {
  const { id } = was;
  switch (step.do) {
    case "task_done": return { do: "done", id, done: true };
    case "task_reopen": return { do: "done", id, done: false };
    case "task_later": return { do: "tomorrow", id };
    case "task_delete": return { do: "delete", id };
    case "task_edit": return { do: "when", id, text: step.to, at: step.at };
    case "task_rename": return { do: "edit", task: { ...plainTask(was), title: step.to } };
    case "task_note": return { do: "edit", task: { ...plainTask(was), note: [was.note, step.to].filter(Boolean).join("\n") } };
    case "task_step": return { do: "edit", task: { ...plainTask(was), steps: [...was.steps, { text: step.to, done: false, note: "" }] } };
  }
}

/** What an edit makes of a task, in words: "amanhã · 15:00 · Urgente". */
const editWords = (step: Extract<TaskStep, { do: "task_edit" }>): string => [
  step.undated ? t("talk.task.undated") : step.day ? dayWords(step.day, nowHere()) : "",
  step.time ?? "",
  step.repeat ? t(`tasks.repeat.${step.repeat}`) : "",
  step.priority ? t(`tasks.priority.${step.priority}`) : "",
].filter(Boolean).join(" · ");

/** What a task becomes, on its card. */
const taskTo = (step: TaskStep): string => (step.do === "task_edit" ? editWords(step) : "to" in step ? step.to : "");

/** A task changed on your click; its line says how it is now. */
async function changeTask(step: TaskStep, id: string): Promise<{ said: string; was: Task | null }> {
  let was: ReturnType<typeof taskOf>;
  // Read on its turn: after another change to the same task, never over it.
  const view = await changeTasks(() => {
    was = taskOf(id);
    if (!was) throw new Error("gone");
    return taskChange(step, was);
  }).catch(() => null);
  if (!was || !view) return { said: t("talk.failed"), was: null };
  const now = taskOf(id);
  const said = step.do === "task_edit" ? [was.title, now ? metaWords(now, nowHere()) : ""].filter(Boolean).join(" · ") : `${t(`talk.task.${step.do}`, was.title)}${"to" in step ? `: ${step.to}` : ""}`;
  return { said: `✓ ${said}`, was: plainTask(was) };
}

/** One or several, in order, with one Desfazer that puts them all back as they were. */
async function changeEach(runs: Run[], actions: TalkActions): Promise<void> {
  const before: { task: Task; run: Run }[] = [];
  let last = "";
  for (const run of runs) {
    const id = run.found?.[0]?.id;
    const step = run.step;
    if (id === undefined || !changesTask(step)) continue;
    await make(run, async () => {
      const { said, was } = await changeTask(step, id);
      if (was) before.push({ task: was, run });
      last = said;
      return said;
    }, actions);
  }
  if (before.length === 0) return;
  // Put back, its card offers the change again. The same task changed twice goes back to the first.
  const undo = async (which: typeof before): Promise<void> => {
    // Taken at once: a second click finds none.
    const going = which.filter(({ run }) => run.back).map(({ task, run }) => ({ task, run, back: run.back }));
    for (const { run } of going) run.back = null;
    for (const { task, run, back } of going.reverse()) {
      if (await changeTasks({ do: "restore", task }).catch(() => null)) run.made = null;
      else run.back = back;
    }
    persistAll();
    actions.redraw();
  };
  for (const { task, run } of before) run.back = () => void undo(before.filter((one) => one.task.id === task.id));
  actions.redraw();
  actions.toast(before.length > 1 ? t("talk.task.changedAll", before.length) : last.replace("✓ ", ""), () => void undo(before));
}

/** A change to the one task it names, waiting for your click; a delete is never one of several. */
const together = (run: Run): boolean => run.made === null && run.state === "ran" && run.sure && run.found?.length === 1 && changesTask(run.step) && run.step.do !== "task_delete";

/** A reminder or a task made, on your click: said by the mascot too, when it can; on its turn, `mark` before it. */
let making = false;
async function made(turn: Heard, text: string, word: string, mark: string, actions: TalkActions): Promise<void> {
  // One for one sentence, however many clicks while it is made.
  if (making) return;
  making = true;
  const view = await busy(turn.owner, () => changeTasks({ do: "add", text })).finally(() => {
    making = false;
  });
  const task = view?.added ? taskOf(view.added.id) : undefined;
  const line = task ? [task.title, metaWords(task, nowHere())].filter(Boolean).join(" · ") : "";
  turn.said = task ? `${mark} ${line}` : t("talk.failed");
  turn.tag = t("talk.noAi");
  turn.task = task?.id ?? null;
  turn.remind = false;
  delete turn.does;
  persist(turn.owner);
  if (task && actions.say?.(`✓ ${word} ${line}`)) return;
  actions.redraw();
}

/** The JiraBot's question `id` is the line's newest: its balloon gives way (main.ts); another question's does not. */
export function hearsJira(id: number): boolean {
  const does = chat.turns.at(-1)?.does;
  return (does?.kind === "jira" && does.jira.id === id) || (does?.kind === "chain" && does.runs.some((run) => run.jira?.id === id));
}
/** The same for the ObsidianBot's conversation: one this conversation asked on. */
export const hearsBot = (conv: number): boolean => obsConvs.get(chat.id) === conv;
/** The JiraBot's answer to a line followed by a newer one, or in another conversation: what it names does not open beside. */
export function jiraDropped(item: JiraItem): boolean {
  const asked = lineJira.get(item.id);
  return asked !== undefined && !latest(asked);
}
/** The ObsidianBot's answer to a line followed by a newer one, or in another conversation (22/12): the note it names does not open. */
export function lineDropped(item: BotItem): boolean {
  const asked = lineConvs.get(item.conv);
  // Only the line's own answer: what is asked after it, in Notas, is yours.
  return asked !== undefined && !latest(asked.turn) && botItems().find((one) => one.conv === item.conv && one.id > asked.after)?.id === item.id;
}

const spans = (all: NoteSpan[]): string => all.map((span) => span.text).join("");

/** The ObsidianBot's answer as plain lines: its links and marks as their words. */
function docText(doc: NoteDoc): string {
  return doc.blocks.map(({ block }) => {
    switch (block.kind) {
      case "heading":
      case "text": return spans(block.spans);
      case "item": return `• ${spans(block.spans)}`;
      case "quote": return block.lines.map(spans).join("\n");
      case "code": return block.text;
      default: return "";
    }
  }).filter(Boolean).join("\n");
}

/** The JiraBot's answer in words, for the file and the model: `""` while it works. */
function jiraText(jira: JiraAsk): string {
  const item = jiraOf(jira);
  if (!jira.went) return jira.went === false ? t("talk.jiraBusy") : "";
  if (!item || item.state === "reading" || item.state === "changing") return "";
  if (item.state === "asking") return t("talk.jiraWaits");
  if (item.state === "failed") return jiraError(item.error ?? "");
  if (item.state === "refused") return t("jira.refused");
  if (item.state === "stopped") return t("jira.stopped");
  return `${t("talk.jiraSaid")} ${plain([...item.answer, ...item.after])}`;
}

function obsText(obs: ObsAsk): string {
  if (obs.error !== null) return botError(obs.error);
  const item = obsOf(obs);
  if (!item || item.state === "reading") return "";
  if (item.state === "failed") return botError(item.error ?? "");
  return `${t("talk.obsSaid")} ${docText(item.said) || item.answer}`;
}

/** A step in words: its line, or its card and what your click did. */
function runText(run: Run): string {
  const step = run.step;
  if (run.jira && !run.lost) return jiraText(run.jira);
  if (run.obs && !run.lost) return obsText(run.obs);
  if (run.did) return `${run.did.mark} ${run.did.title} · ${run.did.sub}`;
  if (run.past && run.ok) return [t("own.chatsAsk", pastCount(run.past)), run.made ?? ""].filter(Boolean).join(" · ");
  if (step.do === "task" || step.do === "note" || step.do === "agent" || ((changesTask(step) || step.do === "agent_delete") && run.ok)) return [step.text, run.made ?? ""].filter(Boolean).join(" · ");
  // One of several opened on your click: that one.
  if (opensFound(step) && run.made) return run.made;
  return run.said;
}

/** A turn as it is kept and as the model reads it (23/12). */
function turnOf(turn: Heard): TalkTurn {
  const does = turn.does;
  const did = turn.did ?? (does?.kind === "chain" ? does.runs.filter((run) => run.state !== "wait").map(runText)
    : does?.kind === "jira" ? [jiraText(does.jira)]
    : does?.kind === "obs" ? [obsText(does.obs)]
    : does?.kind === "task" ? [does.title || does.text]
    : []);
  return { me: turn.me, said: turn.said ?? "", did: did.filter(Boolean), files: turn.files };
}

/** The file's saves, reads and deletes, one at a time in order: an older copy never lands on a newer one, nor a save after its delete, nor a read before a delete asked first. */
let saving: Promise<void> = Promise.resolve();
function queue<T>(job: () => Promise<T>): Promise<T> {
  const done = saving.then(job);
  saving = done.then(() => undefined, () => undefined);
  return done;
}

/** Kept in the file, unless `still` no longer holds when its turn comes; `kept`, whether it was. A failure is said under the conversation. */
function save(kept: TalkChat, still: () => boolean, after: (ok: boolean) => void = () => undefined): Promise<void> {
  return queue(async () => {
    if (!still()) return;
    const list = await api.talkChatSave(kept).catch(() => null);
    if (list) listed = list;
    after(list !== null);
    // Drawn again only when that changes: a redraw sends a failed one again.
    if (failed === (list === null)) return;
    failed = list === null;
    redraw();
  });
}

/** A conversation saved when it changed: on this computer only, masked by Rust; emptied, Rust takes it out. Its turns as they are now. */
function persist(talk: Talk): string {
  const turns = talk.turns.map(turnOf);
  const json = JSON.stringify(turns);
  if (talk.gone || json === talk.sent) return json;
  talk.sent = json;
  void save({ id: talk.id, at_ms: Date.now(), turns }, () => !talk.gone, (ok) => {
    if (ok) talk.saved = json;
    // Not kept, and nothing newer on its way: sent again.
    else if (talk.sent === json) talk.sent = talk.saved;
  });
  return json;
}

/** Each one held saved when it changed; one not open, with nothing on its way and kept as it is, leaves memory: opened again, it is read from the file. */
function persistAll(): void {
  for (const talk of [...held.values()]) {
    const json = persist(talk);
    if (talk !== chat && talk.saved === json && !pending(talk)) held.delete(talk.id);
  }
}

async function loadChats(actions: TalkActions): Promise<void> {
  listed = [];
  listed = await api.talkChats().catch(() => []);
  actions.redraw();
}

/** Opening one, or "Nova conversa": the last asked is the one that opens. */
let opening = 0;

/** "Nova conversa": the bots start anew on their next question too. */
function newChat(): void {
  opening++;
  persist(chat);
  chat = fresh();
  held.set(chat.id, chat);
  listing = false;
  pinned = true;
}

/** A conversation as kept: its turns in words. */
function talkOf(kept: TalkChat): Talk {
  const talk: Talk = { id: kept.id, turns: [], sent: "", saved: "", gone: false, busy: 0 };
  talk.turns = kept.turns.map((turn) => ({ me: turn.me, files: turn.files ?? [], said: turn.said, tag: "", work: false, task: null, did: turn.did, owner: talk }));
  talk.sent = talk.saved = JSON.stringify(talk.turns.map(turnOf));
  return talk;
}

/** An earlier one, back: as held, with what is still on its way, else as kept; never one being deleted. */
async function openChat(id: number, actions: TalkActions): Promise<void> {
  if (deleting.has(id)) return;
  const turn = ++opening;
  const kept = held.get(id) ?? await queue(() => api.talkChat(id).catch(() => null)).then((one) => (one ? talkOf(one) : null));
  // Another asked meanwhile, or this one deleted: it does not open.
  if (!kept || turn !== opening || deleting.has(id)) return;
  persist(chat);
  chat = held.get(id) ?? kept;
  held.set(id, chat);
  listing = false;
  pinned = true;
  actions.redraw();
}

/** 🗑: out of the file at once, back with Desfazer. */
async function deleteChat(id: number, actions: TalkActions): Promise<void> {
  if (deleting.has(id)) return;
  deleting.add(id);
  const live = held.get(id);
  // Before its delete is queued: a save still waiting is not sent after it.
  if (live) live.gone = true;
  held.delete(id);
  // The open one, deleted on Ferlo's page (23/12): a new one in its place at once, so nothing more goes to it.
  const wasOpen = live !== undefined && live === chat;
  if (wasOpen) newChat();
  const gone = await queue(() => api.talkChatDelete(id).catch(() => null));
  deleting.delete(id);
  const back = (): void => {
    if (!live) return;
    live.gone = false;
    live.sent = live.saved = "";
    held.set(id, live);
  };
  if (!gone) {
    back();
    // Not deleted: open again, unless something was said in the new one meanwhile.
    if (wasOpen && live && chat.turns.length === 0) {
      held.delete(chat.id);
      chat = live;
      actions.redraw();
    }
    return;
  }
  listed = (listed ?? []).filter((one) => one.id !== id);
  actions.toast(t("talk.chats.deleted"), () => {
    back();
    // As it was kept, with its star; held, with what came for it meanwhile.
    void save(gone, () => true);
    if (live) persist(live);
    void queue(async () => actions.redraw());
  });
  actions.redraw();
}

interface Live {
  /** `null` while it works: `thinks` says what it does. */
  said: string | null;
  thinks?: string;
  tag: string;
  go: HTMLElement[];
  /** Its answer whole, with its links (23/12). */
  body?: HTMLElement[];
}

/** The JiraBot's question asked from here, as it stands now. */
function jiraNow(jira: JiraAsk, turn: Heard, actions: TalkActions): Live {
  const open = (kind: string): HTMLButtonElement => button(kind, `${t("talk.inJira")} ›`, () => {
    // Taken to the JiraBot: what it names opens there.
    if (jira.id !== null) lineJira.delete(jira.id);
    actions.jira.go();
  });
  if (jira.waiting) return { said: null, thinks: t("talk.jiraWaiting"), tag: t("talk.jiraTag"), go: [open("btn-neutral")] };
  if (jira.went === false) {
    if (!jira.busy) return { said: t("talk.jiraBusy"), tag: t("talk.jiraTag"), go: [open("btn-allow")] };
    // On another question: yours goes once it ends.
    return { said: t("talk.jiraOther"), tag: t("talk.jiraTag"), go: [open("btn-neutral"), button("btn-allow", t("talk.jiraWait"), () => void waitJira(jira, turn, actions))] };
  }
  const item = jiraOf(jira);
  if (!item) return { said: null, thinks: `${t("talk.jiraSaid")} ${t("jira.thinking")}`, tag: t("talk.jiraTag"), go: [] };
  const tag = item.changes.length > 0 ? t("talk.jiraTagChange") : t("talk.jiraTag");
  if (item.state === "reading" || item.state === "changing") return { said: null, thinks: `${t("talk.jiraSaid")} ${botDoing(item)}`, tag, go: [open("btn-allow")] };
  if (item.state === "asking") return { said: t("talk.jiraWaits"), tag, go: [open("btn-allow")] };
  // Ended, and seen here: its own balloon does not come after.
  if (latest(turn)) jiraTold(item.id);
  if (item.state === "failed") return { said: jiraError(item.error ?? ""), tag, go: [open("btn-allow")] };
  if (item.state === "refused") return { said: t("jira.refused"), tag, go: [open("btn-allow")] };
  if (item.state === "stopped") return { said: t("jira.stopped"), tag, go: [open("btn-allow")] };
  return { said: t("talk.jiraSaid"), tag, go: [open("btn-allow")], body: jiraLines([...item.answer, ...item.after]) };
}

/** The ObsidianBot's question asked from here. */
function obsNow(obs: ObsAsk, actions: TalkActions): Live {
  if (obs.error !== null) return { said: botError(obs.error), tag: t("talk.obsTag"), go: [] };
  const item = obsOf(obs);
  const open = button("btn-allow", `${t("talk.open")} ›`, () => {
    if (obs.conv === null) return;
    lineConvs.delete(obs.conv);
    actions.openBot(obs.conv);
  });
  if (!item || item.state === "reading") return { said: null, thinks: t("talk.obsAsked"), tag: t("talk.obsTag"), go: [] };
  const tag = item.read.length > 0 ? t("talk.obsRead", item.read.length) : t("talk.obsTag");
  if (item.state === "failed") return { said: botError(item.error ?? ""), tag, go: [open] };
  // Its [[links]] open their note, as in Notas.
  const body = item.said.blocks.length > 0 ? drawDoc(item.said, { link: actions.openNote }) : [el("p", undefined, item.answer)];
  if (!item.from_notes) body.push(el("p", "obs-hero-hint", t("obsbot.notFromNotes")));
  return { said: t("talk.obsSaid"), tag, go: [open], body };
}

/** A bot's whole answer, drawn as on its page. */
function bodyNode(body: HTMLElement[]): HTMLElement {
  const node = el("div", "jira-said peek-bot");
  node.append(...body);
  return node;
}

/** The task as the tasks read it: made only on "Criar a tarefa". */
function taskCard(does: Pick<Extract<Does, { kind: "task" }>, "text" | "title" | "priority" | "day" | "time">): HTMLElement {
  const node = el("div", "peek-card");
  const when = [does.day ? dayWords(does.day, nowHere()) : "", does.time ?? ""].filter(Boolean).join(" · ");
  node.append("✓ ", el("b", undefined, does.title || does.text), ...(when ? [` · ${when}`] : []));
  if (does.priority !== "normal") node.append(el("span", `peek-pri peek-pri--${does.priority}`, t(`tasks.priority.${does.priority}`)));
  return node;
}

/** What it does from here, and the examples a click puts on the line. */
function helpList(actions: TalkActions): HTMLElement[] {
  const list = el("ul", "peek-does");
  for (const [what, how] of HELP) {
    const row = el("li");
    row.append(el("b", undefined, t(what)), ...(how ? [t(how)] : []));
    list.append(row);
  }
  const chips = el("div", "peek-chips");
  for (const key of TRY) {
    const text = t(key);
    chips.append(button("jira-chip", text, () => {
      fillField("talk", text, text.length);
      actions.redraw();
    }));
  }
  return [list, chips];
}

/** The steps that ran, and the one running; then, once all ran, the cards that wait for your click. */
function chainNodes(runs: Run[], turn: Heard, change: () => HTMLButtonElement, actions: TalkActions): { body: HTMLElement[]; go: HTMLElement[] } {
  const list = el("ul", "peek-steps");
  const go: HTMLElement[] = [];
  for (const run of runs) {
    if (run.state === "wait" || !lined(run)) continue;
    const step = run.step;
    const seen = run.lost ? null : run.jira ? jiraNow(run.jira, turn, actions) : run.obs ? obsNow(run.obs, actions) : null;
    // Ended, and its bot's answer never seen (its conversation cleared meanwhile): it does not think again.
    if (seen && seen.said === null && run.state === "ran" && !(run.jira?.item ?? run.obs?.item)) lost(run);
    const live = run.lost ? null : seen;
    const running = live ? live.said === null : run.state === "run";
    const text = live ? (live.said ?? live.thinks ?? "") : running ? (step.do === "review" && step.number !== null ? t("talk.step.looking", step.number) : t("talk.thinking")) : run.said;
    const item = el("li", `peek-step${running ? " peek-step--run" : run.ok ? "" : " peek-step--off"}`);
    const mark = el("span", "peek-step-mark", running ? "•••" : run.ok ? "✓" : "–");
    mark.setAttribute("aria-hidden", "true");
    const words = el("div", "peek-step-words");
    words.append(el("span", undefined, text), ...(live?.body ? [bodyNode(live.body)] : []));
    item.append(mark, words);
    list.append(item);
    if (live && run.state === "ran") go.push(...live.go);
    const lead = run.state === "ran" ? goes(run) : null;
    if (lead) go.push(button("btn-neutral", `${lead.label} ›`, () => lead.go(actions)));
  }
  const body: HTMLElement[] = list.childElementCount > 0 ? [list] : [];
  if (runs.every((run) => run.state === "ran")) {
    body.push(...runs.flatMap((run) => cardOf(run, turn, change, actions) ?? []));
    const all = runs.filter(together);
    if (all.length > 1) go.push(button("btn-allow", t("talk.task.all", all.length), () => void changeEach(all, actions)));
  }
  return { body, go };
}

/** A step that changes something, on its card: done only on your click. */
function cardOf(run: Run, turn: Heard, change: () => HTMLButtonElement, actions: TalkActions): HTMLElement | null {
  const step = run.step;
  const ask = run.ask;
  if (run.did) return didCard(run, run.did, actions);
  let card: HTMLElement;
  let buttons: HTMLElement[];
  if (run.past && run.ok && step.do === "chats_delete") {
    const past = run.past;
    const count = pastCount(past);
    card = el("div", "peek-card peek-card--red peek-did");
    const whose = [["JiraBot", past.jira.length], ["ObsidianBot", past.obsidian.length], ["Ferlo", past.ferlo.length]] as const;
    card.append(el("b", undefined, t("own.chatsAsk", count)), el("small", undefined, whose.filter(([, n]) => n > 0).map(([name, n]) => `${name} ${n}`).join(" · ")), el("small", undefined, t("own.chatsForever")));
    buttons = [button("btn-deny", t("talk.task.go.task_delete"), () => void make(run, async () => {
      const gone = await deletePast(past, step);
      return gone === count ? `✓ ${t("own.chatsGone", gone)}` : t("own.chatsSome", gone, count);
    }, actions))];
  } else if (namesOwn(step) && run.ok && run.found && run.found.length > 0) {
    const [it] = run.found;
    if (it && run.sure && step.do === "agent_delete") {
      card = el("div", "peek-card peek-card--red peek-did");
      card.append(el("b", undefined, t("own.agentAsk", it.label)), el("small", undefined, it.about));
      buttons = [button("btn-deny", t("talk.task.go.task_delete"), () => void deleteAgent(run, it.id, actions))];
    } else {
      card = el("div", "peek-card", t("talk.step.which"));
      buttons = run.found.map((one) => pickButton(one, () => {
        run.found = [one];
        run.sure = true;
        void changeNamed(run, step).then(() => {
          persistAll();
          actions.redraw();
        });
        actions.redraw();
      }));
    }
  } else if (step.do === "task") {
    card = taskCard(step);
    buttons = [change(), button("btn-allow", t("talk.createTask"), () => void make(run, () => addTask(step.text), actions))];
  } else if (step.do === "note") {
    card = el("div", "peek-card peek-said--bot", step.text);
    buttons = [button("btn-allow", t("talk.keepNote"), () => void make(run, () => addNote(step.text), actions))];
  } else if (step.do === "agent") {
    card = el("div", "peek-card peek-said--bot", step.text);
    const send = (agent: RequestAgent) => () => void make(run, () => actions.toAgent(step.text, agent, turn.files).then((sent) => (sent ? `✓ ${t("talk.agentSent")}` : t("talk.agentKept")), () => t("talk.failed")), actions);
    buttons = [button("btn-neutral", t("talk.inCodex"), send("codex")), button("btn-allow", t("talk.inClaude"), send("claude-code"))];
  } else if (ask) {
    card = el("div", "peek-card", t("prs.ask.confirm", handles(ask.who), pullWhere(ask.pull), ask.login));
    buttons = [button("btn-allow", t("prs.ask.send"), () => void make(run, () => askReview(ask), actions))];
  } else if (changesTask(step) && run.found && run.found.length > 0) {
    const [one] = run.found;
    if (one && run.sure) {
      // The one: its name, when it is, and the change's button (red for a delete).
      const red = step.do === "task_delete";
      card = el("div", `peek-card${red ? " peek-card--red" : ""}`);
      card.append(t(`talk.task.ask.${step.do}`), " ", el("b", undefined, one.label), ...(one.about ? [" · ", el("small", undefined, one.about)] : []), ...(taskTo(step) ? [" → ", el("b", undefined, taskTo(step))] : []));
      buttons = [button(red ? "btn-deny" : "btn-allow", t(`talk.task.go.${step.do}`), () => void changeEach([run], actions))];
    } else {
      // Which one first, never guessed: picking only shows that one's card, with the change and its button.
      card = el("div", "peek-card", t("talk.task.which", step.text));
      buttons = run.found.map((it) => pickButton(it, () => {
        run.found = [it];
        run.sure = true;
        actions.redraw();
      }));
    }
  } else if (opensFound(step) && run.found && run.found.length > 0 && !run.sure) {
    card = el("div", "peek-card", t("talk.step.which"));
    buttons = run.found.map((one) => pickButton(one, () => void make(run, async () => {
      openFound(step, one.id, actions);
      return `✓ ${one.label}`;
    }, actions)));
  } else return null;
  const box = el("div", "peek-step-card");
  if (step.do === "agent") box.append(el("p", "peek-said", t("talk.agentAsk")));
  box.append(card);
  if (run.made !== null) {
    box.append(el("p", "peek-said", run.made || t("talk.making")));
    if (run.back) box.append(footOf(button("btn-neutral", t("talk.undo"), run.back)));
  } else {
    box.append(footOf(...buttons));
  }
  return box;
}

function footOf(...buttons: HTMLElement[]): HTMLElement {
  const foot = el("div", "peek-step-foot");
  foot.append(...buttons);
  return foot;
}

/** What it did to Ferlo itself: what, where it is or how it was, and Desfazer. */
function didCard(run: Run, did: Did, actions: TalkActions): HTMLElement {
  const box = el("div", "peek-step-card");
  const card = el("div", "peek-card peek-did");
  card.append(el("b", undefined, `${did.mark} ${did.title}`), el("small", undefined, did.sub));
  const go = did.go;
  const buttons = [
    ...(go ? [button("btn-neutral", `${t("talk.open")} ›`, () => ("agent" in go ? actions.openAgent(go.agent) : actions.openRule(go.rule)))] : []),
    ...(did.undo ? [button("btn-neutral", t("talk.undo"), () => void undoOwn(run, actions))] : []),
  ];
  box.append(card, ...(buttons.length > 0 ? [footOf(...buttons)] : []));
  return box;
}

/** An agent of yours deleted, on your click; its conversations stay, and Desfazer on its card keeps it again. */
async function deleteAgent(run: Run, id: string, actions: TalkActions): Promise<void> {
  const guide = myGuides().find((one) => one.id === id);
  await make(run, async () => {
    if (!guide || !(await dropGuide(id).then(() => true, () => false))) return t("own.failed");
    run.back = () => {
      run.back = null;
      void keepGuide(guide).then(() => { run.made = null; }, () => { run.made = t("own.undoFailed"); }).then(() => {
        persistAll();
        actions.redraw();
      });
      actions.redraw();
    };
    return `✓ ${t("ag.removed", guide.name)}`;
  }, actions);
}

/** A turn read back from the file: what you said, Ferlo's answer and what it did, in words. The bots' links are not kept: each would have to be checked again against your sites and the vault, as the live ones are. */
function keptNode(said: string, did: string[]): HTMLElement {
  const node = el("div", "peek-heard");
  if (said) node.append(el("p", "peek-said peek-said--bot", said));
  if (did.length > 0) {
    const list = el("ul", "peek-steps");
    for (const line of did) {
      const item = el("li", "peek-step");
      const mark = el("span", "peek-step-mark", "✓");
      mark.setAttribute("aria-hidden", "true");
      item.append(mark, el("span", undefined, line));
      list.append(item);
    }
    node.append(list);
  }
  return node;
}

/** Ferlo's answer to one turn; its tag only under the newest. */
function saidNode(now: Heard, actions: TalkActions): HTMLElement {
  if (now.did) return keptNode(now.said ?? "", now.did);
  const does = now.does;
  const live = does?.kind === "jira" ? jiraNow(does.jira, now, actions) : does?.kind === "obs" ? obsNow(does.obs, actions) : null;
  const words = live ? live.said : now.said;
  const node = el("div", "peek-heard");
  const said = el("p", `peek-said${words === null ? " peek-said--thinking" : ""}${live ? " peek-said--bot" : ""}`, words ?? live?.thinks ?? t("talk.thinking"));
  const foot = el("div", "peek-heard-foot");
  if (latest(now)) foot.append(el("span", "peek-tag", live?.tag ?? now.tag));
  const done = (): void => {
    drop(now);
    // Its only turn undone: saved empty, Rust takes it out of the file.
    persist(now.owner);
    actions.redraw();
  };
  if (now.task) {
    const id = now.task;
    foot.append(
      button("btn-neutral", t("talk.undo"), () => {
        void changeTasks({ do: "delete", id }).then(done);
      }),
      button("btn-neutral", `${t("talk.openTask")} ›`, () => actions.openTask(id)),
    );
  }
  const change = (): HTMLButtonElement => {
    const me = now.me;
    return button("btn-neutral", t("talk.change"), () => {
      done();
      fillField("talk", me, me.length);
      actions.redraw();
    });
  };
  const chain = does?.kind === "chain" ? chainNodes(does.runs, now, change, actions) : null;
  if (chain) foot.append(...chain.go);
  if (now.remind) foot.append(change(), button("btn-allow", t("talk.create"), () => void made(now, now.me, t("talk.remindSet"), "⏰", actions)));
  if (does?.kind === "task") foot.append(change(), button("btn-allow", t("talk.createTask"), () => void made(now, does.text, t("talk.taskSet"), "✓", actions)));
  if (live) foot.append(...live.go);
  if (does?.kind === "organize") {
    const me = now.me;
    foot.append(button("btn-allow", `${t("talk.inObs")} ›`, () => actions.organize(me)));
  }
  if (does?.kind === "note") {
    const path = does.path;
    foot.append(button("btn-allow", `${t("talk.open")} ›`, () => actions.openNote(path)));
  }
  if (now.work) {
    const me = now.me;
    foot.append(
      button("btn-neutral", t("talk.inCodex"), () => actions.toAgent(me, "codex", now.files, me)),
      button("btn-allow", t("talk.inClaude"), () => actions.toAgent(me, "claude-code", now.files, me)),
    );
  }
  const body = does?.kind === "task" ? [taskCard(does)]
    : does?.kind === "help" ? [said, ...helpList(actions)]
    : chain ? [...(words ? [said] : []), ...chain.body]
    : [said, ...(live?.body ? [bodyNode(live.body)] : [])];
  node.append(...body, ...(foot.childElementCount > 0 ? [foot] : []));
  return node;
}

/** The turns one under the other, as the other chats: yours at the right; it stays at the last until you scroll up. */
function threadNode(actions: TalkActions): HTMLElement {
  const thread = el("div", "peek-thread");
  thread.setAttribute("role", "log");
  thread.setAttribute("aria-label", t("talk.ferloLabel"));
  for (const turn of chat.turns) {
    const mine = el("div", "jira-mine");
    mine.append(...attachedNode(turn.files), el("div", "hist-you jira-you", turn.me));
    thread.append(mine, saidNode(turn, actions));
  }
  thread.addEventListener("scroll", () => {
    pinned = thread.scrollHeight - thread.scrollTop - thread.clientHeight < 12;
    scrolled = thread.scrollTop;
  });
  // Drawn anew on every redraw: put back before it is painted.
  requestAnimationFrame(() => {
    thread.scrollTop = pinned ? thread.scrollHeight : scrolled;
  });
  return thread;
}

/** "Conversas": the earlier ones, each with its ☆ and 🗑. */
const listNode = (others: TalkListed[], actions: TalkActions): HTMLElement =>
  chatList("talk", others.map((one) => ({
    ...one,
    on: one.id === chat.id,
    open: () => void openChat(one.id, actions),
    setStar: (on) => void starChat(one.id, on, actions),
    remove: () => void deleteChat(one.id, actions),
  })));

async function starChat(id: number, on: boolean, actions: TalkActions): Promise<void> {
  const list = await queue(() => api.talkChatStar(id, on).catch(() => null));
  if (list) listed = list;
  actions.redraw();
}

/** Every one deleted in Settings: nothing held here is saved again. */
export function chatsCleared(): void {
  for (const one of held.values()) one.gone = true;
  held.clear();
  chat = fresh();
  held.set(chat.id, chat);
  opening++;
  listed = [];
  listing = false;
}

/** Drawn: the list read once, and the bots' answers, which come with their events, saved in whichever conversation asked. */
function keepUp(actions: TalkActions): void {
  redraw = actions.redraw;
  if (listed === null) void loadChats(actions);
  persistAll();
}

/**
 * Ferlo's page (23/12): the same conversation as the line's, whole (or what
 * it does, before the first turn); every one kept beside it, the open one
 * marked; and a new one. One store for both: nothing here is its own.
 */
export function pageParts(actions: TalkActions): { thread: HTMLElement[]; chats: HTMLElement; failed: boolean; turns: number } {
  keepUp(actions);
  listing = false;
  const thread = chat.turns.length > 0 ? [threadNode(actions)] : [el("p", "peek-said", t("talk.help.intro")), ...helpList(actions)];
  return { thread, chats: listNode(listed ?? [], actions), failed, turns: chat.turns.length };
}

/** "Nova conversa", from the page. */
export const startChat = (): void => newChat();

/** The conversation under the line (23/12): its turns, or the earlier ones; "Conversas" and "Nova conversa" under them. `null` with nothing to show. */
export function heardNode(actions: TalkActions): HTMLElement | null {
  keepUp(actions);
  const others = (listed ?? []).filter((one) => one.id !== chat.id);
  if (others.length === 0) listing = false;
  if (chat.turns.length === 0 && others.length === 0) return null;
  const node = el("div", "peek-chat");
  if (listing) node.append(listNode(others, actions));
  else if (chat.turns.length > 0) node.append(threadNode(actions));
  if (failed) node.append(el("p", "ask-error", t("talk.chats.failed")));
  const bar = el("div", "peek-chat-bar");
  if (others.length > 0) {
    const list = button(`btn-neutral peek-chat-btn${listing ? " on" : ""}`, t("talk.chats.list", others.length), () => {
      listing = !listing;
      actions.redraw();
    });
    list.setAttribute("aria-expanded", String(listing));
    bar.append(list);
  }
  if (chat.turns.length > 0) {
    bar.append(button("btn-neutral peek-chat-btn", `+ ${t("talk.chats.new")}`, () => {
      newChat();
      actions.redraw();
    }));
  }
  node.append(bar);
  node.addEventListener("click", (event) => event.stopPropagation());
  return node;
}
