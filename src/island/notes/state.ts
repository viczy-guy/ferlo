import type { NoteHit, NoteRef, NoteView, VaultView } from "../../shared/ipc";
import type { NoteActions } from "./notes";

export const state = {
  /** The vault picked, as the preferences say; none until one is. */
  vaultPath: null as string | null,
  botOn: true,
  vault: null as VaultView | null,
  look: "folders" as "convs" | "favs" | "folders" | "map" | "health",
  hits: null as NoteHit[] | null,
  searchAt: 0,
  searchTimer: undefined as number | undefined,
  /** The note in the panel, and the ones it came from by a link (‹). */
  open: null as NoteView | null,
  mode: "read" as "read" | "edit",
  /** The lines being written, in Edição: the block clicked. */
  editing: null as { from: number; to: number } | null,
  renderTimer: undefined as number | undefined,
  /** Saving over a note changed on disk was refused: its path. */
  conflict: null as string | null,
  problem: null as string | null,
  working: false,
  /** The conversation shown in place of the notes, and the note it is about ("Só sobre"). */
  chatting: false,
  about: null as NoteRef | null,
  /** A change the bot proposed, shown in the panel: its question's id. */
  proposal: null as number | null,
  actionsNow: null as NoteActions | null,
};
