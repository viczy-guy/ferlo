/**
 * Merging a pull request from its page (#330): what GitHub's rules and
 * Atlantis still ask of it, line by line, and the button once nothing is
 * missing. It asks first; Rust reads the rules again and sends it (ADR 0007).
 */

import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, type MergeNeed, type MergeStanding, type MergeWay, type PullRequest, type PullWhole } from "../../shared/ipc";
import { focusOnDraw, keepFocus } from "../history/history";
import { stateSign } from "./page";

export interface MergeView {
  /** The pull request's, one account's. */
  key: string;
  login: string;
  id: string;
  pull: PullRequest;
  whole: PullWhole;
  /** It waits for your review: its page says that first. */
  asked: boolean;
  open: (url: string) => void;
  /** To its Atlantis tab, and to its Actions. */
  toPlan: () => void;
  toChecks: () => void;
  /** All of it read again: it was merged. */
  again: () => void;
  redraw: () => void;
}

/** How one stands, as last read, and what you were asked. */
interface Look {
  standing: MergeStanding | null;
  /** What it was read for: another, and it is read again. */
  of: string;
  /** The page's own reading it goes with: one more, and it is read again. */
  whole: PullWhole | null;
  /** The commit the page was read again for, as it showed another. */
  other: string | null;
  reading: boolean;
  failed: string | null;
  way: MergeWay["method"] | null;
  /** The commit and the branch the question is of; none, not asked. */
  asking: string | null;
  sending: boolean;
  unsent: string | null;
}

const looks = new Map<string, Look>();
const KEPT = 5;

function lookOf(key: string): Look {
  const look = looks.get(key) ?? { standing: null, of: "", whole: null, other: null, reading: false, failed: null, way: null, asking: null, sending: false, unsent: null };
  looks.delete(key);
  looks.set(key, look);
  for (const old of [...looks.keys()].slice(0, -KEPT)) looks.delete(old);
  return look;
}

/** Read when it opens, each time the page is, and when something its rules look at moved. */
function read(look: Look, { login, id, pull, whole, redraw }: MergeView, anew = false): void {
  const { plan } = pull;
  const of = [whole.head, pull.updated_at, pull.checks, pull.review, plan?.at, plan?.stage, plan?.applied_ids.length, whole.checks.map(({ state }) => state.charAt(0)).join("")].join(" ");
  if (look.reading || (look.of === of && look.whole === whole && !anew)) return;
  look.of = of;
  look.whole = whole;
  look.reading = true;
  void api.githubStanding(login, pull.url, id).then(
    (standing) => {
      look.standing = standing;
      look.failed = null;
    },
    (why: unknown) => {
      look.standing = null;
      look.failed = String(why);
    },
  ).finally(() => {
    look.reading = false;
    redraw();
  });
}

const some = (names: string[], more: number): string => names.join(", ") + (more > 0 ? ` ${t("mg.more", more)}` : "");

/** What is missing, in words; `atlantis`: the pull request has a plan. */
function needWords(need: MergeNeed, into: string, atlantis: boolean): string {
  switch (need.kind) {
    case "approval": {
      const words = need.want > need.have ? t("mg.approvals", need.have, need.want) : t("mg.approval");
      return need.owner ? `${words} ${t("mg.owner")}` : words;
    }
    case "atlantis": return need.total > 0 ? t("mg.left", need.left, need.total) : t("mg.notApplied");
    case "failing": return t("mg.failing", some(need.names, need.more));
    case "pending": return t("mg.pending", some(need.names, need.more));
    case "missing": return t("mg.missing", some(need.names, need.more));
    case "threads": return t("mg.threads", need.open);
    case "conflict": return t("mg.conflict", into);
    case "behind": return t("mg.behind", into);
    case "reserved": return atlantis ? `${t("mg.reserved", into)} ${t("mg.byAtlantis")}` : t("mg.reserved", into);
    case "unsure": return t("mg.unsure");
    case "draft": return t("mg.draft");
    case "permission": return t("mg.permission");
    case "atlantis_runs": return t("mg.runs");
    case "atlantis_unseen": return t("mg.unseen");
    case "changes": return t("mg.changes");
    case "queue": return t("mg.queue", into);
    case "rule": return t("mg.rule", into);
  }
}

const RUNS = new Set<MergeNeed["kind"]>(["pending", "atlantis_runs", "unsure"]);

/** One line of the list, with the way to what it is about. */
function needRow(need: MergeNeed, into: string, view: MergeView, look: Look): HTMLElement {
  const row = el("li", "gh-row");
  row.append(...stateSign(RUNS.has(need.kind) ? "pending" : "failing"), el("span", "gh-grow", needWords(need, into, view.pull.plan !== null)));
  const go = (label: string, act: () => void): void => void row.append(keepFocus(button("btn-text gh-link", label, act), `merge ${need.kind}`));
  if ((need.kind === "atlantis" || need.kind === "atlantis_runs") && view.pull.plan) go("Atlantis", view.toPlan);
  else if (need.kind === "failing" || need.kind === "pending") go("Actions", view.toChecks);
  else if (need.kind === "unsure") go(t("ana.again"), () => read(look, view, true));
  else if (need.kind === "rule" || need.kind === "queue" || need.kind === "conflict" || need.kind === "behind" || need.kind === "threads") go(`${t("merge.open")} ↗`, () => view.open(view.pull.url));
  return row;
}

const askedOf = ({ head, into }: MergeStanding): string => `${head} ${into}`;

/** In the box of how it stands: what is missing, or the merge. Nothing once it is not open. */
export function mergeBox(view: MergeView): HTMLElement[] {
  const { key, pull, whole, redraw } = view;
  if (whole.state !== "open" || pull.merged_at) return [];
  const look = lookOf(key);
  read(look, view);
  const { standing } = look;
  if (!standing) {
    if (look.failed === null || look.reading) return [el("p", "gh-dim gh-mergeline", t("mg.reading"))];
    const node = el("div", "gh-row");
    node.append(el("span", "box-error gh-grow", t("mg.failed", fromRust(look.failed))), keepFocus(button("btn-neutral", t("ana.again"), () => {
      read(look, view, true);
      redraw();
    }), "merge again"), button("btn-neutral", `${t("merge.open")} ↗`, () => view.open(pull.url)));
    return [node];
  }
  // Only the commit on the page is merged: another came, and the page is read again first.
  if (standing.head !== whole.head && !look.sending) {
    look.asking = null;
    if (!look.reading && look.other !== standing.head) {
      look.other = standing.head;
      queueMicrotask(view.again);
    }
    return [el("p", "gh-dim gh-mergeline", t("mg.reading"))];
  }
  // Something is missing since, or it goes elsewhere: the question asked goes.
  if (look.asking !== null && !look.sending && (standing.needs.length > 0 || askedOf(standing) !== look.asking)) look.asking = null;
  if (standing.needs.length > 0) {
    const node = el("div");
    const list = el("ul", "gh-needs");
    list.append(...standing.needs.map((need) => needRow(need, standing.into, view, look)));
    node.append(el("b", undefined, t("mg.needs")), list);
    return [node];
  }
  if (look.asking !== null) return [question(look, standing, view)];
  // Yours to review: that comes first, and its button is there.
  if (view.asked) return [];
  const row = el("div", "gh-row");
  row.append(...stateSign("passing"), el("span", "gh-grow", t("mg.ready", standing.into)), keepFocus(button("btn-allow", t("mg.ask"), () => {
    look.asking = askedOf(standing);
    look.unsent = null;
    focusOnDraw("merge no");
    redraw();
  }), "merge ask"));
  return [row];
}

/** Where, as whom, how, and what its commit will say. */
function question(look: Look, standing: MergeStanding, view: MergeView): HTMLElement {
  const { pull, login, redraw } = view;
  const { ways, into, notes, deletes, head } = standing;
  const way = ways.find(({ method }) => method === look.way) ?? ways[0];
  const name = `${pull.repo}#${pull.number}`;
  const panel = el("div", "box-confirm");
  panel.append(el("b", undefined, t("mg.question", name, into, login)));
  if (ways.length > 1) {
    const group = el("span", "gh-seg gh-ways");
    group.setAttribute("role", "group");
    group.setAttribute("aria-label", t("mg.how"));
    for (const { method } of ways) {
      const one = keepFocus(button(method === way?.method ? "on" : "", t(`mg.way.${method}`), () => {
        look.way = method;
        redraw();
      }), `merge way ${method}`);
      one.setAttribute("aria-pressed", String(method === way?.method));
      one.disabled = look.sending;
      group.append(one);
    }
    panel.append(group);
  }
  if (way) panel.append(el("p", "box-as", `${t(`mg.does.${way.method}`)}${way.title ? ` ${t("mg.title", way.title)}` : ""}`));
  for (const note of notes) panel.append(el("p", "box-warn", `${needWords(note, into, false)} ${t("mg.optional")}`));
  if (deletes) panel.append(el("p", "box-as", t("mg.deletes", deletes)));
  if (look.unsent) panel.append(el("p", "box-error", t("review.failed", fromRust(look.unsent))));
  const no = keepFocus(button("btn-text", t("common.cancel"), () => {
    look.asking = null;
    look.unsent = null;
    focusOnDraw("merge ask");
    redraw();
  }), "merge no");
  const go = keepFocus(button("btn-allow", look.sending ? t("mg.sending") : t("mg.go"), () => {
    if (way) void send(look, way.method, head, into, view);
  }), "merge go");
  no.disabled = go.disabled = look.sending;
  for (const node of [no, go]) node.setAttribute("aria-label", `${node.textContent ?? ""} · ${name}`);
  const row = el("div", "box-buttons");
  row.append(no, go);
  panel.append(row);
  return panel;
}

async function send(look: Look, method: MergeWay["method"], head: string, into: string, view: MergeView): Promise<void> {
  if (look.sending) return;
  look.sending = true;
  look.unsent = null;
  view.redraw();
  try {
    await api.githubMerge(view.login, view.pull.url, view.id, head, into, method);
    look.asking = null;
    look.standing = null;
    look.sending = false;
    view.again();
  } catch (why) {
    look.unsent = String(why);
    look.sending = false;
    // What changed since is said in place of the question.
    read(look, view, true);
    view.redraw();
  }
}
