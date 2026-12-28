/** One thing that happened (#305): its title, its time and where it leads; never a conversation's words. */
export interface DayEntry {
  key: string;
  at_ms: number;
  /** When Ferlo knew of it: new is by this. */
  came_ms: number;
  area: "agents" | "prs" | "infra";
  tone: "green" | "blue" | "atlantis" | "amber" | "red";
  say: string;
  place: string;
  agent?: string;
  session?: string;
  url?: string;
}
/** What Home keeps on disk, for two days at most. */
export interface Day {
  entries: DayEntry[];
  /** What came after it is new. */
  seen_ms: number;
  /** The notices marked done, by their keys. */
  done: string[];
}
/** A task (#307), as `ferlo_core::tasks` keeps it: its days "2026-12-16", its hours "14:05", its moments "2026-12-16T14:05", where you are. */
export interface Task {
  id: string;
  title: string;
  note: string;
  steps: { text: string; done: boolean; note: string }[];
  links: TaskLink[];
  priority: "normal" | "important" | "urgent";
  day: string | null;
  time: string | null;
  /** Minutes before it the island tells. */
  lead: number;
  repeat: "daily" | "weekdays" | "weekly" | null;
  done: string | null;
  later: string | null;
  told: string | null;
}
/** What a task is tied to: a pull request's address, a conversation's agent and id, or a note's path in the vault. */
export interface TaskLink {
  kind: "pr" | "plan" | "session" | "note";
  to: string;
  label: string;
}
export type TaskWhen = "late" | "today" | "tomorrow" | "soon" | "none" | "done";
export interface TasksView {
  tasks: (Task & { when: TaskWhen })[];
  /** The reminders not answered yet, by their ids, the most urgent first. */
  due: string[];
  agenda: { day: string; ids: string[] }[];
  /** When any of it changes by itself. */
  next: string;
  added: { id: string; moved: boolean } | null;
}
/** Who can review a pull request of yours (decision 64), as `ferlo_core::review::Reviewers`. */
export interface Reviewers {
  suggested: { login: string; name?: string }[];
  people: { login: string; name?: string }[];
  asked: string[];
}

/** What a click does to the tasks, as `ferlo_core::tasks::Change` reads it. */
export type TaskChange =
  | { do: "add"; text: string }
  | { do: "add_at"; text: string; day: string; time: string }
  | { do: "edit" | "restore"; task: Task }
  | { do: "when"; id: string; text: string; at: string }
  | { do: "done"; id: string; done: boolean }
  | { do: "later"; id: string; minutes: number }
  | { do: "tomorrow" | "told" | "delete"; id: string };
/** Settings' choices, as `MEETING_LEADS` and `URGENT_AGAIN` in ferlo-core. */
export const MEETING_LEADS = [0, 10, 30] as const;
export const URGENT_AGAIN = [5, 10, 15] as const;
