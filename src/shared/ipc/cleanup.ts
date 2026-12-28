/** A folder that could go to the Trash (#310), as `ferlo_core::cleanup::Folder`. */
export interface CleanupFolder {
  kind: "xcode" | "rust" | "node" | "downloaded" | "apps";
  path: string;
  name: string;
  place: string;
  bytes: number;
  used_ms: number | null;
  busy: boolean;
  marked: boolean;
}
/** Something an agent left running. */
export interface CleanupLeft {
  pid: number;
  name: string;
  folder: string | null;
  agent: "claude" | "codex";
  open: boolean;
  since_ms: number;
  bytes: number;
}
export interface CleanupView {
  /** Grows with each change. */
  turn: number;
  mac: boolean;
  measuring: boolean;
  measured: boolean;
  disk: { total: number; free: number } | null;
  /** `asked`, what the programs asked for; `swap`, how much of it the disk holds (23/12). */
  memory: { total: number; used: number; pressure: "normal" | "high" | "critical"; asked: number; swap: number } | null;
  /** Who weighs the most, by app (23/12): `old`, tools' servers an app left from earlier conversations (`from`); `quit`, the pid to ask to close. */
  heavy: CleanupHeavy[];
  left: CleanupLeft[];
  /** The open ones, the one that takes the most first; `stays`: not offered to quit. */
  apps: { pid: number; name: string; bytes: number; stays: "ferlo" | "mac" | null }[];
  folders: CleanupFolder[];
  /** Why none is listed: the folders you chose could not be read. */
  unread: string | null;
  docker: number | null;
  trash: number | null;
  downloads: { count: number; bytes: number } | null;
  /** What it tells by itself (#312), until it is over or put away; `left`, by its pid. */
  warnings: { memory: boolean; disk: boolean; left: number[] };
}
/** As `ferlo_core::cleanup::heavy::Heavy`. */
export interface CleanupHeavy {
  kind: "app" | "agent" | "program" | "old";
  name: string;
  bytes: number;
  count: number;
  from: string | null;
  quit: number | null;
}
/** One of Cleanup's warnings, as `ferlo_core::cleanup::warn::About`. */
export type CleanupWarning = keyof CleanupView["warnings"];
/** As `ferlo_core::cleanup::warn::DISK_UNDER`, in GB. */
export const DISK_UNDER = [10, 20, 50] as const;
/** What became of what you confirmed; `docker` and `trash`, null when not asked for. */
export interface Cleaned {
  count: number;
  bytes: number;
  busy: string[];
  failed: string[];
  docker: boolean | null;
  trash: boolean | null;
}
export const CLEANUP_EVENT = "ferlo://cleanup";

/** The folders you chose for Cleanup (#311), each from your home ("~/code"). */
export interface CleanupFolders {
  look: string[];
  never: string[];
}
export type CleanupList = keyof CleanupFolders;
