import type { GithubNotice, PullRequest, Watched } from "../../shared/ipc";
import { running } from "../atlantis/atlantis";
import { askUp } from "./ask";
import { shownAccounts } from "./github";
import { reviewOrder, type ReviewRow } from "./reviews";
import { isle, arrived } from "../state";
import { atlantisNow } from "../draw";
import { openAtlantis } from "../go";

/** Every pull request waiting for the user's review, of every account shown, each once. */
export function reviewPulls(): Map<string, PullRequest> {
  const pulls = new Map<string, PullRequest>();
  for (const { summary } of isle.github?.enabled ? shownAccounts(isle.github.accounts) : []) {
    for (const pull of summary.review_requests) if (!pulls.has(pull.url)) pulls.set(pull.url, pull);
  }
  return pulls;
}

/** The first shown account a review request asks: the one to approve as (#91). */
export function reviewerOf(url: string): string | undefined {
  return (isle.github?.enabled ? shownAccounts(isle.github.accounts) : []).find(({ summary }) => summary.review_requests.some((p) => p.url === url))?.login;
}

/** The first shown account that sees this open pull request, one of whoever you hid too: the one to read a robot's comments as (#308). */
export function readerOf(url: string): string | null {
  const shown = isle.github?.enabled ? shownAccounts(isle.github.accounts).filter((a) => a.state === "ok") : [];
  return shown.find(({ summary }) => [...summary.mine, ...summary.review_requests, ...(summary.hidden ?? [])].some((p) => p.url === url))?.login ?? null;
}

/** The first shown account that has it, open or lately merged: the one to read it whole as (#324). */
export function seerOf(url: string): string | null {
  const shown = isle.github?.enabled ? shownAccounts(isle.github.accounts) : [];
  return readerOf(url) ?? shown.find(({ summary }) => [...summary.approved_merged, ...summary.atlantis.map(({ pull }) => pull)].some((p) => p.url === url))?.login ?? null;
}

/** The ones of whoever only stands in the list, and of whoever is hidden (#308), each once. */
export function quietPulls(): { listed: PullRequest[]; hidden: PullRequest[] } {
  const hidden = new Map<string, PullRequest>();
  for (const { summary } of isle.github?.enabled ? shownAccounts(isle.github.accounts) : []) for (const pull of summary.hidden ?? []) hidden.set(pull.url, pull);
  return { listed: [...reviewPulls().values()].filter((pull) => pull.tell !== "notify"), hidden: [...hidden.values()] };
}

/** The first shown account a comment or a mention came to, as the box shows it: the one to reply as (#261). */
export function replierOf(notice: GithubNotice): string | undefined {
  return (isle.github?.enabled ? shownAccounts(isle.github.accounts) : []).find(({ summary }) => summary.notices.some((n) => n.key === notice.key && n.url === notice.url && n.reply))?.login;
}

/** The comments each shown account can reply to, by login in lower case: the comment's address, by notice. */
export function repliesRead(): Map<string, Map<string, string>> {
  return new Map((isle.github?.enabled ? shownAccounts(isle.github.accounts) : []).map(({ login, summary }) => [login.toLowerCase(), new Map(summary.notices.filter((n) => n.reply).map((n) => [n.key, n.url]))]));
}

/** The review requests each shown account read, by login in lower case: GitHub's id for each, by address. */
export function reviewsAsked(): Map<string, Map<string, string>> {
  return new Map((isle.github?.enabled ? shownAccounts(isle.github.accounts) : []).map(({ login, summary }) => [login.toLowerCase(), new Map(summary.review_requests.map((p) => [p.url, p.node_id ?? ""]))]));
}

/**
 * A pull request of any account shown, by its address: a box's size, checks
 * and approvers (#255). A review's from the reviews asked: another account
 * shown may have it as its own, without who asked.
 */
export function pullByUrl(url: string, review: boolean): PullRequest | undefined {
  for (const { summary } of isle.github?.enabled ? shownAccounts(isle.github.accounts) : []) {
    // One you approved, merged (#260), is in neither open list.
    const pull = (review ? summary.review_requests : [...summary.mine, ...summary.approved_merged]).find((p) => p.url === url);
    if (pull) return pull;
  }
  return undefined;
}

/** One of the shown accounts' own open pull requests: never one merged that another account approved (#163). */
export function ownPull(url: string): PullRequest | undefined {
  for (const { summary } of isle.github?.enabled ? shownAccounts(isle.github.accounts) : []) {
    const pull = summary.mine.find((p) => p.url === url);
    if (pull) return pull;
  }
  return undefined;
}

/**
 * The account a comment to Atlantis goes as (#163): the shown one whose
 * open pull request it is, its own first, else the one asked to review it;
 * only one GitHub answers for now (Rust sends as no other).
 */
export function atlantisWriter(url: string): string | null {
  const shown = isle.github?.enabled ? shownAccounts(isle.github.accounts).filter((a) => a.state === "ok") : [];
  const owner = shown.find(({ summary }) => summary.mine.some((p) => p.url === url)) ?? shown.find(({ summary }) => summary.review_requests.some((p) => p.url === url));
  return owner?.login ?? null;
}

/** An Atlantis run the island tells of: yours, or of whoever notifies you (#308). */
export const runsForYou = (w: Watched): boolean => running(w.pull.plan) && (w.own || w.pull.tell === "notify");

/** The review requests in PRs, the ones that tell you (#308), how many more wait than GitHub listed, and how many in all count. */
export function reviewsNow(): { rows: ReviewRow[]; more: number; count: number } {
  const rows = [...reviewPulls().values()].filter((pull) => pull.tell === "notify").map((pull) => {
    const key = `github:review:${pull.url}`;
    return { pull, key, fresh: arrived.has(key) };
  });
  // GitHub listed up to 20 per account; the rest are only counted, and not where some are quiet: theirs may be too.
  let more = 0;
  let count = rows.length;
  for (const { summary } of isle.github?.enabled ? shownAccounts(isle.github.accounts) : []) {
    const rest = Math.max(0, summary.review_requests_total - summary.review_requests.length);
    more += rest;
    if (!summary.hidden && summary.review_requests.every((pull) => pull.tell === "notify")) count += rest;
  }
  return { rows: reviewOrder(rows), more, count };
}

/** At most this many cards in the Atlantis section, as each account sends them. */
const MAX_CARDS = 8;

/** The Atlantis section's pull requests, of every account shown, each once, in the core's order. */
export function watchedNow(): Watched[] {
  if (!isle.github?.enabled) return [];
  const byUrl = new Map<string, Watched>();
  for (const { summary } of shownAccounts(isle.github.accounts)) {
    for (const watched of summary.atlantis) if (!byUrl.has(watched.pull.url)) byUrl.set(watched.pull.url, watched);
  }
  return [...byUrl.values()].sort((a, b) => a.order - b.order || b.at.localeCompare(a.at)).slice(0, MAX_CARDS);
}

/** The sign's click: the first run going now, read at the click, not when drawn. */
export function openFirstRun(): void {
  openAtlantis(atlantisNow.find(runsForYou)?.pull.url ?? null);
}

/** The pull requests in the Atlantis section, with the one a notice opened even when it moved over an hour ago. */
export function atlantisCards(pick = isle.focus): Watched[] {
  if (!pick || atlantisNow.some((w) => w.pull.url === pick)) return atlantisNow;
  for (const { summary } of isle.github?.enabled ? shownAccounts(isle.github.accounts) : []) {
    const own = summary.mine.find((p) => p.url === pick);
    const pull = own ?? summary.review_requests.find((p) => p.url === pick);
    // In the cap too: the last card gives way.
    if (pull?.plan) return [{ pull, own: own !== undefined, merged: false, order: 2, at: "" }, ...atlantisNow].slice(0, MAX_CARDS);
  }
  return atlantisNow;
}

/** One of yours just opened, asking who reviews it (decision 64); with GitHub off, none. */
export const prAsks = (): ReturnType<typeof askUp> => (isle.github?.enabled ? askUp(shownAccounts(isle.github.accounts)) : null);
