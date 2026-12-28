/**
 * A pull request from a conversation (25/12, ADR 0006, 16): the screen in
 * the code's place, with what goes, its words and who approves; and the card
 * in the conversation, when a message of yours asked for one. The steps are
 * Rust's (`pull.rs`): here is what they are, and your clicks.
 */

import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, type PullDraft, type PullPeople, type PullRequest, type PullView, type TerminalResume } from "../../shared/ipc";
import { face } from "../github/faces";
import { askButton, askPanel, pullMade } from "../github/ask";
import { fileParts } from "../history/code";
import { morph } from "../history/morph";
import type { ViewNotice } from "../notices/notices";

type Agent = TerminalResume["agent"];

/** What the screen and the card need of the island around them. */
export interface PullKit {
  redraw: () => void;
  /** The screen, on this conversation. */
  screen: () => void;
  /** A file beside it, at the code. */
  file: (path: string) => void;
}

interface Screen {
  node: HTMLElement;
  /** Its title for the panel's head. */
  title: () => string;
  draw: () => void;
}

/** As Rust's `MAX_REVIEWERS`. */
const MOST_ASKED = 10;
const BEFORE = 5;
const TYPED_MS = 400;

const keyOf = (agent: Agent, id: string): string => `${agent} ${id}`;
/** The last one of each conversation, as Rust says it. */
const jobs = new Map<string, PullView>();
let see: (url: string) => void = () => undefined;
let found: (url: string) => { pull: PullRequest; login: string } | null = () => null;

/** `open`: PRs, on that one; `pull`: one of yours as the island reads it, once it does. */
export function setPullHooks(open: typeof see, pull: typeof found): void {
  see = open;
  found = pull;
}

/** One went on; true when it just ended, or stopped. */
export function pullCame(view: PullView): boolean {
  const where = keyOf(view.agent, view.id);
  const went = jobs.get(where)?.going ?? false;
  jobs.set(where, view);
  // You picked who approves, or nobody, on its screen or in your message: the closed island does not ask it again.
  if (view.pull && (!view.chat || view.reviewers.length > 0)) pullMade(view.pull.url);
  return went && !view.going;
}

/** Its files are going: a message for the agent waits. */
export const pullGoing = (agent: string, id: string): boolean => jobs.get(keyOf(agent === "codex" ? "codex" : "claude", id))?.going ?? false;

/** One asked in the conversation ended: green with its number, red with why. On its screen, or stopped by you: you were there. */
export function pullNotice(view: PullView): ViewNotice | null {
  const { failed, pull } = view;
  if (!view.chat || failed?.code === "stopped" || !(pull && view.done) && !failed) return null;
  const make = (): ViewNotice => ({
    key: `${PULL_NOTICE}${view.agent} ${view.id}`,
    tone: failed ? "red" : "green",
    say: failed || !pull ? t("pull.say.failed") : t(view.update ? "pull.updated" : pull.draft ? "pull.madeDraft" : "pull.made", pull.number).replace("✓ ", ""),
    detail: view.leak ? t("pull.leak", view.leak.file, view.leak.line) : failed ? why(failed.code) : pull?.title ?? "",
    agent: view.agent === "codex" ? "codex" : "claude-code",
    where: view.repo.split("/").at(-1) ?? "",
    conversation: view.id,
    again: make,
  });
  return make();
}
export const PULL_NOTICE = "request-pull:";

const madeIn = (agent: Agent, id: string): PullView | null => {
  const job = jobs.get(keyOf(agent, id));
  return job?.done && job.pull ? job : null;
};
/** "Create PR", or "Send to PR #128" once there is one. */
export const pullWord = (agent: Agent, id: string): string => {
  const made = madeIn(agent, id);
  return made?.pull ? t("pull.sendTo", made.pull.number) : t("pull.create");
};
/** The pull request `path` went in, from here. */
export const pullOf = (agent: Agent, id: string, path: string): number | null => {
  const made = madeIn(agent, id);
  return made?.files.includes(path) ? made.pull?.number ?? null : null;
};

const handles = (logins: readonly string[]): string => logins.map((login) => `@${login}`).join(", ");

function stepWord(view: PullView, what: PullView["steps"][number]["what"]): string {
  switch (what) {
    case "words": return t("pull.step.words");
    case "check": return t("pull.step.check");
    case "branch": return t("pull.step.branch", view.to);
    case "add": return t("pull.step.add", view.files.length);
    case "commit": return t("pull.step.commit");
    case "push": return t("pull.step.push", view.to);
    case "pull": return t("pull.step.pull");
    case "ask": return t("pull.step.ask", handles(view.reviewers));
  }
}

/** A code from Rust, in words. */
function why(code: string): string {
  switch (code) {
    case "no-gh": return t("pull.err.noGh");
    case "no-access": return t("pull.err.noAccess");
    case "not-github": return t("pull.err.notGithub");
    case "no-branch": return t("pull.err.noBranch");
    case "main": return t("pull.err.main");
    case "moved": return t("pull.err.moved");
    case "nothing": return t("pull.err.nothing");
    case "not-ours": return t("pull.err.notOurs");
    case "leak-text": return t("pull.err.leakText");
    case "not-now": return t("pull.err.notNow");
    case "no-writer": return t("pull.err.noWriter");
    case "answering": return t("pull.err.answering");
    case "too-big": return t("pull.err.tooBig");
    case "step": return t("pull.err.step");
    case "github": return t("pull.err.github");
    case "stopped": return t("pull.err.stopped");
    case "too-long": return t("pull.err.tooLong");
    case "busy": return t("pull.err.busy");
    case "gone": return t("pull.err.gone");
    case "invalid": return t("pull.err.invalid");
    case "no-git": return t("pull.err.noGit");
    case "not-repo": return t("pull.err.notRepo");
    case "own-programs": return t("pull.err.ownPrograms");
    default: return fromRust(code);
  }
}

/** A button that stays the same one while it is drawn again. */
function key<T extends HTMLElement>(node: T, name: string): T {
  node.dataset.focus = `pull ${name}`;
  return node;
}

/** Its steps, why it stopped and what you can do about it. */
function progress(view: PullView, kit: PullKit, said: (code: string) => void): HTMLElement[] {
  const { agent, id } = view;
  const list = el("div", "pull-steps");
  for (const step of view.steps) {
    const line = el("div", `pull-step pull-step--${step.mark}`);
    const mark = step.mark === "now" ? el("i", "turn-spin") : el("i", "pull-mark", step.mark === "done" ? "✓" : step.mark === "failed" ? "✗" : "○");
    line.append(mark, el("span", undefined, stepWord(view, step.what)));
    list.append(line);
  }
  const out: HTMLElement[] = [list];
  const acts = el("div", "pull-acts");
  const act = (name: string, className: string, label: string, go: () => void): void => {
    acts.append(key(button(className, label, go), `${name} ${agent} ${id}`));
  };
  const call = (work: Promise<unknown>): void => void work.catch((error: unknown) => said(String(error)));
  if (view.going) {
    act("stop", "btn-neutral", t("pull.stop"), () => call(api.pullStop(agent, id)));
    return [...out, acts];
  }
  const { failed, leak } = view;
  if (!failed) return out;
  const alert = el("div", "pull-why");
  alert.setAttribute("role", "alert");
  if (leak) {
    // Already in a commit, leaving the file out changes nothing: what goes is the history.
    const goes = view.steps.some((s) => s.what === "check" && s.mark === "failed");
    alert.append(el("b", undefined, t("pull.leak", leak.file, leak.line)), el("span", undefined, t(goes ? "pull.leakWhat" : "pull.leakOld")));
    out.push(alert);
    if (!leak.outside) act(`see ${leak.file}`, "btn-neutral", t("pull.leakSee"), () => kit.file(leak.file));
    if (goes && view.files.length > 1) act("skip", "btn-neutral", t("pull.leakSkip"), () => call(api.pullAgain(agent, id, true)));
    act("fine", "btn-neutral", t("pull.leakFine"), () => call(api.pullFine(agent, id)));
    act("again", "btn-allow", t("pull.again"), () => call(api.pullAgain(agent, id, false)));
    return [...out, acts];
  }
  alert.append(el("span", undefined, why(failed.code)));
  if (failed.said) alert.append(el("pre", undefined, failed.said));
  out.push(alert);
  if (failed.code === "nothing") return out;
  if (["not-ours", "main", "moved", "invalid", "gone", "not-now", "no-writer", "leak-text"].includes(failed.code)) act("screen", "btn-allow", t("pull.screen"), kit.screen);
  else act("again", "btn-allow", t("pull.again"), () => call(api.pullAgain(agent, id, false)));
  return [...out, acts];
}

/** What came of it: where it is, and who approves when nobody was asked. */
function outcome(view: PullView, said: (code: string) => void): HTMLElement[] {
  const { pull } = view;
  if (!pull) return [];
  const head = el("div", "pull-done");
  head.append(el("b", undefined, t(view.update ? "pull.updated" : pull.draft ? "pull.madeDraft" : "pull.made", pull.number)), el("span", undefined, pull.title), el("small", undefined, `⎇ ${view.to} → ${view.base}${view.files.length > 0 ? ` · ${t("pull.files", view.files.length)}` : ""}`));
  const out: HTMLElement[] = [head];
  if (view.reviewers.length > 0) out.push(el("p", "pull-note", t("pull.asked", handles(view.reviewers))));
  if (view.lost.length > 0) out.push(el("p", "pull-note", t("pull.lost", view.lost.join(", "))));
  if (view.chat && view.left.length > 0) {
    const left = el("p", "pull-note", t("pull.left", view.left.length));
    left.title = view.left.join("\n");
    out.push(left);
  }
  const acts = el("div", "pull-acts");
  acts.append(key(button("btn-allow", t("pull.see"), () => see(pull.url)), `see ${pull.url}`), key(button("btn-neutral", t("pull.out"), () => {
    api.pullOpen(view.agent, view.id).catch((error: unknown) => said(String(error)));
  }), `out ${pull.url}`));
  out.push(acts);
  if (view.reviewers.length === 0) {
    const mine = found(pull.url);
    if (mine) {
      const panel = askPanel(mine.pull);
      if (panel) out.push(panel);
      else acts.append(...askButton(mine.pull, mine.login));
    }
  }
  return out;
}

/** `node` as `fresh` is; the reviewers' picker has a field that is one node from drawing to drawing: put in as it is. */
function put(node: HTMLElement, fresh: HTMLElement): void {
  if (fresh.querySelector(".box-field")) node.replaceChildren(...fresh.childNodes);
  else morph(node, fresh, false);
}

/** Where each card is drawn, the same node while its conversation is open. */
const cards = new Map<string, HTMLElement>();
/** Another conversation shows: a card drawn again is a new one, with this one's clicks. */
export const forgetCards = (): void => cards.clear();
/** What a click of a card could not do, by its conversation. */
const saids = new Map<string, string>();

/** What the conversation says of its pull request; `at`, when it was asked. `null` when there is none, or its screen says it (`shown`). */
export function pullCard(agent: Agent, id: string, shown: boolean, kit: PullKit): { node: HTMLElement; at: number } | null {
  const where = keyOf(agent, id);
  const view = jobs.get(where);
  if (!view || (shown && !view.chat)) return null;
  let node = cards.get(where);
  if (!node) {
    node = el("section", "turn pull-card");
    node.setAttribute("aria-label", t("pull.create"));
    cards.set(where, node);
  }
  const said = (code: string): void => {
    saids.set(where, code);
    kit.redraw();
  };
  const fresh = node.cloneNode(false) as HTMLElement;
  if (view.going) saids.delete(where);
  const error = saids.get(where);
  fresh.append(...(view.done ? outcome(view, said) : [el("b", "pull-title", view.repo ? t(view.update ? "pull.cardUpdate" : "pull.card", view.repo) : t("pull.create")), ...progress(view, kit, said)]), ...(error ? [el("p", "pull-note", why(error))] : []));
  put(node, fresh);
  return { node, at: view.at_ms };
}

interface Texts {
  commit: HTMLInputElement;
  title: HTMLInputElement;
  body: HTMLTextAreaElement;
  branch: HTMLInputElement;
}

/** The screen, in the code's place: read as it opens; its fields are the same ones until it shuts. */
export function pullScreen(agent: Agent, id: string, kit: PullKit, leave: () => void, alive: () => boolean): Screen {
  const where = keyOf(agent, id);
  let draft: PullDraft | null = null;
  let failed: string | null = null;
  const picked = new Set<string>();
  let seeded = false;
  /** Its steps show here: it began on this screen, or was going as it opened. */
  let watching = jobs.get(where)?.going ?? false;
  let starting = false;
  let writing = false;
  let wrote: "ai" | "failed" | null = null;
  let people: PullPeople | null = null;
  let peopleFailed = false;
  let query = "";
  let typing: number | undefined;
  let asked: string[] = [];
  let asDraft = false;
  /** What you changed yourself: no suggestion goes over it. */
  const yours = new Set<keyof Texts>();

  const node = el("div", "pull-screen");
  const body = el("div", "pull-body");
  const notes = el("div", "pull-notes");
  const to = el("div", "pull-to");
  const files = el("div", "pull-files");
  const whom = el("div", "pull-whom");
  const wrap = el("p", "pull-note");
  const foot = el("div", "pull-foot");
  const field = <T extends HTMLInputElement | HTMLTextAreaElement>(name: keyof Texts, input: T, label: string, max: number): [T, HTMLElement] => {
    input.maxLength = max;
    input.className = "box-field box-field--line";
    input.autocomplete = "off";
    input.addEventListener("input", () => {
      yours.add(name);
      draw();
    });
    keys(input);
    const box = el("label", "pull-field");
    box.append(el("span", undefined, label), input);
    return [input, box];
  };
  /** Typing here moves nothing else on the island; Esc goes back to the code. */
  const keys = (input: HTMLElement): void => input.addEventListener("keydown", (event) => {
    event.stopPropagation();
    if (event.isComposing || event.key !== "Escape") return;
    event.preventDefault();
    leave();
  });
  const [branch, branchBox] = field("branch", el("input"), t("pull.branch"), 100);
  branch.spellcheck = false;
  const [commit, commitBox] = field("commit", el("input"), t("pull.commit"), 250);
  const [title, titleBox] = field("title", el("input"), t("pull.title"), 250);
  const [text, textBox] = field("body", el("textarea"), t("pull.body"), 20_000);
  text.rows = 6;
  const texts: Texts = { commit, title, body: text, branch };
  const seek = el("input", "box-field box-field--line");
  seek.maxLength = 60;
  seek.placeholder = t("prs.ask.search");
  seek.setAttribute("aria-label", t("prs.ask.search"));
  keys(seek);
  seek.addEventListener("input", () => {
    query = seek.value.trim();
    window.clearTimeout(typing);
    typing = window.setTimeout(() => void readPeople(), TYPED_MS);
    draw();
  });
  const asDraftBox = el("label", "pull-check");
  const tickDraft = el("input");
  tickDraft.type = "checkbox";
  tickDraft.addEventListener("change", () => {
    asDraft = tickDraft.checked;
    draw();
  });
  const draftWhy = el("small");
  asDraftBox.append(tickDraft, el("span", undefined, t("pull.draft")), draftWhy);
  const only = el("div", "pull-only");
  const approve = el("div", "pull-group", t("pull.approve"));
  only.append(titleBox, approve, seek, whom, textBox, asDraftBox);
  body.append(notes, to, branchBox, files, commitBox, only, wrap);
  node.append(body, foot);

  const job = (): PullView | null => (watching ? jobs.get(where) ?? null : null);
  const paint = (part: HTMLElement, nodes: (HTMLElement | string)[]): void => {
    const fresh = part.cloneNode(false) as HTMLElement;
    fresh.append(...nodes);
    fresh.hidden = nodes.length === 0;
    morph(part, fresh, false);
  };
  const say = (code: string): void => {
    failed = code;
    draw();
  };

  async function read(): Promise<void> {
    failed = null;
    draft = null;
    draw();
    try {
      const now = await api.pullDraft(agent, id);
      if (!alive()) return;
      draft = now;
      // Read again, your marks stay.
      if (!seeded) for (const f of now.files) if (f.own || f.yours) picked.add(f.path);
      seeded = true;
      const there = new Set(now.files.map((f) => f.path));
      for (const path of picked) if (!there.has(path)) picked.delete(path);
      draw();
      void write();
      if (!now.open) void readPeople();
    } catch (error) {
      if (alive()) say(String(error));
    }
  }

  async function write(): Promise<void> {
    if (writing) return;
    writing = true;
    wrote = null;
    draw();
    try {
      const said = await api.pullWords(agent, id, [...picked]);
      for (const name of ["commit", "title", "body", "branch"] as const) if (!yours.has(name)) texts[name].value = said[name];
      wrote = "ai";
    } catch {
      wrote = "failed";
    }
    writing = false;
    if (alive()) draw();
  }

  async function readPeople(): Promise<void> {
    const words = query;
    try {
      const now = await api.pullPeople(agent, id, words);
      if (words !== query) return;
      people = now;
      peopleFailed = false;
    } catch {
      if (words !== query) return;
      peopleFailed = true;
    }
    if (alive()) draw();
  }

  const update = (): boolean => draft?.open !== null && draft?.open !== undefined;
  const ready = (): boolean => {
    if (!draft || starting) return false;
    const goes = picked.size > 0 || draft.ahead > 0;
    return goes && (picked.size === 0 || commit.value.trim() !== "") && (update() || title.value.trim() !== "") && (!draft.main || branch.value.trim() !== "");
  };

  async function start(): Promise<void> {
    if (!draft || !ready()) return;
    starting = true;
    failed = null;
    draw();
    try {
      // The view of a try before must not show as this one's.
      jobs.delete(where);
      await api.pullStart(agent, id, {
        files: [...picked],
        branch: draft.main ? branch.value.trim() : null,
        commit: commit.value.trim(),
        title: draft.open?.title ?? title.value.trim(),
        body: update() ? "" : text.value.trim(),
        draft: !update() && asDraft,
        reviewers: update() ? [] : asked,
      });
      watching = true;
    } catch (error) {
      failed = String(error);
    }
    starting = false;
    kit.redraw();
  }

  function person(login: string, name: string | undefined, note: string): HTMLElement {
    const on = asked.includes(login);
    const row = el("div", "who-row ask-row");
    row.dataset.key = `who ${login}`;
    const words = el("span", "who-words");
    words.append(el("b", undefined, name ?? login), el("small", undefined, note ? `@${login} · ${note}` : `@${login}`));
    const pick = key(button(`btn-neutral ask-pick-one${on ? " on" : ""}`, on ? "✓" : "+", () => {
      asked = asked.includes(login) ? asked.filter((one) => one !== login) : [...asked, login].slice(0, MOST_ASKED);
      draw();
    }), `who ${login}`);
    pick.setAttribute("aria-pressed", String(on));
    pick.setAttribute("aria-label", t(on ? "prs.ask.unpick" : "prs.ask.pick", login));
    row.append(face(login, "box-face", name ?? login), words, pick);
    return row;
  }

  function peopleRows(): HTMLElement[] {
    const rows: HTMLElement[] = [];
    const names = new Map([...(people?.before ?? []), ...(people?.people ?? [])].map((who) => [who.login, who.name]));
    const before = new Set(people?.before.map((who) => who.login));
    const fits = (login: string): boolean => `${login} ${names.get(login) ?? ""}`.toLowerCase().includes(query.replace(/^@/, "").toLowerCase());
    const shown = query ? [...names.keys()].filter(fits) : [...before].slice(0, BEFORE);
    // Whoever you marked stays in sight, whatever you look for.
    for (const login of new Set([...asked, ...shown])) rows.push(person(login, names.get(login), before.has(login) ? t("pull.before") : ""));
    if (peopleFailed) rows.push(el("p", "pull-note", t("pull.peopleFailed")));
    else if (!people) rows.push(el("p", "pull-note", t("prs.ask.looking")));
    else if (shown.length === 0) rows.push(el("p", "pull-note", query ? t("prs.ask.none", query, draft?.repo.split("/").at(-1) ?? "") : t("pull.nobody")));
    return rows;
  }

  function fileRow(file: PullDraft["files"][number]): HTMLElement {
    const { dir, name } = fileParts(file.path);
    const row = el("label", "pull-file");
    row.dataset.key = `file ${file.path}`;
    row.title = file.path;
    const tick = el("input");
    tick.type = "checkbox";
    tick.checked = picked.has(file.path);
    tick.dataset.path = file.path;
    row.append(tick, el("span", "rail-file", name), el("small", undefined, [dir, file.yours ? t("pull.yours") : ""].filter(Boolean).join(" · ")), el("span", "rail-gap"), ...(file.state === "edited" ? [] : [el("em", undefined, t(file.state === "new" ? "code.new" : "code.gone"))]), ...(file.added ? [el("span", "hist-add", `+${file.added}`)] : []), ...(file.removed ? [el("span", "hist-del", `−${file.removed}`)] : []));
    return row;
  }
  files.addEventListener("change", (event) => {
    const tick = event.target;
    const path = tick instanceof HTMLInputElement ? tick.dataset.path : undefined;
    if (path === undefined || !(tick instanceof HTMLInputElement)) return;
    if (tick.checked) picked.add(path);
    else picked.delete(path);
    draw();
  });

  function draw(): void {
    const view = job();
    if (view?.done) {
      const panel = outcome(view, say);
      const fresh = el("div", "pull-body pull-body--done");
      fresh.append(...(failed ? [el("p", "pull-note", why(failed))] : []), ...panel);
      if (body.isConnected) node.replaceChildren(el("div", fresh.className));
      const shown = node.firstElementChild;
      if (shown instanceof HTMLElement) put(shown, fresh);
      return;
    }
    const note = (words: string, ...more: HTMLElement[]): HTMLElement => {
      const line = el("div", "pull-why");
      line.append(el("span", undefined, words), ...more);
      return line;
    };
    paint(notes, [
      ...(failed ? [note(why(failed), key(button("btn-neutral", t("pull.again"), () => void read()), "read"))] : []),
      ...(!draft && !failed ? [el("p", "tab-none", t("pull.reading"))] : []),
      ...(draft?.main ? [note(t("pull.onMain", draft.branch))] : []),
    ]);
    const there = draft !== null;
    for (const part of [files, commitBox, only, wrap, to]) part.hidden = !there;
    branchBox.hidden = !draft?.main;
    foot.hidden = !there && !view;
    if (draft) {
      paint(to, [el("span", undefined, `${draft.repo}${draft.main ? "" : ` · ⎇ ${draft.branch}`} → ${draft.open ? `PR #${draft.open.number} · ${draft.open.title}` : draft.base}`), el("small", undefined, t("pull.as", draft.login))]);
      const group = (label: string, list: PullDraft["files"]): HTMLElement[] => (list.length > 0 ? [el("small", "pull-group", label), ...list.map(fileRow)] : []);
      const own = draft.files.filter((f) => f.own || f.yours);
      paint(files, [
        ...group(t("pull.goes"), own),
        ...group(t("code.others"), draft.files.filter((f) => !own.includes(f))),
        ...(draft.more > 0 ? [el("small", "pull-note", t("code.moreFiles", draft.more))] : []),
        ...(draft.ahead > 0 ? [el("small", "pull-note", t("pull.ahead", draft.ahead))] : []),
        ...(draft.files.length === 0 && draft.ahead === 0 ? [el("p", "pull-note", t("pull.err.nothing"))] : []),
      ]);
      // `checked` is not an attribute: what is drawn again keeps the old one.
      for (const tick of files.querySelectorAll<HTMLInputElement>("input")) tick.checked = picked.has(tick.dataset.path ?? "");
      commitBox.hidden = draft.files.length === 0;
      only.hidden = update();
      if (!update()) paint(whom, peopleRows());
      draftWhy.textContent = t(asked.length > 0 ? "pull.draftAsked" : "pull.draftWhat");
      paint(wrap, writing ? [el("i", "turn-spin"), ` ${t("pull.writing")}`] : [t(wrote === "failed" ? "pull.notWritten" : "pull.written"), " ", key(button("hist-link", t("pull.rewrite"), () => {
        yours.clear();
        void write();
      }), "rewrite")]);
    }
    // While it goes, and once it stopped, what was sent is what it says: changing it starts another.
    const held = view !== null || starting;
    for (const input of body.querySelectorAll<HTMLInputElement | HTMLTextAreaElement | HTMLButtonElement>("input, textarea, button")) input.disabled = held;
    if (view) {
      const parts = progress(view, { ...kit, screen: () => {
        watching = false;
        void read();
      } }, say);
      if (!view.going) {
        parts.at(-1)?.append(key(button("btn-text", t("pull.change"), () => {
          watching = false;
          void read();
        }), "change"));
      }
      paint(foot, parts);
      return;
    }
    const n = picked.size;
    const goes = n > 0 || (draft?.ahead ?? 0) > 0;
    const go = key(button("btn-allow", starting ? t("pull.starting") : draft?.open ? t("pull.sendTo", draft.open.number) : asked.length > 0 ? t("pull.createAsk", handles(asked)) : t("pull.create"), () => void start()), "go");
    go.disabled = !ready();
    paint(foot, [el("small", undefined, goes ? t(update() ? "pull.clickSend" : "pull.click", n) : t("pull.pickOne")), go]);
  }

  void read();
  return { node, draw, title: () => (draft?.open ? t("pull.sendTo", draft.open.number) : t("pull.create")) };
}
