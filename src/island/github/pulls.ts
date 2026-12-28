/**
 * PRs (#305): a row per pull request, what asks for your review first, then
 * yours, the ones that ended, then whoever only stands in the list or is
 * hidden (#308). A click opens one beside the list (28/12, `beside.ts`), with
 * what stands about it, the belt of its robots and its buttons: Approve… and
 * Request changes… (#91) on a review, Reply… on a comment (#261). The facts
 * come from GitHub through Rust.
 */

import { button, copy, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import type { GithubNotice, PullRequest } from "../../shared/ipc";
import { keepFocus } from "../history/history";
import { mergeIcon, prIcon, type Tone } from "../notch";
import { approvers, type BoxActions, buttons, facts, noticeBox } from "../notices/boxes";
import type { ViewNotice } from "../notices/notices";
import { moment } from "../tasks/when";
import { analysisBox, analysisOffer, riskChip, riskWhy } from "./analysis";
import { verdictButtons, verdictPanel } from "./approve";
import { askButton, askedLine, askPanel } from "./ask";
import { applyInFoot, belt, type BeltActions, goingNow, miniBelt } from "./belt";
import { pullBeside, pullGone, type SeenAll, showSummary } from "./beside";
import { readyToMerge } from "./cares";
import { mergedToday } from "./ended";
import { face } from "./faces";
import type { SummarizedAccount } from "./github";
import { whoMenu } from "./people";
import { type ReviewRow, waited } from "./reviews";

export interface PullActions extends BoxActions, BeltActions {
  /** The account a review request asks, to approve as (#91); none, no buttons. */
  reviewer: (url: string) => string | undefined;
  /** The one open beside the list, by its address. */
  shown: string | null;
  toggle: (url: string) => void;
  /** What stands about one, the most urgent first. */
  notices: (url: string) => ViewNotice[];
  /** Marks all of it done; none, nothing of it waits for you. */
  done: (url: string) => (() => void) | null;
  /** A click led to it: it lights up once. */
  lit: (url: string) => boolean;
}

/** What people said of it, and changes asked: each in its own box. The rest its row already says. */
const SAID: ReadonlySet<GithubNotice["kind"]> = new Set(["mention", "comment", "assigned", "changes_requested"]);

interface Row {
  pull: PullRequest;
  /** Its ring: only what asks for something has one. */
  tone: Tone;
  fresh?: boolean;
  /** At its start: who it comes from, or the sign of what it is. */
  sign: Element;
  /** On the right: how long it waits, or its state. */
  end: HTMLElement;
  /** Under the title, after the repository. */
  who?: string;
  /** Beside the title: the risk Claude saw (#305). */
  chip?: HTMLElement | null;
  /** Opened: what it shows first. */
  body: () => HTMLElement[];
  /** Its buttons, or the question one of them opened. `more`: how many files are left to see, and its "⋯". */
  foot: (top: { title: string }, more: HTMLElement[], seen: SeenAll | null) => HTMLElement;
  /** The account asked for its review. */
  reviewer?: string;
  /** Another's: its "⋯" says whether they tell you (#308), and holds Done. */
  others?: true;
  /** A review asked of you (21/12): one line, "#812 ana asks for your review", its risk and why, and × (Done); no repository line nor robots. */
  line?: { title: string; why: string; x: HTMLElement | null };
  /** Yours: its "⋯", with Copy the link. */
  mine?: true;
}

/** Its state, in words of its own color. */
const says = (tone: Tone | "merged", text: string): HTMLElement => el("span", `pr-says tone-${tone}`, text);

/** Whoever opened it: GitHub writes a robot's login so, and keeps its photo under it. */
const authorFace = (pull: PullRequest): Element => (pull.author ? face(pull.author_bot ? `${pull.author}[bot]` : pull.author, "box-face", pull.author_name ?? pull.author) : prIcon());

/** The row open beside the list, from its drawing to `pullPanel`'s, just after. */
let beside: { row: Row; actions: PullActions } | null = null;

/** The pull request open beside the list just drawn; `null` when none is. */
export function pullPanel(): HTMLElement | null {
  const shown = beside;
  beside = null;
  if (!shown) {
    pullGone();
    return null;
  }
  const { row, actions } = shown;
  const { pull } = row;
  const { url } = pull;
  const name = `${pull.repo}#${pull.number}`;
  const said = actions.notices(url).filter((n) => n.github && SAID.has(n.github.kind));
  const who = row.others ? whoMenu(pull, name, doneButton(url, actions), actions.redraw) : row.mine ? ownMenu(pull, name, actions.redraw) : null;
  return pullBeside(pull, {
    login: row.reviewer ?? actions.reader(url),
    asked: row.reviewer !== undefined,
    over: [...row.body(), ...said.map((n) => noticeBox(n, actions))],
    under: belt(pull, name, actions),
    foot: (seen, count) => {
      const node = el("div", "beside-foot");
      node.append(row.foot({ title: `${name} ${pull.title}` }, [count, ...(who ? [who.button] : [])], seen), ...(who?.panel ? [who.panel] : []));
      return [node];
    },
    open: actions.open,
    close: () => actions.toggle(url),
    redraw: actions.redraw,
  });
}

function pullRow(row: Row, actions: PullActions): HTMLElement {
  const { pull } = row;
  const name = `${pull.repo}#${pull.number}`;
  const open = actions.shown === pull.url;
  if (open) beside ??= { row, actions };
  const group = el("article", `pr-group tone-${row.tone}${row.line ? " pr-group--line" : ""}${row.fresh ? " rev-row--new" : ""}${open ? " on" : ""}${actions.lit(pull.url) ? " lit" : ""}`);
  group.dataset.url = pull.url;
  const head = keepFocus(button("pr-head", "", () => actions.toggle(pull.url)), `pr ${pull.url}`);
  head.className = "pr-head";
  head.title = `${name} ${pull.title}`;
  head.setAttribute("aria-expanded", String(open));
  const words = el("span", "pr-words");
  const title = el("b", undefined, row.line?.title ?? `#${pull.number} ${pull.title}`);
  const sub = el("small");
  if (row.fresh) sub.append(el("span", "rev-new", t("reviews.newTag")));
  const repo = pull.repo.split("/").at(-1) ?? pull.repo;
  sub.append(el("span", "rev-where", row.who ? `${repo} · ${row.who}` : repo));
  words.append(title, ...(row.line ? [] : [sub]));
  head.append(row.sign, words);
  const why = row.line?.why ? el("span", "pr-why", row.line.why) : null;
  const end = row.line ? row.line.x : row.end;
  // What stands beside the button is part of what it says.
  head.setAttribute("aria-label", [title, ...(row.line ? [] : sub.children), row.chip, why, row.line ? null : row.end].map((part) => part?.textContent).filter(Boolean).join(" · "));
  const mini = row.line ? null : miniBelt(pull, name, () => {
    // Its stop opens in the summary, which another tab may hide.
    showSummary();
    if (open) actions.redraw();
    else actions.toggle(pull.url);
  });
  const top = el("div", "pr-top");
  top.append(head, ...[row.chip, mini, why, end].filter((part) => part != null));
  group.append(top);
  return group;
}

/** "×" at a review's line: Done, only while something of it waits for you. */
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

/** Yours, its main button, in green: the error, the merge (on GitHub: Ferlo never merges), or Apply…. */
function ownMain(pull: PullRequest, actions: PullActions): HTMLElement[] {
  if (pull.checks === "failing") return [button("btn-allow", `${t("box.seeError")} ↗`, () => actions.open(pull.url))];
  if (readyToMerge(pull)) return [button("btn-allow", `${t("prs.merge")} ↗`, () => actions.open(pull.url))];
  return applyInFoot(pull, actions);
}

/** "Done", only while something of it waits for you. */
function doneButton(url: string, actions: PullActions): HTMLElement[] {
  const done = actions.done(url);
  return done ? [button("btn-neutral", t("needs.done"), done)] : [];
}

/** The foot of one that asks `login` for its review: how many files are left, "⋯" and the verdicts, or their question. */
const asked = (pull: PullRequest, login: string | undefined): Pick<Row, "foot" | "reviewer"> => ({
  reviewer: login,
  foot: (top, more, seen) => (login ? verdictPanel(pull, login, seen) : null) ?? buttons(top, ...more, ...(login ? verdictButtons(pull, login, seen) : [])),
});

/** The reviews asked of you, the new ones first (#179). */
export function reviewRows(rows: ReviewRow[], more: number, actions: PullActions): HTMLElement {
  const list = el("div", "rev-rows");
  if (rows.length === 0) list.append(el("p", "tab-none", t("reviews.empty")));
  else list.append(...analysisOffer());
  for (const { pull, fresh } of rows) {
    const login = actions.reviewer(pull.url);
    const sign = pull.requested_by ? face(pull.requested_by, "box-face") : authorFace(pull);
    sign.classList.add("box-face--small");
    const who = pull.requested_by ?? pull.author;
    list.append(pullRow({
      pull,
      fresh,
      tone: "gray",
      sign,
      end: el("span"),
      who: who ?? undefined,
      chip: riskChip(pull.url, true),
      line: { title: who ? `#${pull.number} ${t("box.review", who)}` : `#${pull.number} ${pull.title}`, why: riskWhy(pull.url), x: doneX(pull, actions) },
      body: () => [...facts(pull), ...analysisBox(pull.url, actions.redraw)],
      ...asked(pull, login),
      others: true,
    }, actions));
  }
  if (more > 0) list.append(el("div", "github-more", t("github.more", more)));
  return list;
}

/** Of whoever only stands in the list, or is hidden (#308): the same row, gray, and the same buttons while your review can go. */
export function quietRows(pulls: PullRequest[], actions: PullActions): HTMLElement {
  const list = el("div", "rev-rows rev-quiet");
  for (const pull of pulls) {
    // Only listed (21/12): a plain line, its author beside it; one that something was said on, or opened from elsewhere, stays a row.
    if (actions.notices(pull.url).length === 0 && actions.shown !== pull.url) {
      const line = el("div", "pr-quiet");
      line.append(prIcon(), el("b", undefined, `#${pull.number} ${pull.title}`), ...(pull.author ? [el("span", "pr-why", pull.author_name ?? pull.author)] : []));
      list.append(line);
      continue;
    }
    const login = actions.reviewer(pull.url);
    list.append(pullRow({
      pull,
      // Something said to you on it still tells.
      tone: actions.notices(pull.url).length > 0 ? "blue" : "gray",
      sign: authorFace(pull),
      end: el("span", "rev-age", waited(pull.requested_at)),
      who: pull.author ?? undefined,
      body: () => facts(pull),
      ...asked(pull, login),
      others: true,
    }, actions));
  }
  return list;
}

/** A pull request of yours in its state's words and color: what asks the most first. */
function ownState(pr: PullRequest): { tone: Tone; say: string } {
  if (pr.checks === "failing") return { tone: "red", say: t("prs.failing") };
  if (pr.review === "changes_requested") return { tone: "amber", say: t("github.changes") };
  if (readyToMerge(pr)) return { tone: "green", say: t("prs.ready") };
  if (pr.review === "approved") return { tone: "blue", say: t("github.approved") };
  if (pr.draft) return { tone: "gray", say: t("github.draft") };
  if (pr.checks === "pending" || goingNow(pr) > 0) return { tone: "gray", say: goingNow(pr) > 0 ? t("prs.going", goingNow(pr)) : t("prs.pending") };
  return { tone: "gray", say: pr.checks === "passing" ? t("prs.passing") : "" };
}

/** Yours, open (#255): each with its state in its color. */
export function ownRows(accounts: SummarizedAccount[], actions: PullActions): HTMLElement {
  const list = el("div", "rev-rows");
  let more = 0;
  for (const { login, summary } of accounts) {
    for (const pull of summary.mine) {
      const { tone, say } = ownState(pull);
      list.append(pullRow({
        pull,
        tone: tone === "red" || tone === "amber" ? tone : "gray",
        sign: prIcon(),
        end: says(tone, say),
        who: accounts.length > 1 ? login : t("prs.you"),
        body: () => [
          ...facts(pull),
          ...(pull.approved_by?.length ? [approvers(pull.approved_by)] : []),
          ...askedLine(pull),
        ],
        foot: (top, more) => askPanel(pull) ?? buttons(top, ...more, el("span", "box-gap"), ...doneButton(pull.url, actions), ...askButton(pull, login), ...ownMain(pull, actions)),
        mine: true,
      }, actions));
    }
    more += Math.max(0, summary.mine_total - summary.mine.length);
  }
  if (list.childElementCount === 0) list.append(el("p", "tab-none", t("github.nothing")));
  if (more > 0) list.append(el("div", "github-more", t("github.more", more)));
  return list;
}

/** When it merged: the hour today, how long ago before. */
function mergedWords(pull: PullRequest, now: number): string {
  if (!pull.merged_at) return t("prs.merged");
  return mergedToday(pull, now) ? t("prs.mergedAt", moment(Date.parse(pull.merged_at)).slice(11)) : t("prs.mergedAgo", waited(pull.merged_at, now));
}

/** The ones that merged lately, in GitHub's purple. */
export function endedRows(pulls: PullRequest[], ofOthers: (pull: PullRequest) => boolean, actions: PullActions): HTMLElement {
  const list = el("div", "rev-rows");
  const now = Date.now();
  for (const pull of pulls) {
    const sign = mergeIcon();
    sign.classList.add("pr-merged");
    list.append(pullRow({
      pull,
      tone: "gray",
      sign,
      end: says("merged", mergedWords(pull, now)),
      who: pull.author ?? undefined,
      body: () => facts(pull),
      foot: (top, more) => buttons(top, ...more, ...(ofOthers(pull) ? [] : doneButton(pull.url, actions))),
      others: ofOthers(pull) || undefined,
    }, actions));
  }
  return list;
}
