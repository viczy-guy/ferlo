import { button, copy, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api } from "../../shared/ipc";
import { keepFocus } from "../history/history";
import { sidePanel } from "../panel/panel";
import { focusBot } from "./bot";
import { star } from "./health";
import { drawDoc } from "./markdown";
import { back, closeNote, errorWords, fail, hooks, kitOf, loadNotes, type NoteActions, settled, trail } from "./notes";
import { state } from "./state";
import { hueOf, refOf, since } from "./list";
import { backlinks, check, diffBody, dirty, discard, draftOf, editBody, leaveBlock, named, proposalOf, reload, save, startEditing, toolbar } from "./edit";

/** The open note in the side panel; `null` with none. */
export function notePanel(actions: NoteActions): HTMLElement | null {
  state.actionsNow = actions;
  const note = state.open;
  if (!note) return null;
  const change = proposalOf(note);
  const draft = draftOf(note);
  const title = el("b", "note-title");
  title.append(star(note, kitOf(actions), "panel"), el("span", `note-dot note-dot--${hueOf(note.folder)}`), note.title);
  const bar = el("div", "note-bar");
  const body: HTMLElement[] = [];
  const crumb = el("div", "note-crumb", `${note.folder || state.vault?.vault || ""} / `);
  crumb.append(el("span", undefined, note.title));
  const sheet = (...inside: HTMLElement[]): HTMLElement => {
    const node = el("div", "note-sheet");
    node.append(crumb, el("div", "note-doc-title", note.title), ...inside);
    return node;
  };
  if (note.secret) {
    const warn = el("div", "note-secret");
    warn.setAttribute("role", "note");
    warn.append(el("b", undefined, `🔒 ${t("notes.secretTitle")}`), el("span", undefined, t(note.secret.critical ? "notes.secretCritical" : "notes.secretAbout", note.secret.line + 1)));
    body.push(warn);
  }
  if (state.conflict === note.path) {
    const box = el("div", "note-conflict");
    box.setAttribute("role", "alert");
    const mine = draft?.text ?? "";
    box.append(el("b", undefined, t("notes.conflict")), el("span", undefined, t("notes.conflictAbout")), button("btn-neutral", t("notes.reload"), reload), button("btn-text", t("notes.copyMine"), () => {
      void copy(mine).then((done) => done && actions.toast(t("notes.copied")));
    }));
    body.push(box);
  }
  if (state.problem) body.push(el("p", "ask-error", state.problem));
  if (change) {
    bar.append(el("span", "note-bar-words", t("obsbot.proposes")), button("btn-allow", t("obsbot.accept"), () => {
      if (state.working) return;
      state.working = true;
      const id = state.proposal;
      const from = state.vaultPath;
      void api.notesSave(note.path, change.text, change.stamp).then((now) => {
        if (id !== null) settled.add(id);
        if (state.vaultPath === from && state.open?.path === note.path) state.open = now;
        actions.toast(t("obsbot.accepted", note.title));
        void loadNotes();
      }, (why: unknown) => {
        if (String(why) === "changed") state.conflict = note.path;
        else state.problem = errorWords(String(why));
      }).finally(() => {
        state.working = false;
        actions.redraw();
      });
    }), button("btn-neutral", t("obsbot.undo"), () => {
      if (state.proposal !== null) settled.add(state.proposal);
      actions.redraw();
    }));
    body.push(...diffBody(change));
  } else {
    const doc = draft?.doc ?? note.doc;
    const seg = el("div", "notes-seg");
    seg.setAttribute("role", "group");
    seg.setAttribute("aria-label", t("notes.mode"));
    for (const [id, key] of [["read", "notes.read"], ["edit", "notes.edit"]] as const) {
      const pick = keepFocus(button(state.mode === id ? "on" : "", t(key), () => {
        if (id === "edit") startEditing(note);
        else leaveBlock(false);
        state.mode = id;
        actions.redraw();
      }), `note mode ${id}`);
      pick.setAttribute("aria-pressed", String(state.mode === id));
      seg.append(pick);
    }
    bar.append(seg);
    if (state.mode === "edit" && draft) body.push(...toolbar(note), sheet(...editBody(note)));
    // Leitura shows what is written, saved or not; a checkbox writes only with nothing waiting.
    else body.push(sheet(...drawDoc(named(doc, note.title), draft ? hooks : { ...hooks, check: (line) => check(note, line) })));
    body.push(el("div", "note-status", t("notes.counts", note.backlinks.length, doc.words, doc.chars)));
    if (note.backlinks.length > 0 && state.mode === "read") body.push(backlinks(note));
  }
  const foot: HTMLElement[] = [];
  if (state.mode === "edit" && draft && !change) {
    const keep = button("btn-allow", t("notes.save"), () => void save());
    keep.disabled = state.working || !dirty(note);
    foot.push(keep, button("btn-neutral", t("notes.discard"), () => discard(actions)));
  }
  // "Falar desta nota": the conversation about it, when it is not already.
  if (state.botOn && !change && !note.secret && state.about?.path !== note.path) {
    foot.push(keepFocus(button("btn-neutral", t("obsbot.talk"), () => {
      state.about = refOf(note);
      state.chatting = true;
      focusBot();
      actions.redraw();
    }), "note talk"));
  }
  return sidePanel({
    key: `note ${note.path}`,
    label: t("notes.panel"),
    title,
    where: `${note.folder || state.vault?.vault || ""} · ${t("notes.edited", since(state.vault?.notes.find((one) => one.path === note.path)?.modified_ms ?? Date.now()))}`,
    saved: !dirty(note),
    ...(trail.length > 0 ? { back } : {}),
    open: { label: t("notes.inObsidian"), go: () => void api.notesOpen(note.path).catch((why: unknown) => fail(String(why))) },
    close: closeNote,
    bar,
    body,
    look: "note",
    foot,
  }, actions.redraw);
}
