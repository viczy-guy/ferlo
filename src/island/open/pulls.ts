import { button, el } from "../../shared/dom";
import type { PullRequest } from "../../shared/ipc";
import { t } from "../../shared/i18n";
import { shownAccounts } from "../github/github";
import { whoPanel } from "../github/people";
import { endedByDay } from "../github/ended";
import { endedRows, ownRows, type PullActions, quietRows, reviewRows } from "../github/pulls";
import { noticeBox } from "../notices/boxes";
import { keepFocus } from "../history/history";
import { isAtlantis, type ViewNotice } from "../notices/notices";
import { pullOf } from "../needs/needs";
import { reviewsSeen, isle } from "../state";
import { boxActions } from "../actions";
import { render } from "../draw";
import { endedPulls, inPulls } from "../go";
import { markDone, isLit } from "../toast";
import { type Waiting, activeNotices } from "../notices/stand";
import { reviewsNow, atlantisWriter, readerOf, reviewerOf, quietPulls } from "../github/now";

/** The hidden ones open (#308), and the ones that merged before today, until the island starts again. */
let hiddenShown = false;
let beforeShown = false;

/** The title of a part of PRs behind a click. */
function foldLine(title: string, shown: boolean, key: string, toggle: () => void): HTMLElement {
  const line = el("div", "main-title", `${title} `);
  const show = keepFocus(button("btn-text", `${t(shown ? "prs.hideAgain" : "prs.see")} ${shown ? "▴" : "▾"}`, () => {
    toggle();
    render();
  }), `prs ${key}`);
  show.setAttribute("aria-expanded", String(shown));
  line.append(show);
  return line;
}

/** PRs (#305): what asks for your review, yours, the ones that ended, and what was said on any other. */
export function pullItems(accounts: ReturnType<typeof shownAccounts>, reviews: ReturnType<typeof reviewsNow>, waiting: Waiting): HTMLElement[] {
  for (const row of reviews.rows) if (row.fresh) reviewsSeen.add(row.key);
  const stand = activeNotices();
  const actions: PullActions = {
    ...boxActions,
    redraw: render,
    writer: atlantisWriter,
    reader: readerOf,
    reviewer: reviewerOf,
    shown: isle.prOpen,
    toggle: (url) => {
      isle.prOpen = isle.prOpen === url ? null : url;
      isle.scrollToPull = isle.prOpen !== null;
      render();
    },
    notices: (url) => stand.filter((n) => n.github && pullOf(n.github.url) === url),
    done: (url) => {
      const need = waiting.needs.find((n) => n.key === url);
      return need ? () => markDone(need) : null;
    },
    lit: isLit,
  };
  const mine = accounts.reduce((n, { summary }) => n + Math.max(summary.mine_total, summary.mine.length), 0);
  const ended = endedByDay(endedPulls(), Date.now());
  const openBefore = ended.before.some((pull) => pull.url === isle.prOpen);
  // A click from elsewhere may lead to one of them: they stay open after it.
  if (openBefore) beforeShown = true;
  const endedList = (pulls: PullRequest[]): HTMLElement => endedRows(pulls, (pull) => merged.has(pull.url), actions);
  const { listed, hidden } = quietPulls();
  const merged = new Set(accounts.flatMap(({ summary }) => summary.approved_merged.map((p) => p.url)));
  const others = waiting.needs.flatMap((need) => need.notices).filter((n) => n.github && !isAtlantis(n) && !inPulls(n.github.url));
  const ignore = (notices: ViewNotice[]): void => {
    const [lead] = notices;
    if (lead) markDone({ key: lead.key, tone: lead.tone, lead, notices }, t("prs.ignored", notices.length));
  };
  const othersTitle = el("div", "main-title", `${t("prs.others")} `);
  if (others.length > 1) othersTitle.append(button("btn-text", t("prs.ignoreAll"), () => ignore(others)));
  return [
    ...(isle.github ? whoPanel(accounts.map(({ summary }) => summary), isle.github.people, render) : []),
    el("div", "main-title", t("prs.review", reviews.count)),
    reviewRows(reviews.rows, reviews.more, actions),
    ...(others.length > 0 ? [othersTitle, ...others.map((n) => noticeBox(n, { ...boxActions, ignore: (one) => ignore([one]) }, isLit(n.key)))] : []),
    el("div", "main-title", t("prs.mine", mine)),
    ownRows(accounts, actions),
    ...(ended.today.length > 0 ? [el("div", "main-title", t("prs.endedToday", ended.today.length)), endedList(ended.today)] : []),
    ...(ended.before.length > 0 ? [foldLine(t("prs.endedBefore", ended.before.length), beforeShown, "before", () => {
      beforeShown = !beforeShown;
      if (openBefore) isle.prOpen = null;
    }), ...(beforeShown ? [endedList(ended.before)] : [])] : []),
    ...(listed.length > 0 ? [el("div", "main-title", t(listed.every((pull) => pull.author_bot) ? "prs.quietBots" : "prs.quiet", listed.length)), quietRows(listed, actions)] : []),
    ...(hidden.length > 0 ? [foldLine(t("prs.hidden", hidden.length), hiddenShown, "hidden", () => (hiddenShown = !hiddenShown)), ...(hiddenShown ? [quietRows(hidden, actions)] : [])] : []),
  ];
}
