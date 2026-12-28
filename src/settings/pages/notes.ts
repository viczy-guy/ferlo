/**
 * Settings › Notas (20/12, 21/12): which Obsidian vault Ferlo reads and
 * writes, the folders it never reads, the ObsidianBot and where a note
 * clicked opens. The vault and a folder to hide are picked in the system's
 * own window; Rust checks them, and showing a hidden folder again is asked
 * by the system.
 */

import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api } from "../../shared/ipc";
import { errorLine, group, item, pageTitle, row, saved, section, sectionFoot, segmented, setText, switchRow } from "../../shared/ui/kit";
import { apply, asking, S } from "../state";

let draw: () => void = () => undefined;
let hidden: string[] | null = null;
let unread: string | null = null;
let busy = false;

/** A code from Rust, in words. */
function said(code: string): string {
  switch (code) {
    case "hidden": return t("notes.err.hidden");
    case "no-vault": return t("notes.err.noVault");
    case "invalid": return t("notes.setHideInvalid");
    case "too-many": return t("notes.setHideMany");
    default: return fromRust(code);
  }
}

/** Read again when the page is drawn for new preferences: the other window may have changed them. */
async function loadHidden(): Promise<void> {
  try {
    hidden = await api.notesHidden();
    unread = null;
  } catch (reason) {
    hidden = null;
    unread = said(String(reason));
  }
  draw();
}

/** `null` is a window closed or a no: nothing changed. */
async function change(run: () => Promise<string[] | null>, error: HTMLElement): Promise<void> {
  if (busy) return;
  busy = true;
  setText(error, "");
  draw();
  try {
    const now = await asking(run);
    if (now) {
      hidden = now;
      saved();
    }
  } catch (reason) {
    setText(error, said(String(reason)));
  }
  busy = false;
  draw();
}

export function notesPart(page: HTMLElement): void {
  const loadError = errorLine();
  const error = errorLine();
  const pick = button("", t("notes.setPick"), () => void apply(() => api.notesPickVault(), error, draw));
  const forget = button("", t("notes.setForget"), () => void apply(() => api.notesForgetVault(), error, draw));
  const vault = row(t("notes.setVault"), t("notes.setVaultNone"), pick, forget);
  const hideError = errorLine();
  const hide = button("", t("notes.setHide"), () => void change(() => api.notesHideFolder(), hideError));
  const folders = row(t("notes.setHidden"), "", hide);
  const shown = el("div", "places");
  const bot = switchRow("ObsidianBot", t("notes.setBotNote"), (on) => void apply(() => api.notesSetBot(on), error, draw));
  const opens = segmented(t("notes.setOpens"), [[false, t("notes.setHere")], [true, t("notes.setInObsidian")]] as const, (on) => void apply(() => api.notesSetObsidian(on), error, draw));
  const where = section(t("notes.setTitle"));
  where.append(group(vault.root, folders.root, shown, hideError, bot.root, row(t("notes.setOpens"), t("notes.setOpensNote"), opens.el).root, error), sectionFoot(t("notes.setFoot")));
  page.append(pageTitle(t("nav.notes"), t("page.notes")), loadError, where);

  draw = () => {
    const prefs = S.island;
    setText(loadError, prefs ? "" : S.islandError ?? "");
    where.hidden = !prefs;
    if (!prefs) return;
    setText(vault.desc, prefs.notes_vault ?? t("notes.setVaultNone"));
    pick.textContent = t(prefs.notes_vault ? "notes.setChange" : "notes.setPick");
    forget.hidden = !prefs.notes_vault;
    const names = hidden ?? [];
    folders.root.hidden = !prefs.notes_vault;
    setText(folders.desc, unread ?? (names.length === 0 ? t("notes.setHiddenNone") : t("notes.setHiddenSome", names.length)));
    hide.disabled = busy || hidden === null;
    shown.hidden = !prefs.notes_vault || names.length === 0;
    shown.replaceChildren(...names.map((name) => {
      const show = button("", t("notes.setShow"), () => void change(() => api.notesShowFolder(name), hideError));
      show.disabled = busy;
      show.setAttribute("aria-label", t("notes.setShowOne", name));
      return item(el("div", "row-text mono", `🔒 ${name}`), show);
    }));
    bot.control.set(prefs.notes_bot);
    opens.set(prefs.notes_obsidian);
  };
  draw();
  void loadHidden();
}

/** New preferences; the hidden folders too, since Rust says a change of them this way. */
export const drawNotes = (): void => {
  draw();
  void loadHidden();
};
