/** The protection's notes (#14), as `ferlo_core::protection` keeps them; a level left out is "free". */
export const SEC_KINDS = ["secrets", "history", "production", "delete", "install", "outside", "push", "mine"] as const;
export type SecKind = (typeof SEC_KINDS)[number];
export type SecLevel = "free" | "ask" | "block";
export const SEC_TARGETS = ["claude-code", "codex", "jira", "obsidian", "reviewer"] as const;
export type SecTarget = "todos" | (typeof SEC_TARGETS)[number];
export interface SecNote {
  id: string;
  name: string;
  why: string;
  rules: Partial<Record<SecKind, SecLevel>>;
  files: string[];
  commands: string[];
  /** Folders outside the project it may still write in, `~/…` or absolute. */
  write: string[];
  instructions: string;
  applies: SecTarget[];
}
export interface Protection {
  /** The Base first, always. */
  notes: SecNote[];
  /** "Use the recommended" was answered. */
  offered: boolean;
  language: string;
}
/** A call the relay blocked, from its log; `release`: it may be allowed once. */
export interface SecBlocked {
  at_ms: number;
  agent: string;
  session: string;
  cwd: string;
  tool: string;
  detail: string;
  cut: boolean;
  why: "ferlo" | { kind: SecKind } | { file: string } | { command: string };
  note: string | null;
  release: boolean;
}
/** A block the relay logged: read the log again. */
export const PROTECTION_EVENT = "ferlo://protection";
