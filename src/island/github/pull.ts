/**
 * A pull request's page in the GitHub section (#324), laid out as GitHub's:
 * its conversation, its commits, its Actions and its changed files, read
 * from GitHub through Rust when it opens and again when it changes there.
 * Everything is drawn as plain text.
 */

import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, type Checks, type PullCheck, type PullRequest, type PullSaid, type PullWhole } from "../../shared/ipc";
import { keepFocus } from "../history/history";
import { dropField, fieldText, textField } from "../notices/field";
import { MAC } from "../window/fit";
import { type Reading, reviewMenu, sentReview, type Verdict } from "./approve";
import { face } from "./faces";
import { filesView } from "./files";
import { ghBox, ghIcon, ghPage, sizeWords, stateSign } from "./page";
import { waited } from "./reviews";
import { filesOf, left, pieces, type Seen } from "./seen";

/** As Rust checks the words (`ferlo_core::suggestion::MAX_TEXT`). */
const MAX_WORDS = 2000;

export type PullTab = "talk" | "commits" | "checks" | "files";

/** One as read, and where you are in it. */
interface Open {
  key: string;
  login: string;
  url: string;
  id: string;
  tab: PullTab;
  whole: PullWhole | null;
  /** What GitHub said of it when it was last asked for: another, and it is read again. */
  version: string;
  reading: boolean;
  failed: string | null;
  sending: boolean;
  unsent: string | null;
  /**
   * The files you saw, and the ones folded, by path.
   * shortcut: in memory; on disk if seeing them again after a restart ever bothers.
   */
  seen: Seen;
  folded: Set<string>;
}

/** Every one opened; of the last ones only, what was read of it: it shows at once, and is read again. */
const opened = new Map<string, Open>();
const KEPT = 5;
/** The one shown. */
let now: Open | null = null;
/** Where the next one opens, when what led to it asks for another place than its conversation. */
let first: PullTab = "talk";

export interface Parts {
  /** The account it is read as; none, only what its row already knew. */
  login: string | null;
  /** The account whose review it waits for. */
  reviewer?: string;
  /** How it stands, in its box in the conversation: its words (none, only whether it is open), what is behind them, and its buttons. */
  say: { sign: Checks | "merged"; text: string; small: string };
  over: HTMLElement[];
  buttons: HTMLElement[];
  /** What one of the buttons opened. */
  panel: HTMLElement | null;
  /** What was said to you on it. */
  notices: HTMLElement[];
  /** Beside the conversation, under its reviewers. */
  aside: HTMLElement[];
  menu: { button: HTMLElement; panel: HTMLElement | null } | null;
  open: (url: string) => void;
  close: () => void;
  redraw: () => void;
}

/** The next one opens there. */
export function openAt(tab: PullTab): void {
  first = tab;
  if (now) now.tab = tab;
}

/** None open any more: the next one opens anew. */
export function pullGone(): void {
  now = null;
}

const sayKey = (key: string): string => `pull say ${key}`;

function openOne(pull: PullRequest, login: string | null): Open {
  const key = `${(login ?? "").toLowerCase()} ${pull.url} ${pull.node_id ?? ""}`;
  const tab = first;
  first = "talk";
  if (now?.key === key) return now;
  const kept = opened.get(key);
  opened.delete(key);
  // The same one, never a copy: a read or a comment under way ends on it.
  now = kept ?? { key, login: login ?? "", url: pull.url, id: pull.node_id ?? "", tab: "talk", whole: null, version: "", reading: false, failed: null, sending: false, unsent: null, seen: new Map(), folded: new Set() };
  Object.assign(now, { tab, version: "", failed: null });
  opened.set(key, now);
  for (const old of [...opened.values()].slice(0, -KEPT)) {
    old.whole = null;
    // Its reply stays only while it has words.
    if (fieldText(sayKey(old.key)).trim() === "") dropField(sayKey(old.key));
  }
  return now;
}

/** Reads it when it opens, and when GitHub says it changed; what was read stays in sight meanwhile. */
function read(open: Open, pull: PullRequest, asked: boolean, redraw: () => void): void {
  const version = `${pull.updated_at} ${pull.checks} ${asked}`;
  if (open.reading || open.version === version) return;
  open.version = version;
  open.reading = true;
  void api.githubPull(open.login, open.url, open.id).then(
    (whole) => {
      open.whole = whole;
      open.failed = null;
    },
    (why: unknown) => {
      open.failed = String(why);
    },
  ).finally(() => {
    open.reading = false;
    redraw();
  });
}

export function pullPage(pull: PullRequest, parts: Parts): HTMLElement {
  const { redraw, reviewer } = parts;
  const open = openOne(pull, parts.login);
  const readable = open.login !== "" && open.id !== "";
  if (readable) read(open, pull, reviewer !== undefined, redraw);
  const again = (): void => {
    open.version = "";
    redraw();
  };
  const go = (tab: PullTab): void => {
    open.tab = tab;
    redraw();
  };
  const { whole, seen } = open;
  const tab = readable ? open.tab : "talk";
  const body = (): HTMLElement[] => {
    if (tab === "talk") return conversation(open, pull, parts, readable, go, again);
    if (!whole) return [waiting(open, again)];
    if (tab === "commits") return commits(whole);
    if (tab === "checks") return checks(whole, pull, parts);
    const all = pieces(whole);
    const missing = left(all, seen);
    const reading: Reading = { left: missing, files: filesOf(all), seen: all.length > 0 && missing === 0 ? { head: whole.head, marks: all.map(({ mark }) => mark) } : null, again };
    return filesView({ key: open.key, all, seen, folded: open.folded, review: reviewer ? [reviewMenu(pull, reviewer, reading)] : [], there: () => api.openUrl(`${pull.url}/files`), redraw });
  };
  return ghPage({
    key: `gh ${open.key} ${tab}`,
    repo: pull.repo,
    buttons: [button("btn-neutral", `${t("merge.open")} ↗`, () => parts.open(pull.url))],
    still: tab === "files" && whole !== null,
    body: [...head(open, pull, parts), ...(readable ? [tabs(open, pull, tab, go)] : []), ...body()],
  });
}

const PILLS = { open: ["pull", "gh.open"], draft: ["pull", "gh.draft"], merged: ["merge", "gh.merged"], closed: ["pull", "gh.closed"] } as const;

const stateOf = ({ whole }: Open, pull: PullRequest): keyof typeof PILLS => (pull.merged_at ? "merged" : whole && whole.state !== "open" ? whole.state : pull.draft ? "draft" : "open");

/** What you said of it: sent now, or as GitHub has it once it no longer waits for you. */
function yours(open: Open, pull: PullRequest, reviewer: string | undefined): Verdict | null {
  const sent = sentReview(pull, reviewer ?? open.login);
  if (sent || reviewer) return sent;
  const voted = open.whole?.reviewers.find(({ who }) => who?.toLowerCase() === open.login.toLowerCase())?.voted;
  return voted ? (voted === "approved" ? "approve" : "request_changes") : null;
}

function head(open: Open, pull: PullRequest, parts: Parts): HTMLElement[] {
  const { whole } = open;
  const node = el("div", "gh-head");
  const top = el("div", "gh-row");
  const title = el("h3", "gh-grow", `${pull.title} `);
  title.append(el("span", "gh-dim", `#${pull.number}`));
  top.append(keepFocus(button("btn-text gh-link", `‹ ${t("gh.pulls")}`, parts.close), "pull back"), title, ...(parts.menu ? [parts.menu.button] : []));
  const state = stateOf(open, pull);
  const [icon, word] = PILLS[state];
  const pill = el("span", `gh-pill gh-pill--${state}`);
  pill.append(ghIcon(icon), t(word));
  const line = el("div", "gh-row");
  line.append(pill);
  const did = yours(open, pull, parts.reviewer);
  if (did) line.append(el("span", `gh-pill gh-pill--${did}`, t(did === "approve" ? "gh.youApproved" : "gh.youAsked")));
  if (whole) {
    const words = el("span", "gh-dim");
    const many = whole.commits.length + whole.commits_more;
    const who = pull.author_name ?? pull.author;
    if (state === "merged") words.append(`${t("gh.went", many)} `);
    else words.append(...(who ? [el("b", undefined, who), " "] : []), `${t("gh.wants", many)} `);
    words.append(el("code", undefined, whole.into), ` ${t("gh.from")} `, el("code", undefined, whole.from));
    line.append(words);
  }
  node.append(top, line, ...(parts.menu?.panel ? [parts.menu.panel] : []));
  return [node];
}

function tabs(open: Open, pull: PullRequest, tab: PullTab, go: (tab: PullTab) => void): HTMLElement {
  const { whole } = open;
  const bar = el("nav", "gh-nav");
  bar.setAttribute("aria-label", t("gh.label"));
  const all: [PullTab, string, number | null][] = [
    ["talk", t("gh.talk"), whole && whole.talk.length + whole.talk_more],
    ["commits", "Commits", whole && whole.commits.length + whole.commits_more],
    ["checks", "Actions", whole && whole.checks.length + whole.checks_more],
    ["files", t("gh.files"), whole ? filesOf(pieces(whole)) : pull.files || null],
  ];
  for (const [id, name, count] of all) {
    const node = keepFocus(button(`gh-tab${tab === id ? " on" : ""}`, name, () => go(id)), `pull tab ${id}`);
    if (tab === id) node.setAttribute("aria-current", "page");
    if (count !== null) node.append(el("span", "gh-count", String(count)));
    bar.append(node);
  }
  bar.append(el("span", "gh-grow"));
  if (pull.additions + pull.deletions > 0) bar.append(sizeWords(pull.additions, pull.deletions));
  return bar;
}

/** Being read, or it could not be. */
function waiting(open: Open, again: () => void): HTMLElement {
  if (open.failed === null || open.reading) return el("p", "gh-none", t("gh.reading"));
  const node = el("div", "gh-none");
  node.append(el("p", "box-error", t("gh.failed", fromRust(open.failed))), button("btn-neutral", t("ana.again"), again));
  return node;
}

/** Someone's words, their photo at the left; without any, one line of what they did. */
function card(by: string, bot: boolean, top: (Node | string)[], ...body: HTMLElement[]): HTMLElement {
  const node = el("div", "gh-said");
  const box = el("div", body.length > 0 ? "gh-card" : "gh-event");
  const line = el("div", body.length > 0 ? "gh-cardhead" : "gh-row");
  line.append(...top);
  box.append(line, ...body);
  node.append(by ? face(bot ? `${by}[bot]` : by, "box-face", by) : ghIcon("pull"), box);
  return node;
}

function conversation(open: Open, pull: PullRequest, parts: Parts, readable: boolean, go: (tab: PullTab) => void, again: () => void): HTMLElement[] {
  const { whole } = open;
  const main = el("div", "gh-main");
  const by = pull.author ?? "";
  if (whole) main.append(card(by, pull.author_bot === true, [el("b", undefined, pull.author_name ?? by), ` ${t("gh.opened")}`], el("p", undefined, whole.body || t("gh.noBody"))));
  else if (readable) main.append(waiting(open, again));
  const box = el("section", "gh-card gh-merge");
  const line = el("div", "gh-row gh-stands");
  const did = yours(open, pull, parts.reviewer);
  const { sign, text, small } = did ? { sign: did === "approve" ? "passing" : "failing", text: t(did === "approve" ? "gh.youApproved" : "gh.youAsked"), small: "" } as const : parts.say;
  const words = el("span", "gh-grow");
  words.append(el("b", undefined, text || t(PILLS[stateOf(open, pull)][1])), ...(small ? [el("small", undefined, small)] : []));
  line.append(...(sign === "merged" ? [ghIcon("merge", "merged")] : stateSign(sign)), words);
  if (parts.reviewer && !did) line.append(button("btn-allow", t("gh.review"), () => go("files")));
  line.append(...parts.buttons);
  box.append(...parts.over, line, ...(parts.panel ? [parts.panel] : []));
  main.append(box, ...parts.notices);
  if (whole) main.append(...more(whole.talk_more, () => parts.open(pull.url)), ...whole.talk.map((one) => said(one, parts)), ...composer(open, parts, again));
  const aside = el("aside", "gh-aside");
  if (whole && whole.reviewers.length > 0) {
    aside.append(el("b", undefined, t("gh.reviewers")));
    for (const { who, voted } of whole.reviewers) {
      const name = who ?? t("gh.team");
      const row = el("div", "gh-row");
      const [state] = stateSign(voted ? (voted === "approved" ? "passing" : "failing") : "pending");
      state?.setAttribute("aria-label", t(voted ? (voted === "approved" ? "github.approved" : "github.changes") : "gh.asked"));
      row.append(face(name, "box-face"), el("span", "gh-grow", name), ...(state ? [state] : []));
      aside.append(row);
    }
  }
  aside.append(...parts.aside);
  const both = el("div", "gh-two");
  both.append(main, ...(aside.childElementCount > 0 ? [aside] : []));
  return [both];
}

function commits(whole: PullWhole): HTMLElement[] {
  // The latest first, as they matter.
  const rows = [...whole.commits].reverse().map(({ sha, title, by, at, state }) => {
    const row = el("div", "gh-line-box");
    const words = el("span", "gh-grow");
    words.append(el("b", undefined, title), el("small", undefined, [by, waited(at)].filter(Boolean).join(" · ")));
    row.append(face(by || "?", "box-face"), words, ...stateSign(state), el("code", "gh-sha", sha));
    return row;
  });
  return [ghBox([el("b", undefined, t("gh.commits", whole.commits.length + whole.commits_more))], ...rows, ...more(whole.commits_more, null))];
}

const minutes = (ms: number): string => t("box.took", Math.floor(ms / 60_000));

/** "passed in 3 min", "running · 2 min ago". */
function checkWords(check: PullCheck, state: Checks): string {
  const ms = check.started && check.ended ? Date.parse(check.ended) - Date.parse(check.started) : NaN;
  if (state === "pending") return [t("gh.running"), waited(check.started)].filter(Boolean).join(" · ");
  const known = Number.isFinite(ms) && ms >= 0;
  if (state === "failing") return known ? t("gh.failedIn", minutes(ms)) : t("gh.didFail");
  return known ? t("gh.passedIn", minutes(ms)) : t("gh.passed");
}

function checks(whole: PullWhole, pull: PullRequest, parts: Parts): HTMLElement[] {
  if (whole.checks.length === 0) return [el("p", "gh-none", t("gh.noChecks"))];
  // Their states as the list has them, read every few seconds.
  const live = new Map((pull.check_runs ?? []).map(({ name, state }) => [name, state]));
  const rows = whole.checks.map((check) => {
    const state = live.get(check.name) ?? check.state;
    const row = el("div", "gh-line-box");
    const words = el("span", "gh-grow");
    words.append(el("b", undefined, check.name), el("small", undefined, checkWords(check, state)));
    row.append(...stateSign(state), words);
    const { url } = check;
    if (url) {
      const go = button("btn-text gh-link", `${t("gh.run")} ↗`, () => parts.open(url));
      go.setAttribute("aria-label", `${t("gh.run")} · ${check.name}`);
      row.append(go);
    }
    return row;
  });
  return [ghBox([el("b", undefined, t("gh.checks"))], ...rows, ...more(whole.checks_more, null))];
}

/** What stays on GitHub only; `go`, the way there. */
function more(count: number, go: (() => void) | null): HTMLElement[] {
  if (count === 0) return [];
  const words = t("gh.more", count);
  return [go ? button("btn-text gh-link gh-more", `${words} ↗`, go) : el("p", "gh-none", words)];
}

function said(one: PullSaid, parts: Parts): HTMLElement {
  const top: (Node | string)[] = [];
  if (one.voted) top.push(...stateSign(one.voted === "approved" ? "passing" : "failing"));
  const did = one.voted ? t(one.voted === "approved" ? "gh.didApprove" : "gh.didAsk") : t("gh.commented");
  top.push(el("b", undefined, one.by), el("span", undefined, `${did} ${waited(one.at)}`));
  if (one.file) top.push(el("code", undefined, one.line ? `${one.file}:${one.line}` : one.file));
  if (one.resolved) top.push(el("span", "gh-tag", t("gh.resolved")));
  const { url } = one;
  if (url) {
    const go = button("btn-text", "↗", () => parts.open(url));
    go.title = t("merge.open");
    go.setAttribute("aria-label", `${t("merge.open")} · ${one.by}`);
    top.push(go);
  }
  const node = card(one.by, one.bot, top, ...(one.text ? [el("p", undefined, one.text)] : []), ...(one.replies ?? []).map((reply) => said(reply, parts)));
  if (one.resolved) node.classList.add("gh-said--resolved");
  return node;
}

function composer(open: Open, parts: Parts, again: () => void): HTMLElement[] {
  const key = sayKey(open.key);
  const send = button("btn-allow", open.sending ? t("review.sending") : t("gh.comment"), () => void go());
  send.title = t("reply.send", MAC);
  const written = (): boolean => fieldText(key).trim() !== "";
  const go = async (): Promise<void> => {
    if (open.sending || !written()) return;
    open.sending = true;
    open.unsent = null;
    parts.redraw();
    try {
      await api.githubComment(open.login, open.url, open.id, fieldText(key));
      dropField(key);
    } catch (why) {
      open.unsent = String(why);
    }
    open.sending = false;
    again();
  };
  const field = textField(key, {
    placeholder: t("gh.say"),
    label: t("gh.say"),
    max: MAX_WORDS,
    onInput: () => {
      send.disabled = open.sending || !written();
    },
    onSubmit: () => void go(),
    onEscape: () => field.blur(),
  });
  field.readOnly = open.sending;
  send.disabled = open.sending || !written();
  const foot = el("div", "gh-row gh-end");
  foot.append(el("small", undefined, t("reply.as", open.login)), send);
  const node = el("div", "gh-said");
  const box = el("div", "gh-main");
  box.append(field, ...(open.unsent ? [el("p", "box-error", t("review.failed", fromRust(open.unsent)))] : []), foot);
  node.append(face(open.login, "box-face"), box);
  return [node];
}
