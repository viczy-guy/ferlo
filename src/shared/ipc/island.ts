import type { Mascot } from "../mascots";
import type { Hat } from "../mascot-hats";
import type { RequestAgent } from "./requests";
import type { JiraFav } from "./jira";
import type { NoteSecret } from "./notes";
import type { GithubNotice, RepoPin } from "./github";

export const RULES_EVENT = "ferlo://rules";
export const HOOKS_EVENT = "ferlo://hooks";
/** Whether the link with the agents is down (decision 51). */
export const LINK_EVENT = "ferlo://link";

/** Pointer entered (`true`) or left (`false`) the island — macOS only. */
export const HOVER_EVENT = "ferlo://hover";

/** A click in another app while a card waits — macOS only. */
export const OUTSIDE_CLICK_EVENT = "ferlo://outside-click";

/** Name of the state event emitted by the Rust side. */
export const STATE_EVENT = "ferlo://state";

export type IslandPosition = "top" | "left" | "right" | "bottom-left" | "bottom-right";

export interface IslandCutout {
  width: number;
  height: number;
}

export const ISLAND_CUTOUT_EVENT = "ferlo://island-cutout";

export interface IslandScreen {
  name: string;
  primary: boolean;
  width: number;
  height: number;
}

/** The cube's hat and colors (23/12), each "#rrggbb"; `null` is its own. */
export interface Dress {
  hat: Hat | null;
  hat_color: string | null;
  body: string | null;
  screen: string | null;
  eyes: string | null;
}

/** How the island looks and where it sits; sent when Settings changes it. */
export interface IslandPrefs {
  mascot: Mascot;
  position: IslandPosition;
  /** Where it was dragged along its edge, 0 to 1 (#184); `null` is the middle. */
  offset: number | null;
  /** Whether it can be dragged there (#184). */
  drags: boolean;
  screen: string | null;
  sound: boolean;
  /** The lively mascot (#145). */
  lively: boolean;
  /** The language shown (#154): the one picked, else the system's. */
  language: "en" | "pt";
  /** The one picked in Settings; `null` follows the system. */
  language_choice: "en" | "pt" | null;
  /** Personalization (#194): each color as picked, or the app's own, "#rrggbb". */
  color_main: string;
  color_body: string;
  color_bandana: string;
  /** What the cube wears (23/12). */
  dress: Dress;
  /** The eyes as drawn, when the pick would vanish into the screen. */
  dress_eyes: "black" | "white" | null;
  /** The body as drawn: black or white when the eyes would vanish into the pick. */
  body_shown: string;
  body_fallback: "black" | "white" | null;
  main_picked: boolean;
  /** The app's own colors: the first of each row in Personalization. */
  own_colors: Record<LookColor, string>;
  /** The opening's animation and its sound. */
  opening: boolean;
  opening_sound: boolean;
  /** The open island's size dragged by its grip (#221); `null` is as it comes. */
  size: [number, number] | null;
  /** The open island's sidebar, in points. */
  side: number;
  /** The mascot's size on the island (#254). */
  mascot_size: MascotSize;
  /** Notices alike join until you look (#258). */
  join_notices: boolean;
  /** The notices' sounds (#259): the family, the volume (0 to 100), which notices ring and the quiet hours. */
  sound_family: SoundFamily;
  sound_volume: number;
  sound_for: SoundScope;
  quiet_hours: boolean;
  /** Tasks (#307): minutes before a meeting, minutes between an urgent reminder's sounds, and whether it sounds in the quiet hours. */
  task_lead: number;
  task_again: number;
  task_quiet: boolean;
  /** Cleanup's warnings (#312), and under how many GB free the disk is told. */
  warn_memory: boolean;
  warn_disk: boolean;
  warn_left: boolean;
  warn_disk_under: number;
  /** The music (#314): on the island, its bars on the closed one, Spotify opened with its window, and closed after ten minutes paused. */
  music: boolean;
  music_bars: boolean;
  music_window: boolean;
  music_closes: boolean;
  /** The small island beside the camera: the mascot and the music's cover. */
  small: boolean;
  /** The mascot says something by itself now and then (21/12). */
  talks: boolean;
  /** Ferlo's model when you talk to it (20/12). */
  talk_model: TalkModel;
  /** The ObsidianBot's model (20/12). */
  bot_model: BotModel;
  /** Days a conversation is kept; 0, for ever. */
  chats_days: number;
  /** The model a new conversation with Claude Code, and with the Codex, starts with (21/12): "" is the agent's own; `null`, the last one picked. */
  new_claude_model: string | null;
  new_codex_model: string | null;
  /** Notes (20/12): the vault's folder, none until picked; whether a note opens in Obsidian. */
  notes_vault: string | null;
  notes_obsidian: boolean;
  /** The ObsidianBot on; off, it reads nothing (21/12). */
  notes_bot: boolean;
  /** The sidebar as you dragged it (20/12), and inside Agents its guides and bots; empty is the factory's order. */
  side_order: string[];
  guide_order: string[];
  bot_order: string[];
  /** Agents in the sidebar folded to its name. */
  agents_folded: boolean;
  /** Notas (21/12): the notes starred, in your order; the credentials you said you changed (a kind, never a value). */
  note_favs: string[];
  notes_changed: { path: string; kind: NoteSecret["kind"] }[];
  /** The cards and pages starred in the JiraBot (21/12), in your order. */
  jira_favs: JiraFav[];
  /** The repositories pinned in GitHub (29/12). */
  github_pins: RepoPin[];
  /** The news last walked through on the island (22/12); `null`, never. */
  news_seen: string | null;
  /** The JiraBot's model (23/12): one of Claude Code's, by its id or by "haiku", "sonnet" (unless chosen), "opus". */
  jira_model: string;
  /** "Sobre você" (23/12): what Ferlo calls you and what you told it, `""` for none; `you_met`, its first conversation is over. */
  you_name: string;
  you_about: string;
  you_met: boolean;
}
/** A guide of yours (20/12), as `ferlo_core::guides::Guide`: its face's color is one of `GUIDE_COLORS`. */
export interface Guide {
  id: string;
  name: string;
  base: RequestAgent;
  color: GuideColor;
  instructions: string;
  /** Its model, by the id of its agent's menu (23/12); `""`, the one the box has picked. */
  model: string;
  /** What is sent to it goes in the plan mode: it changes nothing (23/12; Rust sees to it). */
  read_only: boolean;
}
export const GUIDE_COLORS = ["cyan", "violet", "emerald", "amber", "pink"] as const;
export type GuideColor = (typeof GUIDE_COLORS)[number];
/** `notes`: Notas' favorites, notes' paths; `jira`: the JiraBot's favorites, by their addresses (21/12). */
export type OrderScope = "side" | "guides" | "bots" | "notes" | "jira";
/** As `ferlo_core::prefs::SOUND_FAMILIES` (#259): glass, wood, or today's notes once. */
export type SoundFamily = "glass" | "wood" | "once";
export const SOUND_FAMILIES: readonly SoundFamily[] = ["glass", "wood", "once"];
/** As `ferlo_core::prefs::SOUND_SCOPES` (#259): every notice, amber and red only, or none. */
export type SoundScope = "all" | "needs" | "none";
export const SOUND_SCOPES: readonly SoundScope[] = ["all", "needs", "none"];
/** As `ferlo_core::notices::NOTICE_SWITCHES` (#260): GitHub's notices Settings can turn off. */
export type NoticeSwitch = "mention" | "comment" | "changes_requested" | "assigned" | "merged";
export const NOTICE_SWITCHES: readonly NoticeSwitch[] = ["mention", "comment", "changes_requested", "assigned", "merged"];
/** Which switch turns each of GitHub's notices off, as `NoticeKind::switch`; the rest have none. */
export const NOTICE_SWITCH: Partial<Record<GithubNotice["kind"], NoticeSwitch>> = {
  mention: "mention",
  comment: "comment",
  changes_requested: "changes_requested",
  assigned: "assigned",
  merged: "merged",
  merged_unapplied: "merged",
};
/** The open island's sections What's new can point at, as `ferlo_core::prefs::ISLAND_TABS`; "notices" is Home. */
export type IslandTab = "notices" | "agents" | "prs" | "atlantis";
/** Settings' parts: each one a place to open Settings at (`SETTINGS_PLACES`). Its cards hold them (`CARDS`, src/settings/parts.ts). */
/** Ferlo's own model when you talk to it (20/12); "none" keeps it on the Mac. Since 23/12 a Codex model too, as `codex:` and its id (`ferlo_core::talk::is_talk_model`). */
export const TALK_MODELS = ["haiku", "sonnet", "opus", "none"] as const;
export type TalkModel = (typeof TALK_MODELS)[number] | `codex:${string}`;
/** The ObsidianBot's models (20/12): Sonnet unless chosen. */
export const BOT_MODELS = ["haiku", "sonnet", "opus"] as const;
export type BotModel = (typeof BOT_MODELS)[number];
export type SettingsPage = "you" | "notices" | "island" | "look" | "general" | "skills" | "about" | "tasks" | "agents" | "ai" | "reviewer" | "github" | "cleanup" | "music" | "notes" | "suggestion";
export const ISLAND_TABS: readonly IslandTab[] = ["notices", "agents", "prs", "atlantis"];
/** What an agent has installed (#227), by name and what for: only shown. */
export interface ExtensionItem {
  name: string;
  about: string;
}
export interface ExtensionPlugin {
  name: string;
  about: string;
  /** Its skills' names. */
  skills: string[];
}
export interface AgentExtensions {
  plugins: ExtensionPlugin[];
  skills: ExtensionItem[];
  agents: ExtensionItem[];
  /** The commands that come with it (Claude Code's). */
  builtin: string[];
}
export interface ExtensionsView {
  /** `null` while Claude Code's answer has not come. */
  claude: AgentExtensions | null;
  claude_found: boolean;
  /** Its answer is on the way; `false` with no answer: it could not be read. */
  claude_pending: boolean;
  codex: AgentExtensions;
  codex_found: boolean;
  /** Your own helpers (20/12): Claude Code's `agents` folder, from each file's front matter. */
  mine: ExtensionItem[];
}
export const MASCOT_SIZES = ["small", "medium", "large"] as const;
export type MascotSize = (typeof MASCOT_SIZES)[number];
/** The mascot's width on the island and the folded island's height (#254): 18, 24 or 30 points tall. */
export const MASCOT_SIZE: Record<MascotSize, { width: number; notch: number }> = {
  small: { width: 30, notch: 30 },
  medium: { width: 40, notch: 36 },
  large: { width: 50, notch: 44 },
};
export type LookColor = "main" | "body" | "bandana";
export type OpeningSwitch = "animation" | "sound";
export const ISLAND_PREFS_EVENT = "ferlo://island-prefs";
/** The island opens on its Settings, at a part of them; `null`, where they were left. */
export const SETTINGS_AT_EVENT = "ferlo://settings-at";

/** Where the lively mascot looks (#145): sent when it changes, and once a minute while the mouse moves. */
export interface Gaze {
  /** -1 (left) to 1 (right). */
  x: number;
  /** -1 (up) to 1 (down). */
  y: number;
  near: boolean;
  /** `false` while the screen is locked: nothing may repaint (#51). */
  awake: boolean;
}
export const GAZE_EVENT = "ferlo://gaze";
export const ISLAND_SCREENS_EVENT = "ferlo://island-screens";

export interface AutostartStatus {
  enabled: boolean;
  /** `false` for a dev build or an app still on its disk image. */
  available: boolean;
}

export interface UpdateStatus {
  /** `null` until the user answers the first-run question. */
  enabled: boolean | null;
  /** The test versions too, not only the main ones. */
  testing: boolean;
  state: "unsupported" | "off" | "idle" | "checking" | "downloading" | "ready" | "error";
  /** The new version, while it downloads and once it is ready. */
  version: string | null;
  message: string | null;
  /** "When they finish" (#265): it starts by itself once the island's conversations end. */
  waiting: boolean;
}

/** The last install that failed (#265): what "Report the problem" writes in the suggestion. */
export interface UpdateFailure {
  from: string;
  to: string;
  message: string;
}

export const UPDATES_EVENT = "ferlo://updates";
/** Updating now would stop the island's conversations: the island asks first (#265). */
export const UPDATE_ASK_EVENT = "ferlo://update-ask";
/** The island opens on this tab (`island_show`, #265). */
export const ISLAND_SHOW_EVENT = "ferlo://island-show";
/** The install's refusals (`updates::STARTED`, `CARDS`, `GONE`): something of the island's started while the update screen showed, a card waits for an answer, the package went. */
export const UPDATE_STARTED = "started";
export const UPDATE_CARDS = "cards";
export const UPDATE_GONE = "gone";
export const OPENING_CLOSED_EVENT = "ferlo://opening-closed";
/** Nobody is looking (`true`: locked, idle ten minutes, asleep) or somebody is back (#157). */
export const AWAY_EVENT = "ferlo://away";
