/**
 * Agents › Security (#14): the protection's notes, what each holds back and
 * who it applies to, and what the relay blocked. View helpers only: what a
 * note may be, what leaves an agent less protected (the system asks it) and
 * the file the relay reads are Rust's.
 */

import { button, el, shape } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api, SEC_KINDS, SEC_TARGETS, type Protection, type SecBlocked, type SecKind, type SecLevel, type SecNote, type SecTarget } from "../../shared/ipc";
import { badge, banner, errorLine, pageTitle, sectionFoot, setText } from "../../shared/ui/kit";
import { waited } from "../github/reviews";
import { keepFocus } from "../history/history";
import { addToDay } from "../home/day";
import { dropField, fillField, textField } from "../notices/field";

const BASE = "base";
const LEVELS: readonly SecLevel[] = ["free", "ask", "block"];
/** As `cortex_core::protection`'s caps. */
const MAX_NAME = 60;
const MAX_ENTRY = 200;
const MAX_INSTRUCTIONS = 2000;
/** What a block shows of its command. */
const SHOWN = 160;
type List = "files" | "commands" | "write";
/** One click away (21/12): the usual keys and the commands that wipe things. */
const SUGGEST: Record<List, readonly string[]> = {
  files: ["~/.kube/", "~/.gnupg/", "*.key", ".npmrc", "~/.docker/config.json", "id_rsa"],
  commands: ["terraform destroy", "kubectl delete namespace", "helm uninstall", "aws s3 rm"],
  write: [],
};
/** The prototype's glyphs: a folder, a file, a pattern, a command. */
const GLYPH = {
  folder: "M2.5 4.5a1 1 0 0 1 1-1h3l1.5 1.5h4.5a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1z",
  file: "M4.5 2.5h4.5l3 3v8h-7.5zM9 2.5v3h3",
  pattern: "M8 3.5v9M4.1 5.7l7.8 4.6M4.1 10.3l7.8-4.6",
  command: "M3.8 3h8.4a1.3 1.3 0 0 1 1.3 1.3v7.4a1.3 1.3 0 0 1-1.3 1.3H3.8a1.3 1.3 0 0 1-1.3-1.3V4.3A1.3 1.3 0 0 1 3.8 3zM5 6.4l1.8 1.7L5 9.8M8.6 10h2.6",
} as const;

let notes: Protection | null = null;
let blocked: SecBlocked[] = [];
let open = BASE;
let busy = false;
let failed = "";
/** The block whose rule "Ver a regra" opened (21/12): its line is marked. */
let spot: { note: string; why: SecBlocked["why"]; detail: string } | null = null;
let spotSeen = false;
/** Allowed once, by their `at_ms` and conversation: when. */
const released = new Map<string, number>();
/** As `cortex_core::protection::ONCE_MS`: past it, the relay no longer lets it through. */
const ONCE_MS = 10 * 60_000;
const isReleased = (b: SecBlocked): boolean => Date.now() - (released.get(blockKey(b)) ?? -Infinity) < ONCE_MS;
/** The fields drawn, to start them anew from the file when the section opens. */
const fields = new Set<string>();
let redraw = (): void => undefined;
/** The notes were asked for once, for the lines that name them (21/12). */
let asked = false;

const blockKey = (b: SecBlocked): string => `${b.at_ms}:${b.session}`;
const levelOf = (note: SecNote, kind: SecKind): SecLevel => note.rules[kind] ?? "free";
const applies = (note: SecNote, target: SecTarget): boolean => note.applies.includes("todos") || note.applies.includes(target);

/** The shield-check of Segurança (21/12), as the prototype draws it. */
export function shieldGlyph(): SVGElement {
  return shape("svg", { class: "sec-glyph", width: 16, height: 16, viewBox: "0 0 16 16", "aria-hidden": "true" },
    shape("path", { d: "M8 2l5 1.8v3.9c0 3.1-2.1 5.2-5 6.3-2.9-1.1-5-3.2-5-6.3V3.8zM5.8 8l1.6 1.6 2.9-3.1" }));
}

/** The notes, read once for the lines that name them; `null` until they came. */
function notesNow(rerender: () => void): Protection | null {
  redraw = rerender;
  if (!notes && !asked) {
    asked = true;
    void load();
  }
  return notes;
}

/** How many notes there are, for Agents' Segurança line; `null` until read. */
export const securityCount = (rerender: () => void = redraw): number | null => notesNow(rerender)?.notes.length ?? null;

/** "🛡 Segurança: Base + Produção só leitura" (21/12): the notes that hold `target`, each opening its note (`go` shows the page). */
export function securityLine(target: SecTarget, rerender: () => void, go: () => void): HTMLElement {
  const line = el("div", "sec-line");
  line.append(shieldGlyph(), el("span", undefined, `${t("sec.line")}:`));
  const held = (notesNow(rerender)?.notes ?? []).filter((n) => applies(n, target));
  held.forEach((note, i) => {
    if (i > 0) line.append(el("span", undefined, "+"));
    line.append(keepFocus(button("hist-link sec-line-note", note.id === BASE ? t("sec.base") : note.name, () => {
      open = note.id;
      go();
    }), `sec line ${target} ${note.id}`));
  });
  return line;
}

/** What the relay blocked in conversation `session`, oldest first. */
export const blockedIn = (session: string): SecBlocked[] => blocked.filter((b) => b.session === session).sort((a, b) => a.at_ms - b.at_ms);

/** "⛔ O Ferlo bloqueou `cmd` · Base · liberar uma vez · ver a regra" (21/12), in its conversation; `go` shows the page. */
export function blockedLine(b: SecBlocked, rerender: () => void, go: () => void, retry: () => void): HTMLElement {
  const card = el("div", "sec-inchat");
  const id = b.note ?? BASE;
  const note = notesNow(rerender)?.notes.find((n) => n.id === id);
  card.append(el("div", "sec-inchat-head", `⛔ ${t("sec.feed")}`));
  const code = el("pre", "sec-inchat-code");
  code.append(el("i", undefined, "$ "), cut(b.detail, SHOWN));
  card.append(code);
  // Which rule, in words (21/12): "A regra de segurança “X”, da nota Y, bloqueou esta ação."
  card.append(el("p", "sec-inchat-rule", ruleSaid(b, note)));
  const acts = el("div", "sec-inchat-acts");
  if (isReleased(b)) {
    card.append(el("p", "sec-released", `✓ ${t("sec.chat.released")}`));
    acts.append(keepFocus(button("btn-allow sec-pri", t("sec.chat.retry"), retry), `sec chat retry ${blockKey(b)}`));
  } else if (b.release) {
    const once = keepFocus(button("btn-neutral", t("sec.chat.release"), () => {
      if (busy) return;
      busy = true;
      void api.protectionRelease(b.at_ms, b.session).then((yes) => {
        if (yes) released.set(blockKey(b), Date.now());
      }, (error: unknown) => { failed = fromRust(String(error)); }).finally(() => {
        busy = false;
        rerender();
      });
    }), `sec chat once ${blockKey(b)}`);
    once.disabled = busy;
    acts.append(once);
  }
  // Ferlo's own guard is no note's line: nothing to show there.
  if (b.why !== "ferlo") acts.append(keepFocus(button("btn-ghost", t("sec.chat.seeRule"), () => {
    open = id;
    spot = { note: id, why: b.why, detail: b.detail };
    spotSeen = false;
    go();
  }), `sec chat rule ${blockKey(b)}`));
  card.append(acts);
  return card;
}

/** The rule that held it, as a sentence. */
function ruleSaid(b: SecBlocked, note: SecNote | undefined): string {
  if (b.why === "ferlo") return t("sec.chat.ruleFerlo");
  const rule = "kind" in b.why ? t(`sec.kind.${b.why.kind}`) : "file" in b.why ? `${t("sec.files")} (${b.why.file})` : `${t("sec.kind.mine")} (${b.why.command})`;
  // A note deleted since (or not read yet): the rule alone, never another note's name.
  if (!note) return (b.note ?? BASE) === BASE ? t("sec.chat.rule", rule, t("sec.base")) : t("sec.chat.ruleAlone", rule);
  return t("sec.chat.rule", rule, note.id === BASE ? t("sec.base") : note.name);
}

/** Whether a line of the open note is the one that held `spot`. */
function spotted(note: SecNote, match: (why: Exclude<SecBlocked["why"], "ferlo">) => boolean): boolean {
  return spot !== null && spot.note === note.id && spot.why !== "ferlo" && match(spot.why);
}

/** The line that held it, marked, and in view once (21/12); without words of what it held, the one Ferlo opened for you (23/12). */
function markSpot(line: HTMLElement): void {
  if (!spot) return;
  line.classList.add("sec-spot");
  if (spot.detail) {
    const said = el("span", "sec-spot-said", `${t("sec.spot")} `);
    said.append(el("code", undefined, cut(spot.detail, 60)));
    (line.querySelector(".sec-rule-text, .sec-item-text") ?? line).append(said);
  }
  if (spotSeen) return;
  spotSeen = true;
  requestAnimationFrame(() => line.scrollIntoView({ block: "center", behavior: "smooth" }));
}

/** Its section opened: the notes and the log, as they are on disk. */
export function securityOpened(): void {
  for (const key of fields) dropField(key);
  fields.clear();
  failed = "";
  void load();
}

async function load(): Promise<void> {
  try {
    notes = await api.protectionNotes();
    if (!notes.notes.some((n) => n.id === open)) open = BASE;
  } catch (error) {
    failed = fromRust(String(error));
  }
  await securityHeard();
  redraw();
}

/** The relay logged a block, or the island started: the log read again, each block once in the day. */
export async function securityHeard(): Promise<void> {
  blocked = await api.protectionBlocked().catch(() => blocked);
  for (const b of blocked) {
    const folder = b.cwd.split(/[\\/]/).filter(Boolean).pop() ?? "";
    addToDay({
      key: `block:${blockKey(b)}`,
      at_ms: b.at_ms,
      came_ms: Date.now(),
      area: "agents",
      tone: "red",
      say: t("sec.feed"),
      place: [folder, cut(b.detail, 80)].filter(Boolean).join(" · "),
      agent: b.agent,
      session: b.session,
    });
  }
}

const cut = (text: string, max: number): string => (text.length > max ? `${text.slice(0, max - 1)}…` : text);

/** The island's toast, with its Desfazer. */
let toast: (say: string, back?: () => void) => void = () => undefined;
export function setSecurityToast(say: (say: string, back?: () => void) => void): void {
  toast = say;
}

/** The notes changed: written on your click; less protection offers Desfazer (22/12, no system question). */
async function change(edit: (now: Protection) => void): Promise<void> {
  if (!notes || busy) return;
  const was = JSON.parse(JSON.stringify(notes)) as Protection;
  const next = JSON.parse(JSON.stringify(notes)) as Protection;
  edit(next);
  busy = true;
  failed = "";
  try {
    const saved = await api.protectionSave(next);
    notes = saved.notes;
    // Back as it was, only while nothing changed since: then it is only ever more protection.
    const after = JSON.stringify(saved.notes);
    if (saved.loosened) {
      toast(t("sec.loosened"), () => {
        if (JSON.stringify(notes) === after) void change((now) => Object.assign(now, was));
        else toast(t("sec.undoGone"));
      });
    }
  } catch (error) {
    failed = fromRust(String(error));
    notes = await api.protectionNotes().catch(() => notes);
  }
  busy = false;
  redraw();
}

/** The Base's rule set to `level`, only while it is `from`: written over what the file says now. */
async function setRule(rule: SecKind, from: SecLevel, level: SecLevel): Promise<void> {
  const now = await api.protectionNotes();
  const base = now.notes.find((n) => n.id === BASE);
  if (!base || levelOf(base, rule) !== from) throw new Error("changed");
  base.rules[rule] = level;
  notes = (await api.protectionSave(now)).notes;
}

/**
 * A rule of the Base asked in words (23/12): stricter than it is, written at
 * once, with its way back, your click; as strict or looser, nothing changes
 * here (`undo` null): loosening stays on its page, yours.
 */
export async function askRule(rule: SecKind, level: SecLevel): Promise<{ was: SecLevel; undo: (() => Promise<void>) | null }> {
  notes = await api.protectionNotes();
  const base = notes.notes.find((n) => n.id === BASE);
  if (!base) throw new Error("gone");
  const was = levelOf(base, rule);
  if (LEVELS.indexOf(level) <= LEVELS.indexOf(was)) return { was, undo: null };
  await setRule(rule, was, level);
  return { was, undo: () => setRule(rule, level, was) };
}

/** Its page about to open, on that rule of the Base. */
export function spotRule(rule: SecKind): void {
  open = BASE;
  spot = { note: BASE, why: { kind: rule }, detail: "" };
  spotSeen = false;
}

const editOpen = (edit: (note: SecNote) => void) => (now: Protection): void => {
  const note = now.notes.find((n) => n.id === open);
  if (note) edit(note);
};

/** The page; `reviewer` opens the Revisor's. */
export function securityItems(rerender: () => void, reviewer: () => void): HTMLElement[] {
  redraw = rerender;
  const page = el("div", "kit sec-page");
  page.append(pageTitle(t("sec.title"), t("sec.about")));
  const error = errorLine();
  setText(error, failed);
  if (!notes) {
    page.append(error, el("p", "sec-hint", t("sec.loading")));
    return [page];
  }
  if (!notes.offered) page.append(offer());
  const note = notes.notes.find((n) => n.id === open) ?? notes.notes[0];
  if (!note) return [page];
  page.append(list(notes.notes, note), error, opened(note, reviewer), sectionFoot(t("sec.fence")));
  return [page];
}

/** Once: everything came free; the plan's values, in a click. */
function offer(): HTMLElement {
  const answer = (accept: boolean): void => {
    busy = true;
    void api.protectionRecommend(accept).then((now) => { notes = now; }, (error: unknown) => { failed = fromRust(String(error)); }).finally(() => {
      busy = false;
      redraw();
    });
  };
  const yes = keepFocus(button("btn-primary", t("sec.offer.yes"), () => answer(true)), "sec offer yes");
  const no = keepFocus(button("btn-ghost", t("sec.offer.no"), () => answer(false)), "sec offer no");
  yes.disabled = no.disabled = busy;
  return banner(t("sec.offer.title"), t("sec.offer.text"), yes, no);
}

function who(note: SecNote): string {
  if (note.applies.includes("todos")) return t("sec.target.todos").toLowerCase();
  return note.applies.map((target) => t(`sec.target.${target}`)).join(", ") || t("sec.nobody");
}

/** The notes as lines (21/12): a shield, the name, where it holds; how many it blocked. */
function list(all: SecNote[], shown: SecNote): HTMLElement {
  const box = el("div", "sec-rules");
  for (const note of all) {
    const pick = keepFocus(button("sec-note", "", () => {
      open = note.id;
      spot = null;
      redraw();
    }), `sec note ${note.id}`);
    if (note === shown) pick.setAttribute("aria-current", "true");
    const about = note.id === BASE ? `${t("sec.always")} · ${t("sec.appliedTo", who(note))}` : t("sec.appliedTo", who(note));
    pick.append(shieldGlyph(), el("b", undefined, note.id === BASE ? t("sec.baseTitle") : note.name), el("small", undefined, about));
    const hits = blocked.filter((b) => heldBy(b, note)).length;
    if (hits > 0) pick.append(badge(t("sec.blockedCount", hits), "plain"));
    box.append(pick);
  }
  const add = keepFocus(button("sec-add", t("sec.new"), () => {
    const id = `n${Date.now().toString(36)}`;
    const rules: SecNote["rules"] = {};
    for (const kind of SEC_KINDS) rules[kind] = "ask";
    void change((now) => {
      now.notes.push({ id, name: t("sec.newName"), why: t("sec.newWhy"), rules, files: [], commands: [], write: [], instructions: "", applies: [] });
    }).then(() => {
      if (notes?.notes.some((n) => n.id === id)) open = id;
      redraw();
    });
  }), "sec new");
  add.disabled = busy || all.length >= 20;
  box.append(add);
  return box;
}

/** Ferlo's own guard has no note: it shows under the Base. */
const heldBy = (b: SecBlocked, note: SecNote): boolean => b.note === note.id || (b.note === null && note.id === BASE);

function opened(note: SecNote, reviewer: () => void): HTMLElement {
  const box = el("div", "sec-open");
  const base = note.id === BASE;
  let title: HTMLElement;
  if (base) {
    title = el("h2", "sec-title");
    title.append(shieldGlyph(), t("sec.baseTitle"));
  } else {
    title = nameField(note);
  }
  box.append(title, el("p", "sec-hint", base ? t("sec.baseWhy") : note.why));

  // Each rule its line (21/12): the name and what it is on the left, Livre / Perguntar / Bloquear on the right, in its color once picked.
  const rules = el("div", "sec-rules");
  for (const kind of SEC_KINDS) {
    const line = el("div", "sec-rule");
    const words = el("div", "sec-rule-text");
    words.append(el("b", undefined, t(`sec.kind.${kind}`)), el("span", undefined, t(`sec.kind.${kind}.ex`)));
    const seg = el("span", "sec-seg");
    seg.setAttribute("role", "group");
    seg.setAttribute("aria-label", t(`sec.kind.${kind}`));
    for (const level of LEVELS) {
      const on = levelOf(note, kind) === level;
      const pick = keepFocus(button(`sec-level sec-level--${level}${on ? " on" : ""}`, t(`sec.level.${level}`), () => {
        if (!on) void change(editOpen((n) => { n.rules[kind] = level; }));
      }), `sec ${note.id} ${kind} ${level}`);
      pick.setAttribute("aria-pressed", String(on));
      pick.disabled = busy;
      seg.append(pick);
    }
    line.append(words, seg);
    if (spotted(note, (why) => "kind" in why && why.kind === kind)) markSpot(line);
    rules.append(line);
    // Under its rule (21/12): the folders it may still write in, while writing outside is held; your commands.
    if (kind === "outside" && levelOf(note, "outside") !== "free") rules.append(entries(note, "write"));
    if (kind === "mine") rules.append(entries(note, "commands"));
  }
  box.append(label(t("sec.when")), rules);

  box.append(label(t("sec.files")), entries(note, "files"));
  box.append(label(t("sec.instructions")), instructions(note), el("p", "sec-hint", t("sec.instructions.soon")));
  box.append(label(t("sec.applies")), targets(note));
  box.append(label(t("sec.blocked")), held(note), el("p", "sec-hint", t("sec.strictest")));
  const rev = keepFocus(button("sec-note sec-rev", "", reviewer), "sec reviewer");
  rev.append(reviewerMark(), el("b", undefined, t("ag.reviewer")), el("small", undefined, t("sec.reviewerSay")), el("span", "sec-go", "›"));
  box.append(rev);
  if (!base) {
    const drop = keepFocus(button("btn-ghost btn-danger sec-delete", t("sec.delete"), () => {
      const id = note.id;
      void change((now) => { now.notes = now.notes.filter((n) => n.id !== id); }).then(() => {
        if (!notes?.notes.some((n) => n.id === id)) open = BASE;
        redraw();
      });
    }), "sec delete");
    drop.disabled = busy;
    box.append(drop);
  }
  return box;
}

const label = (text: string): HTMLElement => el("div", "sec-label", text);

/** The Revisor's magnifier, as on Agents' line. */
const reviewerMark = (): SVGElement => shape("svg", { class: "sec-glyph sec-glyph--rev", width: 16, height: 16, viewBox: "0 0 16 16", "aria-hidden": "true" },
  shape("path", { d: "M7 2.8a4.2 4.2 0 1 0 0 8.4a4.2 4.2 0 0 0 0-8.4zM10.1 10.1l3.4 3.4M5.2 7l1.3 1.3 2.4-2.6" }));

function field(key: string): string {
  fields.add(key);
  return key;
}

function nameField(note: SecNote): HTMLElement {
  const node = textField(field(`sec ${note.id} name`), {
    placeholder: t("sec.newName"),
    label: t("sec.name"),
    max: MAX_NAME,
    line: true,
    value: note.name,
    onInput: () => undefined,
    onSubmit: () => node.blur(),
    onEscape: () => node.blur(),
  });
  node.classList.add("sec-name");
  // Written once you leave it; an empty name stays the one it had.
  node.onchange = () => {
    const name = node.value.trim();
    if (name && name !== note.name) void change(editOpen((n) => { n.name = name; }));
    else fillField(`sec ${note.id} name`, note.name, note.name.length);
  };
  return node;
}

function instructions(note: SecNote): HTMLElement {
  const node = textField(field(`sec ${note.id} instructions`), {
    placeholder: t("sec.instructions.place"),
    label: t("sec.instructions"),
    max: MAX_INSTRUCTIONS,
    value: note.instructions,
    onInput: () => undefined,
    onSubmit: () => node.blur(),
    onEscape: () => node.blur(),
  });
  node.onchange = () => {
    if (node.value !== note.instructions) void change(editOpen((n) => { n.instructions = node.value; }));
  };
  return node;
}

const glyph = (d: string): SVGElement => shape("svg", { class: "sec-icon", width: 16, height: 16, viewBox: "0 0 16 16", "aria-hidden": "true" }, shape("path", { d }));

/** An entry as a line shows it: its glyph, its name, and what it holds in words (21/12). */
function described(what: List, entry: string): [string, string, string] {
  const words = entry.split(/\s+/);
  if (what === "commands") return [GLYPH.command, entry, words.length > 1 ? t("sec.cmd.like", `${words[0]} … ${words.slice(1).join(" ")}`) : t("sec.cmd.any", entry)];
  const folder = entry.endsWith("/");
  const name = entry.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || entry;
  if (what === "files" && entry.startsWith("*") && !/[\\/]/.test(entry)) return [GLYPH.pattern, entry, t("sec.what.ends", entry.slice(1))];
  // As the relay reads it: from the home or the root, a place; a bare name, anywhere.
  if (entry.startsWith("~") || entry.startsWith("/")) return [folder ? GLYPH.folder : GLYPH.file, name, folder ? t("sec.what.inside", entry) : entry];
  return [folder ? GLYPH.folder : GLYPH.file, name, t(folder ? "sec.what.anyFolder" : "sec.what.anyName")];
}

/** Adds `entry` to the open note's list; a command listed holds back from then on. */
const addTo = (what: List, entry: string): Promise<void> => change(editOpen((n) => {
  if (!n[what].includes(entry)) n[what].push(entry);
  if (what === "commands" && levelOf(n, "mine") === "free") n.rules.mine = "block";
}));

/** The system's window: the path it gives goes to the list as it is. */
function picker(what: List, folder: boolean): HTMLButtonElement {
  const pick = keepFocus(button("btn-ghost sec-pick", t(folder ? "sec.pick.folder" : "sec.pick.file"), () => {
    if (busy) return;
    void api.protectionPick(folder).then((path) => {
      if (path) void addTo(what, path);
    }, (error: unknown) => {
      failed = fromRust(String(error));
      redraw();
    });
  }), `sec pick ${what} ${folder}`);
  pick.prepend(glyph(folder ? GLYPH.folder : GLYPH.file));
  pick.disabled = busy;
  return pick;
}

/** Files never read, commands of yours, or folders it may still write in: a line each, and ways to add one (21/12). */
function entries(note: SecNote, what: List): HTMLElement {
  const box = el("div", what === "files" ? "sec-list" : "sec-list sec-sub");
  if (what === "write") box.append(el("div", "sec-sub-title", t("sec.write.title")));
  for (const entry of note[what]) {
    const [d, name, holds] = described(what, entry);
    const line = el("div", "sec-item");
    const words = el("div", "sec-item-text");
    words.append(el("b", undefined, name), el("small", undefined, holds));
    const off = keepFocus(button("sec-x", "×", () => void change(editOpen((n) => { n[what] = n[what].filter((e) => e !== entry); }))), `sec ${what} ${entry}`);
    off.setAttribute("aria-label", t("sec.remove", entry));
    off.disabled = busy;
    line.append(glyph(d), words, off);
    if (spotted(note, (why) => ("file" in why && what === "files" && why.file === entry) || ("command" in why && what === "commands" && why.command === entry))) markSpot(line);
    box.append(line);
  }
  if (what === "files" && note.files.length === 0) box.append(el("p", "sec-hint", t("sec.none")));
  const adds = el("div", "sec-adds");
  if (what !== "commands") adds.append(picker(what, true));
  if (what === "files") adds.append(picker(what, false));
  if (what === "write") adds.append(el("span", "sec-hint", t("sec.write.temp")));
  else adds.append(typed(note, what));
  box.append(adds);
  const left = SUGGEST[what].filter((s) => !note[what].includes(s));
  if (left.length > 0) {
    const sugs = el("div", "sec-sugs");
    sugs.append(el("span", undefined, t("sec.sug")));
    for (const s of left) {
      const one = keepFocus(el("button", "chip"), `sec sug ${what} ${s}`);
      one.type = "button";
      one.textContent = `+ ${s}`;
      one.setAttribute("aria-label", t("sec.sug.add", s));
      one.addEventListener("click", () => void addTo(what, s));
      one.disabled = busy;
      sugs.append(one);
    }
    box.append(sugs);
  }
  return box;
}

/** A line to type one in: patterns (`*.pem`), names (`.env`), paths, commands. */
function typed(note: SecNote, what: "files" | "commands"): HTMLElement {
  const key = field(`sec ${note.id} ${what}`);
  const add = textField(key, {
    placeholder: t(what === "files" ? "sec.file.add" : "sec.command.add"),
    label: t(what === "files" ? "sec.file.label" : "sec.command.label"),
    max: MAX_ENTRY,
    line: true,
    onInput: () => undefined,
    onSubmit: () => {
      const entry = add.value.trim();
      if (!entry) return;
      fillField(key, "", 0);
      void addTo(what, entry);
    },
    onEscape: () => add.blur(),
  });
  add.classList.add("sec-entry");
  return add;
}

function targets(note: SecNote): HTMLElement {
  const box = el("div");
  const chips = el("div", "chips");
  const base = note.id === BASE;
  const all: SecTarget[] = ["todos", ...SEC_TARGETS];
  for (const target of all) {
    const on = target === "todos" ? note.applies.includes("todos") : applies(note, target);
    const chip = keepFocus(el("button", "chip"), `sec target ${target}`);
    chip.type = "button";
    chip.textContent = t(`sec.target.${target}`);
    chip.setAttribute("aria-pressed", String(on));
    chip.disabled = base || busy;
    chip.addEventListener("click", () => void change(editOpen((n) => {
      if (target === "todos") {
        n.applies = n.applies.includes("todos") ? [] : ["todos"];
        return;
      }
      const now = n.applies.includes("todos") ? [...SEC_TARGETS] : n.applies.filter((x): x is (typeof SEC_TARGETS)[number] => x !== "todos");
      const next = now.includes(target) ? now.filter((x) => x !== target) : [...now, target];
      n.applies = next.length === SEC_TARGETS.length ? ["todos"] : next;
    })));
    chips.append(chip);
  }
  box.append(chips);
  if (base) box.append(el("p", "sec-hint", t("sec.baseAll")));
  box.append(el("p", "sec-hint", t("sec.onlyClaude")));
  return box;
}

function held(note: SecNote): HTMLElement {
  const mine = blocked.filter((b) => heldBy(b, note));
  if (mine.length === 0) return el("p", "sec-hint", t("sec.blocked.none"));
  const box = el("div", "sec-held");
  for (const b of mine) {
    const line = el("div", "sec-blocked");
    line.append(el("span", "sec-stop", "⛔"));
    const words = el("div", "sec-blocked-text");
    const folder = b.cwd.split(/[\\/]/).filter(Boolean).pop() ?? "";
    const agent = b.agent === "claude-code" ? t("sec.target.claude-code") : b.agent;
    const what = b.why === "ferlo" ? t("sec.blocked.ferlo") : "";
    words.append(el("code", undefined, cut(b.detail, SHOWN)), el("small", undefined, [agent, folder, waited(new Date(b.at_ms).toISOString()), what].filter(Boolean).join(" · ")));
    line.append(words);
    if (isReleased(b)) line.append(el("small", "sec-released", t("sec.released")));
    else if (b.release) {
      const once = keepFocus(button("btn-ghost sec-once", t("sec.release"), () => {
        busy = true;
        void api.protectionRelease(b.at_ms, b.session).then((yes) => {
          if (yes) released.set(blockKey(b), Date.now());
        }, (error: unknown) => { failed = fromRust(String(error)); }).finally(() => {
          busy = false;
          redraw();
        });
      }), `sec once ${blockKey(b)}`);
      once.disabled = busy;
      line.append(once);
    }
    box.append(line);
  }
  return box;
}
