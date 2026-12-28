import type { GuideColor, SettingsPage } from "./island";
import type { RequestAgent } from "./requests";
import type { Task } from "./tasks";
import type { SecKind, SecLevel } from "./protection";

/** What the talk line is (20/12, 21/12), as `ferlo_core::talk::intent` reads it; `many`, the model splits it (22/12); `follow`, it points back: the model reads it with the conversation (23/12). */
export type TalkIntent =
  | { kind: "remind" | "question" | "work" | "help" | "jira" | "clean" | "many" | "follow" }
  | { kind: "music"; play: "play" | "pause" | "next" | "previous" }
  | { kind: "notes"; organize: boolean }
  | { kind: "note"; text: string }
  /** `text` goes to the tasks; the rest is how they read it, shown before it is made. */
  | { kind: "task"; text: string; title: string; priority: Task["priority"]; day: string | null; time: string | null }
  | { kind: "pr"; number: number | null; approve: boolean };
/** A step the model chose from Ferlo's closed list (22/12), as `ferlo_core::talk::Step` checked it. */
export type TalkStep =
  | { do: "task"; text: string; title: string; priority: Task["priority"]; day: string | null; time: string | null }
  | { do: "note" | "notes" | "jira" | "agent"; text: string }
  | { do: "pr"; number: number | null; name: string | null }
  | { do: "analysis"; number: number | null }
  | { do: "review"; number: number | null; names: string[] }
  | { do: "clean" }
  | { do: "music"; play: "play" | "pause" | "next" | "previous" }
  /** A page of the island, by its section's name (23/12). */
  | { do: "open"; page: TalkPage }
  /** One of your tasks, by the words that name it (23/12): changed on your click. */
  | { do: "task_done" | "task_later" | "task_reopen" | "task_delete"; text: string }
  /** `to`, as the tasks read it; the rest is how they do, for its card. */
  | { do: "task_edit"; text: string; to: string; day: string | null; time: string | null; repeat: Task["repeat"]; priority: Task["priority"] | null; undated: boolean; at: string }
  | { do: "task_rename" | "task_note" | "task_step"; text: string; to: string }
  /** A note, a card or a page, by the words that name it (23/12). */
  | { do: "open_note" | "open_card"; text: string }
  /** Ferlo's own (23/12): a setting, its key and value checked by Rust (`ferlo_core::talk::settings`); or its page in Settings. */
  | { do: "set"; key: string; value: string }
  | { do: "settings"; page: SettingsPage }
  /** A card, a page or a note into your favorites, or out of them. */
  | { do: "fav"; text: string; note: boolean; on: boolean }
  | { do: "agent_make"; text: string; guide: GuideDraft }
  | { do: "agent_change"; text: string; guide: GuideDraft }
  | { do: "agent_delete"; text: string }
  | { do: "chats_delete"; of: Chatty[]; days: number | null }
  | { do: "protect"; rule: SecKind; level: SecLevel };
/** Who has conversations to delete, as `ferlo_core::talk::Chatty`. */
export type Chatty = "jira" | "obsidian" | "ferlo";
/** What the line said of an agent of yours, as `ferlo_core::talk::Draft`; its model by its name. */
export interface GuideDraft {
  name: string | null;
  base: RequestAgent | null;
  model: string | null;
  color: GuideColor | null;
  read_only: boolean | null;
  instructions: string | null;
}
/** What goes to the model with a line, so it knows the app (23/12), as `ferlo_core::talk::Told`. */
export interface TalkTold {
  settings: Record<string, string>;
  guides: string[];
  around: string[];
}
/** As `ferlo_core::talk::Page`: the sections' own names. */
export type TalkPage = "notices" | "tasks" | "notes" | "jira" | "atlantis" | "prs" | "cleanup" | "catalog" | "music" | "agents" | "settings" | "ferlo";
/** Ferlo's answer, from the fast model; `work`: the question needs an agent at the code; `steps`, what Ferlo does for it. */
export interface TalkSaid {
  answer: string;
  work: boolean;
  steps: TalkStep[];
  /** A step that deletes or changes Ferlo, left out: the line itself never asked it (23/12). */
  dropped: boolean;
  /** The line itself asks for a change: one that can be undone goes at once (23/12). */
  asks: boolean;
}
/** A turn of a conversation with Ferlo (23/12), as `ferlo_core::talk::chats::Turn`: what each step did or a bot answered in `did`. */
export interface TalkTurn {
  me: string;
  said: string;
  did: string[];
  files?: Attached[];
}
/** What is attached to a message (23/12), by the id Rust gave it. */
export interface Attached {
  id: string;
  name: string;
  kind: "image" | "pdf" | "text";
}
/** `id`, when it began; kept on this computer only, masked by Rust. */
export interface TalkChat {
  id: number;
  at_ms: number;
  turns: TalkTurn[];
  /** Left out: as it is in the file. */
  star?: boolean;
}
/** In the list: its first line is its title. */
export interface TalkListed {
  id: number;
  title: string;
  at_ms: number;
  star: boolean;
}
/** Every conversation was deleted in Settings: the ones held here go too. */
export const CHATS_CLEARED_EVENT = "ferlo://chats-cleared";
/** Days a conversation stays, as `ferlo_core::kept::DAYS`; 0, for ever. */
export const CHATS_DAYS = [7, 30, 90, 0] as const;
