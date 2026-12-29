/**
 * Atlantis's plan whole, in a pull request's page (#324): each project's
 * resources field by field, its outputs, its warnings, and the text
 * Atlantis wrote. Read when it opens and again when Atlantis moves; the
 * facts come from `ferlo_core::atlantis::sheet`.
 */

import { button, copy, el } from "../../shared/dom";
import { fromRust, language, t } from "../../shared/i18n";
import { api, type AtlantisRun, type Plan, type PlanAct, type PlanField, type PlanResource, type PlanSheet, type PlanSheets, type PlanShown, type PlanTold, type PullRequest } from "../../shared/ipc";
import { aloneAsks, askedNow, asking, asPlanned, atlantisAsks, planningOnly } from "../atlantis/act";
import { logLink, nowLine, running, timer } from "../atlantis/atlantis";
import { envTags, kindName } from "../atlantis/plans";
import { keepFocus } from "../history/history";
import { atlantisIcon } from "../notch";
import { ghIcon, standSign } from "./page";
import { waited } from "./reviews";
import type { RunningActions } from "./running";

const ACTS = {
  add: ["+", "gp.add", "gp.added"],
  change: ["~", "gp.change", "gp.changed"],
  replace: ["±", "gp.replace", "gp.replaced"],
  destroy: ["−", "gp.destroy", "gp.destroyed"],
  read: ["≤", "gp.read", "gp.read"],
  move: ["→", "gp.move", "gp.moved"],
  forget: ["○", "gp.forget", "gp.forgot"],
  import: ["↓", "gp.import", "gp.imported"],
  drift: ["!", "gp.drift", "gp.drift"],
} as const;
const COUNTED = ["add", "change", "replace", "destroy"] as const;
type Only = (typeof COUNTED)[number] | "outputs";

/** One plan as read, and where you are in it. */
interface Look {
  sheets: PlanSheets | null;
  /** The ones before them: a project planned alone leaves the others there while it runs. */
  before: PlanSheets | null;
  /** The plan those are of. */
  beforeOf: string;
  /** The plan they are of (`planned_at`): never drawn for another. */
  of: string;
  /** What Atlantis said when it was last read: another, and it is read again. */
  version: string;
  /** The pull request's own time then: its comment may come after its status. */
  seen: string;
  reading: boolean;
  failed: string | null;
  /** Counts the reads: what is drawn is of one of them. */
  read: number;
  only: Only | null;
  raw: boolean;
  /** Every one open, or shut, but the ones you turned. */
  every: boolean | null;
  turned: Map<string, boolean>;
  /** The covered values you asked to see. */
  bare: Set<string>;
  copied: string | null;
}

/** The last ones opened; in memory only, as a plan may carry what nobody should keep. */
const looks = new Map<string, Look>();
const KEPT = 3;
/** The projects drawn last: a redraw (any agent's event) puts the same nodes back. */
let drawn: { key: string; node: HTMLElement } | null = null;

function lookOf(key: string): Look {
  const look = looks.get(key) ?? { sheets: null, before: null, beforeOf: "", of: "", version: "", seen: "", reading: false, failed: null, read: 0, only: null, raw: false, every: null, turned: new Map(), bare: new Set(), copied: null };
  looks.delete(key);
  looks.set(key, look);
  for (const old of [...looks.keys()].slice(0, -KEPT)) looks.delete(old);
  return look;
}

export interface PlanView {
  /** The pull request's, one account's. */
  key: string;
  login: string;
  id: string;
  pull: PullRequest;
  plan: Plan;
  merged: boolean;
  actions: RunningActions;
}

/** Everything its statuses tell of is in the comments read. */
const whole = (sheets: PlanSheets | null, { stage }: Plan): boolean =>
  sheets !== null && sheets.current && sheets.missing === 0 && ((stage !== "applied" && stage !== "apply_failed") || sheets.projects.some(({ applied }) => applied !== null));

/** A plan of its own is only there once planned; what an apply hands out, once it ends. */
function read(look: Look, { login, id, pull, plan, actions }: PlanView): void {
  if (look.of !== plan.planned_at) {
    if (look.sheets) {
      look.before = look.sheets;
      look.beforeOf = look.of;
    }
    look.sheets = null;
  }
  const of = look.of = plan.planned_at;
  const version = `${plan.stage} ${plan.at} ${of} ${plan.runs_done}`;
  if (plan.stage === "planning" || look.reading) return;
  if (look.version === version && (look.seen === pull.updated_at || whole(look.sheets, plan))) return;
  look.version = version;
  look.seen = pull.updated_at;
  look.reading = true;
  void api.githubPlan(login, pull.url, id).then(
    (sheets) => {
      if (look.of !== of) return;
      if (sheets?.at !== look.sheets?.at) {
        look.turned.clear();
        look.bare.clear();
      }
      look.sheets = sheets;
      look.failed = null;
    },
    (why: unknown) => {
      look.failed = String(why);
    },
  ).finally(() => {
    look.reading = false;
    look.read += 1;
    actions.redraw();
  });
}

const tally = (sheets: PlanSheet[], op: PlanAct): number => sheets.reduce((n, { resources }) => n + resources.filter((one) => one.op === op).length, 0);
const outsOf = (sheet: PlanSheet): PlanField[] => (ended(sheet) ? (sheet.applied?.outputs ?? []) : sheet.outputs);
const ended = ({ applied }: PlanSheet): boolean => applied !== undefined && applied !== null && !applied.failed;

/** One project: what its statuses say, what its plan says, or both. */
interface Project {
  id: string;
  label: string;
  run: AtlantisRun | undefined;
  sheet: PlanSheet | undefined;
}

const broke = ({ run, sheet }: Project): boolean => run?.state === "failed" || (sheet !== undefined && (sheet.applied ?? sheet).failed);

function projectsOf({ sheets, before, beforeOf }: Look, plan: Plan, url: string): Project[] {
  const runs = new Map(plan.runs.map((run) => [run.name, run]));
  // A plan going: the one before it is of another commit, but for the projects one planned alone left as they were.
  const only = planningOnly(url, beforeOf);
  const kept = only === null ? [] : (before?.projects ?? []).filter(({ id }) => id !== only);
  const all = plan.stage === "planning" || !sheets ? kept : sheets.projects;
  // Two workspaces of a folder share its label: each by its id then.
  const twice = (label: string): boolean => all.filter((one) => one.label === label).length > 1;
  const known: Project[] = all.map((sheet) => ({ id: sheet.id, label: twice(sheet.label) ? sheet.id : sheet.label, run: runs.get(sheet.id), sheet }));
  const seen = new Set(known.map(({ id }) => id));
  const every = [...known, ...plan.runs.filter(({ name }) => !seen.has(name)).map((run) => ({ id: run.name, label: run.env ? `${run.env} · ${run.label}` : run.label, run, sheet: undefined }))];
  // What failed asks first.
  return [...every.filter(broke), ...every.filter((one) => !broke(one))];
}

export function planView(view: PlanView): HTMLElement[] {
  const { key, pull, plan: raw, actions } = view;
  const look = lookOf(key);
  read(look, view);
  const plan = asPlanned(raw);
  const { redraw } = actions;
  const projects = projectsOf(look, raw, pull.url);
  const sheets = projects.flatMap(({ sheet }) => sheet ?? []);
  const name = `${pull.repo}#${pull.number}`;
  const alone = look.sheets?.alone ?? [];
  const { top, question } = asking(pull.url, alone.length > 0 ? { ...raw, targets: alone } : raw, name, actions);

  const head = el("div", "gh-planhead");
  const icon = atlantisIcon();
  const own = actions.mine(pull.url) !== undefined;
  const now = nowLine({ pull, own, merged: view.merged, order: 0, at: plan.at }, plan, actions.open);
  const asks = atlantisAsks(pull.url, raw, name, actions, own && pull.review === "approved" ? "btn-allow" : null);
  const comment = look.sheets?.url ?? plan.comment_url;
  head.append(icon, now, envTags(plan), el("span", "gh-grow"), ...(comment ? [button("btn-text gh-link", `${t("belt.openPlan")} ↗`, () => actions.open(comment))] : []), ...(asks ? [asks] : []));
  const over = [head, ...top, ...(question ? [question] : [])];
  const again = (): void => {
    look.version = "";
    redraw();
  };
  if (look.failed !== null && !look.reading && raw.stage !== "planning") {
    const node = el("div", "gh-none");
    node.append(el("p", "box-error", t("gh.failed", fromRust(look.failed))), button("btn-neutral", t("ana.again"), again));
    return [...over, node];
  }
  if (sheets.length === 0 && raw.stage !== "planning") return [...over, el("p", "gh-none", t(look.reading ? "gh.reading" : "gp.none"))];

  const some = tools(look, sheets, redraw);
  const stale = look.sheets && raw.stage !== "planning" ? [...apart(projects, look.sheets, raw), ...(look.sheets.current ? [] : [t("gp.older")]), ...(look.sheets.cut ? [t("gp.cut")] : []), ...(look.sheets.missing > 0 ? [t("gp.missing", look.sheets.missing)] : [])] : [];
  const both = el("div", "gh-files");
  const panes = paned(look, view, projects);
  both.append(list(look, projects, panes), panes);
  return [...over, ...some, ...stale.map((why) => el("p", "gh-note gh-note--box", why)), both];
}

/** Some failed, or were thrown away with them: what to do about it. */
function apart(projects: Project[], { alone }: PlanSheets, plan: Plan): string[] {
  if (alone.length === 0 || running(plan)) return [];
  const failed = projects.filter(broke).length;
  const gone = alone.filter(({ unsaved, applied, add, change, destroy }) => unsaved && !applied && add + change + destroy > 0).length;
  if (gone > 0) return [t("gp.unsaved", gone)];
  return failed > 0 ? [t("gp.someFailed", failed, projects.length)] : [];
}

/** What to see: all, only what is created, changed…; tidy, or as Atlantis wrote it. */
function tools(look: Look, sheets: PlanSheet[], redraw: () => void): HTMLElement[] {
  if (sheets.length === 0) return [];
  const bar = el("div", "gh-planbar");
  const outs = sheets.reduce((n, sheet) => n + outsOf(sheet).length, 0);
  const counted: Only[] = [...COUNTED.filter((op) => tally(sheets, op) > 0), ...(outs > 0 ? ["outputs" as const] : [])];
  if (look.only && !counted.includes(look.only)) look.only = null;
  if (!look.raw) {
    for (const only of [null, ...counted]) {
      const on = look.only === only;
      const chip = keepFocus(button(`gh-chip${on ? " on" : ""}`, "", () => {
        look.only = on ? null : only;
        redraw();
      }), `plan only ${only}`);
      chip.setAttribute("aria-pressed", String(on));
      if (only === null) chip.append(t("gp.all"));
      else if (only === "outputs") chip.append(`Outputs ${outs}`);
      else chip.append(el("i", `gh-op--${only}`, ACTS[only][0]), ` ${t(ACTS[only][1])} ${tally(sheets, only)}`);
      bar.append(chip);
    }
  }
  bar.append(el("span", "gh-grow"));
  if (!look.raw) {
    bar.append(keepFocus(button("btn-text gh-link", t(look.every ? "gp.closeAll" : "gp.openAll"), () => {
      look.every = !look.every;
      look.turned.clear();
      redraw();
    }), "plan every"));
  }
  const ways = el("span", "gh-seg");
  ways.setAttribute("role", "group");
  ways.setAttribute("aria-label", t("gh.look"));
  for (const raw of [false, true]) {
    const one = keepFocus(button(look.raw === raw ? "on" : "", t(raw ? "gp.raw" : "gp.tidy"), () => {
      look.raw = raw;
      redraw();
    }), `plan raw ${raw}`);
    one.setAttribute("aria-pressed", String(look.raw === raw));
    ways.append(one);
  }
  bar.append(ways);
  return [bar];
}

/** "+2 ~1 ±1", each in its color; none that changes, said. */
function signs(sheet: PlanSheet): HTMLElement {
  const node = el("span", "gh-signs");
  for (const op of COUNTED) {
    const n = tally([sheet], op);
    if (n > 0) node.append(el("i", `gh-op--${op}`, `${ACTS[op][0]}${n}`));
  }
  if (node.childElementCount === 0 && !sheet.failed) node.append(el("small", undefined, sheet.no_changes ? t("gp.nothing") : sheet.outputs.length > 0 ? "Outputs" : ""));
  return node;
}

function stands(project: Project): Element {
  const { run, sheet } = project;
  if (run?.state === "running" || run?.state === "queued" && !sheet) return standSign({ state: "pending", waiting: run.state === "queued" });
  return standSign({ state: broke(project) ? "failing" : "passing" });
}

function list(look: Look, projects: Project[], panes: HTMLElement): HTMLElement {
  const node = el("nav", "gh-tree gh-jobs gh-projs");
  node.dataset.scroll = "plan projects";
  node.setAttribute("aria-label", t("gp.projects"));
  node.append(el("small", "gh-group", t("gp.projects")));
  for (const project of projects) {
    const { id, label, sheet, run } = project;
    const row = keepFocus(button("gh-leaf", "", () => {
      const box = [...panes.querySelectorAll<HTMLElement>("[data-project]")].find((one) => one.dataset.project === id);
      if (box) panes.scrollTop = box.offsetTop;
    }), `plan to ${id}`);
    row.title = id;
    const words = el("span", "gh-grow", label);
    row.append(stands(project), words, ...(sheet ? [signs(sheet)] : run?.state === "queued" ? [el("small", undefined, t("gh.queued"))] : []));
    node.append(row);
  }
  if (look.sheets) node.append(el("p", "gh-jobs-note", t("gp.note")));
  return node;
}

function paned(look: Look, view: PlanView, projects: Project[]): HTMLElement {
  const { key, pull, plan, actions, login } = view;
  // The one with the keys is taken out and put back: they go back to it, unless something else took them.
  const held = document.activeElement;
  if (held instanceof HTMLElement && drawn?.node.contains(held)) {
    queueMicrotask(() => {
      if (held.isConnected && document.activeElement === document.body) held.focus({ preventScroll: true });
    });
  }
  const state = JSON.stringify([key, language(), look.read, look.only, look.raw, look.every, [...look.turned], [...look.bare], look.copied, plan, login, actions.writer(pull.url), askedNow(pull.url, plan), planningOnly(pull.url, look.beforeOf)]);
  if (drawn?.key !== state) {
    const node = el("div", "gh-diffs");
    node.dataset.scroll = `gh plan ${key}`;
    node.append(...projects.flatMap((project) => box(look, view, project)));
    if (node.childElementCount === 0) node.append(el("p", "gh-none", t("gh.reading")));
    drawn = { key: state, node };
  }
  // Drawn again or not, the keys keep their place.
  for (const one of drawn.node.querySelectorAll<HTMLElement>("[data-focus]")) keepFocus(one, one.dataset.focus ?? "");
  return drawn.node;
}

function box(look: Look, { pull, plan, actions }: PlanView, project: Project): HTMLElement[] {
  const { id, label, run, sheet } = project;
  const outs = sheet ? outsOf(sheet) : [];
  const rows = (sheet?.resources ?? []).filter(({ op }) => !look.only || op === look.only);
  if (look.only && !look.raw && sheet && rows.length === 0 && !(look.only === "outputs" && outs.length > 0)) return [];
  const node = el("article", "gh-file");
  node.dataset.project = id;
  const head = el("div", "gh-filehead gh-projhead");
  const name = el("code", undefined, label);
  name.title = id;
  head.append(stands(project), name);
  if (sheet?.env && !label.startsWith(sheet.env)) head.append(el("span", `plan-env${sheet.production ? " plan-env--prod" : ""}`, sheet.env));
  const said = el("span", "gh-grow gh-dim");
  if (run?.state === "running") said.append(t(plan.stage === "applying" ? "gp.applying" : "gp.planning"), ...(plan.live?.project === id ? [" ", timer(plan.live.since)] : []));
  else if (run?.state === "queued" && running(plan)) said.append(t("gh.queued"));
  else if (sheet?.applied) said.append(t(sheet.applied.failed ? "gp.notApplied" : "gp.applied", waited(sheet.applied.at)));
  head.append(said, ...(sheet ? [signs(sheet)] : []));
  const alone = running(plan) ? undefined : look.sheets?.alone.find((one) => one.id === id);
  if (alone?.unsaved && !alone.applied && alone.add + alone.change + alone.destroy > 0) {
    const tag = el("span", "gh-tag gh-tag--forces", t("gp.notKept"));
    tag.title = t("gp.notKeptWhy");
    head.append(tag);
  }
  if (alone) head.append(...aloneAsks(pull.url, plan, { ...alone, label }, `${pull.repo}#${pull.number}`, actions));
  if (run?.url) head.append(logLink(run.url, run.state === "running", actions.open));
  node.append(head);
  if (!sheet) node.append(el("p", "gh-hint gh-hint--flat", t(!running(plan) ? "gp.elsewhere" : run?.state === "queued" ? "gp.waits" : "gp.comes")));
  else if (look.raw) node.append(...original(look, sheet, actions.redraw));
  else node.append(...tidy(look, sheet, rows, outs, actions));
  if (node.childElementCount === 1) node.classList.add("gh-file--shut");
  return [node];
}

/** A row that opens what is under it. */
function fold(look: Look, key: string, byItself: boolean, redraw: () => void, ...parts: (Node | string)[]): [HTMLElement, boolean] {
  const on = look.turned.get(key) ?? look.every ?? byItself;
  const row = keepFocus(button("gh-step", "", () => {
    look.turned.set(key, !on);
    redraw();
  }), `plan ${key}`);
  row.setAttribute("aria-expanded", String(on));
  row.append(el("i", "gh-dim", on ? "▾" : "▸"), ...parts);
  return [row, on];
}

function tidy(look: Look, sheet: PlanSheet, rows: PlanResource[], outs: PlanField[], actions: RunningActions): HTMLElement[] {
  const { redraw } = actions;
  const out: HTMLElement[] = [];
  const now = sheet.applied;
  if (!look.only) out.push(...wrong(look, `${sheet.id} plan`, sheet, redraw), ...(now ? wrong(look, `${sheet.id} apply`, now, redraw) : []));
  if (sheet.odd || now?.odd) out.push(el("p", "gh-note", t("gp.odd")));
  // What changed outside of Terraform is not what it will do: after it.
  for (const one of [...rows.filter(({ op }) => op !== "drift"), ...rows.filter(({ op }) => op === "drift")]) out.push(...resource(look, sheet, one, redraw));
  if (outs.length > 0 && (!look.only || look.only === "outputs")) {
    const done = ended(sheet);
    const node = el("div", "gh-fields gh-outs");
    const title = el("p");
    title.append(el("b", undefined, "Outputs"), " ", el("small", undefined, t(done ? "gp.outsNow" : "gp.outsPlan")));
    node.append(title, ...outs.map((one, i) => field(look, `${sheet.id} out ${done} ${i}`, one, redraw, done)));
    out.push(node);
  }
  if (!look.only) out.push(...notices(look, `${sheet.id} plan`, sheet, false, redraw), ...(now ? notices(look, `${sheet.id} apply`, now, false, redraw) : []));
  return out;
}

/** Why it failed, on top: Atlantis's refusal, its errors, or where to read it. */
function wrong(look: Look, key: string, told: PlanTold, redraw: () => void): HTMLElement[] {
  const errors = notices(look, key, told, true, redraw);
  if (!told.failed || errors.length > 0) return errors;
  return [el("p", "gh-note gh-note--bad", told.refused || t("gp.failed"))];
}

function notices(look: Look, key: string, told: PlanTold, error: boolean, redraw: () => void): HTMLElement[] {
  return told.notices.flatMap((one, i) => {
    if (one.error !== error) return [];
    const [row, on] = fold(look, `${key} notice ${i}`, error, redraw, ghIcon(error ? "failing" : "skip", error ? "failing" : "amber"), el("span", "gh-grow gh-cutoff", `${t(error ? "gp.error" : "gp.warning")}: ${one.title}`));
    return on ? [row, el("div", "gh-raw", one.text)] : [row];
  });
}

function resource(look: Look, sheet: PlanSheet, one: PlanResource, redraw: () => void): HTMLElement[] {
  const [, word, after] = ACTS[one.op];
  const done = ended(sheet);
  const forced = one.fields.filter(({ forces }) => forces).map(({ name }) => name);
  const about = [kindName(one.kind), forced.length > 0 ? t("gp.because", forced.join(", ")) : ""].filter(Boolean).join(" · ");
  const key = `${sheet.id} ${one.op} ${one.address}`;
  const [row, on] = fold(look, key, one.op === "change" || one.op === "replace" || one.op === "destroy", redraw, el("span", `gh-op gh-op--${one.op}`, t(done ? after : word)), el("code", undefined, one.address), el("small", "gh-grow gh-cutoff", about));
  if (!on) return [row];
  const node = el("div", "gh-fields");
  if (one.why) node.append(el("p", "gh-dim", one.why));
  node.append(...one.fields.map((f, i) => field(look, `${key} ${i}`, f, redraw, false)));
  if (one.later.length > 0) node.append(el("p", "gh-dim", `${one.later.join(", ")}: ${t("gp.later")}`));
  if (one.same > 0) node.append(el("p", "gh-dim", t("gp.same", one.same)));
  if (one.cut) node.append(el("p", "gh-dim", t("gp.moreInRaw")));
  if (node.childElementCount === 0) node.append(el("p", "gh-dim", t("gp.noFields")));
  return [row, node];
}

function field(look: Look, key: string, one: PlanField, redraw: () => void, copies: boolean): HTMLElement {
  const lines = one.diff ?? [];
  const row = el("div", `gh-field${lines.length > 0 ? " gh-field--all" : ""}`);
  const mine = `${key} ${one.name}`;
  row.append(el("code", "gh-dim", one.name));
  const value = el("div");
  if (lines.length > 0) {
    value.className = "gh-code gh-fielddiff";
    for (const line of lines) {
      const sign = line[0] ?? " ";
      const node = el("div", `gh-line${sign === "+" ? " gh-line--in" : sign === "-" ? " gh-line--out" : ""}`);
      node.append(el("span", "gh-sign", sign), el("span", "code-text", line.slice(1)));
      value.append(node);
    }
    if (one.after) value.append(el("p", "gh-dim gh-fieldthen", `→ ${t("gp.later")}`));
  } else {
    if (one.before) value.append(shown(look, `${mine} before`, one.before, "gh-was", redraw), el("span", "gh-dim", " → "));
    if (one.after) value.append(shown(look, `${mine} after`, one.after, copies ? "" : "gh-is", redraw));
    else value.append(el("span", "gh-dim", t("gp.gone")));
  }
  if (one.forces) value.append(el("em", "gh-tag gh-tag--forces", t("gp.forces")));
  if (one.cut) value.append(el("p", "gh-dim", t("gp.long")));
  row.append(value);
  const text = copies && !one.cut && typeof one.after === "object" ? ("text" in one.after ? one.after.text : one.after.covered) : null;
  if (text !== null) {
    const go = keepFocus(button("btn-text gh-link", t(look.copied === mine ? "gp.copied" : "gp.copy"), () => {
      // As a value, not as Terraform quotes it.
      void copy(unquoted(text)).then((copied) => {
        look.copied = copied ? mine : null;
        redraw();
      });
    }), `plan copy ${mine}`);
    go.setAttribute("aria-label", `${t("gp.copy")} · ${one.name}`);
    row.append(go);
  }
  return row;
}

function unquoted(text: string): string {
  // "<<EOT", its lines, "EOT"; with "<<-", they are moved to the right.
  const [, dash, , inside] = /^<<(-?)(\w+)\n(?:([^]*)\n)?[ \t]*\2$/.exec(text) ?? [];
  if (dash !== undefined) {
    const lines = (inside ?? "").split("\n");
    const edge = dash ? Math.min(...lines.filter((line) => line.trim()).map((line) => line.search(/\S/))) : 0;
    return lines.map((line) => line.slice(edge)).join("\n");
  }
  if (!/^".*"$/s.test(text)) return text;
  try {
    return String(JSON.parse(text));
  } catch {
    return text.slice(1, -1);
  }
}

function shown(look: Look, key: string, value: PlanShown, tone: string, redraw: () => void): HTMLElement {
  if (value === "later") return el("span", "gh-dim", t("gp.later"));
  if (value === "hidden") return el("span", "gh-dim", t("gp.hidden"));
  if ("text" in value) return el("code", tone, value.text);
  if (look.bare.has(key)) return el("code", tone, value.covered);
  const go = keepFocus(button("btn-text gh-link", `•••••••• ${t("gp.show")}`, () => {
    look.bare.add(key);
    redraw();
  }), `plan show ${key}`);
  go.title = t("gp.covered");
  return go;
}

/** What Atlantis wrote, its preparation folded: nothing of it is lost. */
function original(look: Look, sheet: PlanSheet, redraw: () => void): HTMLElement[] {
  const part = (key: string, { text, noise, more }: PlanTold): HTMLElement[] => {
    const out: HTMLElement[] = [];
    const lines = noise ? noise.split("\n").length : 0;
    if (lines > 0) {
      const [row, on] = fold(look, `${sheet.id} ${key} noise`, false, redraw, el("span", "gh-dim", t("gp.noise", lines)));
      out.push(row, ...(on ? [el("div", "gh-raw gh-dim", noise)] : []));
    }
    if (text) out.push(tinted(text));
    if (more > 0) out.push(el("p", "gh-hint gh-hint--flat", t("gh.more", more)));
    return out;
  };
  const plan = part("plan", sheet);
  if (!sheet.applied) return plan;
  return [...plan, el("p", "gh-note", t("gp.applyWrote")), ...part("apply", sheet.applied)];
}

/** Terraform's own signs, in their colors; lines of the same one together, as a plan has thousands. */
function tinted(text: string): HTMLElement {
  const node = el("div", "gh-raw");
  let tone = "";
  let lines: string[] = [];
  const flush = (): void => {
    if (lines.length > 0) node.append(el("div", tone && `gh-op--${tone}`, lines.join("\n") || " "));
    lines = [];
  };
  for (const line of text.split("\n")) {
    const own = /^\s*(-\/\+|\+\/-|[+~-]) /.exec(line)?.[1];
    const next = !own ? (/^\s*[╷│╵]/.test(line) ? "change" : "") : own === "+" ? "add" : own === "-" ? "destroy" : own === "~" ? "change" : "replace";
    if (next !== tone) flush();
    tone = next;
    lines.push(line);
  }
  flush();
  return node;
}
