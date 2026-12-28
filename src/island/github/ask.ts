/**
 * Asking for a review (decision 64): on a pull request of yours, and when one
 * was just opened, out of the closed island. You pick who (GitHub's
 * suggestions, or anyone of its repository by name or @) and the button,
 * which names them, asks GitHub: one question, with Undo (25/12). The pull
 * request and the account are said in the picker, and nobody comes picked.
 * View state only: who can review and the request itself are Rust's.
 */

import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, type GithubNotice, type PullRequest, type Reviewers } from "../../shared/ipc";
import { keepFocus } from "../history/history";
import { prIcon } from "../notch";
import { dropField, fieldText, fillField, textField } from "../notices/field";
import { pullWhere } from "../notices/notices";
import { face } from "./faces";
import type { SummarizedAccount } from "./github";

const MAX_QUERY = 60;
/** As Rust's `MAX_TEXT`: a longer note sends nothing. */
const MAX_NOTE = 2000;
/** "· review asked of @ana now", under one of yours, for as long. */
const NOW_MS = 10 * 60_000;
/** A stop in the typing, before GitHub is asked. */
const TYPED_MS = 400;
const DONE_MS = 4000;

interface Ask {
  login: string;
  id: string;
  picked: string[];
  /** `null` while GitHub is asked. */
  found: Reviewers | null;
  failed: string | null;
  sending: boolean;
  /** Who was asked, once GitHub said so: the closed island's card says it before it goes. */
  done: string[] | null;
  /** The closed island's card, not a row. */
  card: boolean;
}

/** By pull request address: a picker open, or what came of it. */
const asks = new Map<string, Ask>();
/** Just opened (the notice's address), in the order they came; and the ones you answered or put away. */
const created: string[] = [];
const handled = new Set<string>();
let typed: number | undefined;
/** Who was just asked on each of yours, and when: its line says so a while. */
const askedNow = new Map<string, { who: string[]; at: number }>();
type Toast = (say: string, back?: () => void) => void;
let toast: Toast = () => undefined;
let redraw = (): void => undefined;

/** `say`, the island's word over its foot, with Undo. */
export function setReviewAskHooks(rerender: () => void, say?: Toast): void {
  redraw = rerender;
  if (say) toast = say;
}

const fieldKey = (url: string): string => `ask review ${url}`;
const noteKey = (url: string): string => `ask note ${url}`;
const handles = (list: string[]): string => list.map((login) => `@${login}`).join(", ");

/** "Pedir revisão…", on a pull request of yours still open. */
export function askButton(pull: PullRequest, login: string): HTMLElement[] {
  if (!pull.node_id || asks.has(pull.url)) return [];
  return [keepFocus(button("btn-neutral", t("prs.ask.button"), () => open(pull, login)), `ask open ${pull.url}`)];
}

/** `draw`: from a click; a card drawn now opens it without drawing again. */
function open(pull: PullRequest, login: string, draw = true, card = false): void {
  asks.set(pull.url, { login, id: pull.node_id ?? "", picked: [], found: null, failed: null, sending: false, done: null, card });
  look(pull.url, "");
  if (draw) redraw();
}

function close(url: string): void {
  asks.delete(url);
  dropField(fieldKey(url));
  dropField(noteKey(url));
  handled.add(url);
  redraw();
}

/** GitHub's suggestions and who of the repository matches the words, once the typing stops. */
function look(url: string, query: string): void {
  window.clearTimeout(typed);
  const ask = asks.get(url);
  if (!ask) return;
  typed = window.setTimeout(() => {
    void api.githubReviewers(ask.login, url, ask.id, query).then((found) => {
      ask.found = found;
      ask.failed = null;
    }, (error: unknown) => {
      ask.found = { suggested: [], people: [], asked: [] };
      ask.failed = fromRust(String(error));
    }).finally(() => {
      if (asks.get(url) === ask) redraw();
    });
  }, query ? TYPED_MS : 0);
}

function row(url: string, ask: Ask, who: { login: string; name?: string }, why: string): HTMLElement {
  const node = el("div", "who-row ask-row");
  const words = el("span", "who-words");
  words.append(el("b", undefined, who.name ?? who.login), el("small", undefined, why ? `@${who.login} · ${why}` : `@${who.login}`));
  const already = ask.found?.asked.some((login) => login.toLowerCase() === who.login.toLowerCase()) ?? false;
  const on = ask.picked.includes(who.login);
  const pick = keepFocus(button(`btn-neutral ask-pick-one${on ? " on" : ""}`, already ? t("prs.ask.already") : on ? "✓" : "+", () => {
    ask.picked = on ? ask.picked.filter((login) => login !== who.login) : [...ask.picked, who.login];
    redraw();
  }), `ask pick ${url} ${who.login}`);
  pick.disabled = already || ask.sending;
  pick.setAttribute("aria-pressed", String(on));
  pick.setAttribute("aria-label", t(on ? "prs.ask.unpick" : "prs.ask.pick", who.login));
  node.append(face(who.login, "box-face", who.name ?? who.login), words, pick);
  return node;
}

/** The picker, or what came of it; `null` when none is open. `none`, the button that closes it. */
export function askPanel(pull: PullRequest, none = t("common.cancel")): HTMLElement | null {
  const ask = asks.get(pull.url);
  if (!ask) return null;
  const panel = el("div", "box-confirm ask-panel");
  const where = pullWhere(pull);
  if (ask.done) {
    panel.append(el("p", "box-done", t("prs.ask.done", handles(ask.done), where)));
    return panel;
  }
  const buttons = el("div", "box-buttons");
  panel.append(el("b", undefined, t("prs.ask.title", where)));
  const query = fieldText(fieldKey(pull.url)).trim();
  const field = textField(fieldKey(pull.url), {
    placeholder: t("prs.ask.search"),
    label: t("prs.ask.search"),
    max: MAX_QUERY,
    line: true,
    onInput: () => look(pull.url, fieldText(fieldKey(pull.url)).trim()),
    onSubmit: () => undefined,
    onEscape: () => {
      if (!fieldText(fieldKey(pull.url))) return close(pull.url);
      fillField(fieldKey(pull.url), "", 0);
      look(pull.url, "");
    },
  });
  panel.append(field);
  const found = ask.found;
  if (!found) panel.append(el("p", "belt-note", t("prs.ask.looking")));
  else {
    const people = found.people.filter((who) => !found.suggested.some((s) => s.login.toLowerCase() === who.login.toLowerCase()));
    // Typed: whoever matches, suggested or not; else GitHub's suggestions only.
    const matching = query ? [...found.suggested.filter((who) => matches(who, query)), ...people] : found.suggested;
    if (!query && matching.length > 0) panel.append(el("div", "main-title", t("prs.ask.suggested")));
    panel.append(...matching.map((who) => row(pull.url, ask, who, found.suggested.includes(who) ? t("prs.ask.suggestedWhy") : "")));
    if (matching.length === 0 && !ask.failed) panel.append(el("p", "belt-note", query ? t("prs.ask.none", query, pull.repo.split("/").at(-1) ?? pull.repo) : t("prs.ask.nobody")));
    if (ask.failed) panel.append(el("p", "box-error", t("prs.ask.failed", ask.failed)));
  }
  panel.append(textField(noteKey(pull.url), {
    placeholder: t("prs.ask.note"),
    label: t("prs.ask.noteLabel"),
    max: MAX_NOTE,
    line: true,
    onInput: () => undefined,
    onSubmit: () => undefined,
    onEscape: () => close(pull.url),
  }));
  panel.append(el("p", "belt-note", t("prs.ask.as", ask.login)));
  const go = button("btn-allow", ask.sending ? t("prs.ask.sending") : ask.picked.length > 0 ? t("prs.ask.to", handles(ask.picked)) : t("prs.ask.pickFirst"), () => {
    if (ask.picked.length === 0) toast(t("prs.ask.pickSay"));
    else void send(pull.url, ask, where);
  });
  const no = button("btn-text", none, () => close(pull.url));
  go.disabled = no.disabled = ask.sending;
  buttons.append(no, go);
  panel.append(buttons);
  return panel;
}

const matches = (who: { login: string; name?: string }, query: string): boolean => {
  const words = query.replace(/^@/, "").toLowerCase();
  return `${who.login} ${who.name ?? ""}`.toLowerCase().includes(words);
};

async function send(url: string, ask: Ask, where: string): Promise<void> {
  if (ask.sending || ask.done || ask.picked.length === 0) return;
  ask.sending = true;
  ask.failed = null;
  redraw();
  const note = fieldText(noteKey(url)).trim();
  try {
    const asked = await api.githubAskReview(ask.login, url, ask.id, ask.picked, note);
    const who = ask.picked;
    dropField(fieldKey(url));
    dropField(noteKey(url));
    if (ask.card) {
      ask.done = who;
      // Out of the island, what came of it is read a moment before it goes back.
      window.setTimeout(() => {
        handled.add(url);
        redraw();
      }, DONE_MS);
    } else asks.delete(url);
    askedNow.set(url, { who, at: Date.now() });
    const say = t("prs.ask.said", handles(who), where) + (!note ? "" : asked.note ? t("prs.ask.saidNote") : t("prs.ask.noteFailed"));
    toast(say, () => void unask(url, ask, who));
  } catch (error) {
    ask.failed = fromRust(String(error));
  }
  ask.sending = false;
  redraw();
}

/** Undo: GitHub takes the request back, and Ferlo's note with it. */
async function unask(url: string, ask: Ask, who: string[]): Promise<void> {
  try {
    await api.githubUnaskReview(ask.login, url, ask.id, who);
    askedNow.delete(url);
    if (ask.card) asks.delete(url);
    toast(t("prs.ask.undone"));
  } catch (error) {
    const why = String(error);
    if (why === "note stayed") {
      askedNow.delete(url);
      toast(t("prs.ask.noteStayed"));
    } else toast(t("prs.ask.undoFailed", fromRust(why)));
  }
  redraw();
}

/** "Review asked of @ana now", under one of yours, a while after. */
export function askedLine(pull: PullRequest): HTMLElement[] {
  const asked = askedNow.get(pull.url);
  if (!asked || Date.now() - asked.at > NOW_MS) return [];
  return [el("p", "belt-note", t("prs.ask.askedNow", handles(asked.who)))];
}

/** A notice that just came (decision 64): one of yours opened comes out asking who reviews it, unless Ferlo made it and you said; `true`, taken here. */
export function askCame(notice: GithubNotice | undefined): boolean {
  if (notice?.kind !== "opened" || handled.has(notice.url)) return false;
  if (!created.includes(notice.url)) created.push(notice.url);
  return true;
}

/** Ferlo made it, in a conversation (25/12): who approves is asked there, not again out of the closed island. */
export const pullMade = (url: string): unknown => handled.add(url);

/** The one just opened the closed island asks about: still open and yours, not answered nor put away. */
export function askUp(accounts: SummarizedAccount[]): { pull: PullRequest; login: string } | null {
  for (const url of created) {
    if (handled.has(url)) continue;
    for (const { login, summary } of accounts) {
      const pull = summary.mine.find((p) => p.url === url);
      if (pull?.node_id) return { pull, login };
    }
  }
  return null;
}

/** "O seu PR foi criado", grown out of the closed island with its picker; `fold` puts it away. */
export function askCard(pull: PullRequest, login: string, fold: () => void): HTMLElement {
  if (!asks.has(pull.url)) open(pull, login, false, true);
  const card = el("div", "card approval ask-card");
  card.setAttribute("role", "group");
  card.setAttribute("aria-label", t("prs.created"));
  const head = el("div", "card-head");
  const away = button("task-x", "–", () => {
    handled.add(pull.url);
    fold();
  });
  away.title = t("tasks.fold");
  away.setAttribute("aria-label", t("tasks.fold"));
  head.append(prIcon(), el("span", "title", t("prs.created")), away);
  card.append(head, el("p", "jira-note", `${pullWhere(pull)} · ${pull.title}`));
  const panel = askPanel(pull, t("prs.ask.notNow"));
  if (panel) card.append(panel);
  return card;
}
