/**
 * The pull requests of the GitHub section (#305, #324): a row each, what
 * asks for your review first, then yours, the ones that ended, then whoever
 * only stands in the list or is hidden (#308). A click opens its page
 * (`pull.ts`), with what stands about it, the belt of its robots and its
 * buttons. The facts come from GitHub through Rust.
 */

import { button, copy, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import type { GithubNotice, PullRequest, RepoPull } from "../../shared/ipc";
import { keepFocus } from "../history/history";
import type { Tone } from "../notch";
import { type BoxActions, facts, noticeBox } from "../notices/boxes";
import type { ViewNotice } from "../notices/notices";
import { moment } from "../tasks/when";
import { analysisBox, riskChip, riskWhy } from "./analysis";
import { askButton, askedLine, askPanel } from "./ask";
import { applyInFoot, belt, type BeltActions, goingNow, miniBelt } from "./belt";
import { readyToMerge } from "./cares";
import { mergedToday } from "./ended";
import type { SummarizedAccount } from "./github";
import { ghIcon } from "./page";
import { whoMenu } from "./people";
import { type Parts, pullGone, pullPage } from "./pull";
import { type ReviewRow, waited, words } from "./reviews";

export interface PullActions extends BoxActions, BeltActions {
  /** The account a review request asks, to approve as (#91); none, no buttons. */
  reviewer: (url: string) => string | undefined;
  /** The account to read it whole as, the merged ones too. */
  seer: (url: string) => string | null;
  /** Whether Ferlo still reads that account. */
  reads: (login: string) => boolean;
  /** The one whose page is open, by its address. */
  shown: string | null;
  toggle: (url: string) => void;
  /** What stands about one, the most urgent first. */
  notices: (url: string) => ViewNotice[];
  /** Marks all of it done; none, nothing of it waits for you. */
  done: (url: string) => (() => void) | null;
  /** A click led to it: it lights up once. */
  lit: (key: string) => boolean;
}

/** What people said of it, and changes asked: each in its own box. The rest its page already says. */
const SAID: ReadonlySet<GithubNotice["kind"]> = new Set(["mention", "comment", "assigned", "changes_requested"]);

interface Row {
  pull: PullRequest;
  /** How it stands, in a few words of their own color. */
  tone: Tone | "merged";
  say: string;
  fresh?: boolean;
  /** Under the title, after the repository. */
  who: string;
  when?: string;
  /** The account asked for its review. */
  reviewer?: string;
  /** Another's: its "⋯" says whether they tell you (#308), and holds Done. */
  others?: true;
  /** Yours, and the account it is of: its "⋯" has Copy the link, its box your buttons. */
  mine?: string;
  /** Of a repository's list, neither yours nor asked of you: the account it is read as, and nothing more. */
  look?: string;
}

/** The row whose page is open, from its drawing to `openedPage`'s, just after; and the last one, its page open after it left the lists. */
let opened: { row: Row; actions: PullActions } | null = null;
let last: { row: Row; login: string } | null = null;

/** The page of the one open; `null` when none is. */
export function openedPage(actions: PullActions): HTMLElement | null {
  const now = opened;
  opened = null;
  if (now) last = { row: now.row, login: now.row.reviewer ?? now.row.look ?? actions.seer(now.row.pull.url) ?? "" };
  // Approved, say: GitHub's next answer takes it away, never the page from under you.
  else if (last?.row.pull.url !== actions.shown || !actions.reads(last?.login ?? "")) last = null;
  if (!last) {
    pullGone();
    return null;
  }
  const { row, login } = last;
  return pullPage(row.pull, parts(now ? row : { pull: row.pull, tone: "gray", say: "", who: row.who, look: row.look }, login, now === null, actions));
}

const SIGNS: Record<Row["tone"], Parts["say"]["sign"]> = { green: "passing", red: "failing", amber: "pending", merged: "merged", gray: "none", blue: "passing", atlantis: "none" };

function parts(row: Row, login: string, gone: boolean, actions: PullActions): Parts {
  const { pull, mine, reviewer } = row;
  const { url } = pull;
  const name = `${pull.repo}#${pull.number}`;
  const said = actions.notices(url).filter((n) => n.github && SAID.has(n.github.kind));
  const done = actions.done(url);
  const finish = done ? [button("btn-neutral", t("needs.done"), done)] : [];
  const analysis = analysisBox(url, actions.redraw);
  return {
    login: login || null,
    reviewer,
    gone,
    look: row.look !== undefined,
    running: actions,
    say: reviewer
      ? { sign: "pending", text: t("gh.waits"), small: [pull.requested_by && t("gh.askedBy", pull.requested_by), waited(pull.requested_at)].filter(Boolean).join(" · ") }
      : { sign: SIGNS[row.tone], text: row.say.replace(/^✓ /, ""), small: "" },
    over: [...facts(pull), ...belt(pull, name, actions), ...(mine ? askedLine(pull) : [])],
    buttons: mine ? [...finish, ...askButton(pull, mine)] : row.others ? [] : finish,
    main: (card, show) => (mine ? ownMain(pull, actions, card, show) : []),
    panel: mine ? askPanel(pull) : null,
    notices: said.map((n) => noticeBox(n, actions, actions.lit(n.key))),
    aside: analysis,
    menu: mine ? ownMenu(pull, name, actions.redraw) : row.others ? whoMenu(pull, name, finish, actions.redraw) : null,
    open: actions.open,
    close: () => actions.toggle(url),
    redraw: actions.redraw,
  };
}

/** Its sign: open, a draft, merged. */
const pullSign = ({ merged_at, draft }: PullRequest): SVGSVGElement => (merged_at ? ghIcon("merge", "merged") : ghIcon("pull", draft ? "dim" : "passing"));

function pullRow(row: Row, actions: PullActions): HTMLElement {
  const { pull } = row;
  const name = `${pull.repo}#${pull.number}`;
  if (actions.shown === pull.url) opened ??= { row, actions };
  const node = el("article", "pr-row");
  const head = keepFocus(button("pr-head", "", () => actions.toggle(pull.url)), `pr ${pull.url}`);
  head.className = "pr-head";
  head.title = `${name} ${pull.title}`;
  const words = el("span", "pr-words");
  const title = el("span", "pr-title");
  const chip = riskChip(pull.url);
  title.append(el("b", undefined, pull.title), ...(chip ? [chip] : []));
  const sub = el("small");
  if (row.fresh) sub.append(el("span", "rev-new", t("reviews.newTag")));
  const repo = pull.repo.split("/").at(-1) ?? pull.repo;
  sub.append(el("span", "pr-where", [`#${pull.number}`, repo, row.who, row.when].filter(Boolean).join(" · ")));
  words.append(title, sub);
  head.append(pullSign(pull), words);
  const why = riskWhy(pull.url);
  const end = row.say ? el("span", `pr-says tone-${row.tone}`, row.say) : null;
  // What stands beside the button is part of what it says.
  head.setAttribute("aria-label", [pull.title, chip?.textContent, sub.textContent, why, row.say].filter(Boolean).join(" · "));
  // A stop opens in its page's conversation.
  const mini = miniBelt(pull, name, () => actions.toggle(pull.url));
  node.append(head, ...[why ? el("span", "pr-why", why) : null, mini, end, doneX(pull, actions)].filter((part) => part !== null));
  return node;
}

/** "×" at a row's end: Done, only while something of it waits for you. */
function doneX(pull: PullRequest, actions: PullActions): HTMLElement | null {
  const done = actions.done(pull.url);
  if (!done) return null;
  const node = button("pr-x", "×", done);
  node.className = "pr-x";
  node.title = t("needs.done");
  node.setAttribute("aria-label", `${t("needs.done")} · ${pull.repo}#${pull.number}`);
  return node;
}

/** The own pull request whose "⋯" is open, and the one whose link was just copied. */
let menu: string | null = null;
let copied: string | null = null;

/** Yours: "⋯" holds Copy the link. */
function ownMenu(pull: PullRequest, name: string, redraw: () => void): { button: HTMLElement; panel: HTMLElement | null } {
  const on = menu === pull.url;
  const dots = keepFocus(button("btn-neutral", "⋯", () => {
    menu = on ? null : pull.url;
    copied = null;
    redraw();
  }), `own menu ${pull.url}`);
  dots.title = t("who.more");
  dots.setAttribute("aria-label", `${t("who.more")} · ${name}`);
  dots.setAttribute("aria-expanded", String(on));
  if (!on) return { button: dots, panel: null };
  const panel = el("div", "who-menu");
  const link = keepFocus(button("btn-neutral", t(copied === pull.url ? "prs.copied" : "prs.copyLink"), () => {
    void copy(pull.url).then((done) => {
      copied = done ? pull.url : null;
      redraw();
    });
  }), `own copy ${pull.url}`);
  panel.append(link);
  return { button: dots, panel };
}

/** Yours, its main button, in green: Apply…, which Atlantis's `card` has once open. */
function ownMain(pull: PullRequest, actions: PullActions, card: boolean, show: () => void): HTMLElement[] {
  // What failed is in the box above it; the merge, in the one under it (`merge.ts`).
  if (pull.checks === "failing" || readyToMerge(pull)) return [];
  return card ? [] : applyInFoot(pull, actions, show);
}

/** The reviews asked of you, the new ones first (#179). */
export function reviewRows(rows: ReviewRow[], more: number, actions: PullActions): HTMLElement[] {
  if (rows.length === 0) return [el("p", "gh-none", t("reviews.empty"))];
  return [...rows.map(({ pull, fresh }) => {
    const who = pull.requested_by ?? pull.author;
    return pullRow({ pull, fresh, tone: "gray", say: going(pull), who: who ? t("box.review", who) : "", when: waited(pull.requested_at), reviewer: actions.reviewer(pull.url), others: true }, actions);
  }), ...moreRow(more)];
}

/** Of whoever only stands in the list, or is hidden (#308): the same row, and the same review while it can go. */
export const quietRows = (pulls: PullRequest[], actions: PullActions): HTMLElement[] =>
  pulls.map((pull) => pullRow({ pull, tone: "gray", say: going(pull), who: pull.author_name ?? pull.author ?? "", when: waited(pull.requested_at), reviewer: actions.reviewer(pull.url), others: true }, actions));

/** "3 running: Atlantis, Tests and Lint"; nothing while nothing runs. */
function going(pull: PullRequest): string {
  const names = goingNow(pull);
  return names.length > 0 ? `${t("prs.going", names.length)}: ${words(names)}` : "";
}

/** A pull request of yours in its state's words and color: what asks the most first. */
function ownState(pr: PullRequest): { tone: Tone; say: string } {
  if (pr.checks === "failing") return { tone: "red", say: t("prs.failing") };
  if (pr.review === "changes_requested") return { tone: "amber", say: t("github.changes") };
  if (readyToMerge(pr)) return { tone: "green", say: t("prs.ready") };
  if (pr.review === "approved") return { tone: "blue", say: t("github.approved") };
  if (pr.checks === "pending" || goingNow(pr).length > 0) return { tone: "gray", say: going(pr) || t("prs.pending") };
  if (pr.draft) return { tone: "gray", say: t("github.draft") };
  return { tone: "gray", say: pr.checks === "passing" ? t("prs.passing") : "" };
}

/** Yours, open (#255): each with its state in its color. */
export function ownRows(accounts: SummarizedAccount[], actions: PullActions): HTMLElement[] {
  const rows = accounts.flatMap(({ login, summary }) => summary.mine.map((pull) => pullRow({ pull, ...ownState(pull), who: accounts.length > 1 ? login : t("prs.you"), mine: login }, actions)));
  const more = accounts.reduce((n, { summary }) => n + Math.max(0, summary.mine_total - summary.mine.length), 0);
  return [...(rows.length > 0 ? rows : [el("p", "gh-none", t("github.nothing"))]), ...moreRow(more)];
}

const moreRow = (more: number): HTMLElement[] => (more > 0 ? [el("p", "gh-none", t("github.more", more))] : []);

/** When it merged: the hour today, how long ago before. */
function mergedWords(pull: PullRequest, now: number): string {
  if (!pull.merged_at) return t("prs.merged");
  return mergedToday(pull, now) ? t("prs.mergedAt", moment(Date.parse(pull.merged_at)).slice(11)) : t("prs.mergedAgo", waited(pull.merged_at, now));
}

/** The ones that merged lately, in GitHub's purple. */
export function endedRows(pulls: PullRequest[], ofOthers: (pull: PullRequest) => boolean, actions: PullActions): HTMLElement[] {
  const now = Date.now();
  return pulls.map((pull) => pullRow({ pull, tone: "merged", say: mergedWords(pull, now), who: pull.author ?? "", others: ofOthers(pull) || undefined }, actions));
}

/** The open ones of a repository (#333), read as `login`; one of your lists is that list's own row, its page too. */
export const repoRows = (pulls: RepoPull[], login: string, asks: (pull: PullRequest) => boolean, actions: PullActions): HTMLElement[] =>
  pulls.map(({ pull, opened_at, comments }) => pullRow({
    pull,
    ...ownState(pull),
    who: pull.author_name ?? pull.author ?? "",
    when: [opened_at && t("gr.opened", waited(opened_at)), asks(pull) && t("gr.asks"), comments > 0 && t("gr.comments", comments)].filter(Boolean).join(" · "),
    look: login,
  }, actions));
