/**
 * Typed contract with the Rust core. The interfaces mirror the `Serialize`
 * shapes in `ferlo-core` / `cortex-app`, and `api` is the only place the UI
 * calls into Rust — if a command or field changes, `npm run check` fails here
 * instead of the UI silently breaking.
 */

import { Channel, invoke } from "@tauri-apps/api/core";

import type { Mascot } from "./mascots";
import type { AlwaysRule, Answers, ConversationHistory, ConversationListed, Crash, DiffLine, HooksInstalled, HooksPreview, HooksStatus, Snapshot, TrashedOne, UiDecision, WritingNow } from "./ipc/sessions";
import type { AutostartStatus, BotModel, Dress, ExtensionsView, Guide, IslandCutout, IslandPosition, IslandPrefs, IslandScreen, IslandTab, LookColor, MascotSize, NoticeSwitch, OpeningSwitch, OrderScope, SettingsPage, SoundFamily, SoundScope, TalkModel, UpdateFailure, UpdateStatus } from "./ipc/island";
import type { AnalysisView, RequestAgent, RequestMode, RequestsView, Reviewer } from "./ipc/requests";
import type { Day, Reviewers, TaskChange, TasksView } from "./ipc/tasks";
import type { JiraAlert, JiraAsked, JiraBlock, JiraFav, JiraItem, JiraPastView } from "./ipc/jira";
import type { BotItem, NoteDoc, NoteHit, NoteSecret, NoteView, OrganizeWay, VaultView } from "./ipc/notes";
import type { Cleaned, CleanupFolders, CleanupList, CleanupView, CleanupWarning } from "./ipc/cleanup";
import type { Protection, SecBlocked } from "./ipc/protection";
import type { MusicAsk, MusicChoice, MusicSite, MusicView } from "./ipc/music";
import type { Attached, TalkChat, TalkIntent, TalkListed, TalkSaid, TalkTold, TalkTurn } from "./ipc/talk";
import type { Explanation, FolderLook, FolderSaved, FolderShown, GithubStatus, Person, PullDraft, PullOrder, PullPeople, PullView, PullWhole, PullLive, PlanSheets, ActionRun, PullCheck, JobWhole, PullWords, MergeStanding, MergeWay, ReviewNote, ReviewVerdict, RepoAbout, RepoCode, RepoFiles, RepoList, RepoNow, RepoPulls, CodeLast, RobotComment, Tell, TerminalOutput, TerminalResume } from "./ipc/github";

export * from "./ipc/sessions";
export * from "./ipc/island";
export * from "./ipc/requests";
export * from "./ipc/tasks";
export * from "./ipc/jira";
export * from "./ipc/notes";
export * from "./ipc/cleanup";
export * from "./ipc/protection";
export * from "./ipc/music";
export * from "./ipc/talk";
export * from "./ipc/github";

/** A suggestion's kind (#250), as `ferlo_core::suggestion::Kind` reads it. */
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
  /** A pull request `login` sees, whole: its description, changes, checks and conversation. */
  githubPull: (login: string, url: string, id: string) => invoke<PullWhole>("github_pull", { login, url, id }),
  /** What runs on it now. */
  githubLive: (login: string, url: string, id: string) => invoke<PullLive>("github_live", { login, url, id }),
  /** Its Atlantis plan, whole; `null`, none in its comments. */
  githubPlan: (login: string, url: string, id: string) => invoke<PlanSheets | null>("github_plan", { login, url, id }),
  /** The repositories `login` sees, the ones pushed to last first (#333); not `all`, the first 100 alone, sooner. */
  githubRepos: (login: string, all: boolean) => invoke<RepoList>("github_repos", { login, all }),
  /** How some of those stand now, at most 30; one GitHub did not answer for is left out. */
  githubRepoNows: (login: string, names: string[]) => invoke<RepoNow[]>("github_repo_nows", { login, names }),
  /** The open pull requests of one of them. */
  githubRepoPulls: (login: string, repo: string) => invoke<RepoPulls>("github_repo_pulls", { login, repo }),
  /** Pins one on top of `login`'s list, or takes it off; the preferences come back with it. */
  githubPin: (login: string, repo: string, on: boolean) => invoke<void>("github_pin", { login, repo, on }),
  /** What a repository's branch has at `path` ("" is its root); without a branch, its own. */
  githubCode: (login: string, repo: string, branch: string | null, path: string) => invoke<RepoCode>("github_code", { login, repo, branch, path }),
  /** What a repository is, and every file it has as of a commit. */
  githubAbout: (login: string, repo: string) => invoke<RepoAbout>("github_about", { login, repo }),
  githubFiles: (login: string, repo: string, commit: string) => invoke<RepoFiles>("github_files", { login, repo, commit }),
  githubCodeLasts: (login: string, repo: string, commit: string, path: string, names: string[]) => invoke<CodeLast[]>("github_code_lasts", { login, repo, commit, path, names }),
  /** The Actions of a repository `login`'s lists tell of, or that it listed: its latest runs, one with its jobs, a job with its steps and what it wrote. */
  githubRuns: (login: string, repo: string) => invoke<ActionRun[]>("github_runs", { login, repo }),
  githubRun: (login: string, repo: string, run: number) => invoke<{ run: ActionRun; jobs: PullCheck[] }>("github_run", { login, repo, run }),
  githubJob: (login: string, repo: string, job: number) => invoke<JobWhole>("github_job", { login, repo, job }),
  /** Runs a failed job shown here again, as `login`: only on a click, once it was asked (ADR 0007). */
  githubRerun: (login: string, repo: string, job: number) => invoke<void>("github_rerun", { login, repo, job }),
  /** What its merge waits for, by GitHub's rules and Atlantis. */
  githubStanding: (login: string, url: string, id: string) => invoke<MergeStanding>("github_standing", { login, url, id }),
  /** Merges it at the commit `head` into the branch `into`, as `login`: only on a click, once it was asked, and never past a rule (ADR 0007). */
  githubMerge: (login: string, url: string, id: string, head: string, into: string, method: MergeWay["method"]) => invoke<void>("github_merge", { login, url, id, head, into, method }),
  /** `text` on its conversation, as `login`: only on a click (ADR 0007). */
  githubComment: (login: string, url: string, id: string, text: string) => invoke<void>("github_comment", { login, url, id, text }),
  /**
   * Reviews the pull request asking `login` for it, with `text` (#91) and `notes` on lines of the commit `head`: only on a
   * click (ADR 0007). An approval is of that commit, and only once every file Ferlo read of it is in `seen`.
   */
  githubReview: (login: string, url: string, id: string, verdict: ReviewVerdict, text: string, head: string, seen: string[], notes: ReviewNote[]) =>
    invoke<void>("github_review", { login, url, id, verdict, text, head, seen, notes }),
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
  /** Its change to the open note, written; the note as it is now. */
  obsbotAccept: (id: number) => invoke<NoteView>("obsbot_accept", { id }),
  /** What you allowed in the question `id`, taken back. */
  obsbotUndo: (id: number) => invoke<void>("obsbot_undo", { id }),
};
