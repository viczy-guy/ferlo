/**
 * Typed contract with the Rust core. The interfaces mirror the `Serialize`
 * shapes in `cortex-core` / `cortex-app`, and `api` is the only place the UI
 * calls into Rust — if a command or field changes, `npm run check` fails here
 * instead of the UI silently breaking.
 */

import { Channel, invoke } from "@tauri-apps/api/core";

import type { Mascot } from "./mascots";
import type { Hat } from "./mascot-hats";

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

export const RULES_EVENT = "cortex://rules";
export const HOOKS_EVENT = "cortex://hooks";
/** Whether the link with the agents is down (decision 51). */
export const LINK_EVENT = "cortex://link";

/** Pointer entered (`true`) or left (`false`) the island — macOS only. */
export const HOVER_EVENT = "cortex://hover";

/** A click in another app while a card waits — macOS only. */
export const OUTSIDE_CLICK_EVENT = "cortex://outside-click";

/** Name of the state event emitted by the Rust side. */
export const STATE_EVENT = "cortex://state";

export type IslandPosition = "top" | "left" | "right" | "bottom-left" | "bottom-right";

export interface IslandCutout {
  width: number;
  height: number;
}

export const ISLAND_CUTOUT_EVENT = "cortex://island-cutout";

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
  /** The news last walked through on the island (22/12); `null`, never. */
  news_seen: string | null;
  /** The JiraBot's model (23/12): one of Claude Code's, by its id or by "haiku", "sonnet" (unless chosen), "opus". */
  jira_model: string;
  /** "Sobre você" (23/12): what Ferlo calls you and what you told it, `""` for none; `you_met`, its first conversation is over. */
  you_name: string;
  you_about: string;
  you_met: boolean;
}
/** A guide of yours (20/12), as `cortex_core::guides::Guide`: its face's color is one of `GUIDE_COLORS`. */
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
/** As `cortex_core::prefs::SOUND_FAMILIES` (#259): glass, wood, or today's notes once. */
export type SoundFamily = "glass" | "wood" | "once";
export const SOUND_FAMILIES: readonly SoundFamily[] = ["glass", "wood", "once"];
/** As `cortex_core::prefs::SOUND_SCOPES` (#259): every notice, amber and red only, or none. */
export type SoundScope = "all" | "needs" | "none";
export const SOUND_SCOPES: readonly SoundScope[] = ["all", "needs", "none"];
/** As `cortex_core::notices::NOTICE_SWITCHES` (#260): GitHub's notices Settings can turn off. */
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
/** The open island's sections What's new can point at, as `cortex_core::prefs::ISLAND_TABS`; "notices" is Home. */
export type IslandTab = "notices" | "agents" | "prs" | "atlantis";
/** Settings' parts: each one a place to open Settings at (`SETTINGS_PLACES`). Its cards hold them (`CARDS`, src/settings/parts.ts). */
/** Ferlo's own model when you talk to it (20/12); "none" keeps it on the Mac. Since 23/12 a Codex model too, as `codex:` and its id (`cortex_core::talk::is_talk_model`). */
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
export const ISLAND_PREFS_EVENT = "cortex://island-prefs";
/** The island opens on its Settings, at a part of them; `null`, where they were left. */
export const SETTINGS_AT_EVENT = "cortex://settings-at";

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
export const GAZE_EVENT = "cortex://gaze";
export const ISLAND_SCREENS_EVENT = "cortex://island-screens";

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

export const UPDATES_EVENT = "cortex://updates";
/** Updating now would stop the island's conversations: the island asks first (#265). */
export const UPDATE_ASK_EVENT = "cortex://update-ask";
/** The island opens on this tab (`island_show`, #265). */
export const ISLAND_SHOW_EVENT = "cortex://island-show";
/** The install's refusals (`updates::STARTED`, `CARDS`, `GONE`): something of the island's started while the update screen showed, a card waits for an answer, the package went. */
export const UPDATE_STARTED = "started";
export const UPDATE_CARDS = "cards";
export const UPDATE_GONE = "gone";
export const OPENING_CLOSED_EVENT = "cortex://opening-closed";
/** Nobody is looking (`true`: locked, idle ten minutes, asleep) or somebody is back (#157). */
export const AWAY_EVENT = "cortex://away";
/** Where a reply is (#261): held, Undo open until `until_ms` (the clock's time); sending, Undo too late. */
export const REPLY_EVENT = "cortex://reply";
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
export const REQUESTS_EVENT = "cortex://requests";
/** Where each analysis of a pull request is (#305). */
export const ANALYSIS_EVENT = "analysis";
export const REQUEST_REVIEW_EVENT = "cortex://request-review";
export const REQUEST_DONE_EVENT = "cortex://request-done";
export const REQUEST_UNANSWERED_EVENT = "cortex://request-unanswered";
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
/** A task (#307), as `cortex_core::tasks` keeps it: its days "2026-12-16", its hours "14:05", its moments "2026-12-16T14:05", where you are. */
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
/** Who can review a pull request of yours (decision 64), as `cortex_core::review::Reviewers`. */
export interface Reviewers {
  suggested: { login: string; name?: string }[];
  people: { login: string; name?: string }[];
  asked: string[];
}
/** The Jira bot's conversation (#309), as `cortex_core::jira` keeps it. */
export interface JiraStep {
  did: "card" | "cards" | "comments" | "moves" | "projects" | "page" | "pages";
  /** The card's key, or the words it looked for; empty when neither. */
  what: string;
  /** `null` while it runs. */
  ok: boolean | null;
}
export interface JiraLine {
  /** An item of a list. */
  item: boolean;
  /** `url`: a page on a site of yours. */
  pieces: { text: string; strong: boolean; code: boolean; url: string | null }[];
}
export interface JiraChange {
  /** `other`: any other operation (23/12), its name in `key`, its inputs as `rows`. */
  kind: "comment" | "move" | "edit" | "create" | "other";
  /** The card, or a new one's project. */
  key: string;
  /** The site it goes to, when you have more than one. */
  site: string | null;
  /** Its name; empty when it was not read. */
  title: string;
  url: string | null;
  /** The comment, or a new card's description. */
  text: string | null;
  /** `name` empty: where the card stands. `before` `null`: not read. */
  rows: { name: string; before: string | null; after: string }[];
  /** It deletes, removes or archives: its card is red. */
  destructive: boolean;
  made: boolean | null;
}
/** A question the JiraBot took (`jira_ask`): its id, and its conversation's (its first question's id). */
export interface JiraAsked {
  id: number;
  conv: number;
}
export interface JiraItem {
  id: number;
  ask: string;
  files: Attached[];
  state: "reading" | "asking" | "changing" | "done" | "refused" | "stopped" | "failed";
  steps: JiraStep[];
  answer: JiraLine[];
  changes: JiraChange[];
  /** What it said once they were made. */
  after: JiraLine[];
  /** Its rewrites of a card's description or a page, shown beside (20/12). */
  proposals: JiraProposal[];
  /** The card or page you asked it to open beside (21/12). */
  open: string | null;
  error: string | null;
}
export const JIRA_EVENT = "cortex://jira";
/** A conversation "+" put away (21/12), as `cortex_core::jira::past::Past`. */
export interface JiraPast {
  /** Its first question's id. */
  id: number;
  ask: string;
  state: JiraItem["state"];
  at_ms: number;
  star: boolean;
}
/** The ones put away, the newest first; `star`, the one on screen's. */
export interface JiraPastView {
  star: boolean;
  past: JiraPast[];
}

/** Notes (20/12), as `cortex_core::notes`: the vault picked in Settings. */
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
/**
 * A credential Ferlo saw, with no AI, in a card, comment or page that passed
 * through the JiraBot or its panel (21/12): where and what kind, never the
 * value. Kept in memory; `done` once you said you changed it.
 */
export interface JiraAlert {
  /** Stable for one place and kind: the url and the kind. */
  id: string;
  title: string;
  url: string;
  /** A card's key (PROJ-4); none for a page. */
  key: string | null;
  page: boolean;
  /** Who wrote the comment it is in (`line` null); else the card's project or the page's space, "" when unknown. `alertWhere` (island/jira/alerts.ts) words it. */
  where: string;
  kind: NoteSecret["kind"];
  critical: boolean;
  /** Its line in the description or page, from 0; none in a comment. */
  line: number | null;
  done: boolean;
}
/** The alerts changed: the whole list. */
export const JIRA_ALERTS_EVENT = "cortex://jira-alerts";
/** A card or page starred in the JiraBot, as `cortex_core::jira::favs::Fav`: kept in the preferences. */
export interface JiraFav {
  url: string;
  /** A card's key, or a page's id. */
  key: string;
  title: string;
  page: boolean;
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
  /** Kept from before Ferlo opened: how many notes its Permitir changed, or its proposal gone. */
  before: { done: number } | "dropped" | null;
}
/** A change the ObsidianBot proposes (23/12), as `cortex_core::notes::ops::Op`: its steps, or why it cannot be done. */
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
export const OBSBOT_EVENT = "cortex://obsbot";
/** The JiraBot's rewrite, as `cortex_core::jira::doc::Proposal`: its blocks as Markdown. */
export interface JiraProposal {
  kind: "card" | "page";
  site: string;
  key: string;
  title: string | null;
  texts: string[];
}
/** A card or page beside the JiraBot (20/12), as `cortex_core::jira::doc::Doc`. */
export interface JiraDoc {
  /** "card:acme.atlassian.net:PROJ-9". */
  id: string;
  kind: "card" | "page";
  key: string;
  site: string;
  url: string;
  title: string;
  status: string | null;
  tone: "gray" | "blue" | "green" | null;
  /** A card's by Jira's name: assignee, reporter, priority, issuetype, labels; a page's: author, updated, labels. */
  fields: [string, string][];
  /** The project, or the space. */
  place: string | null;
  blocks: JiraBlock[];
  comments: { who: string; at: string; lines: JiraLine[] }[];
  /** Its text came whole and can be changed. */
  editable: boolean;
}
export interface JiraBlock {
  kind: "heading" | "paragraph" | "bullets" | "numbers" | "code" | "quote" | "panel" | "table" | "rule" | "expand" | "media" | "other";
  level: number;
  lines: JiraLine[];
  rows: string[][];
  label: string | null;
  /** In Markdown: what its field shows. */
  text: string;
  editable: boolean;
}
/** What the panel's run is doing, or did. */
export interface JiraWork {
  doc: string;
  /** It sends a change; else it reads. */
  send: boolean;
  state: JiraItem["state"];
  made: boolean | null;
  error: string | null;
}
export interface JiraDocs {
  docs: JiraDoc[];
  work: JiraWork | null;
}
export const JIRA_DOCS_EVENT = "cortex://jira-docs";
/** A folder that could go to the Trash (#310), as `cortex_core::cleanup::Folder`. */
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
/** As `cortex_core::cleanup::heavy::Heavy`. */
export interface CleanupHeavy {
  kind: "app" | "agent" | "program" | "old";
  name: string;
  bytes: number;
  count: number;
  from: string | null;
  quit: number | null;
}
/** One of Cleanup's warnings, as `cortex_core::cleanup::warn::About`. */
export type CleanupWarning = keyof CleanupView["warnings"];
/** As `cortex_core::cleanup::warn::DISK_UNDER`, in GB. */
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
export const CLEANUP_EVENT = "cortex://cleanup";

/** The protection's notes (#14), as `cortex_core::protection` keeps them; a level left out is "free". */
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
export const PROTECTION_EVENT = "cortex://protection";

export const MUSIC_EVENT = "cortex://music";
export interface MusicTrack {
  id: string;
  name: string;
  artist: string;
  album: string;
  /** 0 when Spotify did not say. */
  ms: number;
  /** Where its small cover is: `musicCovers` brings it. */
  cover: string | null;
}
/** As `cortex_core::music::Repeat`. */
export const REPEATS = ["off", "list", "one"] as const;
export type MusicRepeat = (typeof REPEATS)[number];
/** As `MusicView` in src-tauri's music.rs (#314). */
export interface MusicView {
  installed: boolean;
  running: boolean;
  /** Whether the Mac lets Ferlo ask things of Spotify. */
  access: "allowed" | "ask" | "asking" | "denied";
  /** The last thing asked of it had no answer. */
  silent: boolean;
  opening: boolean;
  /** As of `at`. */
  now: { playing: boolean; track: MusicTrack | null; position: number; at: number };
  /** `null` until it was asked. */
  volume: number | null;
  shuffle: boolean | null;
  repeat: MusicRepeat;
  cover: string | null;
  /** The song it is of, once it came or there is none. */
  cover_of: string | null;
  played: MusicTrack[];
  /** Of those, the ones a skip went over (#316). */
  skipped: string[];
  bytes: number | null;
}
export type MusicAsk =
  | { do: "play" | "pause" | "next" | "previous" }
  | { do: "seek"; ms: number }
  | { do: "volume"; level: number }
  | { do: "repeat"; mode: MusicRepeat }
  | { do: "shuffle"; on: boolean }
  /** One that played; or one of `list`, which goes on from it. */
  | { do: "track"; id: string; list?: string }
  /** On to a song `by` places ahead, `past` times the same one on the way. */
  | { do: "skip"; to: string; by: number; past: number };
export type MusicChoice = "shown" | "bars" | "window" | "closes";

export const MUSIC_SITE_EVENT = "cortex://music-site";
/** Where Spotify's site sends you back to: what you register with your app there. `back` in cortex-core's music/site.rs. */
export const MUSIC_BACK = "http://127.0.0.1:8888/callback";
/** As `List` in cortex-core's music/site.rs. */
export interface MusicList {
  uri: string;
  kind: "playlist" | "album" | "liked";
  name: string | null;
  total: number;
  read: number;
}
/**
 * As `Song` in cortex-core's music/roll.rs: asked for in its list, gone on to,
 * or asked for alone. With no `id`, a file of yours: nobody else can ask for it.
 */
export interface RollSong extends MusicTrack {
  by: "list" | "skip" | "alone";
}
/** What played, the song on (`at`) and what comes next. */
export interface MusicRoll {
  songs: RollSong[];
  at: number | null;
}
/** As `SiteView` in src-tauri's music/site.rs (#315). */
export interface MusicSite {
  /** Your app there; not a secret. */
  client: string | null;
  link: "off" | "entering" | "on";
  list: MusicList | null;
  roll: MusicRoll;
  /** You signed in before Ferlo asked to read what comes next. */
  again: boolean;
  loading: boolean;
  problem: "single" | "own" | "refused" | "busy" | "offline" | "locked" | "over" | null;
  /** What Spotify's site said of a refusal, in its words. */
  said: string | null;
}
/** The folders you chose for Cleanup (#311), each from your home ("~/code"). */
export interface CleanupFolders {
  look: string[];
  never: string[];
}
export type CleanupList = keyof CleanupFolders;
/** What the talk line is (20/12, 21/12), as `cortex_core::talk::intent` reads it; `many`, the model splits it (22/12); `follow`, it points back: the model reads it with the conversation (23/12). */
export type TalkIntent =
  | { kind: "remind" | "question" | "work" | "help" | "jira" | "clean" | "many" | "follow" }
  | { kind: "music"; play: "play" | "pause" | "next" | "previous" }
  | { kind: "notes"; organize: boolean }
  | { kind: "note"; text: string }
  /** `text` goes to the tasks; the rest is how they read it, shown before it is made. */
  | { kind: "task"; text: string; title: string; priority: Task["priority"]; day: string | null; time: string | null }
  | { kind: "pr"; number: number | null; approve: boolean };
/** A step the model chose from Ferlo's closed list (22/12), as `cortex_core::talk::Step` checked it. */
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
  /** Ferlo's own (23/12): a setting, its key and value checked by Rust (`cortex_core::talk::settings`); or its page in Settings. */
  | { do: "set"; key: string; value: string }
  | { do: "settings"; page: SettingsPage }
  /** A card, a page or a note into your favorites, or out of them. */
  | { do: "fav"; text: string; note: boolean; on: boolean }
  | { do: "agent_make"; text: string; guide: GuideDraft }
  | { do: "agent_change"; text: string; guide: GuideDraft }
  | { do: "agent_delete"; text: string }
  | { do: "chats_delete"; of: Chatty[]; days: number | null }
  | { do: "protect"; rule: SecKind; level: SecLevel };
/** Who has conversations to delete, as `cortex_core::talk::Chatty`. */
export type Chatty = "jira" | "obsidian" | "ferlo";
/** What the line said of an agent of yours, as `cortex_core::talk::Draft`; its model by its name. */
export interface GuideDraft {
  name: string | null;
  base: RequestAgent | null;
  model: string | null;
  color: GuideColor | null;
  read_only: boolean | null;
  instructions: string | null;
}
/** What goes to the model with a line, so it knows the app (23/12), as `cortex_core::talk::Told`. */
export interface TalkTold {
  settings: Record<string, string>;
  guides: string[];
  around: string[];
}
/** As `cortex_core::talk::Page`: the sections' own names. */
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
/** A turn of a conversation with Ferlo (23/12), as `cortex_core::talk::chats::Turn`: what each step did or a bot answered in `did`. */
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
export const CHATS_CLEARED_EVENT = "cortex://chats-cleared";
/** Days a conversation stays, as `cortex_core::kept::DAYS`; 0, for ever. */
export const CHATS_DAYS = [7, 30, 90, 0] as const;
/** What a click does to the tasks, as `cortex_core::tasks::Change` reads it. */
export type TaskChange =
  | { do: "add"; text: string }
  | { do: "add_at"; text: string; day: string; time: string }
  | { do: "edit" | "restore"; task: Task }
  | { do: "when"; id: string; text: string; at: string }
  | { do: "done"; id: string; done: boolean }
  | { do: "later"; id: string; minutes: number }
  | { do: "tomorrow" | "told" | "delete"; id: string };
/** Settings' choices, as `MEETING_LEADS` and `URGENT_AGAIN` in cortex-core. */
export const MEETING_LEADS = [0, 10, 30] as const;
export const URGENT_AGAIN = [5, 10, 15] as const;
/** A suggestion's kind (#250), as `cortex_core::suggestion::Kind` reads it. */
export type SuggestionKind = "idea" | "broken" | "other";

export const api = {
  updatesStatus: () => invoke<UpdateStatus>("updates_status"),
  updatesSetEnabled: (enabled: boolean) => invoke<void>("updates_set_enabled", { enabled }),
  updatesSetTesting: (on: boolean) => invoke<void>("updates_set_testing", { on }),
  /** Shows the update screen, which then installs; with the island's conversations running, the island asks first, unless `now` (#265). */
  updatesStart: (now = false) => invoke<void>("updates_start", { now }),
  /** "When they finish", or its × (#265). */
  updatesWait: (on: boolean) => invoke<void>("updates_wait", { on }),
  /** The update screen only: install; Rust restarts once the car has left (#265). Rejects with why it failed. */
  updatesInstall: () => invoke<void>("updates_install"),
  /** Settings only: the last install that failed, for "Report the problem" (#265). */
  updatesFailure: () => invoke<UpdateFailure | null>("updates_failure"),
  /** The last time Ferlo stopped by itself, until it is seen (#305). */
  crashLast: () => invoke<Crash | null>("crash_last"),
  crashSeen: () => invoke<void>("crash_seen"),
  githubStatus: () => invoke<GithubStatus>("github_status"),
  /** The people's photos as `data:` URLs, by login in lower case (#90). */
  githubPhotos: () => invoke<Record<string, string>>("github_photos"),
  /** Whether someone's pull requests tell you (#308), and whoever is new. */
  githubTell: (person: Person) => invoke<void>("github_tell", { person }),
  githubTellNew: (bots: boolean, tell: Tell) => invoke<void>("github_tell_new", { bots, tell }),
  /** People by name or login, in the repositories of the pull requests in sight. */
  githubFindPeople: (query: string) => invoke<{ login: string; name?: string }[]>("github_find_people", { query }),
  /** What a robot wrote on a pull request, read now as `login`. */
  githubRobotComments: (login: string, url: string, robot: string) => invoke<RobotComment[]>("github_robot_comments", { login, url, robot }),
  /** Approves the pull request asking `login` for its review, or asks for changes with `text` (#91): only on a click (ADR 0007). */
  githubReview: (login: string, url: string, id: string, verdict: "approve" | "request_changes", text: string) =>
    invoke<void>("github_review", { login, url, id, verdict, text }),
  /** Who can review `login`'s own pull request (decision 64): GitHub's suggestions, who is asked, who of its repository matches `query`. */
  githubReviewers: (login: string, url: string, id: string, query: string) => invoke<Reviewers>("github_reviewers", { login, url, id, query }),
  /** Asks `reviewers` to review `login`'s own pull request, as `login`: only once the island's question named them. */
  githubAskReview: (login: string, url: string, id: string, reviewers: string[], note = "") => invoke<{ note: boolean }>("github_ask_review", { login, url, id, reviewers, note }),
  /** Undo (21/12): takes back the review just asked of `reviewers`, and the note Ferlo left with it. */
  githubUnaskReview: (login: string, url: string, id: string, reviewers: string[]) => invoke<void>("github_unask_review", { login, url, id, reviewers }),
  /**
   * Replies with `text`, as `login`, beside the comment the box of notice `key` showed (`url`) (#261): only
   * on a click (ADR 0007). It resolves once sent, after its 5 s to undo; `ticket` is what undoing names it by.
   */
  githubReply: (login: string, key: string, url: string, text: string, ticket: number) =>
    invoke<void>("github_reply", { login, key, url, text, ticket }),
  /**
   * Asks Atlantis for a plan or an apply on the pull request at `url`, as `login` (#163): a comment Rust words,
   * only on a click, for the plan the island showed (`plannedAt`), all of it or one project (Atlantis's id).
   */
  githubAtlantis: (login: string, url: string, plannedAt: string, ask: "plan" | "apply", project: string | null) =>
    invoke<void>("github_atlantis", { login, url, plannedAt, ask, project }),
  /** Whether the reply was still in its 5 s to undo: then it never goes. */
  githubReplyUndo: (ticket: number) => invoke<boolean>("github_reply_undo", { ticket }),
  githubSetEnabled: (enabled: boolean) => invoke<void>("github_set_enabled", { enabled }),
  githubSetAccountShown: (login: string, shown: boolean) => invoke<void>("github_set_account_shown", { login, shown }),
  githubSignIn: () => invoke<void>("github_sign_in"),
  githubInstall: () => invoke<void>("github_install"),
  githubCancelTask: () => invoke<void>("github_cancel_task"),
  githubRefresh: () => invoke<void>("github_refresh"),
  githubSetNotice: (kind: NoticeSwitch, enabled: boolean) => invoke<void>("github_set_notice", { kind, enabled }),
  openUrl: (url: string) => invoke<void>("open_url", { url }),
  suggestionAbout: () => invoke<string>("suggestion_about"),
  /** The issue's number. */
  suggestionSend: (login: string, kind: SuggestionKind, text: string) => invoke<number>("suggestion_send", { login, kind, text }),
  /** Whether the text went in the form: one too long for the address does not. */
  suggestionBrowser: (kind: SuggestionKind, text: string) => invoke<boolean>("suggestion_browser", { kind, text }),
  suggestionOpen: (number: number) => invoke<void>("suggestion_open", { number }),
  rulesList: () => invoke<AlwaysRule[]>("rules_list"),
  ruleRemove: (rule: AlwaysRule) => invoke<void>("rule_remove", { rule }),
  rulesClear: () => invoke<void>("rules_clear"),
  islandFit: (width: number, height: number) => invoke<void>("island_fit", { width, height }),
  /** The grip let go (#221); `null` puts the size as it comes back. */
  islandSetSize: (size: [number, number] | null) => invoke<void>("island_set_size", { size }),
  /** The sidebar's line let go. */
  islandSetSide: (width: number) => invoke<void>("island_set_side", { width }),
  /** Opened by a click, the island stays open until a click outside (#173). */
  islandPin: (pinned: boolean) => invoke<void>("island_pin", { pinned }),
  islandCutout: () => invoke<IslandCutout | null>("island_cutout"),
  islandPrefs: () => invoke<IslandPrefs>("island_prefs"),
  islandSetMascot: (mascot: Mascot) => invoke<void>("island_set_mascot", { mascot }),
  /** `null`: the app's own color again (#194). */
  lookSetColor: (which: LookColor, color: string | null) => invoke<void>("look_set_color", { which, color }),
  /** What the cube wears (23/12): the pieces given; `null`, its own again. */
  lookDress: (pieces: Partial<Dress>) => invoke<void>("look_dress", { pieces }),
  lookSetOpening: (which: OpeningSwitch, enabled: boolean) => invoke<void>("look_set_opening", { which, enabled }),
  islandSetMascotSize: (size: MascotSize) => invoke<void>("island_set_mascot_size", { size }),
  /** Settings → Skills and plugins (#227). */
  /** `ask`: ask Claude Code again if it has not answered (the page shown). */
  agentsExtensions: (ask: boolean) => invoke<ExtensionsView>("agents_extensions", { ask }),
  /** Every conversation on this computer, the newest first (#262): read only when asked. */
  conversationsAll: () => invoke<ConversationListed[]>("conversations_all"),
  /** Its last `messages` messages; refused with `gone` or `failed`. */
  /** `null`: nothing more than at `since`, the last reading's `read`. */
  conversationHistory: (agent: ConversationListed["agent"], id: string, messages: number, since: number | null) =>
    invoke<ConversationHistory | null>("conversation_history", { agent, id, messages, since }),
  /** An address the open conversation's answers say, in the browser. */
  conversationLink: (agent: ConversationListed["agent"], id: string, url: string) => invoke<void>("conversation_link", { agent, id, url }),
  /** Its folder's branch and what changed there since the last commit; refused with `no-git`, `not-repo`, `own-programs` or `failed`. */
  projectLook: (agent: ConversationListed["agent"], id: string) => invoke<FolderLook>("project_look", { agent, id }),
  /** Every file of its folder, but those Git ignores; refused as `projectLook` is. */
  projectTree: (agent: ConversationListed["agent"], id: string) => invoke<{ files: string[]; more: number }>("project_tree", { agent, id }),
  /** A file of its folder: its change, or the file as it is. */
  projectFile: (agent: ConversationListed["agent"], id: string, path: string) => invoke<FolderShown>("project_file", { agent, id, path }),
  /** Its own text, to be edited; refused with `not-text`. */
  projectText: (agent: ConversationListed["agent"], id: string, path: string) => invoke<string>("project_text", { agent, id, path }),
  /** Your "Save": only while the file still says `was`. */
  projectSave: (agent: ConversationListed["agent"], id: string, path: string, was: string, text: string) => invoke<FolderSaved>("project_save", { agent, id, path, was, text }),
  /** The file in Cursor or VS Code (macOS). */
  projectOpen: (agent: ConversationListed["agent"], id: string, path: string) => invoke<void>("project_open", { agent, id, path }),
  /** What a pull request from its folder would have (25/12); refused with a code. */
  pullDraft: (agent: ConversationListed["agent"], id: string) => invoke<PullDraft>("pull_draft", { agent, id }),
  /** Its texts, written by Claude Code from the change of `files`. */
  pullWords: (agent: ConversationListed["agent"], id: string, files: string[]) => invoke<PullWords>("pull_words", { agent, id, files }),
  pullPeople: (agent: ConversationListed["agent"], id: string, query: string) => invoke<PullPeople>("pull_people", { agent, id, query }),
  /** Your click: Rust does each step and tells it (`PULL_EVENT`). */
  pullStart: (agent: ConversationListed["agent"], id: string, order: PullOrder) => invoke<void>("pull_start", { agent, id, order }),
  /** From the step it stopped at; `skip`, without the file that looks like it has a password. */
  pullAgain: (agent: ConversationListed["agent"], id: string, skip: boolean) => invoke<void>("pull_again", { agent, id, skip }),
  /** "Not a password": the system asks. */
  pullFine: (agent: ConversationListed["agent"], id: string) => invoke<boolean>("pull_fine", { agent, id }),
  pullStop: (agent: ConversationListed["agent"], id: string) => invoke<void>("pull_stop", { agent, id }),
  /** It, on GitHub. */
  pullOpen: (agent: ConversationListed["agent"], id: string) => invoke<void>("pull_open", { agent, id }),
  pullJobs: () => invoke<PullView[]>("pull_jobs"),
  /** Its folder, in the system's file manager; refused with `gone` or `no-folder`. */
  conversationFolder: (agent: ConversationListed["agent"], id: string) => invoke<void>("conversation_folder", { agent, id }),
  /** Hidden from Ferlo's list, or shown in it again (#262): their files stay as they are. */
  conversationsHide: (items: Pick<ConversationListed, "agent" | "id">[], hidden: boolean) => invoke<void>("conversations_hide", { items, hidden }),
  /** To the system's Trash, each only when stopped (#262): Rust finds them by their ids. */
  conversationsTrash: (items: Pick<ConversationListed, "agent" | "id">[]) => invoke<TrashedOne[]>("conversations_trash", { items }),
  /** What happened, and what was marked done (#305), as Ferlo's own file keeps it. */
  dayLoad: () => invoke<Day>("day_load"),
  daySave: (day: Day) => invoke<void>("day_save", { day }),
  /** `now`: the moment where you are, for Rust keeps no time zone. */
  tasksView: (now: string) => invoke<TasksView>("tasks_view", { now }),
  tasksChange: (change: TaskChange, now: string) => invoke<TasksView>("tasks_change", { change, now }),
  tasksShowFile: () => invoke<void>("tasks_show_file"),
  tasksSetLead: (minutes: number) => invoke<void>("tasks_set_lead", { minutes }),
  tasksSetAgain: (minutes: number) => invoke<void>("tasks_set_again", { minutes }),
  tasksSetQuiet: (enabled: boolean) => invoke<void>("tasks_set_quiet", { enabled }),
  cleanupView: () => invoke<CleanupView>("cleanup_view"),
  /** `again`: the folders too, however lately they were measured. */
  cleanupLook: (again: boolean) => invoke<void>("cleanup_look", { again }),
  cleanupClean: (paths: string[], docker: boolean, trash: boolean) => invoke<Cleaned>("cleanup_clean", { paths, docker, trash }),
  /** Whether it ended. */
  cleanupStop: (pid: number, name: string) => invoke<boolean>("cleanup_stop", { pid, name }),
  cleanupQuit: (pid: number, name: string) => invoke<boolean>("cleanup_quit", { pid, name }),
  /** The old servers `name` that `from` left (23/12): whether they ended. */
  cleanupEndOld: (name: string, from: string | null) => invoke<boolean>("cleanup_end_old", { name, from }),
  /** "trash", "downloads", or a folder that is listed. */
  cleanupShow: (what: string) => invoke<void>("cleanup_show", { what }),
  cleanupDownloads: () => invoke<void>("cleanup_downloads"),
  /** Puts a warning away. */
  cleanupWarned: (about: CleanupWarning) => invoke<void>("cleanup_warned", { about }),
  cleanupWarn: (about: CleanupWarning, enabled: boolean) => invoke<void>("cleanup_warn", { about, enabled }),
  cleanupWarnUnder: (gb: number) => invoke<void>("cleanup_warn_under", { gb }),
  cleanupFolders: () => invoke<CleanupFolders>("cleanup_folders"),
  /** In the system's own window; `null` when it was closed. */
  cleanupFolderPick: (list: CleanupList) => invoke<CleanupFolders | null>("cleanup_folder_pick", { list }),
  /** Out of "never", the system asks first: `null` on a no. */
  cleanupFolderDrop: (list: CleanupList, folder: string) => invoke<CleanupFolders | null>("cleanup_folder_drop", { list, folder }),
  protectionNotes: () => invoke<Protection>("protection_notes"),
  /** Less protection for anyone, the system asks first: `null` on a no, and nothing changed. */
  /** Written on your click; `loosened`: it holds an agent back less than before (the page offers Desfazer). */
  protectionSave: (notes: Protection) => invoke<{ notes: Protection; loosened: boolean }>("protection_save", { notes }),
  protectionRecommend: (accept: boolean) => invoke<Protection>("protection_recommend", { accept }),
  protectionBlocked: () => invoke<SecBlocked[]>("protection_blocked"),
  /** A folder or a file picked in the system's window, said from the home (`~/.kube/`); `null` when closed. */
  protectionPick: (folder: boolean) => invoke<string | null>("protection_pick", { folder }),
  /** The system asks first: `false` on a no. */
  protectionRelease: (atMs: number, session: string) => invoke<boolean>("protection_release", { atMs, session }),
  musicView: () => invoke<MusicView>("music_view"),
  /** Its section opened: how everything is, and its memory. */
  musicLook: () => invoke<void>("music_look"),
  musicDo: (ask: MusicAsk) => invoke<void>("music_do", { ask }),
  /** "allow": the Mac asks you, or its settings open when you said no before. */
  musicApp: (what: "open" | "quit" | "allow" | "list" | "site") => invoke<void>("music_app", { what }),
  musicSet: (what: MusicChoice, on: boolean) => invoke<void>("music_set", { what, on }),
  musicSite: () => invoke<MusicSite>("music_site"),
  /** Your browser opens on Spotify's page; it ends once you answered there, or gave up. */
  musicEnter: (client: string) => invoke<void>("music_enter", { client }),
  musicLeave: () => invoke<void>("music_leave"),
  /** The list that plays, read again if it changed; or `more` of it. */
  musicList: (more: boolean) => invoke<void>("music_list", { more }),
  /** The small covers at these addresses, 24 at most, in their order. */
  musicCovers: (urls: string[]) => invoke<Array<string | null>>("music_covers", { urls }),
  jiraView: () => invoke<JiraItem[]>("jira_view"),
  /** `today`: where you are, as YYYY-MM-DD. `insteadOf`: the question you rewrote. */
  jiraAsk: (text: string, model: string, today: string, insteadOf: number | null, on: number | null = null, files: Attached[] = []) => invoke<JiraAsked>("jira_ask", { text, model, today, insteadOf, on, files }),
  /** `texts`: the comments you changed, one per change. */
  jiraAnswer: (id: number, allow: boolean, texts: (string | null)[]) => invoke<void>("jira_answer", { id, allow, texts }),
  jiraStop: (id: number) => invoke<void>("jira_stop", { id }),
  /** A new conversation: the one on screen is put away. */
  jiraClear: () => invoke<void>("jira_clear"),
  /** The conversations put away, the newest first. */
  jiraPast: () => invoke<JiraPastView>("jira_past"),
  jiraStar: (id: number, on: boolean) => invoke<void>("jira_star", { id, on }),
  /** Out of the file too; back with `jiraUndelete`. */
  jiraDelete: (id: number) => invoke<void>("jira_delete", { id }),
  jiraUndelete: () => invoke<void>("jira_undelete"),
  /** One put away back on screen. */
  jiraReopen: (id: number) => invoke<void>("jira_reopen", { id }),
  jiraOpen: (url: string) => invoke<void>("jira_open", { url }),
  /** What Ferlo saw so far (21/12); `jiraAlertDone` marks one changed, or back (`done` false). */
  jiraAlerts: () => invoke<JiraAlert[]>("jira_alerts"),
  jiraAlertDone: (id: string, done: boolean) => invoke<void>("jira_alert_done", { id, done }),
  /** Star a card or page, or not: "full" when there is no room for one more. */
  jiraFav: (fav: JiraFav, on: boolean) => invoke<void>("jira_fav", { fav, on }),
  /** Reads a card or page of yours beside it: its id; fails for any other link. */
  jiraDocOpen: (url: string) => invoke<string>("jira_doc_open", { url }),
  /** What the edit would change, to show before Permitir; its ticket goes once. `preview`: no ticket. */
  jiraDocChange: (id: string, title: string, texts: string[], preview: boolean, bot: boolean) => invoke<{ ticket: string; title: string | null; diff: DiffLine[]; blocks: JiraBlock[] }>("jira_doc_change", { id, title, texts, preview, bot }),
  jiraDocSend: (ticket: string) => invoke<void>("jira_doc_send", { ticket }),
  /** Its page opened (22/12): Claude Code started ahead with `model` for the next question. */
  jiraWarm: (model: string) => invoke<void>("jira_warm", { model }),
  islandScreens: () => invoke<IslandScreen[]>("island_screens"),
  islandSetPosition: (position: IslandPosition) => invoke<void>("island_set_position", { position }),
  islandCenter: () => invoke<void>("island_center"),
  /** A drag along the edge (#184), in points from where it started; Rust moves the window. */
  islandDrag: (phase: "start" | "move" | "end", dx: number, dy: number) => invoke<void>("island_drag", { phase, dx, dy }),
  islandSetScreen: (screen: string | null) => invoke<void>("island_set_screen", { screen }),
  islandSetSound: (enabled: boolean) => invoke<void>("island_set_sound", { enabled }),
  islandSetJoinNotices: (enabled: boolean) => invoke<void>("island_set_join_notices", { enabled }),
  islandSetSoundFamily: (family: SoundFamily) => invoke<void>("island_set_sound_family", { family }),
  islandSetSoundVolume: (volume: number) => invoke<void>("island_set_sound_volume", { volume }),
  islandSetSoundFor: (scope: SoundScope) => invoke<void>("island_set_sound_for", { scope }),
  islandSetQuietHours: (enabled: boolean) => invoke<void>("island_set_quiet_hours", { enabled }),
  islandSetLively: (enabled: boolean) => invoke<void>("island_set_lively", { enabled }),
  islandSetTalks: (enabled: boolean) => invoke<void>("island_set_talks", { enabled }),
  islandSetNewsSeen: (id: string) => invoke<void>("island_set_news_seen", { id }),
  aiSetTalkModel: (model: TalkModel) => invoke<void>("ai_set_talk_model", { model }),
  aiSetBotModel: (model: BotModel) => invoke<void>("ai_set_bot_model", { model }),
  aiSetJiraModel: (model: string) => invoke<void>("ai_set_jira_model", { model }),
  /** "Sobre você" (23/12): `null` leaves that part as it is, `""` clears it; refused when it holds a password or a key. */
  youSet: (name: string | null, about: string | null) => invoke<void>("you_set", { name, about }),
  chatsSetDays: (days: number) => invoke<void>("chats_set_days", { days }),
  chatsClear: () => invoke<void>("chats_clear"),
  aiSetGuideModel: (agent: RequestAgent, model: string | null) => invoke<void>("ai_set_guide_model", { agent, model }),
  islandSetSmall: (enabled: boolean) => invoke<void>("island_set_small", { enabled }),
  islandGazeOrigin: (x: number, y: number) => invoke<void>("island_gaze_origin", { x, y }),
  /** The cursor in points from the island window's corner; `null` when it cannot be read. */
  islandPointer: () => invoke<[number, number] | null>("island_pointer"),
  autostartStatus: () => invoke<AutostartStatus>("autostart_status"),
  autostartSet: (enabled: boolean) => invoke<AutostartStatus>("autostart_set", { enabled }),
  /** `landed`: the opening's own way out ran (the assembly shrank, the arrival's car drove off), and the island lands (#192, #265). */
  splashDone: (landed = false) => invoke<void>("splash_done", { landed }),
  /** The opening drew and waits for a click (#192). */
  splashWaits: () => invoke<void>("splash_waits"),
  /** What's new (#180): the screen grows and stays until its buttons; the island appears. */
  splashNews: (height: number) => invoke<void>("splash_news", { height }),
  /** Settings → About → What's new (#180). */
  newsOpen: () => invoke<void>("news_open"),
  /** The launch's opening screen is still up: the island waits (#152); `first`, a new install's first launch (#264). */
  openingShown: () => invoke<{ shown: boolean; first: boolean }>("opening_shown"),
  languageSet: (language: "en" | "pt" | null) => invoke<void>("language_set", { language }),
  awayNow: () => invoke<boolean>("away_now"),
  /** The splash only: the island opens on its Settings, at a part of them. */
  openSettings: (at: "problem" | SettingsPage) => invoke<void>("open_settings", { at }),
  /** The splash only: the island opens on a tab, as a click would (What's new's "See where it is", #265). */
  islandShow: (tab: IslandTab) => invoke<void>("island_show", { tab }),
  /** The system asks first (#311): it is back here on a no. */
  quit: () => invoke<void>("quit"),
  snapshot: () => invoke<Snapshot>("snapshot"),
  /** `true` once answered and, for Always, its rule written down (#256). */
  respond: (requestId: string, decision: UiDecision) =>
    invoke<boolean>("respond", { requestId, decision }),
  answer: (requestId: string, answers: Answers) =>
    invoke<void>("answer", { requestId, answers }),
  hooksStatus: () => invoke<HooksStatus>("hooks_status"),
  linkState: () => invoke<boolean>("link_state"),
  linkTry: () => invoke<void>("link_try"),
  hooksPreview: () => invoke<HooksPreview>("hooks_preview"),
  hooksUninstallPreview: () => invoke<HooksPreview>("hooks_uninstall_preview"),
  /** The system asks first (#311): `null` on a no. */
  hooksUninstall: (token: string) =>
    invoke<HooksInstalled | null>("hooks_uninstall", { token }),
  hooksInstall: (token: string) => invoke<HooksInstalled>("hooks_install", { token }),
  requestsView: () => invoke<RequestsView>("requests_view"),
  /** What a request writes at this moment; `null` when it is not running, or between two steps. */
  requestsWriting: (id: string) => invoke<WritingNow | null>("requests_writing", { id }),
  /** Answers the request's id (`typed`, what of the prompt you wrote yourself); refused with a code: `untrusted:<folder>`, `missing-agent`, `busy`, `chat-busy`, `closing`, `invalid`. */
  requestsStart: (start: { agent: RequestAgent; model: string; mode: RequestMode; effort: string; ultracode: boolean; folder: string; prompt: string; typed: string; resume: string | null; files?: Attached[] }) =>
    invoke<string>("requests_start", start),
  requestsTrust: (folder: string) => invoke<string>("requests_trust", { folder }),
  requestsStop: (id: string) => invoke<boolean>("requests_stop", { id }),
  requestsPickFolder: () => invoke<string | null>("requests_pick_folder"),
  /** Everything but its switch, which is `requestsReviewerOn`. */
  requestsSetReviewer: (reviewer: Reviewer) => invoke<Reviewer>("requests_set_reviewer", { reviewer }),
  requestsReviewerOn: (on: boolean) => invoke<Reviewer>("requests_reviewer_on", { on }),
  requestsDismissReview: (id: string) => invoke<boolean>("requests_dismiss_review", { id }),
  /** A file for a message (23/12): its bytes are the body; refused with `kind`, `too-big`. `agent`: Claude Code's or Codex's chat. */
  attachAdd: (bytes: Uint8Array, name: string, agent: boolean) =>
    invoke<Attached>("attach_add", bytes, { headers: { "x-name": encodeURIComponent(name), ...(agent ? { "x-agent": "1" } : {}) } }),
  /** "+": the system's picker, `room` files at most; `paths`, what an agent opens itself. */
  attachPick: (agent: boolean, room: number) => invoke<{ added: Attached[]; paths: string[]; error: string | null }>("attach_pick", { agent, room }),
  attachImage: (id: string) => invoke<string>("attach_image", { id }),
  attachRemove: (id: string) => invoke<void>("attach_remove", { id }),
  /** Its "@": the files of a trusted folder that fit `query`, as paths from it. */
  requestsFiles: (folder: string, query: string) => invoke<string[]>("requests_files", { folder, query }),
  /** "Review now": refused with `nothing` once Ferlo no longer holds its changes. */
  requestsReviewNow: (id: string) => invoke<void>("requests_review_now", { id }),
  /** A conversation begun in another app, opened there (macOS); refused with `no-app`, `unsupported`, `gone`. */
  conversationOpenIn: (agent: ConversationListed["agent"], id: string, open: "editor" | "claude") => invoke<void>("conversation_open_in", { agent, id, with: open }),
  islandSetOrder: (scope: OrderScope, order: string[]) => invoke<void>("island_set_order", { scope, order }),
  islandSetAgentsFolded: (folded: boolean) => invoke<void>("island_set_agents_folded", { folded }),
  guidesList: () => invoke<Guide[]>("guides_list"),
  /** Answers the list as kept. */
  guidesSave: (guide: Guide) => invoke<Guide[]>("guides_save", { guide }),
  guidesRemove: (id: string) => invoke<Guide[]>("guides_remove", { id }),
  analysisView: () => invoke<AnalysisView[]>("analysis_view"),
  /** Only for one that failed: a commit is read once. */
  analysisAgain: (url: string) => invoke<void>("analysis_again", { url }),
  analysisTurn: (on: boolean) => invoke<Reviewer>("analysis_turn", { on }),
  /** "Explain" under a plan (#162), the run the card shows: refused with a code (`gone`, `busy`, `missing-agent`, `timeout`, `closing`) or the CLI's words. */
  explainPlan: (url: string, plannedAt: string) => invoke<Explanation>("explain_plan", { url, plannedAt }),
  /** `now` as "2026-12-21T15:30": a task's day is read from it. */
  /** `follows`: the conversation has earlier turns (23/12). */
  talkRead: (text: string, now: string, follows: boolean) => invoke<TalkIntent>("talk_read", { text, now, follows }),
  /** The fast model, no tools (20/12); rejects with why it failed. `now` as for `talkRead`; `before`, the conversation so far, and `told`, the app as it is now (23/12). */
  talkAnswer: (question: string, now: string, before: TalkTurn[], files: Attached[], told: TalkTold) => invoke<TalkSaid>("talk_answer", { question, now, before, files, told }),
  /** Ferlo's conversations (23/12), the newest first. */
  talkChats: () => invoke<TalkListed[]>("talk_chats"),
  talkChat: (id: number) => invoke<TalkChat | null>("talk_chat", { id }),
  /** Kept in place of the one with its id; also its Undo after `talkChatDelete`. */
  talkChatSave: (chat: TalkChat) => invoke<TalkListed[]>("talk_chat_save", { chat }),
  talkChatStar: (id: number, on: boolean) => invoke<TalkListed[]>("talk_chat_star", { id, on }),
  talkChatDelete: (id: number) => invoke<TalkChat | null>("talk_chat_delete", { id }),
  /** The terminal (#86, ADR 0006, 13): your shell starts, in the folder of conversation `at` if any, or the agent going on with `resume` (#262; refused with `gone`, `no-folder` or `no-agent`); what it prints comes as bytes, its end as `{ exit }`. */
  terminalOpen: (cols: number, rows: number, onOutput: (message: TerminalOutput) => void, resume: TerminalResume | null, at: TerminalResume | null) => {
    const output = new Channel<TerminalOutput>();
    output.onmessage = onOutput;
    return invoke<number>("terminal_open", { cols, rows, output, resume, at });
  },
  /** Refused with `not-open`, `full` (the shell is not reading) or `invalid`. */
  terminalWrite: (id: number, data: string) => invoke<void>("terminal_write", { id, data }),
  /** `bytes` more of what the shell printed are on screen: it waits when too many are not. */
  terminalDrawn: (id: number, bytes: number) => invoke<void>("terminal_drawn", { id, bytes }),
  terminalResize: (id: number, cols: number, rows: number) => invoke<void>("terminal_resize", { id, cols, rows }),
  terminalClose: (id: number) => invoke<boolean>("terminal_close", { id }),
  /** The island (re)started: a terminal it no longer shows ends. */
  terminalReset: () => invoke<void>("terminal_reset"),
  /** The box or terminal is open: the island may take the keyboard (ADR 0006). */
  islandKeys: (on: boolean) => invoke<void>("island_keys", { on }),
  /** Notes (20/12): refused with a code (`no-vault`, `invalid`, `changed`, `too-big`, `taken`, `secret`) or the system's words. */
  notesView: () => invoke<VaultView>("notes_view"),
  notesRead: (path: string) => invoke<NoteView>("notes_read", { path }),
  /** A picture a note shows, inside the vault, as a `data:` URL (21/12). */
  notesImage: (path: string) => invoke<string>("notes_image", { path }),
  notesRender: (text: string) => invoke<NoteDoc>("notes_render", { text }),
  /** ↵ in a list: the text and its caret, both in UTF-16 units as a field counts. */
  notesEnter: (text: string, caret: number) => invoke<{ text: string; caret: number }>("notes_enter", { text, caret }),
  notesSave: (path: string, text: string, stamp: string) => invoke<NoteView>("notes_save", { path, text, stamp }),
  notesCheck: (path: string, line: number, stamp: string) => invoke<NoteView>("notes_check", { path, line, stamp }),
  notesSearch: (query: string) => invoke<NoteHit[]>("notes_search", { query }),
  /** `now` as "2026-12-20T15:30". */
  notesQuick: (text: string, now: string) => invoke<NoteView>("notes_quick", { text, now }),
  /** In Obsidian; with `url`, a web address written in that note. */
  notesOpen: (path: string, url: string | null = null) => invoke<void>("notes_open", { path, url }),
  /** Once confirmed: to the system's Trash, each still empty on disk; the others are `kept`. */
  notesTrashEmpty: (paths: string[]) => invoke<{ moved: string[]; kept: string[] }>("notes_trash_empty", { paths }),
  /** "Já troquei" on a note's credential of `kind`, or back to the list. */
  notesSecretChanged: (path: string, kind: NoteSecret["kind"], changed: boolean) => invoke<void>("notes_secret_changed", { path, kind, changed }),
  notesPickVault: () => invoke<string | null>("notes_pick_vault"),
  notesForgetVault: () => invoke<void>("notes_forget_vault"),
  notesSetObsidian: (on: boolean) => invoke<void>("notes_set_obsidian", { on }),
  notesSetBot: (on: boolean) => invoke<void>("notes_set_bot", { on }),
  /** The folders hidden in the vault; refused with `hidden` when their list cannot be read. */
  notesHidden: () => invoke<string[]>("notes_hidden"),
  /** One more, picked in the system's own window; `null`: closed. */
  notesHideFolder: () => invoke<string[] | null>("notes_hide_folder"),
  /** Shown again once the system asked; `null`: you said no. */
  notesShowFolder: (folder: string) => invoke<string[] | null>("notes_show_folder", { folder }),
  obsbotView: () => invoke<BotItem[]>("obsbot_view"),
  /** `note`: the one asked about; `conv`: the conversation it goes on (none: a new one), the one it went in. Refused with `busy`, `invalid`, `secret`, `hidden`, `off`, `no-vault` or `missing-agent`. */
  obsbotAsk: (text: string, note: string | null, model: string, conv: number | null, files: Attached[] = []) => invoke<number>("obsbot_ask", { text, note, model, conv, files }),
  /** "Apagar esta conversa". */
  /** Out of the file too; back with `obsbotUndelete`. */
  obsbotClear: (conv: number) => invoke<void>("obsbot_clear", { conv }),
  obsbotUndelete: () => invoke<void>("obsbot_undelete"),
  obsbotStar: (conv: number, on: boolean) => invoke<void>("obsbot_star", { conv, on }),
  /** Tags proposed for the notes without one, the way picked (21/12); refused like `obsbotAsk`. `""`: "Outro jeito", it asks how again (22/12). */
  obsbotOrganize: (id: number, way: OrganizeWay | "suggest" | "", model: string) => invoke<void>("obsbot_organize", { id, way, model }),
  /** Permitir: the tags it proposed written, or the notes moved, for `paths`; its changes (23/12), by their places in the list. */
  obsbotAllow: (id: number, paths: string[]) => invoke<void>("obsbot_allow", { id, paths }),
};

export type Checks = "passing" | "failing" | "pending" | "none";
export type Review = "approved" | "changes_requested" | "required" | "none";
/** What a plan does to a resource, the most dangerous first (#161). */
export type PlanOp = "destroy" | "replace" | "change" | "add";
export interface PlanGroup {
  /** The project, when the plan has several with changes: "production · data/rds". */
  project: string | null;
  op: PlanOp;
  /** The resource type: "aws_instance". */
  kind: string;
  count: number;
  /** The first resource's address, shown when it is alone. */
  address: string;
}
/** A project of the run shown (#173): the plan's, or the apply's once it applies. */
export interface AtlantisRun {
  name: string;
  /** The folders after the region: "data/rds", else the name. */
  label: string;
  env: string | null;
  state: "running" | "failed" | "queued" | "done" | "skipped";
  /** Its plan's counts, once planned. */
  add: number;
  change: number;
  destroy: number;
  /** Its log on the Atlantis server, live while it runs. */
  url: string | null;
}
/** What runs now in a plan or an apply (#173). */
export interface AtlantisLive {
  /** Atlantis prepares (its pre-workflow hooks), before the first project. */
  preparing: boolean;
  project: string | null;
  /** Since when, as GitHub writes it (ISO 8601). */
  since: string;
  url: string | null;
}
/** A changed file of a conversation's folder (`cortex_core::project`). */
export interface FolderFile {
  path: string;
  state: "new" | "edited" | "gone";
  /** `git add`: not yet, before its last change, or done. */
  staged: "no" | "part" | "yes";
  added: number | null;
  removed: number | null;
  /** What adds it, to be typed in your terminal. */
  add: string | null;
}
export interface FolderLook {
  branch: string | null;
  files: FolderFile[];
  more: number;
}
export interface FolderShown {
  hunks: HistoryHunk[];
  more: number;
  /** The lines are its change since the last commit, not the file as it is. */
  changed: boolean;
  binary: boolean;
  editable: boolean;
}
/** A pull request on its way went on (25/12): a `PullView`. */
export const PULL_EVENT = "cortex://pull";
export interface PullMade {
  number: number;
  url: string;
  title: string;
  draft: boolean;
}
export interface PullView {
  agent: "claude" | "codex";
  id: string;
  /** Asked by a message in the conversation. */
  chat: boolean;
  at_ms: number;
  repo: string;
  base: string;
  to: string;
  title: string;
  draft: boolean;
  /** It was there before: more was sent to it. */
  update: boolean;
  files: string[];
  added: number;
  removed: number;
  /** Changed in the folder, and not in it. */
  left: string[];
  steps: { what: "words" | "check" | "branch" | "add" | "commit" | "push" | "pull" | "ask"; mark: "wait" | "now" | "done" | "failed" }[];
  failed: { code: string; said: string } | null;
  /** The line that looks like a password: where, never what it says. */
  leak: { file: string; line: number; /** Not in the conversation's folder. */ outside: boolean } | null;
  pull: PullMade | null;
  login: string;
  reviewers: string[];
  /** Named in your message and not found. */
  lost: string[];
  going: boolean;
  done: boolean;
}
export interface PullDraft {
  repo: string;
  login: string;
  base: string;
  branch: string;
  /** On the main one: a new one is needed. */
  main: boolean;
  open: PullMade | null;
  /** Commits GitHub does not have yet. */
  ahead: number;
  files: { path: string; state: FolderFile["state"]; added: number | null; removed: number | null; own: boolean; yours: boolean }[];
  more: number;
}
export interface PullWords {
  commit: string;
  title: string;
  body: string;
  branch: string;
}
export interface PullPeople {
  /** Who approved yours last, the most often first. */
  before: { login: string; name?: string }[];
  people: { login: string; name?: string }[];
}
export interface PullOrder {
  files: string[];
  branch: string | null;
  commit: string;
  title: string;
  body: string;
  draft: boolean;
  reviewers: string[];
}
export type FolderSaved = { kind: "done" } | { kind: "changed"; now: string; hunks: HistoryHunk[]; more: number };
/** A conversation the terminal goes on with (#262), or whose folder it opens in: Rust finds its folder. */
export interface TerminalResume {
  agent: ConversationListed["agent"];
  id: string;
}

/** What the terminal sends: what the shell printed (bytes; a large piece may come as a list of numbers), or that it ended. */
export type TerminalOutput = ArrayBuffer | number[] | { exit: number };
/** Claude Code's three answers about a plan (#162), from `cortex_core::explain`. */
export interface Explanation {
  changes: string;
  risks: string;
  undo: string;
}
/** A pull request's latest Atlantis run (#161), from `cortex_core::atlantis`. */
export interface Plan {
  stage: "planning" | "planned" | "plan_failed" | "locked" | "applying" | "applied" | "apply_failed";
  add: number;
  change: number;
  replace: number;
  destroy: number;
  /** Projects planned so far, and those of them without changes. */
  projects: number;
  unchanged: number;
  env: string | null;
  production: boolean;
  /** Resource types whose data a destroy or a replace loses. */
  data: string[];
  /** What deserves care, the most serious first. */
  alerts: ("data" | "production" | "drift" | "partial" | "no_detail")[];
  groups: PlanGroup[];
  /** The list shows part of the plan, or none of it. */
  partial: boolean;
  error: string | null;
  locked_by: number | null;
  comment_url: string | null;
  /** When its plan ran, as GitHub writes it: an explanation is kept by it. */
  planned_at: string;
  /** Every account its projects are in (the folder before the region), production first (#173). */
  envs: { name: string; production: boolean }[];
  /** While a plan or an apply runs: what runs now. */
  live: AtlantisLive | null;
  /** The projects of the run shown: running, failed, queued, done, skipped. */
  runs: AtlantisRun[];
  /** Projects left out of `runs` for size. */
  runs_hidden: number;
  /** Of the run shown, the projects done and those it runs, counted before `runs` is cut. */
  runs_done: number;
  runs_total: number;
  /** Once applied: what its applies did, by Terraform's own lines; null until every project's was read (#248). */
  applied: { add: number; change: number; destroy: number } | null;
  /** With several projects changing, each one, to apply alone (#163). */
  targets: PlanTarget[];
  /** An apply Atlantis refused to run: its plan stands, to apply once that is met (#163). */
  refused: "approval" | "mergeable" | "diverged" | "policies" | "locked" | "other" | null;
  /** What Atlantis may be asked now, as Rust allows it (#163): Apply… only on a plan its own account wrote. */
  can_plan: boolean;
  can_apply: boolean;
  /** When this run's stage began, as GitHub writes it: a new run, another time. */
  at: string;
}
/** One project of a plan that changes several (#163): the Resumo's heading for it, Atlantis's id, the comment that applies it alone. */
export interface PlanTarget {
  label: string;
  id: string;
  command: string;
  add: number;
  change: number;
  destroy: number;
  env: string | null;
  production: boolean;
  /** Applied since the plan, alone. */
  applied: boolean;
}
export interface PullRequest {
  repo: string;
  number: number;
  title: string;
  url: string;
  draft: boolean;
  author: string | null;
  checks: Checks;
  review: Review;
  plan: Plan | null;
  /** On a review request: when the user's review was asked for (ISO 8601), when GitHub tells (#179). */
  requested_at?: string;
  /** And who asked for it. */
  requested_by?: string;
  /** On a review request or one of yours: GitHub's own id for it, which a review from the island names (#91). */
  node_id?: string;
  /** Its size (#255): lines added and removed, and files changed. */
  additions: number;
  deletions: number;
  files: number;
  /** Its checks by name, each once, the failing first; left out without any. */
  check_runs?: { name: string; state: Checks }[];
  /** Who approved it, and when the last of them did (ISO 8601). */
  approved_by?: string[];
  approved_at?: string;
  /** One merged: when (ISO 8601). */
  merged_at?: string;
  /** One you approved, merged (#260): the branch it went into. */
  base?: string;
  /** Who opened it (#308): their name, and whether GitHub says it is a robot. */
  author_name?: string;
  author_bot?: boolean;
  /** When it last changed on GitHub (ISO 8601). */
  updated_at: string;
  /** Whether it tells you, by what you chose of its author (#308). */
  tell: Tell;
  /** The robots at work on it, and the ones that wrote (#308). */
  robots?: Robot[];
}
/** Whether someone's pull requests tell you, only stand in PRs, or hide (#308). */
export type Tell = "notify" | "list" | "hide";
export interface Person {
  login: string;
  name?: string;
  bot: boolean;
  tell: Tell;
}
/** Who may tell you (#308): whoever is not chosen yet follows the choice for new ones. */
export interface People {
  new_people: Tell;
  new_bots: Tell;
  chosen: Person[];
}
/** A robot on a pull request (#308): an app whose checks run on it, or that only wrote. */
export interface Robot {
  /** Its login. */
  id: string;
  name: string;
  state: "running" | "failed" | "open" | "done" | "said";
  /** Its checks that ended, of how many. */
  done: number;
  total: number;
  /** When the first one still running started (ISO 8601). */
  since?: string;
  /** By name, the failing first, the first ones only. */
  runs?: { name: string; state: Checks }[];
  /** Its comments on the code: open, and resolved; when it last wrote (ISO 8601). */
  open: number;
  resolved: number;
  said_at?: string;
}
/** A robot's comment, as plain text (#308). */
export interface RobotComment {
  title?: string;
  severity?: "high" | "medium" | "low";
  text: string;
  file?: string;
  line?: number;
  /** The code up to the line it is about, which is the last. */
  code?: string[];
  url: string;
  at?: string;
  resolved: boolean;
}
/** Something on GitHub worth a notice (#131), most urgent first. */
export interface GithubNotice {
  /** The same while the notice stands; a new failure or plan gets a new one. */
  key: string;
  kind:
    | "review"
    | "approved"
    | "failed"
    | "plan_ready"
    | "plan_destroys"
    | "plan_failed"
    | "applied"
    | "apply_failed"
    | "action"
    | "mention"
    | "comment"
    | "assigned"
    | "changes_requested"
    | "merged"
    | "merged_unapplied"
    | "opened";
  /** Where it happened: "cortex #128 · checks". */
  detail: string;
  url: string;
  /** The pull request's number and short title (0 and "" for a failed action); "approved" names them in its phrase. */
  number: number;
  title: string;
  /** The Atlantis run it tells about; on a review request, its plan when that destroys nothing. */
  plan?: Plan;
  /** Who did it, when GitHub tells (#260): who mentioned or commented, asks for changes, merged. */
  by?: string;
  /** Their words, on one line, cut. */
  quote?: string;
  /** When it happened (ISO 8601). */
  at?: string;
  /** A comment on a line of code: the file and the line. */
  file?: string;
  line?: number;
  /** A comment's or a mention's words: where a reply from its box goes (#261); where exactly, only Rust knows. */
  reply?: { on: "line" | "pull" | "issue" };
}
/** A pull request in the island's Atlantis tab (#173). */
export interface Watched {
  pull: PullRequest;
  /** The user's own; else it asks for their review. */
  own: boolean;
  merged: boolean;
  /** 0 while its run goes, 1 locked, 2 moved in the last hour; `at`, when it moved (ISO 8601). */
  order: number;
  at: string;
}
export interface GithubSummary {
  login: string;
  mine: PullRequest[];
  mine_total: number;
  review_requests: PullRequest[];
  review_requests_total: number;
  fetched_at_ms: number;
  /** Others' pull requests the user approved, lately merged (#260). */
  approved_merged: PullRequest[];
  /** The ones that ask for your review, of whoever you hid (#308). */
  hidden?: PullRequest[];
  notices: GithubNotice[];
  /** The notices your choices keep quiet (#308): told again, they are no news. */
  hushed?: string[];
  /** Runs going first, then locked plans, then what moved in the last hour (#173). */
  atlantis: Watched[];
  /** The notices turned off when it was read (#260). */
  off?: NoticeSwitch[];
}
export interface AccountStatus {
  login: string;
  active: boolean;
  shown: boolean;
  state: "ok" | "error" | "signed_out" | "hidden";
  message: string | null;
  summary: GithubSummary | null;
  /** On the first answer after launch only: the notices that came while Cortex was closed (#157). */
  new_since_last_run?: string[];
}
export type GithubTask =
  | { kind: "idle" }
  | { kind: "installing" }
  | { kind: "signing_in"; code: string | null }
  | { kind: "failed"; message: string };
export interface GithubStatus {
  enabled: boolean;
  state: "off" | "checking" | "ok" | "no_gh" | "signed_out" | "error";
  message: string | null;
  accounts: AccountStatus[];
  installer: "brew" | "winget" | null;
  task: GithubTask;
  /** The notices turned off in Settings (#260). */
  notices_off: NoticeSwitch[];
  /** Who may tell you (#308). */
  people: People;
}
export const GITHUB_DEVICE_URL = "https://github.com/login/device";
export const GITHUB_CLI_URL = "https://cli.github.com/";
/** Must match `release_notes_url` in cortex-core: `open_url` accepts only that page. */
export const releaseNotesUrl = (version: string): string => `https://github.com/viczy-guy/ferlo/releases/tag/v${version}`;
export const GITHUB_EVENT = "cortex://github";
/** Every photo, whenever one arrives (#90). */
export const GITHUB_PHOTOS_EVENT = "cortex://github-photos";
/** A status as drawn: `fetched_at_ms` changes on every check (5 s) but is never shown. */
export const githubShown = (status: GithubStatus | null): string =>
  JSON.stringify(status, (key, value: unknown) => (key === "fetched_at_ms" ? undefined : value));
