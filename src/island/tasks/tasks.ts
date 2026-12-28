/**
 * Tasks (#307): the field that reads a sentence, the list, the agenda, and a
 * task open in the side panel, a step of it too (20/12). View helpers only:
 * what a sentence means, when a task is told and what a click does to it are
 * Rust's.
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, MEETING_LEADS, type Task, type TaskLink, type TaskWhen } from "../../shared/ipc";
import { focusOnDraw, keepFocus } from "../history/history";
import { dropField, fieldText, fillField, textField } from "../notices/field";
import { panelSaved, sidePanel } from "../panel/panel";
import { againMinutes } from "./reminder";
import { changeTasks, nowHere, plain, type SeenTask, taskOf, tasksFailed, tasksNow } from "./store";
import { columns, FIRST_HOUR, hourAt, LAST_HOUR } from "./when";
import { dayWords, leadWords, metaWords, rowWords, TONE, weekday } from "./words";

export interface TaskActions {
  redraw: () => void;
  /** A word at the section's foot, with Undo when there is a way back. */
  toast: (text: string, back?: () => void) => void;
  /** Lights a task's row, in sight. */
  light: (id: string) => void;
  lit: (id: string) => boolean;
  /** Opens what a task is tied to. */
  follow: (link: TaskLink) => void;
  /** What is in sight to tie one to. */
  links: () => TaskLink[];
  /** Before a line goes: once it did, the keys go on to the next one. */
  onward: () => () => void;
}

const PRIORITIES = ["normal", "important", "urgent"] as const;
const REPEATS = [null, "daily", "weekdays", "weekly"] as const;
const GROUPS: readonly TaskWhen[] = ["late", "today", "tomorrow", "soon", "none", "done"];
/** The done ones drawn at once; the rest, on a click. */
const DONE_SHOWN = 5;
/** What is written goes to the file this long after the last key. */
const SAVE_MS = 800;
const NEW = "task new";

let layout: "list" | "agenda" = "list";
/** The agenda's day, counted from today. */
let dayAt = 0;
/** The task open, by its id, and what of it is. */
let open: string | null = null;
/** The step of it open in the panel, by its place. */
let stepAt: number | null = null;
let linking = false;
let allDone = false;
/** The agenda's empty hour clicked: the field writes there. */
let slot: { day: string; time: string } | null = null;
/** Written in a step, with its name when the writing began (`from`): the file may move it meanwhile. */
type StepTyped = { text?: string; note?: string; from: string };
/** Written in the open task, not saved yet; a step's, by its place. */
let typed: { title?: string; note?: string; steps?: Record<number, StepTyped> } = {};
let saving: number | undefined;

const FIELDS = ["name", "note", "step", "stepname", "stepnote"] as const;
const field = (id: string, name: (typeof FIELDS)[number]): string => `task ${name} ${id}`;

/** The last save, while it is on its way. */
let flying: Promise<boolean> | null = null;

/** Saves the open task with what is written in it, over what it is by then; `false` when it could not: what was written stays. */
async function save(changes?: (task: Task) => Partial<Task>): Promise<boolean> {
  window.clearTimeout(saving);
  const id = open;
  const task = id === null ? undefined : taskOf(id);
  const words = typed;
  typed = {};
  if (!task || (!changes && Object.keys(words).length === 0)) return flying ?? true;
  // A name wiped out stays what it was, a step's too.
  const { title, steps: stepsTyped, ...rest } = words;
  const going: Promise<boolean> = changeTasks(() => {
    const now = plain(taskOf(task.id) ?? task);
    const edits = new Map<number, StepTyped>();
    for (const [place, was] of Object.entries(stepsTyped ?? {})) {
      // By its place, unless the file moved it meanwhile and its name shows where; a name just saved is not found: its place.
      const at = Number(place);
      const moved = now.steps[at]?.text === was.from ? -1 : now.steps.findIndex((s) => s.text === was.from);
      edits.set(moved >= 0 ? moved : at, was);
    }
    const steps = now.steps.map((step, at) => {
      const was = edits.get(at);
      return was ? { ...step, ...(was.note === undefined ? {} : { note: was.note }), ...(was.text?.trim() ? { text: was.text } : {}) } : step;
    });
    return { do: "edit", task: { ...now, ...rest, steps, ...(title?.trim() ? { title } : {}), ...changes?.({ ...now, steps }) } };
  }).then((kept) => {
    if (!kept && open === id) typed = { ...words, ...typed };
    if (flying === going) flying = null;
    if (kept && Object.keys(typed).length === 0) panelSaved(true);
    return kept !== null;
  });
  flying = going;
  return going;
}

/** The task at `id` open, or none; one not saved stays open, with why. */
function turnTo(id: string | null, actions: TaskActions): void {
  const turn = (): void => {
    if (open !== null) for (const name of FIELDS) dropField(field(open, name));
    open = id;
    stepAt = null;
    linking = false;
  };
  if (!flying && Object.keys(typed).length === 0) turn();
  else void save().then((kept) => {
    // Gone meanwhile: nothing to keep it for.
    if (kept || (open !== null && !taskOf(open))) turn();
    actions.redraw();
  });
}

/** The island closed: an hour picked in the agenda was for that look. */
export function tasksClosed(): void {
  slot = null;
  dayAt = 0;
  allDone = false;
}

/** Esc: the open task closes; `false` when none is. */
export function closeTask(actions: TaskActions): boolean {
  if (open === null) return false;
  // A step open goes back to its task first.
  if (stepAt !== null) {
    focusOnDraw(`task step go ${open} ${stepAt}`);
    stepAt = null;
    actions.redraw();
    return true;
  }
  focusOnDraw(`task ${open}`);
  turnTo(null, actions);
  actions.redraw();
  return true;
}

/** From the reminder, Home or a line: the list, with that task open and lit. */
export function openTask(id: string, actions: TaskActions): void {
  layout = "list";
  if (open !== id) turnTo(id, actions);
  actions.light(id);
}

/** Done, or to do again, with the way back. */
export async function setDone(task: SeenTask, done: boolean, actions: TaskActions): Promise<void> {
  if (open === task.id) await save();
  const before = plain(taskOf(task.id) ?? task);
  const onward = actions.onward();
  const view = await changeTasks({ do: "done", id: task.id, done });
  if (view && done) {
    const next = view.tasks.find((one) => one.id === task.id);
    const again = next && !next.done && next.day ? ` · ${t("tasks.next", dayWords(next.day, nowHere()))}` : "";
    if (!again && open === task.id) turnTo(null, actions);
    actions.toast(`${t("needs.doneSay", task.title)}${again}`, restore(before, actions));
  } else actions.redraw();
  onward();
}

const restore = (task: Task, actions: TaskActions) => (): void => {
  void changeTasks({ do: "restore", task }).then(actions.redraw);
};

/** Put off to tomorrow, with the way back. */
export async function toTomorrow(task: SeenTask, actions: TaskActions): Promise<void> {
  const before = plain(task);
  if (await changeTasks({ do: "tomorrow", id: task.id })) actions.toast(t("tasks.toTomorrowSay", task.title), restore(before, actions));
  else actions.redraw();
}

async function remove(task: SeenTask, actions: TaskActions): Promise<void> {
  if (!(await save())) {
    actions.redraw();
    return;
  }
  const before = plain(taskOf(task.id) ?? task);
  turnTo(null, actions);
  if (await changeTasks({ do: "delete", id: task.id })) actions.toast(t("tasks.deletedSay", task.title), restore(before, actions));
  else actions.redraw();
}

/** The sentence written becomes a task, lit where it went. */
async function add(text: string, actions: TaskActions): Promise<void> {
  if (!text.trim()) return;
  const view = await changeTasks(slot ? { do: "add_at", text, ...slot } : { do: "add", text });
  if (!view?.added) {
    actions.redraw();
    return;
  }
  const { id, moved } = view.added;
  slot = null;
  fillField(NEW, "", 0);
  const task = taskOf(id);
  // In the agenda, its day comes in sight.
  const at = view.agenda.findIndex((day) => day.ids.includes(id));
  if (layout === "agenda" && at >= 0) dayAt = at;
  actions.light(id);
  if (moved && task?.time) actions.toast(t("tasks.moved", task.time));
  else actions.redraw();
}

/** Why the last change did not go: under the field, and where the open task was being changed. */
const failure = (): HTMLElement[] => {
  const why = tasksFailed();
  return why ? [el("p", "box-error task-error", why)] : [];
};

/** The section: its head, the field, and the list or the agenda. */
export function taskItems(actions: TaskActions): HTMLElement[] {
  const words = el("div");
  words.append(el("h2", undefined, t("tabs.tasks")), el("p", undefined, t(layout === "list" ? "tasks.aboutList" : "tasks.aboutAgenda")));
  const head = el("div", "main-head");
  const file = button("task-file", t("tasks.file"), showFile);
  head.append(words, file);
  const line = el("div", "task-new");
  // The field, with ↵ in it (21/12).
  const ask = el("div", "task-ask");
  const write = textField(NEW, {
    placeholder: slot ? t("tasks.newAt", slot.time) : t("tasks.new"),
    label: t("tasks.newLabel"),
    max: 500,
    line: true,
    onInput: () => undefined,
    onSubmit: () => void add(write.value, actions),
    onEscape: () => {
      slot = null;
      fillField(NEW, "", 0);
      write.blur();
      actions.redraw();
    },
  });
  const enter = el("span", "task-kbd", "↵");
  enter.setAttribute("aria-hidden", "true");
  ask.append(write, enter);
  line.append(ask);
  if (slot) {
    const at = button("task-chip", `${dayWords(slot.day, nowHere())} · ${slot.time} ×`, () => {
      slot = null;
      actions.redraw();
    });
    at.setAttribute("aria-label", t("tasks.slotOff"));
    line.append(at);
  }
  line.append(pills(t("tasks.layout"), "layout", [["list", t("tasks.list")], ["agenda", t("tasks.agenda")]], layout, (one) => {
    layout = one;
    actions.redraw();
  }));
  return [head, line, ...failure(), ...(layout === "list" ? list(actions) : agenda(actions))];
}

function list(actions: TaskActions): HTMLElement[] {
  const { tasks } = tasksNow();
  if (tasks.length === 0) {
    const none = el("div", "task-none");
    none.append(el("b", undefined, t("tasks.none")), ...([1, 2, 3] as const).map((n) => el("p", undefined, t(`tasks.example${n}`))));
    return [none];
  }
  return GROUPS.flatMap((when) => {
    const group = tasks.filter((task) => task.when === when);
    if (group.length === 0) return [];
    const shown = when === "done" && !allDone ? group.slice(0, DONE_SHOWN) : group;
    const rows = el("div", "task-rows");
    for (const task of shown) rows.append(...taskRow(task, actions));
    if (shown.length < group.length) {
      rows.append(button("btn-text", t("home.more", group.length - shown.length), () => {
        allDone = true;
        actions.redraw();
      }));
    }
    return [el("div", "main-title", `${t(`tasks.group.${when}`)} · ${group.length}`), rows];
  });
}

function circle(className: string, done: boolean, label: string, act: () => void, key: string): HTMLElement {
  const node = keepFocus(button(`task-circle ${className}`, done ? "✓" : "", act), key);
  node.setAttribute("role", "checkbox");
  node.setAttribute("aria-checked", String(done));
  node.setAttribute("aria-label", label);
  return node;
}

/** A task's line: a click opens it in the side panel, and the next one closes it. `go`, where its click leads, when not to itself. */
export function taskRow(task: SeenTask, actions: TaskActions, go?: () => void): HTMLElement[] {
  const shown = !go && open === task.id && !task.done;
  // Just written, it flashes (21/12): `lit` keeps time across redraws.
  const row = el("div", `task tone-${TONE[task.priority]}${task.done ? " task--done" : ""}${shown ? " task--open" : ""}${actions.lit(task.id) ? " lit task--flash" : ""}`);
  row.append(circle("", task.done !== null, t("tasks.check", task.title), () => void setDone(task, task.done === null, actions), `task check ${task.id}`));
  const turn = (): void => {
    if (task.done) return;
    turnTo(shown ? null : task.id, actions);
    actions.redraw();
  };
  const body = keepFocus(button("task-go", "", go ?? turn), `task ${task.id}`);
  body.append(el("b", undefined, task.title));
  row.append(body);
  if (!go && !task.done) body.setAttribute("aria-expanded", String(shown));
  // In icons (21/12); in words under the pointer. Late, only its day in red.
  const now = nowHere();
  const meta = el("small");
  meta.title = metaWords(task, now);
  rowWords(task, now).forEach((word, i) => meta.append(...(i > 0 ? [" · "] : []), i === 0 && task.when === "late" && task.day ? el("span", "late", word) : word));
  body.append(meta);
  if (task.done) return [row];
  if (task.priority !== "normal") row.append(el("span", "task-tag", t(`tasks.priority.${task.priority}`)));
  const link = task.links[0];
  // Its number alone: the line is the task's.
  if (link && !go) row.append(chip(link, actions, link.kind === "note" ? link.label : link.label.split(" ")[0]));
  if (!go && task.when !== "tomorrow") {
    const later = button("task-later", t("tasks.toTomorrow"), () => void toTomorrow(task, actions));
    later.setAttribute("aria-label", `${t("tasks.toTomorrow")} · ${task.title}`);
    row.append(later);
  }
  return [row];
}

const linkWords = ({ kind, label }: TaskLink, shown = label): string => `${t(`tasks.link.${kind}`)} ${shown}`;
const chip = (link: TaskLink, actions: TaskActions, shown?: string): HTMLElement => {
  const node = button("task-chip task-link", `${linkWords(link, shown)} ›`, () => actions.follow(link));
  node.title = link.label;
  return node;
};

/** What you write is kept a moment after you stop; only a failure is drawn. */
const written = (change: typeof typed, actions: TaskActions): void => {
  typed = { ...typed, ...change, ...(change.steps ? { steps: { ...typed.steps, ...change.steps } } : {}) };
  panelSaved(false);
  window.clearTimeout(saving);
  saving = window.setTimeout(() => void save().then((kept) => !kept && actions.redraw()), SAVE_MS);
};

function named(task: SeenTask, actions: TaskActions): HTMLElement {
  const node = textField(field(task.id, "name"), {
    placeholder: "",
    label: t("tasks.name"),
    max: 200,
    line: true,
    value: task.title,
    onInput: () => written({ title: node.value }, actions),
    onSubmit: () => {
      node.blur();
      void save();
    },
    onEscape: () => node.blur(),
  });
  node.classList.add("task-name");
  return node;
}

/** The task open, or a step of it, in the side panel; `null` with none. */
export function taskPanel(actions: TaskActions): HTMLElement | null {
  const task = open === null ? undefined : taskOf(open);
  if (!task || task.done) return null;
  const step = stepAt === null ? undefined : task.steps[stepAt];
  return step && stepAt !== null ? stepSheet(task, stepAt, step, actions) : sheet(task, actions);
}

const unsaved = (): boolean => Object.keys(typed).length > 0;
const showFile = (): void => void api.tasksShowFile().catch(() => { /* No file yet, or no file manager. */ });

/** The open task: its description in a big field, then its steps, what it is tied to, and when. */
function sheet(task: SeenTask, actions: TaskActions): HTMLElement {
  const note = textField(field(task.id, "note"), {
    placeholder: t("tasks.notePlace"),
    label: t("tasks.note"),
    max: 4000,
    value: task.note,
    onInput: () => written({ note: note.value }, actions),
    onSubmit: () => void save().then(actions.redraw),
    onEscape: () => note.blur(),
  });
  note.classList.add("task-note-big");
  const steps = el("div", "main-title", task.steps.length > 0 ? `${t("tasks.steps")} · ${task.steps.filter((s) => s.done).length}/${task.steps.length}` : t("tasks.steps"));
  if (task.steps.length > 0) steps.append(el("span", "task-hint", t("tasks.stepHint")));
  const body: HTMLElement[] = [note, steps];
  const change = (changes: (now: Task) => Partial<Task>): void => void save(changes).then(actions.redraw);
  task.steps.forEach((step, i) => {
    const line = el("div", `task-step${step.done ? " task--done" : ""}`);
    const off = button("task-x", "×", () => change((now) => ({ steps: now.steps.filter((_, at) => at !== i) })));
    off.setAttribute("aria-label", t("tasks.stepOff", step.text));
    // Its name opens it beside, in the panel, with its own description.
    const name = keepFocus(button("task-step-go", "", () => {
      stepAt = i;
      focusOnDraw(field(task.id, "stepnote"));
      actions.redraw();
    }), `task step go ${task.id} ${i}`);
    name.title = t("tasks.stepOpen");
    name.append(el("span", undefined, step.text));
    if (step.note.trim()) name.append(el("i", "task-step-note", "≡"));
    name.append(el("span", "task-step-arrow", "›"));
    line.append(
      circle("task-circle--small", step.done, t("tasks.check", step.text), () => change((now) => ({ steps: now.steps.map((s, at) => (at === i ? { ...s, done: !step.done } : s)) })), `task step ${task.id} ${i}`),
      name,
      off,
    );
    body.push(line);
  });
  const step = textField(field(task.id, "step"), {
    placeholder: t("tasks.stepNew"),
    label: t("tasks.stepNew"),
    max: 200,
    line: true,
    onInput: () => undefined,
    onSubmit: () => {
      const text = step.value.trim();
      if (!text) return;
      fillField(field(task.id, "step"), "", 0);
      change((now) => ({ steps: [...now.steps, { text, done: false, note: "" }] }));
    },
    onEscape: () => step.blur(),
  });
  step.classList.add("task-bare");
  body.push(step, el("div", "main-title", t("tasks.tied")), tied(task, actions, change), el("div", "main-title", t("tasks.whenTitle")), timing(task, change), ...failure());
  return sidePanel({
    key: `task ${task.id}`,
    label: t("tasks.panel"),
    title: named(task, actions),
    where: `${t("tabs.tasks")} · ${t(`tasks.group.${task.when}`)}`,
    saved: !unsaved(),
    open: { label: t("tasks.file"), go: showFile },
    close: () => void closeTask(actions),
    body,
    foot: [button("btn-neutral task-delete", t("tasks.delete"), () => void remove(task, actions)), el("span", "task-keeps", t("tasks.keepsFile"))],
  }, actions.redraw);
}

/** A step open in the panel, in the place of its task: its name, its own description, and back. */
function stepSheet(task: SeenTask, i: number, step: Task["steps"][number], actions: TaskActions): HTMLElement {
  const back = (): void => {
    stepAt = null;
    focusOnDraw(`task step go ${task.id} ${i}`);
    actions.redraw();
  };
  const name = textField(field(task.id, "stepname"), {
    placeholder: "",
    label: t("tasks.stepName"),
    max: 200,
    line: true,
    value: step.text,
    onInput: () => written({ steps: { [i]: { ...typed.steps?.[i], from: typed.steps?.[i]?.from ?? step.text, text: name.value } } }, actions),
    onSubmit: () => name.blur(),
    onEscape: () => name.blur(),
  });
  name.classList.add("task-name", "task-name--step");
  const note = textField(field(task.id, "stepnote"), {
    placeholder: t("tasks.stepNotePlace"),
    label: t("tasks.stepNote"),
    max: 4000,
    value: step.note,
    onInput: () => written({ steps: { [i]: { ...typed.steps?.[i], from: typed.steps?.[i]?.from ?? step.text, note: note.value } } }, actions),
    onSubmit: () => void save().then(actions.redraw),
    onEscape: back,
  });
  note.classList.add("task-note-big", "task-note-step");
  const done = button(step.done ? "btn-neutral" : "btn-allow", t(step.done ? "tasks.stepUndo" : "tasks.stepDone"), () => void save((now) => ({ steps: now.steps.map((s, at) => (at === i ? { ...s, done: !step.done } : s)) })).then(actions.redraw));
  return sidePanel({
    key: `step ${task.id} ${i}`,
    label: t("tasks.step"),
    title: name,
    where: t("tasks.stepOf", i + 1, task.steps.length, task.title),
    saved: !unsaved(),
    back,
    open: { label: t("tasks.file"), go: showFile },
    // × closes the whole panel; Esc, only the step.
    close: () => {
      stepAt = null;
      closeTask(actions);
    },
    body: [note, ...failure()],
    foot: [done, button("btn-neutral", `‹ ${t("tasks.backToTask")}`, back), el("span", "task-keeps", t("tasks.keeps"))],
  }, actions.redraw);
}

function tied(task: SeenTask, actions: TaskActions, change: (changes: (now: Task) => Partial<Task>) => void): HTMLElement {
  const node = el("div", "task-ties");
  for (const link of task.links) {
    const one = el("span", "task-tie");
    const off = button("task-x", "×", () => change((now) => ({ links: now.links.filter((l) => l.kind !== link.kind || l.to !== link.to) })));
    off.setAttribute("aria-label", t("tasks.tieOff", linkWords(link)));
    one.append(chip(link, actions), off);
    node.append(one);
  }
  const free = actions.links().filter((link) => !task.links.some((l) => l.kind === link.kind && l.to === link.to));
  if (task.links.length < 5) {
    const tie = keepFocus(button("task-chip", linking ? t("tasks.tieClose") : t("tasks.tie"), () => {
      linking = !linking;
      actions.redraw();
    }), "task tie");
    tie.setAttribute("aria-expanded", String(linking));
    node.append(tie);
  }
  if (linking) {
    const menu = el("div", "task-menu");
    for (const link of free) {
      menu.append(button("task-chip", linkWords(link), () => {
        linking = false;
        change((now) => ({ links: [...now.links, link] }));
      }));
    }
    if (free.length === 0) menu.append(el("p", "tab-none", t("tasks.tieNone")));
    node.append(menu);
  }
  return node;
}

/** One of a few, beside its name. */
function choice<T extends string | number | null>(name: string, key: string, options: readonly (readonly [T, string])[], on: T | undefined, pick: (value: T) => void, tone?: (value: T) => string): HTMLElement {
  const node = el("div", "task-choice");
  node.append(el("span", undefined, name), pills(name, key, options, on, pick, tone));
  return node;
}

/** One of a few, side by side in a frame (21/12); `tone`, the color of one picked. */
function pills<T extends string | number | null>(name: string, key: string, options: readonly (readonly [T, string])[], on: T | undefined, pick: (value: T) => void, tone?: (value: T) => string): HTMLElement {
  const node = el("div", "convs-views task-seg");
  node.setAttribute("role", "group");
  node.setAttribute("aria-label", name);
  for (const [value, label] of options) {
    const one = keepFocus(button(`convs-view${value === on ? " on" : ""}${tone ? ` tone-${tone(value)}` : ""}`, label, () => pick(value)), `task ${key} ${value}`);
    one.setAttribute("aria-pressed", String(value === on));
    node.append(one);
  }
  return node;
}

/** The hour's field: the same node across redraws, so what is typed in it stays; `set`, the open task's. */
const hour: { id: string | null; node: HTMLInputElement | null; set: (time: string) => void } = { id: null, node: null, set: () => undefined };

function hourField(task: SeenTask): HTMLInputElement {
  let node = hour.node;
  if (!node) {
    node = document.createElement("input");
    node.type = "time";
    node.className = "task-time";
    node.setAttribute("aria-label", t("tasks.hour"));
    const field = node;
    field.addEventListener("change", () => hour.set(field.value));
    // Typing here moves nothing else on the island; Esc leaves it.
    field.addEventListener("keydown", (event) => {
      event.stopPropagation();
      if (event.key === "Escape") field.blur();
    });
    hour.node = node;
  }
  const had = document.activeElement === node;
  if (hour.id !== task.id || !had) node.value = task.time ?? "";
  hour.id = task.id;
  // Moved by the redraw, it keeps the keys.
  if (had) queueMicrotask(() => node.isConnected && node.focus({ preventScroll: true }));
  return node;
}

/** When, in a frame (21/12): the urgency and what it does, the day, the hour, the warning and the repeat, all in sight. */
function timing(task: SeenTask, change: (changes: (now: Task) => Partial<Task>) => void): HTMLElement {
  const box = el("div", "task-when");
  const urgency = choice(t("tasks.urgency"), "urgency", PRIORITIES.map((p) => [p, t(`tasks.priority.${p}`)] as const), task.priority, (priority) => change(() => ({ priority })), (p) => TONE[p]);
  urgency.append(el("small", undefined, task.priority === "urgent" ? t("tasks.does.urgent", againMinutes()) : t(`tasks.does.${task.priority}`)));
  const now = nowHere();
  // Seven days from today; a day further on stays in sight while it is the task's.
  const days = tasksNow().agenda.map(({ day }, i) => [day, i === 0 ? t("tasks.today") : i === 1 ? t("tasks.tomorrow") : weekday(day)] as const);
  if (task.day && !days.some(([day]) => day === task.day)) days.unshift([task.day, dayWords(task.day, now)]);
  const day = choice(t("tasks.day"), "day", days, task.day ?? undefined, (picked) => change(() => ({ day: picked })));
  const time = el("div", "task-choice");
  // A time needs a day: none yet, today.
  hour.set = (value) => change((was) => (value ? { time: value, day: was.day ?? now.slice(0, 10) } : { time: null }));
  time.append(el("span", undefined, t("tasks.hour")), hourField(task));
  box.append(urgency, day, time);
  const leads = [...new Set([...MEETING_LEADS, task.lead])].sort((a, b) => a - b);
  if (task.time) box.append(choice(t("tasks.tell"), "lead", leads.map((lead) => [lead, leadWords(lead)] as const), task.lead, (lead) => change(() => ({ lead }))));
  box.append(choice(t("tasks.repeats"), "repeat", REPEATS.map((repeat) => [repeat, repeat ? t(`tasks.repeat.${repeat}`) : t("tasks.repeat.no")] as const), task.repeat, (repeat) => change(() => ({ repeat }))));
  return box;
}

/** Seven days, then the hours of the one picked; an empty one is where the next task goes. */
function agenda(actions: TaskActions): HTMLElement[] {
  const view = tasksNow();
  const now = nowHere();
  const planned = view.agenda[dayAt] ?? view.agenda[0];
  if (!planned) return [];
  const byId = new Map(view.tasks.map((task) => [task.id, task]));
  const on = (ids: string[]): SeenTask[] => ids.flatMap((id) => byId.get(id) ?? []);
  const days = el("div", "task-days");
  days.setAttribute("role", "group");
  days.setAttribute("aria-label", t("tasks.day"));
  view.agenda.forEach(({ day, ids }, i) => {
    const pick = keepFocus(button(`task-day${day === planned.day ? " on" : ""}`, "", () => {
      dayAt = i;
      slot = null;
      actions.redraw();
    }), `task agenda ${i}`);
    const dots = el("span", "task-dots");
    for (const task of on(ids).slice(0, 4)) dots.append(el("i", `tone-${TONE[task.priority]}`));
    pick.setAttribute("aria-pressed", String(day === planned.day));
    pick.setAttribute("aria-label", `${dayWords(day, now)} · ${t("tasks.count", ids.length)}`);
    pick.append(el("small", undefined, i === 0 ? t("tasks.today") : weekday(day)), el("b", undefined, String(Number(day.slice(8)))), dots);
    days.append(pick);
  });

  const hours = el("div", "task-hours");
  const count = LAST_HOUR + 1 - FIRST_HOUR;
  hours.style.setProperty("--hours", String(count));
  for (let hour = FIRST_HOUR; hour <= LAST_HOUR; hour += 1) {
    const time = `${String(hour).padStart(2, "0")}:00`;
    const free = button(`task-hour${slot?.time === time && slot.day === planned.day ? " on" : ""}`, time, () => {
      slot = { day: planned.day, time };
      // The keys go to the field, with what is in it.
      fillField(NEW, fieldText(NEW), fieldText(NEW).length);
      actions.redraw();
    });
    free.dataset.add = t("tasks.addHere");
    free.setAttribute("aria-label", t("tasks.addAt", time));
    hours.append(free);
  }
  const here = on(planned.ids);
  const timed = here.flatMap((task) => (task.time ? [{ task, time: task.time }] : [])).sort((a, b) => a.time.localeCompare(b.time));
  const at = columns(timed.map(({ time }) => time), 1);
  timed.forEach(({ task, time }, i) => {
    const block = keepFocus(button(`task-block tone-${TONE[task.priority]}${open === task.id ? " on" : ""}${actions.lit(task.id) ? " lit" : ""}`, "", () => {
      turnTo(open === task.id ? null : task.id, actions);
      actions.redraw();
    }), `task block ${task.id}`);
    const { at: column, of } = at[i] ?? { at: 0, of: 1 };
    block.style.setProperty("--top", String(hourAt(time)));
    block.style.setProperty("--column", String(column));
    block.style.setProperty("--of", String(of));
    block.append(el("b", undefined, task.title), el("small", undefined, [time, task.lead > 0 ? leadWords(task.lead) : "", task.repeat ? t(`tasks.repeat.${task.repeat}`) : ""].filter(Boolean).join(" · ")));
    hours.append(block);
  });
  if (dayAt === 0 && Number(now.slice(11, 13)) >= FIRST_HOUR && Number(now.slice(11, 13)) <= LAST_HOUR) {
    const line = el("div", "task-now");
    line.title = t("tasks.now");
    line.style.setProperty("--top", String(hourAt(now.slice(11))));
    hours.append(line);
  }
  const loose = here.filter((task) => !task.time);
  const rows = el("div", "task-rows");
  for (const task of loose) rows.append(...taskRow(task, actions));
  return [days, hours, ...(loose.length > 0 ? [el("div", "main-title", `${t("tasks.noHour")} · ${loose.length}`), rows] : [])];
}
