/**
 * Notas' guides of 21/12: ★ Favoritas (yours in your order, then the last
 * ones you worked on) and Saúde do cofre (the credentials Ferlo saw here,
 * with no AI; the empty notes; the notes without tags), and the strip over
 * them. A credential is said by its kind, its note and its line, never its
 * value. The empty notes go to the Trash only through Rust, which checks
 * each again (`src-tauri/src/notes/health.rs`).
 */

import { button, el } from "../../shared/dom";
import { language, t } from "../../shared/i18n";
import { api, type IslandPrefs, type NoteListed, type NoteSecret, type VaultView } from "../../shared/ipc";
import { keepFocus } from "../history/history";
import { savedOrder, saveOrder, sortable } from "../side/sort";
import { botFace } from "./bot";

export interface HealthKit {
  redraw: () => void;
  toast: (text: string, back?: () => void) => void;
  /** A refusal, worded where the notes say what went wrong. */
  fail: (why: string) => void;
  /** As a click in the list: here, or in Obsidian when Settings say so. */
  open: (path: string) => void;
  /** Here, in the panel, at a line (from 0). */
  openAt: (path: string, line: number) => void;
  /** The vault read again. */
  reload: () => void;
  since: (ms: number) => string;
  drafted: (path: string) => boolean;
  botOn: boolean;
}

/** What the ObsidianBot is asked by "Organizar com o ObsidianBot" (its helper listens). */
const ORGANIZE = "organiza minhas notas com tags";

/** The credentials you said you changed, as the preferences have them (or as just clicked). */
let changed: IslandPrefs["notes_changed"] = [];
/** The empty notes marked, by path; whether "Apagar…" asks now; a move under way. */
const picked = new Set<string>();
let asking = false;
let trashing = false;
let doneOpen = false;

export function setHealthPrefs(prefs: IslandPrefs): void {
  changed = prefs.notes_changed;
}

type Leak = NoteListed & { credential: NoteSecret };
const hasLeak = (note: NoteListed): note is Leak => note.credential !== null;
const isChanged = (note: Leak): boolean => changed.some((one) => one.path === note.path && one.kind === note.credential.kind);
const byLevel = (a: Leak, b: Leak): number => Number(b.credential.critical) - Number(a.credential.critical) || a.title.localeCompare(b.title);
/** Still to change, the critical first. */
const openLeaks = (view: VaultView): Leak[] => view.notes.filter(hasLeak).filter((note) => !isChanged(note)).sort(byLevel);
const doneLeaks = (view: VaultView): Leak[] => view.notes.filter(hasLeak).filter(isChanged).sort(byLevel);
const folderName = (view: VaultView, note: NoteListed): string => note.folder || view.vault || "/";

/** The strip over the guides: what the check found, each one click from Saúde. */
export function healthStrip(view: VaultView, go: () => void): HTMLElement {
  const leaks = openLeaks(view);
  const critical = leaks.filter((note) => note.credential.critical).length;
  const empty = view.notes.filter((note) => note.empty !== null).length;
  const untagged = view.notes.filter((note) => !note.tagged).length;
  const tile = (tone: string, icon: string, big: string, small: string, key: string): HTMLElement => {
    const node = keepFocus(button(`vh-tile${tone}`, "", go), `notes tile ${key}`);
    const words = el("span", "vh-tile-words");
    words.append(el("b", undefined, big), el("small", undefined, small));
    const mark = el("span", "vh-icon", icon);
    mark.setAttribute("aria-hidden", "true");
    node.append(mark, words);
    return node;
  };
  const node = el("div", "vh-strip");
  node.append(
    tile(critical > 0 ? " vh-tile--red" : leaks.length > 0 ? " vh-tile--amber" : "", "🔐", leaks.length > 0 ? t("health.creds", leaks.length) : t("health.noCreds"), leaks.length > 0 ? t("health.split", critical, leaks.length - critical) : t("health.inSight"), "creds"),
    tile("", "🗒", t("health.empties", empty), t(empty > 0 ? "health.emptyGo" : "health.emptyNone"), "empty"),
    tile("", "#", t("health.untagged", untagged), t("health.untaggedGo"), "tags"),
  );
  return node;
}

/** ☆ / ★: the note in your favorites, at their end, or out of them (with a way back). */
export function star(note: { path: string; title: string }, kit: HealthKit, where: string): HTMLElement {
  const on = savedOrder("notes").includes(note.path);
  const node = keepFocus(button(`vh-star${on ? " on" : ""}`, on ? "★" : "☆", () => {
    const was = [...savedOrder("notes")];
    const next = on ? was.filter((path) => path !== note.path) : [...was, note.path];
    void saveOrder("notes", next).then(() => {
      if (on) kit.toast(t("health.unstarred", note.title), () => void saveOrder("notes", was).catch(() => kit.toast(t("health.favFailed"))).finally(kit.redraw));
    }, () => kit.toast(t("health.favFailed"))).finally(kit.redraw);
    kit.redraw();
  }), `notes star ${where} ${note.path}`);
  const label = t(on ? "health.starOff" : "health.starOn");
  node.title = label;
  node.setAttribute("aria-label", label);
  node.setAttribute("aria-pressed", String(on));
  return node;
}

function title(text: string, hint?: string): HTMLElement {
  const node = el("div", "main-title");
  node.append(text);
  if (hint) node.append(el("span", "vh-hint", hint));
  return node;
}

function noteButton(view: VaultView, note: NoteListed, kit: HealthKit, key: string): HTMLElement {
  const go = keepFocus(button("vh-go", "", () => kit.open(note.path)), key);
  const said = [...(kit.drafted(note.path) ? [`✎ ${t("notes.draft")}`] : []), folderName(view, note), kit.since(note.modified_ms)];
  go.append(el("b", undefined, note.title), el("small", undefined, said.join(" · ")));
  return go;
}

/** ★ Favoritas: yours in your order (hold and drag, or ⌥↑ ⌥↓), then the six you worked on last. */
export function favsGuide(view: VaultView, kit: HealthKit): HTMLElement[] {
  const byPath = new Map(view.notes.map((note) => [note.path, note]));
  // A note no longer in the vault (moved, deleted, hidden) is not shown.
  const favs = savedOrder("notes").flatMap((path) => byPath.get(path) ?? []);
  const out: HTMLElement[] = [title(t("health.favsTitle", favs.length), t("health.favsHold"))];
  if (favs.length === 0) out.push(el("p", "notes-empty", t("health.favsNone")));
  else {
    const list = el("div", "vh-favs");
    for (const note of favs) {
      const row = keepFocus(el("div", "vh-fav vh-fav--sort"), `notes fav ${note.path}`);
      row.dataset.sort = note.path;
      row.tabIndex = 0;
      row.title = t("ag.hold");
      const grip = el("span", "vh-grip", "⋮⋮");
      grip.setAttribute("aria-hidden", "true");
      row.append(grip, star(note, kit, "fav"), noteButton(view, note, kit, `notes fav go ${note.path}`));
      list.append(row);
    }
    sortable(list, "notes", kit.redraw);
    out.push(list);
  }
  out.push(title(t("health.recent")));
  const recent = el("div", "vh-favs");
  for (const at of view.recent.slice(0, 6)) {
    const note = view.notes[at];
    if (!note) continue;
    const row = el("div", "vh-fav");
    row.append(star(note, kit, "recent"), noteButton(view, note, kit, `notes recent ${note.path}`));
    recent.append(row);
  }
  out.push(recent);
  return out;
}

/** "Já troquei", or back to the list: drawn so at once, kept by Rust in the preferences. */
function markChanged(note: Leak, done: boolean, kit: HealthKit): void {
  const was = changed;
  const kind = note.credential.kind;
  changed = [...changed.filter((one) => one.path !== note.path), ...(done ? [{ path: note.path, kind }] : [])];
  kit.redraw();
  void api.notesSecretChanged(note.path, kind, done).then(() => {
    if (done) kit.toast(t("health.changedToast", note.title), () => markChanged(note, false, kit));
  }, (why: unknown) => {
    changed = was;
    kit.fail(String(why));
  });
}

/** One credential: its level, its note, what it looks like, where; and what to do. */
function leakRow(view: VaultView, note: Leak, kit: HealthKit): HTMLElement {
  const { critical, kind, line } = note.credential;
  const row = el("div", `vh-leak vh-leak--${critical ? "red" : "amber"}`);
  const words = el("div", "vh-leak-words");
  words.append(el("b", undefined, note.title), el("small", undefined, `${t(`health.kind.${kind}`)} · ${folderName(view, note)} · ${t("health.line", line + 1)}`));
  const act = el("div", "vh-leak-acts");
  act.append(
    keepFocus(button("btn-neutral vh-small", t("health.open"), () => kit.openAt(note.path, line)), `notes leak open ${note.path}`),
    keepFocus(button("btn-neutral vh-small", `${t("notes.inObsidian")} ↗`, () => void api.notesOpen(note.path).catch((why: unknown) => kit.fail(String(why)))), `notes leak obsidian ${note.path}`),
    keepFocus(button("btn-neutral vh-small", t("health.changed"), () => markChanged(note, true, kit)), `notes leak done ${note.path}`),
  );
  row.append(el("span", "vh-level", t(critical ? "health.critical" : "health.sensitive")), words, act);
  return row;
}

/** "Já trocadas": folded, each with its way back to the list. */
function doneFold(done: Leak[], kit: HealthKit): HTMLElement {
  const fold = el("details", "vh-done");
  fold.open = doneOpen;
  fold.addEventListener("toggle", () => {
    doneOpen = fold.open;
  });
  fold.append(el("summary", undefined, t("health.doneTitle", done.length)));
  for (const note of done) {
    const row = el("div", "vh-done-row");
    const ok = el("span", "vh-ok", "✓");
    ok.setAttribute("aria-hidden", "true");
    row.append(ok, el("b", undefined, note.title), el("small", undefined, t(`health.kind.${note.credential.kind}`)), keepFocus(button("notes-link", t("health.doneBack"), () => markChanged(note, false, kit)), `notes leak back ${note.path}`));
    fold.append(row);
  }
  return fold;
}

/** The marked ones to the Trash, each checked again by Rust; what stayed is said. */
function trash(notes: NoteListed[], kit: HealthKit): void {
  if (trashing) return;
  trashing = true;
  void api.notesTrashEmpty(notes.map((note) => note.path)).then(({ moved, kept }) => {
    for (const path of moved) picked.delete(path);
    asking = false;
    const names = kept.map((path) => notes.find((note) => note.path === path)?.title ?? path).join(", ");
    kit.toast([...(moved.length > 0 ? [t("health.trashed", moved.length)] : []), ...(kept.length > 0 ? [t("health.trashKept", names)] : [])].join(" · "));
    kit.reload();
  }, (why: unknown) => kit.fail(String(why))).finally(() => {
    trashing = false;
    kit.redraw();
  });
}

function emptyRow(view: VaultView, note: NoteListed, kit: HealthKit): HTMLElement {
  const on = picked.has(note.path);
  const row = el("div", `clean-row vh-empty${on ? " clean-row--on" : ""}`);
  const mark = keepFocus(button("clean-mark", "", () => {
    if (!picked.delete(note.path)) picked.add(note.path);
    asking = false;
    kit.redraw();
  }), `notes empty ${note.path}`);
  mark.setAttribute("role", "checkbox");
  mark.setAttribute("aria-checked", String(on));
  const box = el("span", "clean-box", on ? "✓" : "");
  box.setAttribute("aria-hidden", "true");
  const words = el("span", "clean-words");
  words.append(el("b", undefined, note.title), el("small", undefined, `${folderName(view, note)} · ${t(`health.why.${note.empty ?? "blank"}`)} · ${kit.since(note.modified_ms)}`));
  mark.append(box, words);
  row.append(mark);
  return row;
}

/** Under the empty notes, not over them: what is marked, then the question before anything goes. */
function emptyFoot(chosen: NoteListed[], kit: HealthKit): HTMLElement {
  if (asking && chosen.length > 0) {
    const node = el("div", "clean-ask");
    node.setAttribute("role", "group");
    node.setAttribute("aria-label", t("health.ask", chosen.length));
    const row = el("div", "clean-buttons");
    const move = keepFocus(button("btn-allow", t("health.move"), () => trash(chosen, kit)), "notes empty move");
    move.disabled = trashing;
    row.append(keepFocus(button("btn-neutral", t("common.cancel"), () => {
      asking = false;
      kit.redraw();
    }), "notes empty cancel"), move);
    node.append(el("b", undefined, t("health.ask", chosen.length)), el("p", undefined, t("health.askWhere", chosen.map((note) => note.title).join(" · "))), row);
    return node;
  }
  const node = el("div", "clean-bar clean-marked");
  const ask = keepFocus(button("btn-allow", t("health.delete"), () => {
    asking = true;
    kit.redraw();
  }), "notes empty ask");
  ask.disabled = chosen.length === 0;
  node.append(el("span", "clean-say", chosen.length > 0 ? t("health.marked", chosen.length) : t("health.markedNone")), ask);
  return node;
}

/** Saúde do cofre: the credentials of the notes, the empty notes, and the tags of the map. */
export function healthGuide(view: VaultView, kit: HealthKit): HTMLElement[] {
  const leaks = openLeaks(view);
  const out: HTMLElement[] = [title(t("health.credsTitle", leaks.length), t("health.neverValue"))];
  if (leaks.length === 0) out.push(el("p", "notes-empty", t("health.nothing")));
  for (const note of leaks) out.push(leakRow(view, note, kit));
  const about = el("p", "vh-about");
  about.append(`${t("health.credsNote")} `, el("b", undefined, t("health.critical")), t("health.credsNoteCritical"));
  out.push(about);
  const done = doneLeaks(view);
  if (done.length > 0) out.push(doneFold(done, kit));

  const empty = view.notes.filter((note) => note.empty !== null);
  // Marked and gone meanwhile (moved, written, hidden): no longer marked.
  for (const path of picked) if (!empty.some((note) => note.path === path)) picked.delete(path);
  const chosen = empty.filter((note) => picked.has(note.path));
  out.push(title(t("health.emptyTitle", empty.length), t("health.emptyWhat")));
  if (empty.length === 0) out.push(el("p", "notes-empty", t("health.emptyNoneHere")));
  else out.push(...empty.map((note) => emptyRow(view, note, kit)), emptyFoot(chosen, kit));

  const untagged = view.notes.filter((note) => !note.tagged);
  out.push(title(t("health.tagsTitle", untagged.length)));
  const box = el("div", "vh-organize");
  const words = el("div", "vh-organize-words");
  words.append(el("b", undefined, untagged.length > 0 ? t("health.untaggedBig", untagged.length) : t("health.allTagged")), el("small", undefined, t("health.tagsWhy")));
  const go = keepFocus(button("btn-allow vh-small", t("health.organize"), () => window.dispatchEvent(new CustomEvent("ferlo:bot-ask", { detail: ORGANIZE }))), "notes organize");
  go.disabled = untagged.length === 0 || !kit.botOn;
  box.append(botFace(34), words, go);
  out.push(box);
  // The bot never reads a note with a credential: the critical ones still open are said to stay out.
  const left = untagged.filter((note) => leaks.some((leak) => leak.path === note.path && leak.credential.critical));
  const list = new Intl.ListFormat(language() === "pt" ? "pt-BR" : "en-US");
  if (left.length > 0) out.push(el("p", "vh-about", t("health.out", list.format(left.map((note) => note.title)), left.length)));
  return out;
}
