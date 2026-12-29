/**
 * The open pull requests of a repository (#333), whoever's: yours and the
 * ones that ask for you open as they do in your list; another one, only to
 * be read.
 */

import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, type PullRequest, type RepoPulls } from "../../shared/ipc";
import { keepFocus } from "../history/history";
import { ownPull, reviewPulls } from "./now";
import { ghBox } from "./page";
import { type PullActions, repoRows } from "./pulls";
import { follow, load, type Read, readOf, repoPage, toldPulls, waiting } from "./repos";
import { LATER } from "./watch";

const FILTERS = ["all", "review", "mine"] as const;
let filter: (typeof FILTERS)[number] = "all";
let of = "";
const reads = new Map<string, Read<RepoPulls>>();

export interface Inside {
  /** Its own page. */
  page: () => HTMLElement;
  /** Read again while `node` is in sight: the page of one of them. */
  follow: (node: HTMLElement) => void;
}

/** Its rows are made at once: the page of one may be the one open. */
export function pullsInside({ name, login }: { name: string; login: string }, actions: PullActions): Inside {
  const key = `${login} ${name}`;
  if (of !== key) filter = "all";
  of = key;
  const read = readOf(reads, key);
  const ask = async (): Promise<RepoPulls> => {
    const got = await api.githubRepoPulls(login, name);
    toldPulls(login, name, got.open);
    return got;
  };
  const again = (node: HTMLElement): void => follow(`pulls ${key}`, node, read, ask, () => LATER, actions.redraw);
  const asks = reviewPulls();
  const has: Record<typeof filter, (pull: PullRequest) => boolean> = { all: () => true, review: ({ url }) => asks.has(url), mine: ({ url }) => ownPull(url) !== undefined };
  const { data } = read;
  const rows = data ? repoRows(data.pulls.filter(({ pull }) => has[filter](pull)), login, (pull) => asks.has(pull.url), actions) : [];
  return {
    follow: again,
    page: () => {
      const page = repoPage(() => {
        if (!data) return { key: "", body: [waiting(read, "gh pulls again", () => load(read, ask), actions.redraw)] };
        const chips = el("div", "gh-row");
        chips.setAttribute("role", "group");
        chips.setAttribute("aria-label", t("gh.filter"));
        for (const one of FILTERS) {
          const chip = keepFocus(button(`gh-chip${filter === one ? " on" : ""}`, t(`gh.filter.${one}`), () => {
            filter = one;
            actions.redraw();
          }), `gh inside ${one}`);
          chip.setAttribute("aria-pressed", String(filter === one));
          chips.append(chip);
        }
        // Under a filter too: one of those may be among them.
        const more = data.open - data.pulls.length;
        const list = ghBox([el("b", undefined, t("gr.open", data.open)), el("span", "gh-dim", t("gr.closed", data.closed))], ...(rows.length > 0 ? rows : [el("p", "gh-none", t("github.nothing"))]), ...(more > 0 ? [el("p", "gh-none", t("gh.more", more))] : []));
        return { key: filter, body: [chips, ...(read.failed ? [el("p", "box-error", t("gh.failed", fromRust(read.failed)))] : []), list] };
      }, actions.open, actions.redraw);
      again(page);
      return page;
    },
  };
}
