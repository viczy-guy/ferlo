/**
 * The JiraBot's favorites (21/12): the cards and pages you starred, in your
 * order. You chose them, so Rust keeps them in the preferences, each one's
 * address, key and title only; here, the star that adds or takes one away.
 * A star drawn changes with the preferences Rust sends back.
 */

import { button } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type IslandPrefs, type JiraFav } from "../../shared/ipc";
import { inOrder } from "../side/order";
import { savedOrder } from "../side/sort";

let favs: JiraFav[] = [];
let toast: (say: string, back?: () => void) => void = () => undefined;

export function setFavToast(say: (say: string, back?: () => void) => void): void {
  toast = say;
}

/** The preferences came: true when the favorites changed. */
export function setJiraFavs(prefs: IslandPrefs): boolean {
  const changed = JSON.stringify(prefs.jira_favs) !== JSON.stringify(favs);
  favs = prefs.jira_favs;
  return changed;
}

/** In your order: as saved, or as just dropped, before the preferences come back. */
export function jiraFavs(): JiraFav[] {
  const byUrl = new Map(favs.map((fav) => [fav.url, fav]));
  return inOrder(favs.map((fav) => fav.url), savedOrder("jira")).flatMap((url) => byUrl.get(url) ?? []);
}

export const isFav = (url: string): boolean => favs.some((fav) => fav.url === url);

function star(fav: JiraFav, on: boolean, then?: () => void): void {
  void api.jiraFav(fav, on).then(then, (error: unknown) => {
    if (String(error) === "full") toast(t("jira.favs.full"));
  });
}

/** ☆ or ★: into your favorites, or out of them with an undo that puts it back in its place. */
export function starButton(fav: JiraFav): HTMLButtonElement {
  const on = isFav(fav.url);
  const label = t(on ? "jira.favs.unstar" : "jira.favs.star");
  const node = button(`jira-star${on ? " on" : ""}`, on ? "★" : "☆", () => {
    if (!on) {
      star(fav, true);
      return;
    }
    const was = jiraFavs().map((one) => one.url);
    star(fav, false);
    toast(t("jira.favs.out", fav.title || fav.key), () => star(fav, true, () => void api.islandSetOrder("jira", was).catch(() => undefined)));
  });
  node.title = label;
  node.setAttribute("aria-label", label);
  node.setAttribute("aria-pressed", String(on));
  return node;
}
