import type { Attached } from "./talk";

/** Notes (20/12), as `ferlo_core::notes`: the vault picked in Settings. */
export interface NoteListed {
  path: string;
  title: string;
  folder: string;
  modified_ms: number;
  /** The notes it links to, by their place in `notes`. */
  links: number[];
  /** Something shaped like a credential: it never goes to an AI. */
  secret: boolean;
  /** Which credential and where (21/12, the vault's health): never its value. */
  credential: NoteSecret | null;
  /** Nothing written in it, and why: nothing, only its name, only its properties, only empty list lines. */
  empty: "blank" | "title" | "props" | "list" | null;
  /** It has tags (in its properties or a #tag); one not read counts as tagged. */
  tagged: boolean;
}
export interface VaultView {
  vault: string | null;
  notes: NoteListed[];
  folders: { name: string; notes: number[] }[];
  recent: number[];
  truncated: boolean;
  /** `no-vault`: its folder is gone; `hidden`: the hidden folders' list cannot be read. */
  error: string | null;
  /** The folders hidden in Settings: none of their notes is here. */
  hidden: string[];
}
export interface NoteRef {
  path: string;
  title: string;
  folder: string;
}
export type NoteStyle = "text" | "bold" | "italic" | "code" | "mark" | "strike" | "link" | "url" | "tag";
export interface NoteSpan {
  style: NoteStyle;
  text: string;
  /** A link's note (none: it does not exist), a URL's address. */
  to?: string;
}
export type NoteBlock =
  | { kind: "heading"; level: number; spans: NoteSpan[] }
  | { kind: "text"; spans: NoteSpan[] }
  | { kind: "item"; depth: number; number: string | null; task: boolean | null; spans: NoteSpan[] }
  | { kind: "quote"; callout: string | null; folded: boolean; title: NoteSpan[]; lines: NoteSpan[][] }
  | { kind: "code"; lang: string; text: string }
  | { kind: "table"; rows: NoteSpan[][][] }
  | { kind: "rule" }
  | { kind: "embed"; target: string; to: string | null }
  | { kind: "image"; target: string; to: string | null };
export interface NoteDoc {
  props: { name: string; values: string[] }[];
  /** The properties' last line. */
  props_to: number | null;
  /** Each block and its lines in the note, first and last. */
  blocks: { from: number; to: number; block: NoteBlock }[];
  words: number;
  chars: number;
}
export interface NoteSecret {
  kind: "private_key" | "aws" | "github" | "slack" | "jwt" | "url_password" | "bearer" | "assigned";
  critical: boolean;
  line: number;
}

export interface NoteView extends NoteRef {
  text: string;
  /** What it was when read: a save over anything else is refused (`changed`). */
  stamp: string;
  doc: NoteDoc;
  backlinks: NoteRef[];
  secret: NoteSecret | null;
}
export interface NoteHit extends NoteRef {
  /** The first line with what was looked for; none when only its name has it, or it has a credential. */
  line: string | null;
}
/** The ObsidianBot (20/12), as `src-tauri/src/notes/bot.rs`. */
export interface BotItem {
  id: number;
  /** Its conversation, and when it was asked. */
  conv: number;
  at_ms: number;
  ask: string;
  files: Attached[];
  note: NoteRef | null;
  state: "reading" | "done" | "failed";
  read: NoteRef[];
  skipped: NoteRef[];
  answer: string;
  /** The answer drawn, its [[links]] to the vault's notes. */
  said: NoteDoc;
  used: NoteRef[];
  change: (NoteRef & { stamp: string; text: string; diff: { change: "same" | "added" | "removed"; text: string }[] }) | null;
  /** The note you asked it to open, one it read (21/12). */
  open: NoteRef | null;
  /** False when it answered from what it knows, not from your notes (22/12). */
  from_notes: boolean;
  error: string | null;
  /** What was asked (21/12): Ferlo answers the credentials, the empty notes, tags and moves itself. */
  kind: "ask" | "review" | "secrets" | "empty" | "organize" | "move";
  /** The notes with a credential, critical and not: never what it is. */
  secrets: { critical: number; sensitive: number } | null;
  /** "organiza minhas notas com tags": the notes without one, those left out for a credential, and what it proposes. */
  organize: { untagged: number; out: number; way: OrganizeWay | { yours: string } | null; suggest: OrganizeWay | { yours: string } | null; picked: boolean; proposed: (NoteRef & { tags: string[] })[]; done: BotDone | null } | null;
  /** "move as notas de X para Y"; none: it could not find what or where. */
  moves: { from: string; to: string; new: boolean; notes: NoteRef[]; done: BotDone | null } | null;
  /** The changes it proposes to the vault (23/12), done only on Permitir. */
  changes: { ops: BotOp[]; done: BotDone | null } | null;
  /** Its conversation is starred: it does not go by itself. */
  star: boolean;
  /** Kept from before Ferlo opened, or accepted: how many notes it changed, or its proposal gone. */
  before: { done: number } | "dropped" | null;
  /** How many changes can be taken back, and what taking back did. */
  back: number;
  undone: BotDone | null;
}
/** A change the ObsidianBot proposes (23/12), as `ferlo_core::notes::ops::Op`: its steps, or why it cannot be done. */
export interface BotOp {
  kind: "create" | "edit" | "append" | "rename" | "move" | "folder" | "link" | "merge" | "split" | "trash";
  path: string;
  steps: BotStep[];
  refused: "invalid" | "missing" | "taken" | "secret" | "unread" | "too_big" | "empty" | "too_long" | null;
}
/** One step on disk, in the order it is done. */
export type BotStep =
  | { step: "folder"; path: string }
  | { step: "new"; path: string; text: string }
  /** Only the lines it adds and takes away; each run kept between them is one "same" line. */
  | { step: "over"; path: string; diff: { change: "same" | "added" | "removed"; text: string }[] }
  /** `more` added at the note's end. */
  | { step: "append"; path: string; more: string }
  | { step: "rename"; path: string; to: string }
  | { step: "trash"; path: string };
export type OrganizeWay = "subject" | "kind" | "project";
/** What your Permitir did: how many, and the ones left as they were. */
export interface BotDone {
  done: number;
  left: NoteRef[];
}
export const OBSBOT_EVENT = "ferlo://obsbot";
