/**
 * The JiraBot's alerts (21/12): a credential Ferlo saw, with no AI, in a
 * card, comment or page that passed through it. Rust keeps them, in memory;
 * here only what is drawn: where and what kind, never the value (Rust never
 * sends it). "Já troquei" takes one off the list, with an undo.
 */

import { t } from "../../shared/i18n";
import { api, type JiraAlert } from "../../shared/ipc";

let alerts: JiraAlert[] = [];
let toast: (say: string, back?: () => void) => void = () => undefined;
let redraw = (): void => undefined;

export function setAlertHooks(rerender: () => void, say: (say: string, back?: () => void) => void): void {
  redraw = rerender;
  toast = say;
}

export function setJiraAlerts(all: JiraAlert[]): void {
  alerts = all;
}

/** Not changed yet, the critical ones first. */
export const openAlerts = (): JiraAlert[] => alerts.filter((a) => !a.done).sort((a, b) => Number(b.critical) - Number(a.critical));
export const doneAlerts = (): JiraAlert[] => alerts.filter((a) => a.done);
/** The card or page at `url`, while it has one not changed yet. */
export const alertsAt = (url: string): JiraAlert[] => openAlerts().filter((a) => a.url === url);

/** What it looks like, never its value. */
export function alertWhat(alert: JiraAlert): string {
  switch (alert.kind) {
    case "private_key": return t("jira.alerts.kind.privateKey");
    case "aws": return t("jira.alerts.kind.aws");
    case "github": return t("jira.alerts.kind.github");
    case "slack": return t("jira.alerts.kind.slack");
    case "jwt": return t("jira.alerts.kind.jwt");
    case "url_password": return t("jira.alerts.kind.urlPassword");
    case "bearer": return t("jira.alerts.kind.bearer");
    default: return t("jira.alerts.kind.assigned");
  }
}

/** Its name: a card's key and title, a page's title. */
export const alertName = (alert: JiraAlert): string => (alert.key ? `${alert.key} ${alert.title}` : alert.title);

/** Where it is: "Jira · comentário de Bruno Lima", "Confluence · DEV · linha 31". */
export function alertWhere(alert: JiraAlert): string {
  const app = t(alert.page ? "conf.name" : "jira.doc.jira");
  if (alert.line === null) return `${app} · ${alert.where ? t("jira.alerts.commentBy", alert.where) : t("jira.alerts.comment")}`;
  return [app, alert.where, t("jira.alerts.line", alert.line + 1)].filter(Boolean).join(" · ");
}

/** Where it is in its card or page, for the strip over it: "na linha 31", "no comentário". */
export const alertSpot = (alert: JiraAlert): string => (alert.line === null ? t("jira.alerts.inComment") : t("jira.alerts.atLine", alert.line + 1));

/** You changed it where it came from, or it goes back on the list. */
export function markDone(alert: JiraAlert, done = true): void {
  const set = (on: boolean): void => {
    // Drawn so at once; Rust's list follows.
    alerts = alerts.map((a) => (a.id === alert.id ? { ...a, done: on } : a));
    redraw();
    void api.jiraAlertDone(alert.id, on).catch(() => { /* As Rust has it, at its next list. */ });
  };
  set(done);
  if (done) toast(t("jira.alerts.marked", alertName(alert)), () => set(false));
}
