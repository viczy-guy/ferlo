/**
 * The JiraBot's start (21/12), like Notas': under the bot's card two tiles,
 * the credentials Ferlo saw and your favorites, then their guides,
 * Conversas (23/12) | ★ Favoritos | Alertas. The same alert rows answer "tem credencial exposta
 * no Jira?" in the conversation, with no AI.
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type JiraAlert, type JiraDoc, type JiraFav } from "../../shared/ipc";
import { keepFocus } from "../history/history";
import { waited } from "../github/reviews";
import { sortable } from "../side/sort";
import { alertName, alertWhat, alertWhere, doneAlerts, markDone, openAlerts } from "./alerts";
import { docsNow, openAt, openDoc, recentDocs } from "./doc";
import { jiraFavs, starButton } from "./favs";

export type JiraGuide = "convs" | "favs" | "alerts";

/** A tile of the strip: a guide, open with a click. */
function tile(tone: string, glyph: string, big: string, small: string, go: () => void): HTMLButtonElement {
  const node = button(`jira-tile${tone ? ` jira-tile--${tone}` : ""}`, "", go);
  const words = el("span", "jira-tile-words");
  words.append(el("b", undefined, big), el("small", undefined, small));
  node.append(el("span", "jira-tile-glyph", glyph), words);
  return node;
}

/** The two tiles, then the guide's hint and the switch. */
export function homeStrip(guide: JiraGuide, pick: (guide: JiraGuide) => void): HTMLElement[] {
  const open = openAlerts();
  const critical = open.filter((a) => a.critical).length;
  const strip = el("div", "jira-strip");
  strip.append(
    tile(critical > 0 ? "red" : open.length > 0 ? "amber" : "", "🔐",
      open.length > 0 ? t("jira.home.creds", open.length) : t("jira.home.noCreds"),
      open.length > 0 ? t("jira.home.levels", critical, open.length - critical) : t("jira.home.inSight"),
      () => pick("alerts")),
    tile("", "★", t("jira.home.favs", jiraFavs().length), t("jira.home.favsSmall"), () => pick("favs")),
  );
  const row = el("div", "jira-guide-row");
  const seg = el("div", "doc-seg");
  for (const [on, words] of [["convs", t("chats.tab")], ["favs", t("jira.home.favsTab")], ["alerts", open.length > 0 ? t("jira.home.alertsTabN", open.length) : t("jira.home.alertsTab")]] as const) {
    const node = keepFocus(button(`doc-seg-b${guide === on ? " on" : ""}`, words, () => pick(on)), `jira guide ${on}`);
    node.setAttribute("aria-pressed", String(guide === on));
    seg.append(node);
  }
  row.append(el("span", "jira-note", t(({ convs: "chats.hint", favs: "jira.home.favsHint", alerts: "jira.home.alertsHint" } as const)[guide])), seg);
  return [strip, row];
}

/** A section's title, with its note at the right. */
function sectionHead(title: string, note?: string): HTMLElement {
  const node = el("div", "jira-sec-l");
  node.append(el("span", undefined, title));
  if (note) node.append(el("small", undefined, note));
  return node;
}

/** "Jira · Em andamento", "Confluence · DEVOPS": what the panel read of it, if it did. */
function whereOf(fav: JiraFav, doc: JiraDoc | undefined): string {
  return [t(fav.page ? "conf.name" : "jira.doc.jira"), fav.page ? doc?.place : doc?.status].filter(Boolean).join(" · ");
}

const nameOf = (fav: JiraFav): string => (fav.page ? fav.title : `${fav.key} ${fav.title}`);
export const favOf = (doc: JiraDoc): JiraFav => ({ url: doc.url, key: doc.key, title: doc.title, page: doc.kind !== "card" });

function docRow(fav: JiraFav, where: string, className: string): HTMLElement {
  const row = el("div", `jira-fav ${className}`);
  const name = keepFocus(button("jira-fav-name", nameOf(fav), () => void openDoc(fav.url)), `jira fav ${fav.url}`);
  name.title = fav.url;
  const words = el("div", "jira-fav-words");
  words.append(name, el("span", "jira-why", where));
  row.append(starButton(fav), words);
  return row;
}

/** ★ Favoritos: yours, in your order (hold and drag), then the ones you opened last. */
function favsNodes(redraw: () => void): HTMLElement[] {
  const favs = jiraFavs();
  const docs = new Map(docsNow().map((doc) => [doc.url, doc]));
  const out = [sectionHead(t("jira.favs.title", favs.length), t("jira.favs.drag"))];
  if (favs.length === 0) out.push(el("p", "jira-note", t("jira.favs.none")));
  else {
    const list = el("div", "jira-favs");
    for (const fav of favs) {
      const row = docRow(fav, whereOf(fav, docs.get(fav.url)), "jira-fav--sort");
      row.prepend(el("span", "jira-grip", "⋮⋮"));
      row.dataset.sort = fav.url;
      list.append(row);
    }
    sortable(list, "jira", redraw);
    out.push(list);
  }
  const recent = recentDocs();
  if (recent.length > 0) {
    const list = el("div", "jira-favs");
    for (const { doc, at } of recent) list.append(docRow(favOf(doc), `${whereOf(favOf(doc), doc)} · ${waited(new Date(at).toISOString())}`, ""));
    out.push(sectionHead(t("jira.favs.recent")), list);
  }
  return out;
}

/** One credential: where and what it looks like, never its value, and what to do. */
function alertRow(alert: JiraAlert): HTMLElement {
  const row = el("div", `jira-alert jira-alert--${alert.critical ? "red" : "amber"}`);
  const words = el("div", "jira-fav-words");
  words.append(el("b", undefined, alertName(alert)), el("span", "jira-why", `${alertWhat(alert)} · ${alertWhere(alert)}`));
  const acts = el("span", "jira-alert-acts");
  acts.append(
    keepFocus(button("btn-neutral", t("jira.alerts.open"), () => openAt(alert)), `jira alert open ${alert.id}`),
    keepFocus(button("btn-neutral", t(alert.page ? "jira.alerts.inConf" : "jira.alerts.inJira"), () => void api.jiraOpen(alert.url).catch(() => undefined)), `jira alert out ${alert.id}`),
    keepFocus(button("btn-neutral", t("jira.alerts.done"), () => markDone(alert)), `jira alert done ${alert.id}`),
  );
  row.append(el("span", "jira-level", t(alert.critical ? "jira.alerts.critical" : "jira.alerts.sensitive")), words, acts);
  return row;
}

/** Already changed, folded, each with a way back to the list. */
function doneFold(): HTMLElement[] {
  const done = doneAlerts();
  if (done.length === 0) return [];
  const fold = el("details", "jira-done");
  fold.append(el("summary", undefined, t("jira.alerts.doneN", done.length)));
  for (const alert of done) {
    const row = el("div", "jira-done-row");
    row.append(el("span", "jira-ok", "✓"), el("b", undefined, alertName(alert)), el("span", "jira-why", alertWhat(alert)), button("hist-link", t("jira.alerts.back"), () => markDone(alert, false)));
    fold.append(row);
  }
  return [fold];
}

/** Alertas: the credentials not changed yet, the critical first. */
function alertsNodes(): HTMLElement[] {
  const open = openAlerts();
  const hint = el("p", "jira-note", t("jira.alerts.how"));
  return [
    sectionHead(t("jira.alerts.title", open.length), t("jira.alerts.never")),
    ...(open.length > 0 ? open.map(alertRow) : [el("p", "jira-note", t("jira.alerts.none"))]),
    hint,
    ...doneFold(),
  ];
}

/** `convs`, its conversations, the page's own. */
export function guideNodes(guide: JiraGuide, redraw: () => void, convs: () => HTMLElement): HTMLElement[] {
  if (guide === "convs") return [convs()];
  return guide === "alerts" ? alertsNodes() : favsNodes(redraw);
}

/** "tem credencial exposta no Jira?", answered here with what passed through, no AI. */
export function leaksAnswer(go: () => void): HTMLElement[] {
  const open = openAlerts();
  const out: HTMLElement[] = [el("p", undefined, open.length > 0 ? t("jira.leaks.found", open.length) : t("jira.leaks.none"))];
  out.push(...open.map(alertRow), ...doneFold());
  if (open.length > 0) {
    const acts = el("div", "jira-tools");
    acts.append(button("btn-neutral", t("jira.leaks.see"), go));
    out.push(el("p", "jira-note", t("jira.leaks.then")), acts);
  }
  return out;
}
