/**
 * "Review changes ▾" on a pull request that asks for your review (#91,
 * #324): comment, approve, or ask for changes, with your words and what you
 * said on its lines, as the account it asks, and what deserves care. An approval waits until you saw every file
 * (28/12). Rust sends it, on that click only, to a pull request it read
 * (ADR 0007).
 */

import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, type PullRequest, type ReviewVerdict } from "../../shared/ipc";
import { keepFocus } from "../history/history";
import { dropField, fieldText, textField } from "../notices/field";
import { cares, type Care } from "./cares";
import { type LineNote, type LineNotes, MAX_NOTES, noteField, noteWords } from "./notes";

export type Verdict = ReviewVerdict;

/** How much of it you saw. */
export interface Reading {
  /** The commit read, and its files' marks: what an approval names, once you saw them all. */
  head: string;
  marks: string[];
  sawAll: boolean;
  left: number;
  files: number;
  /** Refused: it is read again. */
  again: () => void;
}

interface Step {
  /** None until you pick. */
  verdict: Verdict | null;
  /** The account the question named, which the review goes as, and its pull request: GitHub's id for the one shown. */
  login: string;
  url: string;
  id: string;
  /** Closed, its words wait for the next question; they leave with the request. */
  open: boolean;
  sending: boolean;
  done: boolean;
  error: string | null;
  /** Its field takes the keys once drawn: your click opened it. */
  focus: boolean;
  /** What it says on lines, and what is being written there. */
  notes: LineNote[];
}

/** By account and pull request (`stepKey`): the question open or closed, on its way, or what came of it. */
const steps = new Map<string, Step>();
let redraw = (): void => undefined;
let keepOpen = (): void => undefined;

/** As Rust checks the words (`ferlo_core::suggestion::MAX_TEXT`). */
const MAX_WORDS = 2000;

export function setReviewHooks(rerender: () => void, pin: () => void): void {
  redraw = rerender;
  keepOpen = pin;
}

/**
 * GitHub's answer came, by account: the review requests each shown one
 * read, by address, with GitHub's id for each. A review sent, or with
 * nothing written, leaves once its account's answer no longer has that pull
 * request (answered here or on GitHub, or another one at its address); what
 * was written and not sent stays, for you to read, or for when it asks again.
 * While that account has no answer (it failed, it is hidden), it waits.
 */
export function keepReviews(asked: ReadonlyMap<string, ReadonlyMap<string, string>>): void {
  for (const [key, step] of steps) {
    const read = asked.get(step.login.toLowerCase());
    if (read === undefined) continue;
    // Asked still, after only a comment: another review can go.
    if (read.get(step.url) === step.id && !(step.done && step.verdict === "comment")) continue;
    if (!step.done && (step.notes.length > 0 || fieldText(fieldKey(key)).trim() !== "")) {
      step.open = false;
      continue;
    }
    steps.delete(key);
    dropField(fieldKey(key));
    for (const note of step.notes) dropField(noteField(key, note));
  }
}

/** Another account shown for the same request, or another pull request at its address, never takes over a question, nor its words. */
const stepKey = (login: string, url: string, id: string): string => `${login.toLowerCase()} ${url} ${id}`;
const fieldKey = (key: string): string => `review:${key}`;
const keyOf = (pull: PullRequest, login: string): string => stepKey(login, pull.url, pull.node_id ?? "");

/** The review of it as `login`, begun if it was not. */
function stepOf(pull: PullRequest, login: string): Step {
  const key = keyOf(pull, login);
  const step = steps.get(key) ?? { verdict: null, login, url: pull.url, id: pull.node_id ?? "", open: false, sending: false, done: false, error: null, focus: false, notes: [] };
  steps.set(key, step);
  return step;
}

/** What was written and not sent of a review no longer asked for: said where its button was, its lines' in their places. */
export function keptWords(pull: PullRequest, login: string): HTMLElement[] {
  const key = keyOf(pull, login);
  const step = steps.get(key);
  const words = fieldText(fieldKey(key)).trim();
  if (!step || step.done || (step.notes.length === 0 && words === "")) return [];
  const node = el("div", "gh-kept");
  node.append(el("b", undefined, t("review.kept")), ...(words ? [el("p", undefined, words)] : []));
  return [node];
}

/** What the review says on lines, `asked` for still; none once it went. */
export function lineNotes(pull: PullRequest, login: string, asked: boolean): LineNotes | null {
  const key = keyOf(pull, login);
  const step = steps.get(key);
  if (step?.done || (!asked && !step)) return null;
  const close = (note: LineNote, keep: boolean): void => {
    const one = stepOf(pull, login);
    note.writing = false;
    if (!keep) one.notes = one.notes.filter((other) => other !== note);
    dropField(noteField(key, note));
    redraw();
  };
  return {
    login,
    key,
    all: step?.notes ?? [],
    still: !asked || step?.sending === true,
    full: (step?.notes.length ?? 0) >= MAX_NOTES,
    write: ({ path, name, mark, side, line }) => {
      const { notes } = stepOf(pull, login);
      const has = notes.find((note) => note.path === path && note.side === side && note.line === line && note.mark === mark);
      if (has) Object.assign(has, { writing: true, focus: true });
      else notes.push({ path, name, mark, side, line, text: "", writing: true, focus: true });
      keepOpen();
      redraw();
    },
    put: (note) => {
      note.text = noteWords(key, note).trim();
      close(note, true);
    },
    cancel: (note) => close(note, note.text !== ""),
    drop: (note) => close(note, false),
  };
}

/** What just went to it as `login`; none, nothing yet. */
export function sentReview(pull: PullRequest, login: string): Verdict | null {
  const step = steps.get(keyOf(pull, login));
  return step?.done ? step.verdict : null;
}

/** Esc: the review open closes first, its words kept; not while it goes: what comes of it shows there. */
export function closeReview(): boolean {
  const open = [...steps.values()].filter((step) => step.open && !step.done);
  for (const step of open) if (!step.sending) step.open = false;
  return open.length > 0;
}

const WENT = { approve: "review.approved", request_changes: "review.changed", comment: "review.commented" } as const;

/** The button, and what it opened, as `login`; or what came of it. */
export function reviewMenu(pull: PullRequest, login: string, reading: Reading): HTMLElement {
  const key = keyOf(pull, login);
  const step = steps.get(key);
  if (step?.done && step.verdict) return el("p", "box-done", t(WENT[step.verdict], pull.number));
  const node = el("div", "gh-popper");
  const go = keepFocus(button("btn-allow", `${t("gh.review")}${step && step.notes.length > 0 ? ` (${step.notes.length})` : ""} ▾`, () => {
    if (step?.sending) return;
    const open = !step?.open;
    Object.assign(stepOf(pull, login), { open, focus: open });
    keepOpen();
    redraw();
  }), `review ${key}`);
  go.setAttribute("aria-expanded", String(step?.open === true));
  node.append(go);
  if (step?.open) node.append(menu(pull, step, key, reading));
  return node;
}

function menu(pull: PullRequest, step: Step, key: string, reading: Reading): HTMLElement {
  const panel = el("section", "gh-pop");
  const question = t("review.as", pull.number, pull.repo.split("/").at(-1) ?? pull.repo, step.login);
  panel.setAttribute("aria-label", `${t("review.finish")} · ${question}`);
  // Its file changed since: the line may be another, so it is written again or it goes.
  const moved = step.notes.filter(({ mark }) => !reading.marks.includes(mark));
  const writing = step.notes.filter((note) => note.writing && !moved.includes(note)).length;
  // GitHub asks for words with changes; with an approval they are yours to give.
  const held = (): boolean => {
    if (step.sending || step.verdict === null || moved.length > 0 || writing > 0) return true;
    if (step.verdict === "approve") return !reading.sawAll;
    return fieldText(fieldKey(key)).trim() === "" && !(step.verdict === "comment" && step.notes.length > 0);
  };
  const submit = (): void => {
    if (!held()) void send(key, reading);
  };
  const go = button("btn-allow", t(step.sending ? "review.sending" : "review.send"), submit);
  go.setAttribute("aria-label", `${go.textContent ?? ""} · ${question}`);
  const field = textField(fieldKey(key), {
    placeholder: t("review.words"),
    label: t("review.words"),
    max: MAX_WORDS,
    onInput: () => {
      go.disabled = held();
    },
    onSubmit: submit,
    onEscape: () => {
      closeReview();
      redraw();
    },
  }, step.focus);
  step.focus = false;
  // Read-only, not disabled, while it goes: a disabled field loses the keys and its caret.
  field.readOnly = step.sending;
  go.disabled = held();
  const pick = (verdict: Verdict, name: string, what: string, off: boolean): HTMLElement => {
    const label = el("label", "gh-pick");
    const radio = keepFocus(el("input"), `review ${verdict} ${key}`);
    radio.type = "radio";
    radio.name = "review";
    radio.checked = step.verdict === verdict;
    radio.disabled = off || step.sending;
    radio.addEventListener("change", () => {
      step.verdict = verdict;
      redraw();
    });
    const words = el("span");
    words.append(el("b", undefined, name), el("small", undefined, what));
    label.append(radio, words);
    return label;
  };
  const { left, files, sawAll } = reading;
  panel.append(
    el("b", undefined, t("review.finish")),
    el("small", undefined, question),
    field,
    pick("comment", t("review.doComment"), t("review.commentWhat"), false),
    pick("approve", t("review.doApprove"), sawAll ? t("review.sawAll") : t("review.left", left, files), !sawAll),
    pick("request_changes", t("review.doChanges"), t("review.changesWhat"), false),
  );
  if (step.verdict === "approve") for (const care of cares(pull)) panel.append(el("p", care.kind === "destroys" || care.kind === "replaces" ? "box-warn box-warn--hot" : "box-warn", careText(care)));
  if (writing > 0) panel.append(el("p", "box-warn", t("review.writing", writing)));
  if (moved.length > 0) panel.append(el("p", "box-warn", t("review.moved")));
  for (const note of moved) {
    const line = el("div", "gh-moved");
    const words = el("span", "gh-grow");
    words.append(el("code", undefined, `${note.name}:${note.line}`), el("p", undefined, noteWords(key, note)));
    const out = keepFocus(button("btn-text", t("rules.remove"), () => lineNotes(pull, step.login, true)?.drop(note)), `review moved ${noteField(key, note)}`);
    out.disabled = step.sending;
    line.append(words, out);
    panel.append(line);
  }
  if (step.error) panel.append(el("p", "box-error", t("review.failed", fromRust(step.error))));
  const foot = el("div", "gh-row gh-end");
  if (step.notes.length > 0 && moved.length + writing === 0) foot.append(el("small", "gh-grow", t("review.notes", step.notes.length)));
  foot.append(go);
  panel.append(foot);
  return panel;
}

function careText(care: Care): string {
  switch (care.kind) {
    case "running":
      return t("review.checksRunning");
    case "failing":
      return t("review.checksFailing");
    case "destroys":
      return t("review.destroys", care.n, care.production);
    case "replaces":
      return t("review.replaces", care.n, care.production);
  }
}

async function send(key: string, { sawAll, head, marks, again }: Reading): Promise<void> {
  const step = steps.get(key);
  const verdict = step?.verdict;
  if (!step?.open || !verdict || step.sending || step.done) return;
  step.sending = true;
  step.error = null;
  redraw();
  try {
    await api.githubReview(step.login, step.url, step.id, verdict, fieldText(fieldKey(key)), head, sawAll ? marks : [], step.notes.map(({ path, side, line, text }) => ({ path, side, line, text })));
    step.done = true;
    // Its words go, unless its request went and came back meanwhile: another question's.
    if (steps.get(key) === step) dropField(fieldKey(key));
  } catch (error) {
    // The words stay in their field, to send again or copy; the keys too, if it still has them.
    step.error = String(error);
  }
  step.sending = false;
  // What it says now; or a new commit, perhaps: what it changed comes back to be seen.
  again();
}
