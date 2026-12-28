import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, type JiraFav, type SettingsPage, type TalkPage, type TalkStep, type Task, type TaskChange } from "../../shared/ipc";
import { openDoc, recentDocs } from "../jira/doc";
import { jiraFavs } from "../jira/favs";
import { favOf } from "../jira/home";
import { errorWords as botError } from "../notes/bot";
import { vaultNotes } from "../notes/notes";
import { pullWhere } from "../notices/notices";
import { savedOrder } from "../side/sort";
import { changeTasks, nowHere, plain as plainTask, taskOf } from "../tasks/store";
import { dayWords, metaWords } from "../tasks/words";
import { named } from "./find";
import { changeAgent, type Did, favCard, favNote, type Past, pastBots, pastCount } from "./own";
import { askJiraHere, busy, changesTask, current, type Found, type Heard, held, jiraAsk, jiraEnded, jiraOf, type NamedStep, namesOwn, opensFound, type PastStep, pending, PICKS, type Run, type TalkActions, type TaskStep, until } from "./talk";
import { state } from "./state";
import { persist, persistAll, queue } from "./kept";

/** Changed at once, said on its card; refused, why on its line. */
export async function doOwn(run: Run, job: () => Promise<Did>): Promise<void> {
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
export const starNotes = (on: boolean): Found[] => vaultNotes().filter((note) => on || savedOrder("notes").includes(note.path)).map((note) => ({ id: note.path, label: note.title, about: note.path }));
const cards = (): JiraFav[] => [...new Map([...recentDocs().map(({ doc }) => favOf(doc)), ...jiraFavs()].map((fav) => [fav.url, fav])).values()];
const cardFound = (fav: JiraFav): Found => ({ id: fav.url, label: [fav.key, fav.title].filter(Boolean).join(" "), about: "" });
export const starCards = (on: boolean): Found[] => (on ? cards() : jiraFavs()).map(cardFound);

/** As long as a card takes to be read, once the JiraBot found it. */
const READ_MS = 20_000;
/** One not opened lately: the JiraBot opens it beside, and that is the one. */
export async function findCard(run: Run, text: string, turn: Heard, actions: TalkActions): Promise<void> {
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
export async function changeNamed(run: Run, step: NamedStep): Promise<void> {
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
export async function undoOwn(run: Run, actions: TalkActions): Promise<void> {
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
    return one.id !== state.chat.id && !one.star && !(live && pending(live)) && (days === null || one.at_ms < Date.now() - days * 86_400_000);
  }).map((one) => one.id);
}

export const pastOf = async (step: PastStep): Promise<Past> => ({ ...await pastBots(step.of, step.days), ferlo: step.of.includes("ferlo") ? await oldTalks(step.days) : [] });

/** Each deleted, one by one; how many went. One starred or opened since it was counted stays. */
export async function deletePast(counted: Past, step: PastStep): Promise<number> {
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
    if (id === state.chat.id) throw new Error("open");
    const live = held.get(id);
    if (live) live.gone = true;
    held.delete(id);
    await queue(() => api.talkChatDelete(id));
    state.listed = (state.listed ?? []).filter((one) => one.id !== id);
  });
  return gone;
}

/** What `words` name among `all`, the first `PICKS`: `false` for none. */
export function find(run: Run, all: Found[], words: string): boolean {
  const { found, sure } = named(all, words, (one) => one.label);
  run.found = found.slice(0, PICKS);
  run.sure = sure && found.length === 1;
  return run.found.length > 0;
}

/** "Abrindo …" for the one surely found, "qual?" otherwise; `none` without any. */
export function foundSaid(run: Run, none: string): string {
  const [one] = run.found ?? [];
  if (!one) return none;
  return run.sure ? t("talk.step.opening", one.label) : t("talk.step.which");
}

export const settingsName = (page: SettingsPage): string => `${t("tabs.settings")} › ${t(`nav.${page}`)}`;

/** A page by the name the sidebar gives it. */
export const pageName = (page: TalkPage): string => (page === "jira" ? t("side.jira") : page === "ferlo" ? "Ferlo" : t(`tabs.${page}`));

/** Opened: what a step found, on your click among several or by itself when only one. */
export function openFound(step: TalkStep, id: string, actions: TalkActions): void {
  if (step.do === "open_note") actions.openNote(id);
  else if (step.do === "open_card") void openDoc(id);
  else if (step.do === "pr") actions.openPull(id);
}

/** One of several found, its name and what tells it from the others. */
export function pickButton(one: Found, go: () => void): HTMLButtonElement {
  const pick = button("btn-neutral peek-pick", "", go);
  pick.append(el("span", undefined, one.label), ...(one.about ? [el("small", undefined, one.about)] : []));
  return pick;
}

/** Your pull request and who each name is, asked of GitHub as the PR card does; nothing is asked of them yet. */
export async function findReview(run: Run, number: number | null, names: string[], actions: TalkActions): Promise<void> {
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
export const waits = (run: Run): boolean => run.made === null && (run.step.do === "task" || run.step.do === "note" || run.step.do === "agent" || run.ask !== null
  || (changesTask(run.step) && (run.found?.length ?? 0) > 0) || (opensFound(run.step) && (run.found?.length ?? 0) > 0 && !run.sure)
  || carded(run));
/** Something of Ferlo's named, or conversations counted, not done yet: on its card. */
const carded = (run: Run): boolean => !run.did && run.ok && ((namesOwn(run.step) && (run.found?.length ?? 0) > 0) || (run.past !== null && pastCount(run.past) > 0));
/** Shown as a line ("✓ …"); the rest are only cards: a task to change is a line only when none was found. */
export const lined = (run: Run): boolean => run.step.do !== "task" && run.step.do !== "note" && run.step.do !== "agent" && !run.did && !carded(run) && !(changesTask(run.step) && (run.found?.length ?? 0) > 0);

/** Where a step leads, a button in the foot; `auto`, it opens there by itself once the steps ran. */
export function goes(run: Run): { label: string; go: (actions: TalkActions) => void; auto: boolean } | null {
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
export async function make(run: Run, go: () => Promise<string>, actions: TalkActions): Promise<void> {
  if (run.made !== null) return;
  run.made = "";
  actions.redraw();
  run.made = await go();
  persistAll();
  actions.redraw();
}

export async function addTask(text: string): Promise<string> {
  const view = await changeTasks({ do: "add", text }).catch(() => null);
  const task = view?.added ? taskOf(view.added.id) : undefined;
  return task ? `✓ ${t("talk.taskSet")} ${[task.title, metaWords(task, nowHere())].filter(Boolean).join(" · ")}` : t("talk.failed");
}

export const addNote = (text: string): Promise<string> =>
  api.notesQuick(text, nowHere().slice(0, 16)).then((note) => `✓ ${t("talk.noted", note.folder ? `${note.folder}/${note.title}` : note.title)}`, (why: unknown) => botError(String(why)));

export function askReview(ask: NonNullable<Run["ask"]>): Promise<string> {
  const who = handles(ask.who);
  const where = pullWhere(ask.pull);
  return api.githubAskReview(ask.login, ask.pull.url, ask.pull.node_id ?? "", ask.who).then(() => t("prs.ask.said", who, where), (error: unknown) => t("prs.ask.failed", fromRust(String(error))));
}

export const handles = (list: string[]): string => list.map((login) => `@${login}`).join(", ");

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
export const taskTo = (step: TaskStep): string => (step.do === "task_edit" ? editWords(step) : "to" in step ? step.to : "");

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
export async function changeEach(runs: Run[], actions: TalkActions): Promise<void> {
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
export const together = (run: Run): boolean => run.made === null && run.state === "ran" && run.sure && run.found?.length === 1 && changesTask(run.step) && run.step.do !== "task_delete";

/** A reminder or a task made, on your click: said by the mascot too, when it can; on its turn, `mark` before it. */
let making = false;
export async function made(turn: Heard, text: string, word: string, mark: string, actions: TalkActions): Promise<void> {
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
