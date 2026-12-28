/** Where a reply is (#261): held, Undo open until `until_ms` (the clock's time); sending, Undo too late. */
export const REPLY_EVENT = "ferlo://reply";
export interface ReplyTurn {
  ticket: number;
  phase: "held" | "sending";
  until_ms: number;
}

/** Requests asked from the island (#86, ADR 0006). */
export type RequestAgent = "claude-code" | "codex";
/** How much the agent does without asking (#219); the Codex has no "manual". */
export type RequestMode = "manual" | "edits" | "plan" | "auto";
export type RunState = "waiting" | "running" | "done" | "failed" | "stopped";
export interface RequestRecord {
  id: string;
  agent: RequestAgent;
  /** "" is the agent's own default. */
  model: string;
  /** `null` for a request from before there was a choice. */
  mode: RequestMode | null;
  /** Sent to one of your agents that only reads (23/12). */
  only_reads: boolean;
  folder: string;
  prompt: string;
  started_ms: number;
  ended_ms: number | null;
  state: RunState;
  answer: string;
  /** The agent's conversation, to go on with it. */
  session: string | null;
  /** The conversation it belongs to (#225): the first request's id; `null` for a first request. */
  chat: string | null;
  files: string[];
  refused: number;
  unanswered: number;
  /** A code from Ferlo (`missing-agent`, `missing-relay`, `folder-changed`) or the CLI's own words. */
  error: string | null;
  current: string | null;
  /** The mini reviewer was on when it was asked (Claude Code only). */
  reviewer: boolean;
  review: RequestReview | null;
}
export interface ReviewPoint {
  file: string;
  line: number | null;
  text: string;
}
/** What the mini reviewer found on a request. */
export interface RequestReview {
  state: "running" | "done" | "failed";
  points: ReviewPoint[];
  error: string | null;
  dismissed: boolean;
}
export type ReviewLook = "logic" | "security" | "tests" | "clarity" | "performance";
/** The mini reviewer (ADR 0006, 12): experimental, off by default, only reads. */
export interface Reviewer {
  on: boolean;
  name: string;
  color: string;
  looks: ReviewLook[];
  strictness: "light" | "normal" | "strict";
  model: "same" | "fast";
  /** Up to 300 characters: changes what it comments on, never what it may do. */
  instruction: string;
  /** It reads the pull requests that ask for your review (#305); `null`: not answered yet, so off. */
  pulls: boolean | null;
  pulls_model: "same" | "fast";
}
/** What Claude said of a pull request (#305): an opinion, and never whether to approve. */
export interface Analysis {
  risk: "low" | "medium" | "high";
  why: string;
  summary: string;
  points: { file: string; line: number | null; text: string }[];
  /** It has a text speaking to an AI: the risk is high. */
  talks_to_ai: boolean;
  /** How many of its files were read, of how many. */
  read: number;
  files: number;
}
export type AnalysisView = { url: string } & ({ state: "reading" } | { state: "done"; analysis: Analysis } | { state: "failed"; error: string });
/** A model as the agent's own CLI lists it (#219): `id` "" is its default. */
export interface ModelInfo {
  id: string;
  name: string;
  about: string;
  /** The efforts it takes, lowest first; none: no choice. */
  efforts: string[];
}
export interface RequestAgentView {
  id: RequestAgent;
  /** Where Ferlo found its CLI; `null`: not installed. */
  path: string | null;
  /** Its default first. */
  models: ModelInfo[];
  /** Its modes, its default first (#219). */
  modes: RequestMode[];
  /** Claude Code says Ultracode can be turned on. */
  ultracode: boolean;
}
/** A conversation (#225): requests that went on with each other. */
export interface RequestChat {
  id: string;
  /** Yours, or its first message's first line. */
  name: string;
  named: boolean;
  agent: RequestAgent;
  folder: string;
  /** Its requests' ids, oldest first. */
  records: string[];
  /** One of its requests is still waiting or running: one message at a time. */
  busy: boolean;
  /** The session to go on with: the newest request's that has one. */
  session: string | null;
}
export interface RequestsView {
  /** The requests of the conversations shown, newest first. */
  records: RequestRecord[];
  /** The last conversations, newest first (#225). */
  chats: RequestChat[];
  agents: RequestAgentView[];
  /** Each agent's last choices; `null` and "" are the agent's own. */
  last: {
    agent: RequestAgent | null;
    claude_model: string;
    codex_model: string;
    claude_mode: RequestMode | null;
    codex_mode: RequestMode | null;
    claude_effort: string;
    codex_effort: string;
    folder: string | null;
  };
  folders: string[];
  running: number;
  reviewer: Reviewer;
  /** The requests "Review now" can review (20/12): their changes are still in memory. */
  reviewable: string[];
}
export const REQUESTS_EVENT = "ferlo://requests";
/** Where each analysis of a pull request is (#305). */
export const ANALYSIS_EVENT = "analysis";
export const REQUEST_REVIEW_EVENT = "ferlo://request-review";
export const REQUEST_DONE_EVENT = "ferlo://request-done";
export const REQUEST_UNANSWERED_EVENT = "ferlo://request-unanswered";
