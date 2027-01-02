import type { NoteDoc } from "./notes";

export type SessionState =
  | "idle"
  | "thinking"
  | "working"
  | "waiting_approval"
  | "waiting_input"
  | "finished"
  | "error";

/** Where a conversation began (#262): the island's are the ones it asked. */
export type ConversationOrigin = "vscode" | "app" | "terminal" | "island" | "other";

/** A conversation Claude Code or the Codex keeps on this computer (#262). */
export interface ConversationListed {
  agent: "claude" | "codex";
  /** The agent's own id: Claude Code's session, the Codex's thread. */
  id: string;
  /** Its title, else its first message, cut; empty with neither. */
  title: string;
  folder: string;
  origin: ConversationOrigin;
  /** When it began and when it last moved, as the agent wrote them (ISO). */
  started: string;
  updated: string;
  /** Your messages and its answers. */
  messages: number;
  /** Its helpers' own conversations. */
  helpers: number;
  pull: { repo: string; number: number; url: string } | null;
  /** Its first message: for the search only. */
  first: string;
  /** Hidden from Ferlo's list: its file stays as it is. */
  hidden: boolean;
}

/** What became of a conversation sent to the Trash (#262): Rust moves only a stopped one. */
export interface TrashedOne {
  agent: ConversationListed["agent"];
  id: string;
  result: "moved" | "running" | "gone" | "failed";
}

/** A command it ran or a file it touched, on one line (#262). */
export type HistoryDid = "ran" | "read" | "edited" | "created" | "deleted" | "searched" | "fetched" | "used";

/** Lines in a row of a change, each with its sign first; `old` and `new`, where they start, 0 while it is not known. */
export interface HistoryHunk {
  old: number;
  new: number;
  lines: string[];
}

/** What a step did (25/12): a change's lines, or what a tool answered (a command's last lines, a reading's first). `more`: lines left out. */
export type HistoryBody =
  | { kind: "diff"; hunks: HistoryHunk[]; more: number }
  | { kind: "out"; command: string | null; lines: string[]; more: number };

/** What every entry may say besides (25/12): times as its agent wrote them. */
interface HistoryStep {
  /** Its tool's id, the same while it is written. */
  id?: string;
  at?: string;
  end?: string;
  /** What a command is for, in its agent's words. */
  say?: string;
  body?: HistoryBody;
  /** An answer, read as Markdown. */
  said?: NoteDoc;
}

/** The agent's own list of what is to do, as it last left it. */
export interface HistoryPlan {
  todos: { text: string; state: "waiting" | "now" | "done" }[];
  at: string | null;
}

/** What an agent Ferlo runs writes at this moment: `step` is `null` while it thinks; `done`, its file is about to say it. */
export interface WritingNow {
  step: HistoryEntry | null;
  done: boolean;
}

/** One thing in a conversation's history (#262), in the order it happened. */
export type HistoryEntry = HistoryStep & (
  | { kind: "you"; text: string; image: boolean }
  | { kind: "agent"; text: string }
  | {
      kind: "tool";
      did: HistoryDid;
      what: string;
      /** Done, failed, or no answer yet. */
      ok: boolean | null;
      added: number;
      removed: number;
      /** You allowed it, or refused it, on its card. */
      asked: boolean | null;
      error: string | null;
    }
  | { kind: "helper"; name: string; ask: string; steps: number | null; ok: boolean | null }
  | { kind: "pull"; repo: string; number: number; url: string }
  | { kind: "error"; text: string }
);

/** A conversation's last messages, read only when it is opened (#262). */
export interface ConversationHistory {
  entries: HistoryEntry[];
  /** Messages before the first shown. */
  earlier: number;
  plan: HistoryPlan | null;
  /** Up to where its file was read: the next reading's `since`. */
  read: number;
  folder: string;
  /** What continues it in a terminal, for "Copy the command"; `null` when it cannot. */
  command: string | null;
}

export interface SessionKey {
  agent: string;
  session_id: string;
}

export interface Step {
  at_ms: number;
  label: string;
}

export interface FileChange {
  path: string;
  added: number;
  removed: number;
}

export interface SessionView {
  key: SessionKey;
  state: SessionState;
  prompt: string | null;
  /** What it runs in this turn; at a failure, the last step before it. */
  current: string | null;
  ticker: Step[];
  changes: FileChange[];
  cwd: string | null;
  started_at_ms: number;
  last_event_ms: number;
  /** What its last notification said: the question it waits on (#255). */
  notification: string | null;
  /** Its last request's, once it stopped. */
  receipt: Receipt | null;
  /** Asked from the island (ADR 0006): the request it runs for. */
  request: string | null;
  /** Its helpers (#257), in the order they started. */
  helpers: HelperView[];
  /** It stopped while helpers still worked: it waits on them. */
  stopped: boolean;
}

/** A helper the conversation called (#257): one of Claude Code's own, or one of the user's agents. */
export interface HelperView {
  id: string;
  /** Its kind: "Explore", "aws-security-auditor"; empty when not given. */
  name: string;
  /** What it was asked, when its call said. */
  asked: string | null;
  /** What it runs now; `null` while it thinks. */
  doing: string | null;
  started_ms: number;
  /** Once it stopped; it goes a minute later. */
  finished_ms: number | null;
}

/** What a request took, written as its agent stops (#255): "4 min · 3 files · +40 −12". */
export interface Receipt {
  /** When it stopped, and how long after its prompt. */
  at_ms: number;
  took_ms: number;
  files: number;
  added: number;
  removed: number;
}

export interface QuestionOption {
  label: string;
  description: string;
}

export interface Question {
  question: string;
  header: string;
  options: QuestionOption[];
  multi_select: boolean;
}

/** A card waiting for the user: an approval, or a question when `questions` is not empty. */
export interface PendingApproval {
  request_id: string;
  session: SessionKey;
  tool_name: string;
  detail: string;
  questions: Question[];
  /** The exact change of an Edit, or the whole content of a Write. */
  diff: DiffLine[];
  /** Diff lines left out for size. */
  diff_hidden: number;
  /** What "Always" would remember; `null` when no safe rule exists. */
  always_rule: AlwaysRule | null;
  /** The folder its agent works in: its project's, else where it stands. */
  folder: string | null;
  /** Risks the card names, each a fact Rust found (#256). */
  outside_project: boolean;
  outside_sandbox: boolean;
  /** It deletes, rewrites Git's history or changes production (#89): a red card, asked every time. */
  destructive: boolean;
  created_ms: number;
  /** Asked from the island (ADR 0006): the request it belongs to. Waits 9 minutes; no terminal to answer in. */
  request: string | null;
  /** The helper that asks (#257), by its kind; `null` for the conversation itself. */
  helper: string | null;
}

/** An "Always allow" rule: for Bash, `pattern` is the program name. */
export interface AlwaysRule {
  tool_name: string;
  pattern: string;
  /** The agent and the folder it was given for (#88); absent in one from before 1.0, for any of them. */
  agent?: string;
  folder?: string;
}

export interface Snapshot {
  sessions: SessionView[];
  approvals: PendingApproval[];
}

/** Decisions the UI can send for a pending approval. */
export type UiDecision = "allow" | "deny" | "always" | "ask";

/** Question text → chosen label (multi-select: labels joined by ", "). */
export type Answers = Record<string, string>;

export interface DiffLine {
  kind: "same" | "added" | "removed";
  text: string;
}

export interface HooksStatus {
  installed: boolean;
  outdated: boolean;
  settings_path: string;
}

export interface HooksPreview {
  diff: DiffLine[];
  token: string;
  settings_path: string;
  changes: boolean;
}

export interface HooksInstalled {
  backup_path: string | null;
}

/** When Ferlo stopped by itself, which version and where in its code (#305). */
export interface Crash {
  at_ms: number;
  version: string;
  place: string;
}
