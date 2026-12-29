import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { analysisOffer } from "../github/analysis";
import { shownAccounts } from "../github/github";
import { actionsPage } from "../github/actions";
import { codePage } from "../github/code";
import { homePage } from "../github/home";
import { pullsInside } from "../github/inside";
import { areaNow, homeNow, homeTabs, repoNow } from "../github/repos";
import { ghBox, ghPage } from "../github/page";
import { whoButton, whoPanel } from "../github/people";
import { endedByDay } from "../github/ended";
import { openAt } from "../github/pull";
import { endedRows, openedPage, ownRows, type PullActions, quietRows, reviewRows } from "../github/pulls";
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
import { reviewsNow, atlantisWriter, readerOf, reviewerOf, quietPulls, seerOf } from "../github/now";

/** The hidden ones open (#308), and the ones that merged before today, until the island starts again. */
let hiddenShown = false;
let beforeShown = false;
const FILTERS = ["all", "review", "mine"] as const;

/** A box whose rows show on a click. */
function foldBox(title: string, shown: boolean, key: string, toggle: () => void, rows: () => HTMLElement[]): HTMLElement {
  const show = keepFocus(button("btn-text gh-link", `${t(shown ? "prs.hideAgain" : "prs.see")} ${shown ? "▴" : "▾"}`, () => {
    toggle();
    render();
  }), `prs ${key}`);
  show.setAttribute("aria-expanded", String(shown));
  return ghBox([el("b", "gh-grow", title), show], ...(shown ? rows() : []));
}

/** The GitHub section (#305, #324, #333): the page of the pull request open; the repository you are in; the repositories; else what asks for your review, yours, the ones that ended, and what was said on any other. */
export function pullItems(accounts: ReturnType<typeof shownAccounts>, reviews: ReturnType<typeof reviewsNow>, waiting: Waiting): HTMLElement[] {
  for (const row of reviews.rows) if (row.fresh) reviewsSeen.add(row.key);
  const stand = activeNotices();
  const logins = new Set(accounts.map(({ login }) => login.toLowerCase()));
  const actions: PullActions = {
    ...boxActions,
    redraw: render,
    writer: atlantisWriter,
    reader: readerOf,
    seer: seerOf,
    reads: (login) => logins.has(login.toLowerCase()),
    reviewer: reviewerOf,
    shown: isle.prOpen,
    toggle: (url) => {
      isle.prOpen = isle.prOpen === url ? null : url;
      openAt("talk");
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
  const { listed, hidden } = quietPulls();
  const merged = new Set(accounts.flatMap(({ summary }) => summary.approved_merged.map((p) => p.url)));
  // Every row is made, one behind a click too: its page may be the one open.
  const rows = {
    review: reviewRows(reviews.rows, reviews.more, actions),
    mine: ownRows(accounts, actions),
    today: endedRows(ended.today, (pull) => merged.has(pull.url), actions),
    before: endedRows(ended.before, (pull) => merged.has(pull.url), actions),
    listed: quietRows(listed, actions),
    hidden: quietRows(hidden, actions),
  };
  const repo = repoNow();
  const area = areaNow();
  // After those: one that is in both opens as yours.
  const inside = repo && area === "pulls" ? pullsInside(repo, actions) : null;
  const page = openedPage(actions);
  if (page) {
    inside?.follow(page);
    return [page];
  }
  // Told of by a notice, and in no list: nothing of it is open.
  isle.prOpen = null;
  if (inside) return [inside.page()];
  if (area === "actions") return [actionsPage(boxActions.open, render)];
  if (area === "code") return [codePage(boxActions.open, render)];
  if (homeNow() === "repos") return [homePage(reviews.count + mine, boxActions.open, render)];
  const others = waiting.needs.flatMap((need) => need.notices).filter((n) => n.github && !isAtlantis(n) && !inPulls(n.github.url));
  const ignore = (notices: ViewNotice[]): void => {
    const [lead] = notices;
    if (lead) markDone({ key: lead.key, tone: lead.tone, lead, notices }, t("prs.ignored", notices.length));
  };
  const box = (title: string, list: HTMLElement[]): HTMLElement[] => (list.length > 0 ? [ghBox([el("b", undefined, title)], ...list)] : []);
  const filter = isle.prFilter;
  const chips = el("div", "gh-row");
  chips.setAttribute("role", "group");
  chips.setAttribute("aria-label", t("gh.filter"));
  for (const one of FILTERS) {
    const chip = keepFocus(button(`gh-chip${filter === one ? " on" : ""}`, t(`gh.filter.${one}`), () => {
      isle.prFilter = one;
      render();
    }), `prs filter ${one}`);
    chip.setAttribute("aria-pressed", String(filter === one));
    chips.append(chip);
  }
  const othersBox = (): HTMLElement => {
    const node = el("section", "gh-others");
    const head = el("div", "gh-row");
    head.append(el("b", "gh-grow", t("prs.others")), ...(others.length > 1 ? [button("btn-text gh-link", t("prs.ignoreAll"), () => ignore(others))] : []));
    node.append(head, ...others.map((n) => noticeBox(n, { ...boxActions, ignore: (one) => ignore([one]) }, isLit(n.key))));
    return node;
  };
  const toReview = filter !== "mine";
  const yours = filter !== "review";
  return [ghPage({
    key: "gh list",
    stays: true,
    buttons: [whoButton(render)],
    body: [
      ...(isle.github ? whoPanel(accounts.map(({ summary }) => summary), isle.github.people, render) : []),
      homeTabs(reviews.count + mine, render),
      chips,
      ...(toReview && reviews.rows.length > 0 ? analysisOffer() : []),
      ...(toReview ? box(t("prs.review", reviews.count), rows.review) : []),
      ...(filter === "all" && others.length > 0 ? [othersBox()] : []),
      ...(yours ? [
        ...box(t("prs.mine", mine), rows.mine),
        ...box(t("prs.endedToday", ended.today.length), rows.today),
        ...(rows.before.length > 0 ? [foldBox(t("prs.endedBefore", ended.before.length), beforeShown, "before", () => (beforeShown = !beforeShown), () => rows.before)] : []),
      ] : []),
      ...(toReview ? [
        ...box(t(listed.every((pull) => pull.author_bot) ? "prs.quietBots" : "prs.quiet", listed.length), rows.listed),
        ...(hidden.length > 0 ? [foldBox(t("prs.hidden", hidden.length), hiddenShown, "hidden", () => (hiddenShown = !hiddenShown), () => rows.hidden)] : []),
      ] : []),
    ],
  })];
}
