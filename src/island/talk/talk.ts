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

import { attachError } from "../attach/attach";
import { t } from "../../shared/i18n";
import { api, type BotItem, type JiraItem, type PullRequest, type RequestAgent, type SecKind, type SettingsPage, type TalkPage, type TalkStep, type Task, type Attached } from "../../shared/ipc";
import { myGuides } from "../agents/agents";
import { riskLine } from "../github/analysis";
import { recentDocs } from "../jira/doc";
import { askJira, type JiraActions, jiraAsking, jiraBusy, jiraItem } from "../jira/jira";
import { botItems, errorWords as botError } from "../notes/bot";
import { vaultNotes } from "../notes/notes";
import { pullWhere } from "../notices/notices";
import { nowHere, tasksNow } from "../tasks/store";
import { metaWords } from "../tasks/words";
import { type Did, guideSay, makeAgent, type Past, pastCount, protect, setOwn, toldNow } from "./own";
import { state } from "./state";
import { changeEach, changeNamed, doOwn, find, findCard, findReview, foundSaid, goes, pageName, pastOf, settingsName, starCards, starNotes, together, waits } from "./steps";
import { persist, turnOf } from "./kept";

export { chatsCleared, heardNode, pageParts, startChat } from "./draw";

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
export interface JiraAsk {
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
export interface ObsAsk {
  conv: number | null;
  /** Why it could not be asked. */
  error: string | null;
  /** Its last answer's id when this was asked. */
  after: number;
  item: BotItem | null;
}

/** What else it shows under the line (21/12). */
export type Does =
  | { kind: "help" }
  | { kind: "jira"; jira: JiraAsk }
  | { kind: "obs"; obs: ObsAsk }
  | { kind: "organize" }
  | { kind: "note"; path: string }
  | { kind: "task"; text: string; title: string; priority: Task["priority"]; day: string | null; time: string | null }
  | { kind: "chain"; runs: Run[] };

/** A step the model chose, as it runs here (22/12). */
export interface Run {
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
export interface Found {
  id: string;
  label: string;
  about: string;
}

/** Found, at most: more say only the first ones. */
export const PICKS = 5;
export type TaskStep = Extract<TalkStep, { do: `task_${string}` }>;
export const changesTask = (step: TalkStep): step is TaskStep => step.do.startsWith("task_");
/** A step on something of Ferlo's its words name: a favorite, an agent of yours. */
export type PastStep = Extract<TalkStep, { do: "chats_delete" }>;
export type NamedStep = Extract<TalkStep, { do: "fav" | "agent_change" | "agent_delete" }>;
export const namesOwn = (step: TalkStep): step is NamedStep => step.do === "fav" || step.do === "agent_change" || step.do === "agent_delete";
/** A step that opens what it names, by itself once it is only one. */
export const opensFound = (step: TalkStep): boolean => step.do === "open_note" || step.do === "open_card" || step.do === "pr";

/** One turn: what you said and what Ferlo answered. */
export interface Heard {
  me: string;
  /** The part of `me` you wrote yourself: what you pasted is not yours to ask with. */
  typed: string;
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
export interface Talk {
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

/** The turns the model gets with a new line, as Rust keeps them (`ferlo_core::talk::chats::HISTORY`). */
const HISTORY = 10;
/** The help's examples: a click puts one on the line. */
export const TRY = ["talk.try.cards", "talk.try.task", "talk.try.notes", "talk.try.organize"] as const;
export const HELP = [["talk.help.tasks", "talk.help.tasksDo"], ["talk.help.notes", "talk.help.notesDo"], ["talk.help.jira", "talk.help.jiraDo"], ["talk.help.agents", "talk.help.agentsDo"], ["talk.help.more", null]] as const;

/** The open one, and those left with something on their way or not kept yet: what comes for them goes there, and they open again as they are. */
export const held = new Map<number, Talk>([[state.chat.id, state.chat]]);
/** Being deleted: not opened, nor a read of it that started before. */
export const deleting = new Set<number>();
/** The ObsidianBot's and the JiraBot's conversation of each of Ferlo's: another conversation starts them anew. In memory: Ferlo started again, they start anew. */
const obsConvs = new Map<number, number>();
const jiraConvs = new Map<number, number>();
/** The ObsidianBot's conversations the line asked on, with the turn and its last answer's id then. */
export const lineConvs = new Map<number, { turn: Heard; after: number }>();
/** The same for the JiraBot's questions, by the id it gave them. */
export const lineJira = new Map<number, Heard>();

/** Its conversation's newest: a newer line there stops its chain; another conversation opened does not (it goes on and saves there). */
export const current = (turn: Heard): boolean => !turn.owner.gone && turn.owner.turns.at(-1) === turn;
/** The same, in the open conversation: only then what it names opens beside. */
export const latest = (turn: Heard): boolean => turn.owner === state.chat && current(turn);
const alive = (turn: Heard): boolean => !turn.owner.gone && turn.owner.turns.includes(turn);

/** `job` counted as on its way for `talk`: it stays in memory until it ends. */
export async function busy<T>(talk: Talk, job: () => Promise<T>): Promise<T> {
  talk.busy++;
  try {
    return await job();
  } finally {
    talk.busy--;
  }
}

export function drop(turn: Heard): void {
  turn.owner.turns = turn.owner.turns.filter((one) => one !== turn);
}

/** Handled here: `true`; `false` only for the caller's old path, unused since work is asked first (21/12). */
export async function hear(prompt: string, actions: TalkActions, aiOff = false, files: Attached[] = [], typed = ""): Promise<boolean> {
  // The conversation it was said in, whichever is opened while it is read.
  const owner = state.chat;
  return busy(owner, () => hearIn(owner, prompt, actions, aiOff, files, typed));
}

async function hearIn(owner: Talk, prompt: string, actions: TalkActions, aiOff: boolean, files: Attached[], typed: string): Promise<boolean> {
  const before = owner.turns.slice(-HISTORY).map(turnOf);
  // With files, only the model can tell what is asked.
  const intent = files.length > 0 ? { kind: "question" as const } : await api.talkRead(prompt, nowHere(), before.length > 0).catch(() => null);
  const noAi = t("talk.noAi");
  const now: Heard = { me: prompt, typed, files, said: null, tag: noAi, work: false, task: null, owner };
  const set = (part: Partial<Heard>): void => {
    Object.assign(now, part);
  };
  owner.turns.push(now);
  state.listing = false;
  state.pinned = true;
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

export const jiraAsk = (text: string): JiraAsk => ({ text, went: null, busy: false, waiting: false, id: null, item: null });

/** On this conversation's JiraBot conversation while that is the one on its screen (Rust checks, 23/12); else it starts a new one. */
export async function askJiraHere(jira: JiraAsk, turn: Heard, actions: TalkActions): Promise<void> {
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
export async function waitJira(jira: JiraAsk, turn: Heard, actions: TalkActions): Promise<void> {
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
export async function until(done: () => boolean, still: () => boolean): Promise<boolean> {
  for (let waited = 0; still() && !done() && waited < BOT_WAIT_MS; waited += POLL_MS) {
    await new Promise((go) => window.setTimeout(go, POLL_MS));
  }
  return done();
}

export function lost(run: Run): void {
  run.lost = true;
  run.ok = false;
  run.said = t("talk.failed");
}

/** Its answer: the first after it in that conversation, kept once seen (the conversation may be cleared in Notas). */
export function obsOf(obs: ObsAsk): BotItem | null {
  const found = obs.conv === null ? undefined : botItems().find((one) => one.conv === obs.conv && one.id > obs.after);
  if (found) obs.item = found;
  return obs.item;
}

/** Its answer: the JiraBot's question with the id it gave; as last seen once its conversation was put away. */
export function jiraOf(jira: JiraAsk): JiraItem | null {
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

export const jiraEnded = (jira: JiraAsk): boolean => {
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
export function pending(talk: Talk): boolean {
  return talk.busy > 0 || talk.turns.some(({ does }) => {
    if (does?.kind === "jira") return jiraOpen(does.jira);
    if (does?.kind === "obs") return obsOpen(does.obs);
    return does?.kind === "chain" && does.runs.some((run) => run.made === "" || (!run.lost && ((run.jira !== null && jiraOpen(run.jira)) || (run.obs !== null && obsOpen(run.obs)))));
  });
}

/** The open conversation waits for an answer, Ferlo's or a bot's. */
export const talkPending = (): boolean => pending(state.chat);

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

/** The JiraBot's question `id` is the line's newest: its balloon gives way (mode.ts); another question's does not. */
export function hearsJira(id: number): boolean {
  const does = state.chat.turns.at(-1)?.does;
  return (does?.kind === "jira" && does.jira.id === id) || (does?.kind === "chain" && does.runs.some((run) => run.jira?.id === id));
}
/** The same for the ObsidianBot's conversation: one this conversation asked on. */
export const hearsBot = (conv: number): boolean => obsConvs.get(state.chat.id) === conv;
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
