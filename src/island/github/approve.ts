/**
 * "Review changes ▾" on a pull request that asks for your review (#91,
 * #324): approve, or ask for changes, with your words, as the account it
 * asks, and what deserves care. An approval waits until you saw every file
 * (28/12). Rust sends it, on that click only, to a pull request it read
 * (ADR 0007).
 */

import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, type PullRequest } from "../../shared/ipc";
import { keepFocus } from "../history/history";
import { dropField, fieldText, textField } from "../notices/field";
import { cares, type Care } from "./cares";

export type Verdict = "approve" | "request_changes";

/** How much of it you saw. */
export interface Reading {
  /** What an approval names, the commit read and its files' marks; none while one is left to see. */
  seen: { head: string; marks: string[] } | null;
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
 * read, by address, with GitHub's id for each. A question, open or closed,
 * or a review sent, leaves with its words once its account's answer no
 * longer has that pull request (answered here or on GitHub, or another one
 * at its address); while that account has no answer (it failed, it is
 * hidden), it waits.
 */
export function keepReviews(asked: ReadonlyMap<string, ReadonlyMap<string, string>>): void {
  for (const [key, step] of steps) {
    const read = asked.get(step.login.toLowerCase());
    if (read === undefined || read.get(step.url) === step.id) continue;
    steps.delete(key);
    dropField(fieldKey(key));
  }
}

/** Another account shown for the same request, or another pull request at its address, never takes over a question, nor its words. */
const stepKey = (login: string, url: string, id: string): string => `${login.toLowerCase()} ${url} ${id}`;
const fieldKey = (key: string): string => `review:${key}`;
const keyOf = (pull: PullRequest, login: string): string => stepKey(login, pull.url, pull.node_id ?? "");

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

/** The button, and what it opened, as `login`; or what came of it. */
export function reviewMenu(pull: PullRequest, login: string, reading: Reading): HTMLElement {
  const key = keyOf(pull, login);
  const step = steps.get(key);
  if (step?.done) return el("p", "box-done", t(step.verdict === "approve" ? "review.approved" : "review.changed", pull.number));
  const node = el("div", "gh-popper");
  const go = keepFocus(button("btn-allow", `${t("gh.review")} ▾`, () => {
    if (step?.sending) return;
    const open = !step?.open;
    if (step) Object.assign(step, { open, focus: open });
    else steps.set(key, { verdict: null, login, url: pull.url, id: pull.node_id ?? "", open, sending: false, done: false, error: null, focus: true });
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
  // GitHub asks for words with changes; with an approval they are yours to give.
  const held = (): boolean => step.sending || step.verdict === null || (step.verdict === "approve" ? reading.seen === null : fieldText(fieldKey(key)).trim() === "");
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
  const { left, files, seen } = reading;
  panel.append(
    el("b", undefined, t("review.finish")),
    el("small", undefined, question),
    field,
    pick("approve", t("review.doApprove"), seen ? t("review.sawAll") : t("review.left", left, files), seen === null),
    pick("request_changes", t("review.doChanges"), t("review.changesWhat"), false),
  );
  if (step.verdict === "approve") for (const care of cares(pull)) panel.append(el("p", care.kind === "destroys" || care.kind === "replaces" ? "box-warn box-warn--hot" : "box-warn", careText(care)));
  if (step.error) panel.append(el("p", "box-error", t("review.failed", fromRust(step.error))));
  const foot = el("div", "gh-row gh-end");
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

async function send(key: string, { seen, again }: Reading): Promise<void> {
  const step = steps.get(key);
  const verdict = step?.verdict;
  if (!step?.open || !verdict || step.sending || step.done) return;
  step.sending = true;
  step.error = null;
  redraw();
  try {
    await api.githubReview(step.login, step.url, step.id, verdict, fieldText(fieldKey(key)), seen?.head ?? "", seen?.marks ?? []);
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
