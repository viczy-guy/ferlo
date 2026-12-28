/**
 * The island. Dumb by design: it draws the latest snapshot from Rust and
 * forwards clicks back. The only state kept here is view state (which tab
 * is open, which options are ticked, where the first steps are).
 */

import { listen } from "@tauri-apps/api/event";

import { button, el } from "../shared/dom";
import {
  api,
  AWAY_EVENT,
  REPLY_EVENT,
  type ReplyTurn,
  HOOKS_EVENT,
  LINK_EVENT,
  GAZE_EVENT,
  type DayEntry,
  type Gaze,
  GITHUB_EVENT,
  ANALYSIS_EVENT,
  CLEANUP_EVENT,
  PROTECTION_EVENT,
  PULL_EVENT,
  type CleanupView,
  type CleanupWarning,
  MUSIC_EVENT,
  MUSIC_SITE_EVENT,
  type MusicSite,
  type MusicView,
  type AnalysisView,
  GITHUB_PHOTOS_EVENT,
  type GithubNotice,
  githubShown,
  type GithubStatus,
  HOVER_EVENT,
  type HooksStatus,
  ISLAND_CUTOUT_EVENT,
  JIRA_ALERTS_EVENT,
  CHATS_CLEARED_EVENT,
  JIRA_EVENT,
  JIRA_DOCS_EVENT,
  type JiraAlert,
  type JiraDocs,
  type JiraItem,
  OBSBOT_EVENT,
  type BotItem,
  type IslandCutout,
  ISLAND_PREFS_EVENT,
  ISLAND_SHOW_EVENT,
  SETTINGS_AT_EVENT,
  ISLAND_TABS,
  type IslandPosition,
  type IslandPrefs,
  type IslandTab,
  MASCOT_SIZE,
  type MascotSize,
  NOTICE_SWITCH,
  type NoticeSwitch,
  OPENING_CLOSED_EVENT,
  OUTSIDE_CLICK_EVENT,
  type PendingApproval,
  type PullRequest,
  type PullView,
  REQUEST_DONE_EVENT,
  REQUEST_REVIEW_EVENT,
  REQUEST_UNANSWERED_EVENT,
  type RequestAgent,
  type RequestRecord,
  REQUESTS_EVENT,
  type RequestsView,
  type SessionView,
  type Snapshot,
  STATE_EVENT,
  type TalkModel,
  type TaskLink,
  UPDATE_ASK_EVENT,
  UPDATES_EVENT,
  type UpdateStatus,
  type Watched, type Attached } from "../shared/ipc";
import type { Mascot } from "../shared/mascots";
import { fromRust, language, setLanguage, t } from "../shared/i18n";
import { applyLook } from "../shared/look";
import { hears, playSound, setSoundPrefs } from "../shared/sounds";
import { atlantisAbout, atlantisCard, atlantisSign, running, tick } from "./atlantis/atlantis";
import { onBeat } from "./beat";
import { askBox, askComposing, askDrawn, askHolds, askNow, asking as askOpen, askPicking, closeAsk, holdKeys, retryInBox, setAskHooks, setTalkMenu, talkMenuOpen } from "./box/ask";
import { wroteOf } from "./box/typed";
import { agentsBox, agentsFolded, agentsPage, foldAgents, guideIcon, guideOf, isTaken, type Kit, openPage, pageItems, readGuides, setAgentsPrefs } from "./agents/agents";
import { agentWords, approvalCard, armCard, cardKey, cardLine, cardsOutOfSight, pruneSelections, questionCard, savedNote, stateLabel } from "./cards/cards";
import { keepReviews, setReviewHooks } from "./github/approve";
import { askCame, askCard, askUp, setReviewAskHooks } from "./github/ask";
import { heldReplies, keepReplies, letGo, replyTurn, setReplyHooks } from "./github/reply";
import { photoKey, setPhotos } from "./github/faces";
import { shownAccounts } from "./github/github";
import { setAnalyses } from "./github/analysis";
import { whoButton, whoPanel } from "./github/people";
import { endedByDay } from "./github/ended";
import { endedRows, ownRows, type PullActions, quietRows, reviewRows } from "./github/pulls";
import { agentColor, agentIcon, agentKnown, agentName, byStart, byUrgency, rank, sessionKey, sessionTone, type Tone, topTone } from "./notch";
import { comeTalk, greet, isLively, livelyMascot, mouseNear, moveNow, onGaze, poke, react, setBusy, setLively, setReading, setResting, setState, stir } from "./mascot/lively";
import { islandWidth } from "../shared/mascot-layers";
import { CUBE_SEAT } from "../shared/mascot-cube";
import { idleHush, idleSay, idleUntil } from "./mascot/idle";
import { botFrame, botKid, critter, type CritterState, critterState, guideKind, guideState } from "./critter/critter";
import { readingNow, refreshSigns, setWorkHooks, signsKey, workNodes } from "./working";
import { type BoxActions, noticeBox } from "./notices/boxes";
import { agenda, happenedNow, newsCount } from "./home/count";
import { dayKey, dayNow, happened, keepDone, loadDay, sawDay } from "./home/day";
import { agendaCard, feedLink, happenedPage, healthBanner, homeCards, homeClosed, homeFeed, homeHead, homeKey, planLine, pullsCard, type Run, runningCard, showFeed } from "./home/home";
import { musicBars, musicDrawn, musicFacts, musicFoot, musicFootKey, musicItems, musicKey, musicMini, musicOpened, musicPicked, musicPlaying, musicRow, musicSays, musicThere, musicWing, musicWingKey, setMusic, setMusicPrefs, setMusicSite, whenMusicChanges } from "./music/music";
import { type CatalogActions, catalogEscape, catalogItems, catalogPanel, isNewSection, newItems, type NewSection } from "./catalog/catalog";
import type { Facts } from "./catalog/list";
import { cleanupEscape, cleanupItems, cleanupOpened, cleanupSays, cleanupTab, cleanupWarned, setCleanup, setCleanupPrefs, warnedLine } from "./cleanup/cleanup";
import { securityHeard, setSecurityToast, spotRule } from "./security/security";
import { askJira, foldJira, MAX_ASK as MAX_JIRA_ASK, type JiraActions, jiraAsking, jiraBusy, jiraCard, jiraCardId, jiraDrawn, jiraItems, jiraKey, jiraLine, jiraLinked, jiraOpened, jiraPastChanged, jiraPuck, jiraSays, jiraTalking, jiraTelling, jiraTold, jiraUp, jiraWaits, sawJira, setJira, setJiraModel, showJiraHome, warmJira } from "./jira/jira";
import { face } from "./jira/face";
import { botBalloon, botDoing, botRow, botSign } from "./jira/live";
import { closeHistory, historyBusy, historyDrawn, historyEscape, historyItems, historyOpen, historyShown, historyStepsInPlace, keepFocus, openRequest, staleHistory } from "./history/history";
import { outsideQueuesGo, replyEscape, replyQueuesGo, setReplyToast } from "./history/reply";
import { agentsList, listInPlace, talkBox, titleOf } from "./agents/page";
import { allEscape, allItems, agentsView, isListed, knownOf, listedOf, type Live, openListed, openWaiting, showNow, staleAll, viewSwitch } from "./history/list";
import { attached, attaches, attachPicking, attachReady, attachSent, startAttaching, withFiles } from "./attach/attach";
import { dropField, fieldComposing, fieldsDrawn, fieldText, setFieldHooks, textField } from "./notices/field";
import { mascotGap, outBalloon, outCard } from "./out/out";
import { approvalOut, type ChatTells, chatOut, chatsOut, credOut, jiraOut, obsOut, type OutHooks, outLine, phraseOut, prOut, pullOut, reminderOut, warnedOut } from "./out/balloons";
import { type Found, fromAlerts, fromNotes, siftSeen } from "./out/creds";
import { escapeOut, floatClear, floatRects, floatShown, mascotAway, mascotHome, mascotOut, onSettle, showMini as miniOut, showOut, speak, type Out, type Tell } from "./out/float";
import { stepSaid } from "./out/step";
import { mascotBack, sameTeller, type Teller, teller } from "./out/who";
import { atRest, restWhen, setRestHook } from "./rest";
import { writeIdea } from "../settings/pages/suggestion";
import { setSettingsHooks, settingsAt, settingsBack, settingsEscape, settingsList, settingsNode, settingsPicking, settingsShown } from "./settings/settings";
import { act, agentNotice, CRASH, crashNotice, facedBy, githubNotice, isAtlantis, joinKind, noticeLine, type Phrase, sayLine, type ViewNotice } from "./notices/notices";
import { arrive, type Arrivals, covered, drawn, EMPTY, ends, hold as holdSaid, members, next as moveOn, skip } from "./notices/arrivals";
import { type Onboarding, type Steps, stepsDone } from "./steps/count";
import { stepsBox } from "./steps/steps";
import { isReview, reviewOrder, type ReviewRow } from "./github/reviews";
import { chatOf, doneNotice, failureText, firstLine, pendingRecords, pendingRow, requestById, requestsView, reviewNotice, runningChats, setRequestsView, unansweredNotice } from "./conversations/conversations";
import { PULL_NOTICE, pullCame, pullNotice, setPullHooks } from "./code/pr";
import { codeDrawn, codeOpen, codePanel, codeTerminal, codeUnsaved, codeWidth } from "./code/panel";
import { setShellHooks, shellDrawn, shellItems, shellLive, shellOpened } from "./box/shell";
import { updatePill, updateQuestion } from "./updates/updates";
import { cornerMoves } from "./fit/fit";
import { type Need, needsOf, pullOf, waits } from "./needs/needs";
import { type Line, peek, turn, turns, waitingBadge } from "./pill/pill";
import { minButton } from "./minimize";
import { park, type Parked, staysOpen, unpark } from "./parked";
import { watchPress } from "./press";
import { keepSelection } from "./selection";
import { changeTasks, dueTasks, loadTasks, nowHere, type SeenTask, tasksFailed, tasksNow, tasksStale } from "./tasks/store";
import { closeTask, openTask, setDone, type TaskActions, taskItems, taskPanel, tasksClosed } from "./tasks/tasks";
import { closeDoc, docDrawn, jiraPanel, seeProposals, setDocHooks, setJiraDocs } from "./jira/doc";
import { setJiraAlerts } from "./jira/alerts";
import { setJiraFavs } from "./jira/favs";
import { panelGone } from "./panel/panel";
import { closeFerloMenu, ferloPage } from "./talk/page";
import { chatsCleared, hear, heardNode, hearsBot, hearsJira, jiraDropped, lineDropped, talkPending, type TalkActions } from "./talk/talk";
import { askFromAway, loadNotes, type NoteActions, notePanel, notesBotOn, notesCount, notesEscape, notesItems, notesTalking, openBotChat, openNote, recentNotes, setNotesPrefs, vaultState, whenVaultRead } from "./notes/notes";
import { botAnswering, botBusy, botItems, setBot } from "./notes/bot";
import { foldReminders, inSight, reminderCard, reminderKey, reminderLine, reminderTones, reminderUp, ringReminder, setTaskPrefs, settleSeen, told } from "./tasks/reminder";
import { TONE } from "./tasks/words";
import { type Section, sectionEmpty, sidebar, testBar, sideDragging, type SideItem } from "./side/side";
import { SIDE_MIN, SIDE_NORMAL } from "./side/width";
import { NEWS_ID, tourDue } from "./tour/plan";
import { endMeet, meetDrawn, meeting, startMeet } from "./tour/meet";
import { endTour, startTour, tourDrawn, touring } from "./tour/tour";
import { setTour } from "../settings/state";

/** The open island as it comes: `OPEN_SIZE` in cortex-core's placement. */
const OPEN_SIZE: [number, number] = [660, 600];
/** The open island's padding above and below what it holds (side.css). */
const OPEN_PADDING = 24;
/** How much wider the open island grows while the side panel is open (20/12); the code's, `codeWidth`. */
const PANEL_W = 460;
/** By how much, in the section shown: 0 while none is open. */
let panelWide = 0;
/** `MAX_OPEN` in cortex-core's placement: the grip drags it this large at most, the screen first. */
const MAX_OPEN = 1600;
/** The open island's size, as its grip left it (#221) or as it comes. */
let openSize: [number, number] = OPEN_SIZE;
/** How long the island takes to open or fold: the `--island` time in tokens.css (#244). */
const MORPH_MS = 360;
/** The closed island's spring (21/12): how long, and how far past its size it goes. */
const SPRING_MS = 500;
const SPRING_OVER = 0.12;
/** How long the pointer must be gone before the peek folds. */
const HIDE_DELAY_MS = 350;
/** How long each thing that waits stays on the pill, with more than one. */
const TURN_MS = 2600;

const root = document.getElementById("island")!;

let snapshot: Snapshot = { sessions: [], approvals: [] };
let github: GithubStatus | null = null;
let updates: UpdateStatus | null = null;
let updatesError: string | null = null;
let mascot: Mascot = "eyes";
let mascotSize: MascotSize = "small";
let position: IslandPosition = "top";
/** It can be dragged along its edge (#184); Rust says where. */
let draggable = true;
let cutout: IslandCutout | null = null;
/** The small island picked in Settings: it shows only beside the camera, folded. */
let smallIsland = true;
const smallNow = (): boolean => smallIsland && !standing();
/** On the small island at the top, what comes out goes over the desktop (21/12). */
const floatsNow = (): boolean => smallNow() && position === "top";
/** The pointer came to the small island's cover: the mini player is under it, instead of the talk. */
let mini = false;
/** The mini player was opened over the talk: the island stays as wide (21/12). */
let miniWide = false;
/** It was there at the last draw: gone, the talk under it takes the keys back. */
let miniDrawn = false;
let soundReady = false;
/** `null` until Rust answers. */
let hooksInstalled: boolean | null = null;
/** Installed by an older Ferlo (Home tells, 19/12). */
let hooksOld = false;
/** The link with the agents is down (decision 51): Home says so until it is back. */
let linkDown = false;
/** A new install's first steps (#264): on Home until "Later", or all done. */
let steps = false;
/** A new install, told by Rust: the first steps open once the opening goes and somebody looks. */
let stepsOwed = false;
/** The island opened itself (the first steps, #264; the update's question asked from Settings, #265): once they close, it lets go. */
let pinnedByItself = false;
/** The question before updating over the island's conversations (#265), on top of Home until answered or the island folds. */
let updateAsk = false;
/** All done: the box goes a moment after "All set". */
let stepsTimer: number | undefined;
const STEPS_DONE_MS = 2200;
/** The first steps' Claude Code row: its review, done or failed. */
let onboarding: Onboarding = { phase: "closed" };
/** The pointer is over the island (or left it less than `HIDE_DELAY_MS` ago). */
let hovered = false;
/** The pointer is over the window now, whatever the island keeps open meanwhile. */
let pointerIn = false;
/** The closed island was clicked: the talk with Ferlo is open under it (23/12), until Esc, ×, a click elsewhere or the next click, which opens the island. */
let talkOpen = false;
/** The talk just opened, or came back after the mini player: its line takes the keys. */
let talkFocus = false;
let hideTimer: number | undefined;
/** Who was out of the island at the last draw of the closed island (19/12): it comes out once, and the mascot goes back once. */
let toldBy: Teller | null = null;
/** The card whose critter came out: it comes out once per card. */
let cardOut: string | null = null;
/** What you wrote in the peek is on its way (19/12). */
let talking = false;
/** Counts the clicks elsewhere: one during a send means the island stays folded once it went. */
let talkTurn = 0;
/** Cards folded away by a click outside the island; a new card opens it again. */
let dismissed = new Set<string>();
/** What the folded island shows, or `null` while unfolded. */
let folded: string | null = null;
/** Each session's last event when the user last clicked it, or the island. */
const seen = new Map<string, number>();
/** Cards already rung for: a new card rings even when its session was amber already. */
const rungCards = new Set<string>();
/** Green (finished) or red (failed) sessions nobody clicked yet, kept after the session is gone. */
const unseen = new Map<string, ViewNotice>();
/** GitHub notices marked done, on disk too (#305); forgotten once the notice goes, so its return is news. */
const seenNotices = new Set<string>();
/** Each account's GitHub notices already there; an account's first answer is not news. */
const knownNotices = new Map<string, Set<string>>();
/** The notices of each account hidden since: what was marked done of them stays so until it is shown again. shortcut: only while Ferlo runs; on disk, if a restart in between bothers. */
const hiddenNotices = new Map<string, Set<string>>();
/** The notices each account's last answer had turned off (#260): turned back on, what stood is not news. */
const offBefore = new Map<string, readonly NoticeSwitch[]>();
/** And the notices your choice of who tells kept quiet in it (#308): told again, they are no news either. */
const hushedBefore = new Map<string, ReadonlySet<string>>();
/** GitHub's notices of the shown accounts, worked out once per render. */
let githubNow: ViewNotice[] = [];
/** Each session's state, to speak on a change that has a phrase. */
const previousStates = new Map<string, SessionView["state"]>();
/**
 * What the folded island says (#131): the phrase on screen, those waiting
 * their turn, and the groups of notices alike still open (#258).
 */
let arrivals: Arrivals = EMPTY;
/** Ends the phrase on screen: set while one is drawn. */
let sayTimer: number | undefined;
let idleTimer: number | undefined;
/** Ferlo's model (Settings → Intelligence, or his page, 23/12); "none": only what it understands by itself. */
let talkModel: TalkModel = "haiku";
/** Where Ferlo's page was opened from: Esc goes back there. */
let ferloFrom: Section = "notices";
let idleSeen: string | null = null;
/** "Ele fala sozinho" (21/12): the mascot's own lines, on unless turned off. */
let talksOn = true;
/** The news last walked through (22/12): until the preferences are read, seen. */
let newsSeen: string | null = NEWS_ID;
/** Whether the first conversation is over (23/12). */
let youMet = true;
/** What the mascot says once a balloon's work is done ("✓ Permitido uma vez."), on the next draw. */
let sayNext: string | null = null;
/** Memory and disk warnings put away for now (×): they stay in Início. */
const warnedAway = new Set<string>();
/** The ObsidianBot just answered: its kid says so (F38) until seen or put away. */
let obsSaid: { item: BotItem; until: number } | null = null;
const OBS_SAID_MS = 5000;
/** Credentials a bot found (21/12), not told yet, the critical first; the first one is out once drawn, a sensitive one for its seconds. */
let creds: Found[] = [];
let credShown: { key: string; until: number } | null = null;
const CRED_MS = 5000;

/** What the mascot may say by itself (20/12): what waits for you or you have not seen first (28/12), else some small talk, at its hour. */
function idleNow(): string[] {
  const waits = snapshot.sessions.find((s) => s.state === "waiting_input" || s.state === "waiting_approval");
  if (waits) return [t("idle.waits", chatName(waits))];
  const done = activeNotices().filter((n) => n.tone === "green").flatMap((n) => chatTells(n) ?? []);
  if (done[0]) return [t("idle.unseen", done[0].name)];
  const now = new Date();
  const working = snapshot.sessions.filter((s) => s.state === "working" || s.state === "thinking").length;
  const song = musicPlaying();
  return [
    t("idle.calm"),
    t("idle.watching"),
    ...(now.getHours() >= 9 && now.getHours() < 19 ? [t("idle.water")] : []),
    ...(now.getDay() === 5 ? [t("idle.friday")] : []),
    ...(working > 0 ? [t("idle.working", working)] : []),
    ...(song ? [t("idle.song", song)] : []),
  ];
}
/** The JiraBot's balloon goes then (#313). */
let botTimer: number | undefined;
let credTimer: number | undefined;
/** Notices alike join until you look (#258): Settings → Notices & sounds. */
let joinNotices = true;
let tone: Tone = "gray";
/** The color rose, or a phrase came: the next mascot drawn reacts to it, once; `good`, it hops. */
let bounce: { tone: Exclude<Tone, "gray"> | "pink"; good?: boolean } | null = null;
/**
 * Nobody is looking (#157): the screen is locked, the mouse and the keyboard
 * rested ten minutes, or the computer slept. Nothing rings or speaks then.
 */
let away = false;
/** Something came while nobody was looking, or while Ferlo was closed. */
let cameAway = false;
/** Back, and something came: one soft sound and the mascot's jump are owed. */
let welcomeOwed = false;
/** Requests asked from the island that ended or waited (#86): standing until clicked. */
const requestNotices = new Map<string, ViewNotice>();
/** Requests that failed before their agent started a conversation, whole as they ended (#263): the view shortens older ones, or no longer has them. */
const failedAlone = new Map<string, RequestRecord>();
/** The ones that just came: spoken once, as a session's change of state is. */
const requestSpoken: ViewNotice[] = [];
/** A card came while nobody was looking: its sound rings once somebody is back. */
let cardWhileAway = false;
/** The opening screen went: the island is in sight. */
let revealed = false;
/** The notch was drawn once since nobody is looking; it then waits as it is. */
let awayDrawn = false;
/** Opened by a click: open until a click outside (#173). */
let pinned = false;
/** The request the box just sent (#263): its conversation is outlined in the list until the box opens again or the island folds. */
let justSent: string | null = null;
/** The section the open island shows; `null` while it is closed (the pill, the peek, a card). */
let view: Section | null = null;
/** The card a line led to: it goes before the ones that came earlier. */
let cardFirst: string | null = null;
/** The card on top as last drawn in Agents: another one comes into view. */
let cardOnTop: string | null = null;
/** The section just changed: it comes in once, softly. */
let entering = false;
/**
 * The sidebar is drawn anew at each redraw, and a face's loop (a bot's float
 * and blink, a model's peek) started over each time: the bots seemed to blink
 * at each click (23/12). Each looping one goes by the page's clock instead.
 */
function inStep(node: Element | null): void {
  for (const a of node?.getAnimations({ subtree: true }) ?? []) {
    if (a instanceof CSSAnimation && a.playState === "running" && a.effect?.getTiming().iterations === Infinity) a.startTime = 0;
  }
}
/** When it last did; its coming in lasts `ENTER_MS` (side.css `main-in` and its delays). */
let enteredAt = -Infinity;
const ENTER_MS = 300;
/** What a click led to, by its key or its address: lit for a moment where it is, and scrolled to once. */
let lit = new Set<string>();
let litAt = 0;
let scrollToLit = false;
/** As the `lit` animation lasts in side.css. */
const LIT_MS = 1800;
/** The pull request open in PRs, by its address. */
let prOpen: string | null = null;
/** It just opened there: it comes into view whole. */
let scrollToPull = false;
/** A line of Home, or a task, led here: "‹ Home" goes back. */
let cameFrom: "notices" | "tasks" | "catalog" | NewSection | null = null;
/** The test build is the one in use, picked in Settings → General: the same app, with everything new. */
const onTest = (): boolean => updates?.testing === true;
/** Answer clicked on Home (21/12), for a conversation the island runs: its reply box takes the keys if drawn this soon. */
let replyAt = 0;
const REPLY_MS = 5000;
/** When Home was last drawn since the island opened: what it showed is not new the next time. */
let homeAt: number | null = null;
/** Just marked done: Undo brings it back for a moment; `end`, once it cannot. `closed`: on the closed island, from a reminder's card. */
let undo: { say: string; back: (() => void) | undefined; end: () => void; timer: number; closed: boolean } | null = null;
const UNDO_MS = 4500;
/** The sidebar's width, as its line left it. */
let sideNow = SIDE_NORMAL;
/** The pill's lines take turns. */
let turnTimer: number | undefined;
/** The Atlantis card open: its pull request's URL; "" once the user closed it. */
let focus: string | null = null;
/** The card just picked comes into view once drawn. */
let scrollToFocus = false;
/** The Atlantis section's pull requests, worked out once per render. */
let atlantisNow: Watched[] = [];
/** How many of them run now: the sign's number. */
let atlantisRuns = 0;
/** Ticks the running clocks while they are in sight (#173). */
let clockTimer: number | undefined;
/** Review requests that came as news: NEW in PRs until opened or seen there (#179). */
const arrived = new Set<string>();
/** The new ones PRs showed: once the island folds, they are not new anymore. */
const reviewsSeen = new Set<string>();
/** A press on the island's edge part; past `DRAG_POINTS` it is a drag along the edge (#184). */
let press: { x: number; y: number; id: number; dragging: boolean } | null = null;
/** Just dropped: the pointer passing over it as it lands does not open it. */
let droppedUntil = 0;
/** The click that ends a drag is not a click on the island; the next press is. */
let swallowClick = false;
/** The latest move of a drag, sent once a frame. */
let dragTo = { dx: 0, dy: 0 };
let dragFrame: number | undefined;
/** A click stays a click: a drag starts once the pointer went this far, pressed. */
const DRAG_POINTS = 6;

/**
 * How the island is drawn: folded to its pill, which only breathes under the
 * pointer; a peek under it, the talk with Ferlo once it is clicked (23/12) or
 * the mini player while the pointer is on the cover; the pill grown into a
 * card, when an agent is stopped on one; or open, its sidebar and a section,
 * on the next click.
 */
type Mode = "folded" | "peek" | "card" | "open";
function modeNow(): Mode {
  if (view !== null && (pinned || hovered)) return "open";
  if (savedNote() || (undo?.closed && !undoInTalk())) return "card";
  // The cover gone (the music ended), so is its player.
  const player = mini && hovered && smallNow() && Boolean(musicWingKey());
  // On the small island at the top a card comes out under what is open, which stays (23/12).
  if (cardUp()) return (talkOpen || player) && floatsNow() ? "peek" : "card";
  if (player) return "peek";
  if (!talkOpen) return "folded";
  // Cards a click outside folded away are back on a click; on the small island at the top, the ones you ignored are not (21/12).
  return snapshot.approvals.length > 0 && !floatsNow() ? "card" : "peek";
}

/** The talk open stays, the word and its Undo under it (23/12). */
const undoInTalk = (): boolean => undo !== null && undo.closed && talkOpen;

/** A card waits for you: an agent's first; the others only with somebody there (#307). */
function cardUp(): boolean {
  if (!nothingWaits()) return true;
  if (away || snapshot.approvals.length > 0) return false;
  // Its answer under the line you asked it on, no card (21/12).
  const says = (item: JiraItem | null): boolean => item !== null && !(talkOpen && hearsJira(item.id));
  return Boolean(jiraUp() || reminderUp() || prAsks() || says(jiraSays(hovered)));
}

/** No card to show: each was folded away, or there is none. */
function nothingWaits(): boolean {
  return snapshot.approvals.every((a) => dismissed.has(a.request_id));
}

const toneOf = (session: SessionView): Tone =>
  sessionTone(session, (seen.get(sessionKey(session)) ?? -1) >= session.last_event_ms);

// Who works on the closed island (#226): its ties to the island, before any draw.
setWorkHooks({
  sessions: () => snapshot.sessions,
  tone: toneOf,
  reviewStands: (id) => requestNotices.has(`request-review:${id}`),
  redraw: render,
  mascot: () => mascot,
});
// Something gone from over the desktop (21/12): the window shrinks back to the island.
onSettle(() => {
  if (drawnMode !== "open") void fitWindowToContent(sizeBefore(), false);
});

setSettingsHooks({
  open: () => openOn("settings"),
  protection: () => {
    openPage("security");
    openOn("agents");
  },
  aside: () => {
    foldNow();
    render();
    // Opened on something else meanwhile (a card that came), it stays there.
    return () => {
      if (!pinned) openOn("settings");
    };
  },
});
// Settings › About: the tour of what is new, again (22/12); a card waiting for you goes first.
setTour(() => {
  if (cardIds().length === 0) tourOn();
});

/** Every GitHub notice of the shown accounts, once each, clicked away or not; and the boxes kept for replies sent (#261). */
function allGithubNotices(): ViewNotice[] {
  if (!github?.enabled) return [];
  const byKey = new Map<string, ViewNotice>();
  for (const { summary } of shownAccounts(github.accounts)) {
    for (const notice of summary.notices) {
      const view = githubNotice(notice);
      if (!byKey.has(view.key)) byKey.set(view.key, view);
    }
  }
  const views = [...byKey.values()];
  const shown = new Set(shownAccounts(github.accounts).map((a) => a.login.toLowerCase()));
  for (const { login, notice } of heldReplies()) {
    // A hidden account's boxes go, kept ones too: Rust then writes nothing as it.
    if (!shown.has(login.toLowerCase())) continue;
    const view = keptBox(login, notice);
    // Where its box stood (githubNow is still the last list): its Undo stays under the pointer.
    const was = githubNow.findIndex((n) => n.key === view.key);
    const at = was >= 0 ? was : githubNow.findIndex((n) => n.key === `github:${notice.key}`);
    views.splice(at < 0 ? views.length : Math.min(at, views.length), 0, view);
  }
  return views;
}

/** A box with a reply let go: the reply of the account it shows (a kept box's own). */
function letReplyGo(view: ViewNotice): void {
  const login = view.github?.reply ? (view.replier ?? replierOf(view.github)) : undefined;
  if (login && view.github) letGo(login, view.github);
}

/** A reply's box as it was sent, kept while GitHub's answer moved its notice on: a key of its own, beside a newer comment's, and its reply's account. */
function keptBox(login: string, notice: GithubNotice): ViewNotice {
  return { ...githubNotice(notice), key: `github:${notice.key} ${notice.url} ${login.toLowerCase()}`, replier: login, again: () => keptBox(login, notice) };
}

/** Every notice standing, the most urgent first: agents', gone sessions' and GitHub's. */
function activeNotices(): ViewNotice[] {
  const live = new Set(snapshot.sessions.map(sessionKey));
  const notices = [
    ...snapshot.sessions.filter((s) => !s.request).map((s) => agentNotice(s, toneOf(s))),
    ...[...unseen.values()].filter((n) => !live.has(n.key)),
    ...requestNotices.values(),
    ...githubNow.filter((n) => !seenNotices.has(n.key)),
  ].filter((n): n is ViewNotice => n !== null);
  return notices.sort((a, b) => rank(b.tone) - rank(a.tone));
}

/** You looked, or nobody looks: nothing waits to be said and the groups close (#258). */
function quiet(): void {
  window.clearTimeout(sayTimer);
  sayTimer = undefined;
  arrivals = EMPTY;
}

/** The phrase on screen (#258): its notices still standing, or `null`. */
function phraseNow(standing: ViewNotice[]): (Phrase & { id: string; tone: Exclude<Tone, "gray"> }) | null {
  const said = arrivals.saying;
  if (!said) return null;
  const byKey = new Map(standing.map((n) => [n.key, n]));
  const notices = members(arrivals, said.entry).flatMap((key) => byKey.get(key) ?? []);
  const top = topTone(notices.map((n) => n.tone));
  // "4 new notices" with one left standing is that one's own line.
  return top === "gray" ? null : { id: said.entry.id, tone: top, notices, many: said.entry.many !== undefined && notices.length > 1 };
}

/**
 * GitHub's notices that just appeared, the most urgent first. An account's
 * first answer (after launch, after turning GitHub on, or once it is shown
 * again) is not news; a notice that went and comes back is.
 */
function freshGithubNotices(): ViewNotice[] {
  // Standing already, in another account shown: not news.
  const before = new Set(githubNow.map((n) => n.key));
  githubNow = allGithubNotices();
  const standing = new Set(githubNow.map((n) => n.key));
  const fresh: ViewNotice[] = [];
  const accounts = github?.enabled ? shownAccounts(github.accounts) : [];
  for (const [login, keys] of knownNotices) {
    if (accounts.some((a) => a.login === login)) continue;
    knownNotices.delete(login);
    hiddenNotices.set(login, keys);
  }
  for (const login of hiddenNotices.keys()) {
    // Shown again, or signed out.
    if (accounts.some((a) => a.login === login) || (github?.enabled && !github.accounts.some((a) => a.login === login))) hiddenNotices.delete(login);
  }
  // Only once every account answered: one that failed for a moment would bring back what you marked done.
  if (accounts.length > 0 && github?.accounts.every((a) => !a.shown || (a.state === "ok" && a.summary !== null))) {
    const hidden = [...hiddenNotices.values()];
    for (const key of seenNotices) if (!standing.has(key) && !hidden.some((keys) => keys.has(key))) seenNotices.delete(key);
  }
  for (const { login, summary, new_since_last_run: news } of accounts) {
    const keys = new Set(summary.notices.map((n) => githubNotice(n).key));
    const known = knownNotices.get(login);
    knownNotices.set(login, keys);
    const wasOff = offBefore.get(login) ?? [];
    offBefore.set(login, summary.off ?? []);
    const wasHushed = hushedBefore.get(login);
    hushedBefore.set(login, new Set(summary.hushed));
    if (!known) {
      // Not news, except what came while Ferlo was closed (#157).
      for (const notice of summary.notices) {
        const view = githubNotice(notice);
        if (news?.includes(notice.key) && !seenNotices.has(view.key)) {
          cameAway = true;
          happened(view);
          if (isReview(view)) arrived.add(view.key);
        }
      }
      continue;
    }
    for (const notice of summary.notices) {
      const view = githubNotice(notice);
      const switched = NOTICE_SWITCH[notice.kind];
      if ((switched && wasOff.includes(switched)) || wasHushed?.has(notice.key)) continue;
      if (!known.has(view.key) && !before.has(view.key) && !seenNotices.has(view.key) && !fresh.some((f) => f.key === view.key)) fresh.push(view);
    }
  }
  for (const view of fresh) if (isReview(view)) arrived.add(view.key);
  for (const key of arrived) if (!standing.has(key)) arrived.delete(key);
  return fresh.sort((a, b) => rank(b.tone) - rank(a.tone));
}

/**
 * What came, and the island's color (#258). Each notice that came takes its
 * place in line, alike ones joining; one sound for those that do not join,
 * else a quiet "tic" for those that did (#259).
 * Green, blue and turquoise color the island only while their phrase speaks;
 * amber and red stay until you act.
 */
function updateTone(): void {
  const live = new Set<string>();
  const spoken: ViewNotice[] = [];
  for (const session of snapshot.sessions) {
    const key = sessionKey(session);
    live.add(key);
    const t = toneOf(session);
    const view = session.request ? null : agentNotice(session, t);
    // A phrase on a change of state that has one, even within one color.
    if (view && session.state !== previousStates.get(key)) spoken.push(view);
    previousStates.set(key, session.state);
    if (view && (t === "green" || t === "red")) unseen.set(key, view);
    else unseen.delete(key);
  }
  for (const key of seen.keys()) if (!live.has(key)) seen.delete(key);
  for (const key of previousStates.keys()) if (!live.has(key)) previousStates.delete(key);
  const cards = new Set(cardIds());
  const newCard = [...cards].some((id) => !rungCards.has(id));
  for (const id of rungCards) if (!cards.has(id)) rungCards.delete(id);
  for (const id of cards) rungCards.add(id);
  spoken.push(...requestSpoken.splice(0));
  const came = [...spoken, ...freshGithubNotices()].sort((a, b) => rank(b.tone) - rank(a.tone));
  for (const view of came) happened(view);
  keepDone(seenNotices);
  let ring: Tone = newCard ? "amber" : "gray";
  if (away) {
    // Nobody is looking (#157): what came waits on Home, without a sound or a phrase.
    cardWhileAway ||= newCard;
    cameAway ||= came.length > 0;
  } else {
    if (cameAway) {
      cameAway = false;
      welcomeOwed = true;
    }
    // A nap ends for what is new, not for what stands (#145).
    if (came.length > 0 || newCard) stir();
    let review = false;
    let tic = false;
    if (soundReady) {
      const now = Date.now();
      const there = new Set(activeNotices().map((n) => n.key));
      for (const view of came) {
        // One of yours just opened (decision 64) comes out as a card, with who reviews it.
        if (askCame(view.github)) {
          ring = topTone([ring, view.tone]);
          continue;
        }
        const { state, joined } = arrive(arrivals, { key: view.key, tone: view.tone, kind: joinNotices ? joinKind(view) : null, stays: view.session?.state === "waiting_input" }, now, (key) => there.has(key));
        arrivals = state;
        tic ||= joined;
        if (joined) continue;
        ring = topTone([ring, view.tone]);
        review ||= isReview(view);
      }
    }
    if (soundReady && ring !== "gray") {
      const rang = playSound(ring);
      // Under a louder sound, a moment later: a new review always rings (#179).
      if (review && (!rang || ring !== "blue") && hears("blue")) window.setTimeout(() => !away && playSound("blue"), 2500);
    } else if (tic) playSound("join");
  }
  const stand = activeNotices();
  const keys = new Set(stand.map((n) => n.key));
  // On the pill, the line moves on: the phrase ended, or its notices went. Open or grown into a card, it waits.
  if (["folded", "peek"].includes(modeNow())) arrivals = moveOn(arrivals, Date.now(), (key) => keys.has(key));
  const color = colorNow(stand);
  if (color !== "gray" && rank(color) > rank(tone)) bounce = { tone: color };
  tone = color;
}

/** The island's color (#258): amber and red while they stand, the others while their phrase speaks. */
function colorNow(stand: ViewNotice[]): Tone {
  const urgent = (t: Tone): Tone => (rank(t) >= rank("amber") ? t : "gray");
  return topTone([...(jiraAsking() ? ["amber" as const] : []), ...reminderTones(), ...cleanupWarned().map((): Tone => "amber"), ...snapshot.sessions.map((s) => urgent(toneOf(s))), ...stand.map((n) => urgent(n.tone)), phraseNow(stand)?.tone ?? "gray"]);
}

/** Every pull request waiting for the user's review, of every account shown, each once. */
function reviewPulls(): Map<string, PullRequest> {
  const pulls = new Map<string, PullRequest>();
  for (const { summary } of github?.enabled ? shownAccounts(github.accounts) : []) {
    for (const pull of summary.review_requests) if (!pulls.has(pull.url)) pulls.set(pull.url, pull);
  }
  return pulls;
}

/** The first shown account a review request asks: the one to approve as (#91). */
function reviewerOf(url: string): string | undefined {
  return (github?.enabled ? shownAccounts(github.accounts) : []).find(({ summary }) => summary.review_requests.some((p) => p.url === url))?.login;
}

/** The first shown account that sees this open pull request, one of whoever you hid too: the one to read a robot's comments as (#308). */
function readerOf(url: string): string | null {
  const shown = github?.enabled ? shownAccounts(github.accounts).filter((a) => a.state === "ok") : [];
  return shown.find(({ summary }) => [...summary.mine, ...summary.review_requests, ...(summary.hidden ?? [])].some((p) => p.url === url))?.login ?? null;
}

/** The ones of whoever only stands in the list, and of whoever is hidden (#308), each once. */
function quietPulls(): { listed: PullRequest[]; hidden: PullRequest[] } {
  const hidden = new Map<string, PullRequest>();
  for (const { summary } of github?.enabled ? shownAccounts(github.accounts) : []) for (const pull of summary.hidden ?? []) hidden.set(pull.url, pull);
  return { listed: [...reviewPulls().values()].filter((pull) => pull.tell !== "notify"), hidden: [...hidden.values()] };
}

/** The first shown account a comment or a mention came to, as the box shows it: the one to reply as (#261). */
function replierOf(notice: GithubNotice): string | undefined {
  return (github?.enabled ? shownAccounts(github.accounts) : []).find(({ summary }) => summary.notices.some((n) => n.key === notice.key && n.url === notice.url && n.reply))?.login;
}

/** The comments each shown account can reply to, by login in lower case: the comment's address, by notice. */
function repliesRead(): Map<string, Map<string, string>> {
  return new Map((github?.enabled ? shownAccounts(github.accounts) : []).map(({ login, summary }) => [login.toLowerCase(), new Map(summary.notices.filter((n) => n.reply).map((n) => [n.key, n.url]))]));
}

/** The review requests each shown account read, by login in lower case: GitHub's id for each, by address. */
function reviewsAsked(): Map<string, Map<string, string>> {
  return new Map((github?.enabled ? shownAccounts(github.accounts) : []).map(({ login, summary }) => [login.toLowerCase(), new Map(summary.review_requests.map((p) => [p.url, p.node_id ?? ""]))]));
}

/**
 * A pull request of any account shown, by its address: a box's size, checks
 * and approvers (#255). A review's from the reviews asked: another account
 * shown may have it as its own, without who asked.
 */
function pullByUrl(url: string, review: boolean): PullRequest | undefined {
  for (const { summary } of github?.enabled ? shownAccounts(github.accounts) : []) {
    // One you approved, merged (#260), is in neither open list.
    const pull = (review ? summary.review_requests : [...summary.mine, ...summary.approved_merged]).find((p) => p.url === url);
    if (pull) return pull;
  }
  return undefined;
}

/** One of the shown accounts' own open pull requests: never one merged that another account approved (#163). */
function ownPull(url: string): PullRequest | undefined {
  for (const { summary } of github?.enabled ? shownAccounts(github.accounts) : []) {
    const pull = summary.mine.find((p) => p.url === url);
    if (pull) return pull;
  }
  return undefined;
}

/**
 * The account a comment to Atlantis goes as (#163): the shown one whose
 * open pull request it is, its own first, else the one asked to review it;
 * only one GitHub answers for now (Rust sends as no other).
 */
function atlantisWriter(url: string): string | null {
  const shown = github?.enabled ? shownAccounts(github.accounts).filter((a) => a.state === "ok") : [];
  const owner = shown.find(({ summary }) => summary.mine.some((p) => p.url === url)) ?? shown.find(({ summary }) => summary.review_requests.some((p) => p.url === url));
  return owner?.login ?? null;
}

/** An Atlantis run the island tells of: yours, or of whoever notifies you (#308). */
const runsForYou = (w: Watched): boolean => running(w.pull.plan) && (w.own || w.pull.tell === "notify");

/** The review requests in PRs, the ones that tell you (#308), how many more wait than GitHub listed, and how many in all count. */
function reviewsNow(): { rows: ReviewRow[]; more: number; count: number } {
  const rows = [...reviewPulls().values()].filter((pull) => pull.tell === "notify").map((pull) => {
    const key = `github:review:${pull.url}`;
    return { pull, key, fresh: arrived.has(key) };
  });
  // GitHub listed up to 20 per account; the rest are only counted, and not where some are quiet: theirs may be too.
  let more = 0;
  let count = rows.length;
  for (const { summary } of github?.enabled ? shownAccounts(github.accounts) : []) {
    const rest = Math.max(0, summary.review_requests_total - summary.review_requests.length);
    more += rest;
    if (!summary.hidden && summary.review_requests.every((pull) => pull.tell === "notify")) count += rest;
  }
  return { rows: reviewOrder(rows), more, count };
}

/** The island open on a section until a click outside; `keys`: on your click, it takes the keyboard too. */
function openOn(section: Section, keys = true): void {
  // Opened elsewhere than where it was minimized: they start over, as at any close; what you are led to was picked just before.
  if (minimized) {
    minimized = false;
    if (section !== "prs") prOpen = null;
    if (section !== "atlantis") focus = null;
    tasksClosed();
    homeClosed();
  }
  setPinned(true);
  if (keys) {
    // Yours now: the first steps or the update's question closing no longer let it go (#264).
    pinnedByItself = false;
    // Beside the box's own: closed with Esc, the island keeps them for the next one.
    holdKeys("click", true);
  }
  entering ||= view !== section;
  if (section === "terminal") shellOpened();
  if (section === "jira" && keys) jiraOpened();
  if (section === "jira" && view !== section) warmJira();
  // The file is yours too: what you changed in it shows.
  if (section === "tasks" && view !== section) void loadTasks().then(render);
  if (section === "notes" && view !== section) void loadNotes();
  if (section === "cleanup" && view !== section) cleanupOpened();
  // From the closed island, the page is just there: no list coming in (22/12).
  if (section === "music" && view !== section) musicOpened(view === null);
  // Changed outside Ferlo, the hooks are read again: Home and the catalog tell when they went.
  if ((section === "notices" || section === "catalog") && view !== section) {
    const was = `${hooksInstalled} ${hooksOld}`;
    void refreshHooksStatus().then(() => {
      if (`${hooksInstalled} ${hooksOld}` !== was) render();
    });
  }
  view = section;
  render();
}

/** A section of the sidebar clicked: the island opens on it for ten minutes. */
function pick(section: Section): void {
  // Clicked again, its cards.
  if (section === "settings" && view === section) settingsList();
  if (section === "notices" && view === section) showFeed(false);
  if (section === "agents") openPage(null);
  lit = new Set();
  cameFrom = null;
  openOn(section);
}

/** Ferlo's face or name at the top of the sidebar (23/12): his page; Esc goes back to where it was. */
function openFerlo(): void {
  if (view !== null && view !== "ferlo") ferloFrom = view;
  pick("ferlo");
}

function ferloBack(): void {
  closeFerloMenu();
  pick(ferloFrom === "ferlo" ? "notices" : ferloFrom);
}

/** What the catalog tells of each connection: what the rest of the island already knows. */
function catalogFacts(): Facts {
  const there = (id: "claude-code" | "codex"): boolean | null => {
    const agents = requestsView()?.agents;
    return agents ? agents.some((agent) => agent.id === id && agent.path !== null) : null;
  };
  return {
    claude: there("claude-code"),
    codex: there("codex"),
    hooks: hooksInstalled === null ? null : !hooksInstalled ? "off" : hooksOld ? "old" : "on",
    github: github && (github.enabled ? github.state : "off"),
    accounts: github ? shownAccounts(github.accounts).length : 0,
    atlassian: jiraLinked(),
    vault: vaultState(),
    spotify: musicFacts(),
  };
}

/** The other build came in, what is new shown or gone: from the top of the sidebar, softly. */
function buildChanged(): void {
  root.querySelector(".side-scroll")?.scrollTo(0, 0);
  if (!reducedMotion.matches) root.querySelector(".open-body")?.animate([{ opacity: 0.2 }, { opacity: 1 }], { duration: 320, easing: "ease-out" });
}

/** Back to the main build. Nothing is installed: what is new no longer shows. */
function leaveTest(): void {
  void api.updatesSetTesting(false).catch((error: unknown) => toast(fromRust(String(error))));
}

/** The suggestion's page, from anywhere; from what is new, "‹ …" goes back. */
function suggest(about?: string): void {
  const from = view === "catalog" || (view !== null && isNewSection(view)) ? view : null;
  void settingsAt("suggestion").then(() => {
    if (about) writeIdea(t("test.about", about));
  });
  cameFrom = from;
  render();
}

/** From the catalog to where one is used or connected; "‹ Catálogo" goes back. */
const catalogActions: CatalogActions = {
  redraw: render,
  suggest,
  settings: (page) => {
    void settingsAt(page);
    cameFrom = "catalog";
    render();
  },
  go: (section) => {
    pick(section);
    cameFrom = "catalog";
    render();
  },
};

/** What Ferlo's page draws with. */
const ferloKit = (): Parameters<typeof ferloPage>[1] => ({
  mascot,
  model: talkModel,
  codex: requestsView()?.agents.find((agent) => agent.id === "codex")?.models ?? [],
  busy: talking,
  send: () => void talk(),
  back: ferloBack,
});

/** The pill clicked: where it folded in the last half hour, else on Home (21/12); the first time after 0.13 came, Ferlo asks who you are (23/12) and the mascot walks you through it (22/12). */
function openIsland(): void {
  // Any card waiting for you goes first: an agent's, the Jira bot's, a reminder, a PR to create, the first steps, the update's question.
  const waits = cardIds().length > 0 || (jiraUp() ?? prAsks() ?? reminderUp()) !== null || steps || updateAsk;
  const back = unpark(Date.now());
  if (back && !waits && youMet && !tourDue(newsSeen, false)) {
    goBack(back);
    return;
  }
  openOn("notices");
  const tour = (): void => {
    if (tourDue(newsSeen, waits)) tourOn();
  };
  if (youMet || waits) tour();
  else startMeet({ root, mascot, done: tour });
}

/** "Minimize" folded it: Home, Tasks, PRs and Atlantis keep where they were, until it opens again (27/12). */
let minimized = false;

/** What it folded on, where it was scrolled. */
function goBack({ section, scroll }: Parked): void {
  if (section === "settings") settingsBack();
  minimized = false;
  openOn(section as Section);
  for (const [n, key] of scrollKeys(root)) n.scrollTop = scroll.get(key) ?? n.scrollTop;
}

function tourOn(): void {
  startTour({
    root,
    mascot,
    shown: () => view,
    has: (section) => section !== "music" || musicThere(),
    go: pick,
    seen: () => {
      if (newsSeen === NEWS_ID) return;
      newsSeen = NEWS_ID;
      void api.islandSetNewsSeen(NEWS_ID).catch(() => { /* Shown again at the next open. */ });
    },
  });
}

/** The section whose chat is in sight: a bot's conversation, Ferlo's page, or an agent's (23/12). */
function chatOpen(): Section | null {
  if (view === "ferlo") return view;
  if (view === "jira") return jiraTalking() ? view : null;
  if (view === "notes") return notesTalking() ? view : null;
  return view === "agents" && historyOpen() ? view : null;
}

/** That chat waits for an answer. */
function chatAnswering(): boolean {
  switch (view) {
    case "ferlo": return talking || talkPending();
    case "jira": return (jiraBusy() ?? jiraAsking()) !== null;
    case "notes": return botAnswering();
    default: return historyBusy(liveNow());
  }
}

/** The island closes to its pill, until the pointer comes back. */
function foldNow(here = false): void {
  // Folded already, what it folded on stays the one to come back to.
  if (modeNow() === "open") park(here ? view : chatOpen(), scrollsNow(), Date.now());
  setPinned(false);
  view = null;
  window.clearTimeout(hideTimer);
  hideTimer = undefined;
  hovered = false;
  talkOpen = false;
  // A look at the pointer under way must not open it again (a drag folds it).
  watchTurn++;
  hoverTurn++;
}

/** The closed island clicked (23/12): the talk with Ferlo first, the whole island on the next. Straight to it for the first steps, the update's question, the first conversation and the tour. */
function clickClosed(mode: Mode): void {
  if (talkOpen || (mode === "card" && !floatsNow()) || steps || updateAsk || !youMet || tourDue(newsSeen, false)) {
    openIsland();
    return;
  }
  talkOpen = talkFocus = true;
  mini = miniWide = false;
  // A click elsewhere closes it, and is told only while pinned.
  setPinned(true);
  pinnedByItself = false;
  holdKeys("click", true);
  render();
}

/** Esc or ×: back to the pill, what was written gone with them. */
function closeTalk(): void {
  dropField("talk");
  talkOpen = false;
  render();
}

/** What a click led to lights up for a moment, in sight. */
function light(...keys: string[]): void {
  lit = new Set(keys);
  litAt = Date.now();
  scrollToLit = true;
}

const isLit = (key: string): boolean => lit.has(key) && Date.now() - litAt < LIT_MS;

/** Done (#305): everything that need stands for goes, with an Undo for a moment. */
function markDone(need: Need): void {
  undo?.end();
  const back: (() => void)[] = [];
  for (const { key, ...notice } of need.notices) {
    if (notice.github) {
      const fresh = arrived.delete(key);
      seenNotices.add(key);
      back.push(() => {
        seenNotices.delete(key);
        if (fresh) arrived.add(key);
      });
    } else if (requestNotices.delete(key)) back.push(() => requestNotices.set(key, { key, ...notice }));
    else {
      const before = seen.get(key);
      const gone = unseen.get(key);
      if (notice.session) seen.set(key, notice.session.last_event_ms);
      unseen.delete(key);
      back.push(() => {
        if (before === undefined) seen.delete(key);
        else seen.set(key, before);
        if (gone) unseen.set(key, gone);
      });
    }
  }
  const end = (): void => {
    // Not before: the words of a reply you were writing come back with it.
    for (const notice of need.notices) {
      letReplyGo(notice);
      failedAlone.delete(notice.key.replace(/^request(-wait)?:/, ""));
      if (notice.key === CRASH) void api.crashSeen().catch(() => { /* Told again at the next launch. */ });
    }
  };
  const say = noticeLine(need.lead, pullByUrl)[1]?.querySelector("b")?.textContent ?? need.lead.say;
  const onward = nextLine();
  toast(t("needs.doneSay", say), () => {
    for (const one of back) one();
    render();
  }, end);
  onward();
}

/** A word over the section's foot, for a moment; `back`, its Undo; `gone`, once there is no way back. Draws. */
function toast(say: string, back?: () => void, gone: () => void = () => undefined): void {
  undo?.end();
  const clear = (): void => {
    window.clearTimeout(undo?.timer);
    undo = null;
  };
  const end = (): void => {
    clear();
    gone();
  };
  undo = {
    say,
    back: back && (() => {
      clear();
      back();
      // What it undoes may draw nothing: the word goes with its click, or Undo looks dead (23/12).
      render();
    }),
    end,
    timer: window.setTimeout(() => {
      end();
      render();
    }, UNDO_MS),
    closed: view === null,
  };
  render();
}

/** A line of Home with the keys on it may go: once it did, they go on to the next one. */
function nextLine(): () => void {
  const lines = (): HTMLElement[] => [...root.querySelectorAll<HTMLElement>(".home-go, .task-go")];
  const held = document.activeElement?.closest(".home-need, .task");
  const rows = lines();
  const at = rows.findIndex((row) => held?.contains(row));
  const [mine, next] = [rows[at], rows[at + 1] ?? rows[at - 1]].map((row) => row?.dataset.focus);
  return () => {
    const now = lines();
    if (mine && !now.some((row) => row.dataset.focus === mine)) now.find((row) => row.dataset.focus === next)?.focus({ preventScroll: true });
  };
}

/** "Done: ana asks for your review · Undo", over the section's foot. */
function undoToast(): HTMLElement[] {
  if (!undo) return [];
  const node = el("div", "toast");
  node.setAttribute("role", "status");
  // Its click is its own: under the talk, not the island opening.
  node.addEventListener("click", (event) => event.stopPropagation());
  node.append(el("span", undefined, undo.say), ...(undo.back ? [button("btn-text", t("reply.undo"), undo.back)] : []));
  return [node];
}

/** Opened by a click, the island stays open until a click outside; Rust reports that click (#173). */
function setPinned(on: boolean): void {
  if (pinned === on) return;
  pinned = on;
  // A click's keys go with the pin; the box or a field keep theirs.
  if (!on) {
    pinnedByItself = false;
    holdKeys("click", false);
    armCard(null);
  }
  // Unpinned in Rust, an outside click would never come: fold on hover out instead.
  void api.islandPin(on).catch(() => {
    if (!on || !pinned) return;
    pinned = talkOpen = false;
    holdKeys("click", false);
    armCard(null);
    render();
  });
}

/** The Atlantis section on a pull request's card (#173). */
function openAtlantis(url: string | null): void {
  focus = url;
  scrollToFocus = true;
  if (url) light(url);
  openOn("atlantis");
}

/** An Atlantis notice's place: its pull request's card (#173); without one, GitHub. */
function goToCard(notice: ViewNotice): void {
  const url = notice.url ?? null;
  if (atlantisCards(url).some((w) => w.pull.url === url)) openAtlantis(url);
  else actOn(notice);
}

/** A notice's exact place, the notice staying: its card, its pull request, its conversation. */
function goTo(notice: ViewNotice): void {
  cameFrom = view === "notices" && pinned ? "notices" : null;
  light(notice.key);
  if (!notice.github) {
    // A conversation opens its history; another agent's, its row among those at work.
    const { session } = notice;
    if (requestNotices.has(notice.key)) actOn(notice);
    else if (session && (session.key.agent === "claude-code" || session.key.agent === "codex")) {
      // Its chat, as a click on its row (28/12): what it said is seen; what it asks stays until answered.
      if (notice.tone !== "amber") acknowledgeSession(session);
      openConversation(session.key.agent, session.key.session_id);
    } else {
      if (historyOpen()) closeHistory(false);
      showNow();
      openOn("agents");
    }
  } else if (isAtlantis(notice)) goToCard(notice);
  else openPull(notice.github.url, notice.key);
}

/** PRs with that pull request open and lit; `key`, the notice that has a box of its own there. */
function openPull(url: string, key = ""): void {
  prOpen = pullOf(url) ?? url;
  light(prOpen, key);
  openOn("prs");
}

/** Whether PRs shows it: among the reviews asked, yours, or the ones that ended. */
const inPulls = (url: string): boolean => {
  const pull = pullOf(url);
  return pull !== null && (pullByUrl(pull, true) ?? pullByUrl(pull, false) ?? endedPulls().find((p) => p.url === pull)) !== undefined;
};

/** The pull requests that ended lately: the ones you approved, and yours Atlantis still tells of. */
function endedPulls(): PullRequest[] {
  const open = new Set([...reviewPulls().keys()]);
  const ended = new Map<string, PullRequest>();
  for (const { summary } of github?.enabled ? shownAccounts(github.accounts) : []) {
    for (const pull of summary.mine) open.add(pull.url);
    for (const pull of [...summary.approved_merged, ...summary.atlantis.filter((w) => w.merged).map((w) => w.pull)]) ended.set(pull.url, pull);
  }
  return [...ended.values()].filter((pull) => !open.has(pull.url));
}

/** Where a line of what happened leads (#305): in Ferlo while it still shows it, else its page on GitHub. */
function placeOf(entry: DayEntry): Section | null {
  if (entry.area === "agents") return "agents";
  const pull = entry.url ? pullOf(entry.url) : null;
  if (entry.area === "infra" && atlantisCards(pull).some((w) => w.pull.url === pull)) return "atlantis";
  return entry.url && inPulls(entry.url) ? "prs" : null;
}

function goToEntry(entry: DayEntry): void {
  const place = placeOf(entry);
  if (place === null) {
    if (entry.url) openLink(entry.url);
    return;
  }
  cameFrom = "notices";
  if (place === "agents") openConversation(entry.agent ?? "", entry.session ?? null);
  else if (place === "atlantis") openAtlantis(pullOf(entry.url ?? ""));
  else openPull(entry.url ?? "");
}

/** A conversation's history (#263), once listed; without one, the list. */
function openConversation(agent: string, session: string | null): void {
  const known = agent === "claude-code" ? "claude" : agent === "codex" ? "codex" : null;
  openListed(known && session ? { agent: known, id: session } : null);
  openPage(null);
  if (historyOpen()) closeHistory(false);
  // The box gives way, what you wrote kept: the history is what you asked for.
  closeAsk();
  openOn("agents");
}

/** At most this many cards in the Atlantis section, as each account sends them. */
const MAX_CARDS = 8;

/** The Atlantis section's pull requests, of every account shown, each once, in the core's order. */
function watchedNow(): Watched[] {
  if (!github?.enabled) return [];
  const byUrl = new Map<string, Watched>();
  for (const { summary } of shownAccounts(github.accounts)) {
    for (const watched of summary.atlantis) if (!byUrl.has(watched.pull.url)) byUrl.set(watched.pull.url, watched);
  }
  return [...byUrl.values()].sort((a, b) => a.order - b.order || b.at.localeCompare(a.at)).slice(0, MAX_CARDS);
}

/** The sign's click: the first run going now, read at the click, not when drawn. */
function openFirstRun(): void {
  openAtlantis(atlantisNow.find(runsForYou)?.pull.url ?? null);
}

/** The pull requests in the Atlantis section, with the one a notice opened even when it moved over an hour ago. */
function atlantisCards(pick = focus): Watched[] {
  if (!pick || atlantisNow.some((w) => w.pull.url === pick)) return atlantisNow;
  for (const { summary } of github?.enabled ? shownAccounts(github.accounts) : []) {
    const own = summary.mine.find((p) => p.url === pick);
    const pull = own ?? summary.review_requests.find((p) => p.url === pick);
    // In the cap too: the last card gives way.
    if (pull?.plan) return [{ pull, own: own !== undefined, merged: false, order: 2, at: "" }, ...atlantisNow].slice(0, MAX_CARDS);
  }
  return atlantisNow;
}

/** A link in an Atlantis card: the pull request, its plan's comment, a live log. */
function openLink(url: string): void {
  void api.openUrl(url).catch(() => { /* Nothing to undo. */ });
}

/** The running clocks tick only while in sight and somebody looks (#51). */
function setClock(on: boolean): void {
  if (on && clockTimer === undefined) clockTimer = window.setInterval(() => tick(root), 1000);
  if (!on && clockTimer !== undefined) {
    window.clearInterval(clockTimer);
    clockTimer = undefined;
  }
}

/** What only a change on GitHub ends, or your Done: opened, it still waits for you (#305). */
const STAYS: ReadonlySet<GithubNotice["kind"]> = new Set(["review", "failed", "action", "changes_requested", "plan_destroys", "plan_failed", "apply_failed"]);

/** A notice's own button: what was only to read goes, and GitHub's open. */
function actOn(notice: ViewNotice): void {
  if (notice.key === CRASH) {
    // Written there for you to read and send: Settings marks it seen.
    requestNotices.delete(CRASH);
    void settingsAt("crash").catch(() => { /* Told again at the next launch. */ });
    return;
  }
  if (requestNotices.delete(notice.key)) {
    if (notice.key.startsWith(PULL_NOTICE)) {
      openConversation(notice.agent ?? "", notice.conversation ?? null);
      return;
    }
    // Its conversation's history, with its reply (#263): a reply that failed before it ran has no session of its own, its conversation has.
    const id = notice.key.replace(/^request(-wait|-review)?:/, "");
    // Failed before its agent started a conversation: no history; your message goes back in the box, with why.
    const alone = failedAlone.get(id);
    if (alone) {
      failedAlone.delete(id);
      retryInBox(alone.agent, alone.folder, alone.prompt, wroteOf(id), failureText(alone));
      showBox();
      return;
    }
    const record = requestById(id);
    const session = record?.session ?? chatOf(id)?.session;
    openConversation(record?.agent ?? notice.agent ?? "", session ?? notice.conversation ?? null);
    return;
  }
  if (notice.url) {
    if (!notice.github || !STAYS.has(notice.github.kind)) {
      seenNotices.add(notice.key);
      letReplyGo(notice);
      arrived.delete(notice.key);
    }
    void api.openUrl(notice.url).catch(() => { /* The notice is cleared either way. */ });
    render();
    return;
  }
  const session = snapshot.sessions.find((s) => sessionKey(s) === notice.key);
  if (session) {
    acknowledgeSession(session);
  } else {
    unseen.delete(notice.key);
    render();
  }
}

/** A click on a session's card: that session goes back to gray. */
function acknowledgeSession(session: SessionView): void {
  const before = toneOf(session);
  const key = sessionKey(session);
  seen.set(key, session.last_event_ms);
  unseen.delete(key);
  // A redraw for nothing would drop a text selection or cut the mascot's jump.
  if (toneOf(session) !== before) render();
}

/** What a notice's line shows: who, their photo as it is now (#90), what and where. */
function lineKey(notice: ViewNotice): string {
  const faced = facedBy(notice, pullByUrl);
  // Who asks for a review comes with GitHub's next answer, after the notice.
  const asks = notice.github?.kind === "review" ? pullByUrl(notice.github.url, true)?.requested_by ?? "" : "";
  return `${notice.key}|${notice.tone}|${notice.say}|${notice.detail}|${notice.github?.title ?? ""}|${asks}|${faced ? `${faced}:${photoKey(faced)}` : ""}`;
}

/** What waits for you, as the pill, the peek and Home say it: each once, the agents stopped on a card first. */
interface Waiting {
  lines: Line[];
  /** The most urgent one's color. */
  tone: Tone;
  /** What they say: the same, nothing to draw again. */
  key: string;
  needs: Need[];
}

function waitingNow(stand: ViewNotice[]): Waiting {
  const cards = snapshot.approvals;
  const jira = jiraWaits();
  const jiraTone = jira?.state === "asking" ? "amber" : "blue";
  const reminders = dueTasks();
  const warned = cleanupWarned();
  const needs = needsOf(stand);
  return {
    lines: [
      ...cards.map((card): Line => ({ key: card.request_id, tone: "amber", parts: () => cardLine(card), act: t("needs.answer"), go: () => goToCards(card.request_id) })),
      ...(jira ? [{
        key: jiraCardId(jira),
        tone: jiraTone,
        parts: () => jiraLine(jira),
        act: t(jira.state === "asking" ? "needs.answer" : "jira.see"),
        go: goToJira,
        done: jira.state === "asking" ? undefined : () => {
          sawJira();
          render();
        },
      } satisfies Line] : []),
      ...reminders.map((task): Line => ({
        key: `task ${task.id}`,
        tone: TONE[task.priority],
        parts: () => reminderLine(task),
        act: t("tasks.open"),
        go: () => goToTask(task),
        done: () => void setDone(task, true, taskActions),
      })),
      ...warned.map((one): Line => ({
        key: `cleanup ${one.about}`,
        tone: "amber",
        parts: () => warnedLine(one),
        act: t("cleanup.see"),
        go: () => goToCleanup(one.about),
        done: () => void api.cleanupWarned(one.about).catch(() => { /* It stands, then. */ }),
      })),
      ...needs.map((need): Line => ({ key: need.key, tone: need.tone, parts: (whole) => noticeLine(need.lead, pullByUrl, whole), act: act(need.lead), go: () => goTo(need.lead), done: () => markDone(need) })),
    ],
    tone: topTone([...cards.map((): Tone => "amber"), ...(jira ? [jiraTone] as const : []), ...reminders.map((task) => TONE[task.priority]), ...warned.map((): Tone => "amber"), ...needs.map((n) => n.tone)]),
    key: [...cards.map((c) => c.request_id), ...(jira ? [jiraKey(jira)] : []), ...reminders.map(reminderKey), ...warned.map((one) => `${one.about} ${one.small}`), ...needs.map((n) => lineKey(n.lead))].join(),
    needs,
  };
}

/** Agents, on that card: the others wait under it. */
function goToCards(id: string): void {
  cardFirst = id;
  cameFrom = view === "notices" && pinned ? "notices" : null;
  if (historyOpen()) closeHistory(false);
  openOn("agents");
}

/** Every card that waits on you: the agents' and the Jira bot's (#309). */
function cardIds(): string[] {
  const jira = jiraAsking();
  return [...snapshot.approvals.map((a) => a.request_id), ...(jira ? [jiraCardId(jira)] : [])];
}

const goToMusic = (): void => openOn("music");

/** Cleanup, on what that warning is about (#312). */
function goToCleanup(about: CleanupWarning): void {
  cameFrom = view === "notices" && pinned ? "notices" : null;
  cleanupTab(about);
  openOn("cleanup");
}

/** JiraBot, the keys where you ask. */
function goToJira(): void {
  cameFrom = view === "notices" && pinned ? "notices" : null;
  openOn("jira");
}

const jiraActions: JiraActions = { redraw: render, go: goToJira, toast };
setSecurityToast(toast);

const noteActions: NoteActions = { redraw: render, toast, settings: () => void settingsAt("notes") };

// ---------------------------------------------------------------------------
// Tasks (#307)

const taskActions: TaskActions = {
  redraw: render,
  toast,
  light: (id) => light(`task ${id}`),
  lit: (id) => isLit(`task ${id}`),
  follow: followLink,
  links: linksNow,
  onward: nextLine,
};

/** Tasks, with that one open; its reminder is answered by it. */
function goToTask(task: SeenTask): void {
  cameFrom = view === "notices" && pinned ? "notices" : null;
  openTask(task.id, taskActions);
  if (tasksNow().due.includes(task.id)) void told(task.id).then(render);
  openOn("tasks");
}

/** Where a task's pull request, plan or conversation is now. */
function followLink({ kind, to }: TaskLink): void {
  const space = to.indexOf(" ");
  if (kind === "session") {
    cameFrom = "tasks";
    openConversation(to.slice(0, space), to.slice(space + 1));
  } else if (kind === "note") {
    // Read only through the notes' own reading, inside the vault; never as an address.
    cameFrom = "tasks";
    void openNote(to);
    openOn("notes");
  } else if (kind === "plan" && atlantisCards(to).some((w) => w.pull.url === to)) {
    cameFrom = "tasks";
    openAtlantis(to);
  } else if (inPulls(to)) {
    cameFrom = "tasks";
    openPull(to);
  } else void api.openUrl(to).catch(() => toast(t("tasks.tieGone")));
}

/** What a task can be tied to now: the pull requests in sight, their plans, the conversations at work and the notes opened last. */
function linksNow(): TaskLink[] {
  const mine = github?.enabled ? shownAccounts(github.accounts).flatMap(({ summary }) => summary.mine) : [];
  const pulls = new Map([...mine, ...reviewPulls().values()].map((pull) => [pull.url, pull]));
  return [
    ...[...pulls.values()].map((pull): TaskLink => ({ kind: "pr", to: pull.url, label: `#${pull.number} ${pull.title}` })),
    ...atlantisNow.map(({ pull }): TaskLink => ({ kind: "plan", to: pull.url, label: `#${pull.number}${pull.plan?.env ? ` ${pull.plan.env}` : ""}` })),
    ...snapshot.sessions.map((s): TaskLink => ({ kind: "session", to: `${s.key.agent} ${s.key.session_id}`, label: s.prompt ?? s.cwd?.split(/[\\/]/).filter(Boolean).at(-1) ?? s.key.agent })),
    ...recentNotes().slice(0, 5).map((note): TaskLink => ({ kind: "note", to: note.path, label: note.title })),
  ];
}

/** What the JiraBot asks or answered, and a reminder, seen from a section that does not show them. */
function reminderStrip(): HTMLElement[] {
  const [first] = dueTasks();
  const jira = view === "jira" ? null : jiraWaits();
  const bot: HTMLElement[] = [];
  if (jira) {
    const line = button(`stopped tone-${jira.state === "asking" ? "amber" : "blue"}`, "", goToJira);
    line.append(...jiraLine(jira), el("span", "say-act", `${t(jira.state === "asking" ? "needs.answer" : "jira.see")} ›`));
    bot.push(line);
  }
  if (!first) return bot;
  const line = button(`stopped tone-${TONE[first.priority]}`, "", () => goToTask(first));
  line.append(...reminderLine(first), el("span", "say-act", `${t("tasks.open")} ›`));
  return [...bot, line];
}

/** The one up, or in Tasks the first one standing. */
function reminderNow(task: SeenTask | null, fold?: () => void): HTMLElement[] {
  return task ? [reminderCard(task, dueTasks().length - 1, taskActions, () => goToTask(task), fold)] : [];
}

/** The reminders this draw shows: all of them on Home (none on its "what happened" page), the first as a card or over another section. The pill's turns, or its number alone, do not count. */
function remindersDrawn(mode: Mode): SeenTask[] {
  if (mode === "card" || (mode === "peek" && cardUp())) return snapshot.approvals.length > 0 || savedNote() || undo || jiraUp() || prAsks() ? [] : [reminderUp() ?? []].flat();
  if (mode !== "open") return [];
  if (view === "notices") return homeFeed() ? [] : dueTasks();
  return dueTasks().slice(0, 1);
}

/** Often enough for a reminder to come on its minute; at rest, two texts compared. */
const TASKS_TICK_MS = 10_000;
let minuteDrawn = "";
async function tasksTick(): Promise<void> {
  const failed = tasksFailed();
  let changed = tasksStale() && ((await loadTasks()) !== null || tasksFailed() !== failed);
  if (soundReady && revealed) {
    const rang = ringReminder(away);
    if (rang && !away) {
      stir();
      bounce = { tone: rang };
    }
    changed ||= rang !== null;
  }
  changed = (await settleSeen(hovered || away)) || changed;
  // "In 10 min" is 9 now, and the agenda's line went down.
  const minute = nowHere();
  changed ||= !away && minute !== minuteDrawn && (dueTasks().length > 0 || view === "tasks" || view === "notices");
  minuteDrawn = minute;
  if (changed) render();
}

/** Everything the folded pill shows: the same key means nothing to repaint. */
function foldedKey(phrase: Phrase | null, waiting: Waiting): string {
  // A conversation's name comes with its list, after its notice.
  const say = phrase ? phrase.notices.map((n) => `${lineKey(n)}|${JSON.stringify(chatTells(n))}`).join() : "";
  // The Atlantis sign turns until nobody looks (#173): then it is drawn once more, still.
  const atlantis = atlantisRuns > 0 ? `${atlantisRuns}${away ? " still" : ""}` : "";
  // Who works (#226), as drawn.
  const signs = `${signsKey()}${away ? " still" : ""}`;
  const bot = jiraBusy();
  return `${bot ? botDoing(bot) : ""}|${botBusy()}|${tone}|${mascot}|${mascotSize}|${position}|${bounce?.tone}|${waiting.key}|${waiting.lines.length}|${cutout?.width}|${cutout?.height}|${say}|${language()}|${atlantis}|${signs}|${musicKey()}|${smallNow() ? `small ${musicWingKey()}` : ""}`;
}

/** At the left or right edge the island stands (#183) and opens along it (#189); the bottom corners lie as on top. */
const standing = (): boolean => position === "left" || position === "right";

/**
 * Press and drag the island along its edge (#184): sideways on top, up and
 * down at the sides. It folds while it moves and Rust moves the window; a
 * short press stays a click.
 */
function listenForDrags(): void {
  const cardInView = (): boolean => snapshot.approvals.some((a) => !dismissed.has(a.request_id)) || (drawnMode === "card" && (jiraUp() ?? prAsks() ?? reminderUp()) !== null);
  /** The drag ends where the pointer is: Rust moves the window there and saves it. */
  const finish = (): void => {
    const moved = press?.dragging === true;
    press = null;
    if (dragFrame !== undefined) cancelAnimationFrame(dragFrame);
    dragFrame = undefined;
    if (!moved) return;
    void api.islandDrag("end", dragTo.dx, dragTo.dy).catch(() => { /* Unsaved: back where it was next launch. */ });
    swallowClick = true;
    droppedUntil = Date.now() + 1000;
    render();
  };
  root.addEventListener("pointerdown", (event) => {
    swallowClick = false;
    press = null;
    // By its pill and its peek, or open, by the sidebar's top: in a section, a press selects text.
    const grip = event.target instanceof Element && event.target.closest(".closed, .side-row, .side-head") !== null && event.target.closest(".peek-talk") === null;
    if (event.button !== 0 || !grip || cardInView() || !draggable) return;
    press = { x: event.screenX, y: event.screenY, id: event.pointerId, dragging: false };
    dragTo = { dx: 0, dy: 0 };
  });
  root.addEventListener("pointermove", (event) => {
    if (!press || event.pointerId !== press.id) return;
    // Released where the island did not hear it, or a card came to answer.
    if ((event.buttons & 1) === 0 || cardInView()) {
      finish();
      return;
    }
    dragTo = { dx: event.screenX - press.x, dy: event.screenY - press.y };
    if (!press.dragging) {
      // Only along the edge: across it, the press stays a click.
      if (Math.abs(position === "top" ? dragTo.dx : dragTo.dy) < DRAG_POINTS) return;
      press.dragging = true;
      pointer.over();
      root.setPointerCapture(event.pointerId);
      void api.islandDrag("start", 0, 0).catch(() => { /* It stays where it was. */ });
      foldNow();
      render();
    }
    dragFrame ??= requestAnimationFrame(() => {
      dragFrame = undefined;
      void api.islandDrag("move", dragTo.dx, dragTo.dy).catch(() => { /* The next move tries again. */ });
    });
  });
  const release = (event: PointerEvent): void => {
    if (!press || event.pointerId !== press.id) return;
    if (event.type === "pointerup") dragTo = { dx: event.screenX - press.x, dy: event.screenY - press.y };
    finish();
  };
  root.addEventListener("pointerup", release);
  root.addEventListener("pointercancel", release);
  root.addEventListener("lostpointercapture", release);
  window.addEventListener("blur", () => finish());
  root.addEventListener("click", (event) => {
    if (!swallowClick) return;
    swallowClick = false;
    event.stopImmediatePropagation();
    event.preventDefault();
  }, { capture: true });
}

/** The size shown: the one kept, within the screen the island is on now. */
function shownSize(): [number, number] {
  const fit = (value: number, base: number, room: number): number => Math.round(Math.max(base, Math.min(value, room)));
  return [fit(openSize[0], OPEN_SIZE[0], window.screen.availWidth), fit(openSize[1], OPEN_SIZE[1], window.screen.availHeight)];
}

/** The open island's size as CSS lengths: its width, less at a side of the screen, where its sidebar is only icons, and the height of what it holds. Touched only when it changes (#51), on every draw: another screen may hold less. */
function applySize(): void {
  const [width, height] = shownSize();
  const set = (name: string, value: string): void => {
    if (root.style.getPropertyValue(name) !== value) root.style.setProperty(name, value);
  };
  const wide = (standing() ? width - (SIDE_NORMAL - SIDE_MIN) : width) + panelWide;
  set("--open-w", `${Math.min(wide, window.screen.availWidth - 16)}px`);
  set("--open-h", `${height - OPEN_PADDING}px`);
}

/** Two presses this close on the grip put the size as it comes back (a double click: under pointer capture it may not reach the grip). */
const DOUBLE_PRESS_MS = 400;
let lastGripPress = 0;

/** The grip (#221): two strokes in the open island's corner away from its edge. */
function gripNode(): HTMLElement {
  const grip = el("div", "island-grip");
  grip.title = t("island.grip");
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 12 12");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", "M10.5 4.5l-6 6M10.5 8l-2.5 2.5");
  svg.append(path);
  grip.append(svg);
  grip.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    // Not a drag along the edge, nor a poke.
    event.stopPropagation();
    event.preventDefault();
    const now = performance.now();
    if (now - lastGripPress < DOUBLE_PRESS_MS) {
      lastGripPress = 0;
      void api.islandSetSize(null).catch(() => { /* It keeps the size it has. */ });
      return;
    }
    lastGripPress = now;
    const from = shownSize();
    resizing = { x: event.screenX, y: event.screenY, id: event.pointerId, from, want: from, reached: false };
    root.setPointerCapture(event.pointerId);
    root.dataset.resizing = "";
    // Pressed while it still eases, held still: the ease must not fit the window under it (#301).
    if (cornered()) stopMorph();
  });
  return grip;
}

let resizing: { x: number; y: number; id: number; from: [number, number]; want: [number, number]; reached: boolean } | null = null;
let resizeFrame: number | undefined;

/** In a bottom corner the island hangs from the window's corner: a larger window shows it just the same (#301). */
const cornered = (): boolean => position === "bottom-left" || position === "bottom-right";
/** Held in a bottom corner, the window takes at once all the grip can reach, and fits the island again when let go (#301). */
const heldInCorner = (): boolean => resizing !== null && cornered();

/** Growing, the window grows first, so the island never spills out of it for a frame; then the size shows and the window fits it. */
async function showResize(): Promise<void> {
  const [width, height] = shownSize();
  if (resizing && heldInCorner()) {
    // Asked once per hold: the window may come out a pixel off it, or bounded by the screen.
    if (!resizing.reached) {
      resizing.reached = true;
      // ISLAND_MAX_HEIGHT in src-tauri's island.rs.
      const reach = { width: Math.min(MAX_OPEN, window.screen.availWidth), height: Math.min(MAX_OPEN + 200, window.screen.availHeight) };
      await fitWindow(reach).catch(() => { /* Let go, it fits the island again. */ });
    }
  } else {
    // The open island is its width, and its height while the grip is held, give or take its bar.
    const has = MAC && asked ? asked : { width: window.innerWidth, height: window.innerHeight };
    const room = { width: Math.max(has.width, width), height: Math.max(has.height, height + 40) };
    if (!sameSize(room, has)) await fitWindow(room).catch(() => { /* The fit below tries again. */ });
  }
  applySize();
  await fitWindowToContent(undefined, false);
}

/**
 * Drag the grip and the open island grows with the pointer (#221). Where it
 * is centered (across the top, along a side) it grows on both sides, so it
 * grows twice the pointer's move and the grip stays under it; held against
 * the screen's edge, on one side only. Never under the size as it comes nor
 * over the screen. Let go, Rust keeps the size.
 */
function listenForResizes(): void {
  root.addEventListener("pointermove", (event) => {
    if (!resizing || event.pointerId !== resizing.id) return;
    // Let go where the island did not hear it.
    if ((event.buttons & 1) === 0) {
      finish();
      return;
    }
    const dx = event.screenX - resizing.x;
    const dy = event.screenY - resizing.y;
    resizing.x = event.screenX;
    resizing.y = event.screenY;
    const area = window.screen as Screen & { availLeft?: number; availTop?: number };
    const free = (start: number, size: number, edge: number, length: number): boolean => start > edge + 1 && start + size < edge + length - 1;
    const both = position === "top"
      ? free(window.screenX, window.outerWidth, area.availLeft ?? 0, area.availWidth)
      : free(window.screenY, window.outerHeight, area.availTop ?? 0, area.availHeight);
    const across = position === "top" ? (both ? 2 : 1) : position === "right" || position === "bottom-right" ? -1 : 1;
    const along = position === "left" || position === "right" ? (both ? 2 : 1) : position === "top" ? 1 : -1;
    resizing.want = [resizing.want[0] + across * dx, resizing.want[1] + along * dy];
    openSize = [Math.min(resizing.want[0], MAX_OPEN), Math.min(resizing.want[1], MAX_OPEN)];
    openSize = shownSize();
    // At once, not eased: the island follows the pointer.
    resizeFrame ??= requestAnimationFrame(() => {
      resizeFrame = undefined;
      void showResize();
    });
  });
  const finish = (): void => {
    if (!resizing) return;
    const moved = openSize[0] !== resizing.from[0] || openSize[1] !== resizing.from[1];
    const corner = heldInCorner();
    resizing = null;
    delete root.dataset.resizing;
    if (moved) {
      swallowClick = true;
      const asItComes = openSize[0] === OPEN_SIZE[0] && openSize[1] === OPEN_SIZE[1];
      void api.islandSetSize(asItComes ? null : openSize).catch(() => { /* As it comes again at the next launch. */ });
    }
    // Fitted again in any case: held, the list took all the height.
    render();
    // A redraw may not come (text being composed, a tab dragged, folded while held): the window must not stay as large as the reach.
    if (corner) void fitWindowToContent(sizeBefore(), false);
  };
  const release = (event: PointerEvent): void => {
    if (resizing && event.pointerId === resizing.id) finish();
  };
  window.addEventListener("blur", finish);
  root.addEventListener("pointerup", release);
  root.addEventListener("pointercancel", release);
  root.addEventListener("lostpointercapture", release);
}

/** Touch the class only when it changes: any DOM change costs a repaint (#51). */
function setClass(open: boolean): void {
  // Away, nothing turns (#51, #173): a turning ring repaints on every frame.
  // The small island at work shows only who runs beside the mascot (21/12).
  const work = open || smallNow() ? "" : readingNow() ? " island--reading" : "";
  const name = `island tone-${tone}${open ? " island--open" : ""}${!open && standing() ? " island--standing" : ""}${cutout ? " island--cutout" : ""}${!open && smallNow() ? " island--small" : ""}${away || atRest() ? " island--away" : ""}${breathing && root.classList.contains("island--near") ? " island--near" : ""}${work}`;
  if (root.className !== name) root.className = name;
  if (root.dataset.position !== position) root.dataset.position = position;
}

// ---------------------------------------------------------------------------
// Rendering

function reveal(): void {
  // A new install: the island opens by itself, once, on Home with the first steps (#264). Not
  // while nobody looks: open, every event would redraw it (#51); it waits for them to be back.
  // Nor while it lands: measured mid-squash, its window would be fitted to a squashed island.
  // On macOS a click elsewhere folds it, as one opened by a click; elsewhere, without the
  // keyboard (ADR 0006: it never takes it by itself), it stays until a click in it.
  if (stepsOwed && !away && !document.body.classList.contains("arrive")) {
    stepsOwed = false;
    steps = true;
    openByItself();
  }
  if (revealed) return;
  revealed = true;
  document.body.classList.remove("waiting");
  // What came meanwhile rings now (#157).
  if (welcomeOwed) queueMicrotask(render);
}

/** Each list that scrolls, by its key and its turn: the same pull request in two lists keeps each its own place. */
function scrollKeys(root: HTMLElement): [HTMLElement, string][] {
  const seen = new Map<string, number>();
  return [...root.querySelectorAll<HTMLElement>("[data-scroll]")].map((n) => {
    const key = n.dataset.scroll ?? "";
    const nth = seen.get(key) ?? 0;
    seen.set(key, nth + 1);
    return [n, `${key} ${nth}`];
  });
}

const pointer = watchPress(root, window, render);

function render(): void {
  // A character being composed in the box or a notice's field: the island is drawn once it is done.
  if (askComposing() || fieldComposing()) return;
  // The sidebar's line being dragged: the island is drawn once it is let go.
  if (sideDragging()) return;
  // Nor under your click: the button you press would go before you let it go (#305).
  if (pointer.holds()) return;
  // Nothing to ask anymore (#265): what it named all ended, the update went, or a card came first.
  if (updateAsk && !updateAskable()) updateAnswered();
  // A card waits on the user: it cannot wait for the opening screen.
  if (snapshot.approvals.length > 0) reveal();
  const pending = new Set(snapshot.approvals.map((a) => a.request_id));
  dismissed = new Set([...dismissed].filter((id) => pending.has(id)));
  pruneSelections(new Set(cardIds()));
  updateTone();
  const busy = atWorkNow() > 0 || jiraBusy() !== null;
  setBusy(busy);
  // The cube's look (22/12): broken for a failure, hopping for what waits for you, writing code while one works.
  setState(tone, busy);
  atlantisNow = watchedNow();
  atlantisRuns = atlantisNow.filter(runsForYou).length;
  if (welcomeOwed && revealed && soundReady && !away) {
    // Back, and something came (#157): one soft sound, once, and the mascot jumps.
    welcomeOwed = false;
    bounce = { tone: "pink" };
    ringWelcome();
  }

  const mode = modeNow();
  // A card seen again is new to the eye: it waits its moment anew (#256).
  if (!document.querySelector(".card.approval, .fl-balloon--card")) cardsOutOfSight();
  const stand = activeNotices();
  if (mode === "open" && view === "jira") sawJira();
  const waiting = waitingNow(stand);
  if (mode === "open" && view !== null) {
    talkOpen = false;
    // Opened from the pill at once, not through the talk: back to the middle.
    root.style.translate = root.style.transformOrigin = "";
    floatClear();
    drawOpen(view, waiting);
  }
  else drawClosed(mode === "open" ? "folded" : mode, stand, waiting);
  inSight(remindersDrawn(mode));
  drawnMode = mode;
  breathe();
  if (!away) onBeat(root);
  restSoon();
  // The tour lies over the open island: closed, it counts as seen; a card that came goes first, and the tour waits for the next open.
  if (touring()) {
    if (mode !== "open") endTour(true, false);
    else if (cardIds().length > 0) endTour(false);
    else tourDrawn();
  }
  if (meeting()) {
    // Closed, it is over; a card that came goes first, and it waits for the next open.
    if (mode === "open" && cardIds().length === 0) meetDrawn();
    else {
      endMeet();
      if (mode !== "open") void api.youSet(null, null).catch(() => { /* Asked again at the next open. */ });
    }
  }
}

/** Closed, with no agent at work, nothing waiting for you, no Atlantis run and the mouse far, the island rests in a while. */
function restSoon(anew = false): void {
  restWhen(drawnMode === "folded" && !away && !pointerIn && !mouseNear() && tone !== "amber" && atlantisRuns === 0 && atWorkNow() === 0 && jiraBusy() === null && !botBusy() && !readingNow(), anew);
}

/** How it was last drawn: another way, its content comes in softly. */
let drawnMode: Mode | null = null;

/** The soft sound of coming back; under a louder one it waits for that one to end. */
function ringWelcome(): void {
  if (!hears("pink") || playSound("pink")) return;
  window.setTimeout(() => {
    if (!away) playSound("pink");
  }, 2500);
}

/** Where each list is scrolled, read before a redraw takes nodes it keeps (a note's pictures) out of the old one. */
function scrollsNow(): Map<string, number> {
  const scrolled = new Map<string, number>();
  for (const [n, key] of scrollKeys(root)) scrolled.set(key, n.scrollTop);
  return scrolled;
}

/** A redraw (any agent event) must not scroll the user back to the top. */
function keepScroll(draw: () => void, scrolled = scrollsNow()): void {
  draw();
  for (const [n, key] of scrollKeys(root)) {
    const top = scrolled.get(key);
    if (top) n.scrollTop = top;
  }
}

/** The pill's lines take turns only while one is in sight and somebody looks (#51). */
function setTurning(on: boolean): void {
  if (on) turnTimer ??= window.setInterval(() => turn(root), TURN_MS);
  else {
    window.clearInterval(turnTimer);
    turnTimer = undefined;
  }
}

/** The closed island: its pill and, under it, the peek or the card it grew into. */
function drawClosed(mode: "folded" | "peek" | "card", stand: ViewNotice[], waiting: Waiting): void {
  // Opened again, it starts anew.
  view = null;
  // The update's question was for that look (#265): the pill asks again.
  updateAsk = false;
  lit = new Set();
  if (!minimized) prOpen = cameFrom = null;
  if (!undo?.closed) undo?.end();
  if (!minimized) tasksClosed();
  if (homeAt !== null) {
    sawDay(homeAt);
    homeAt = null;
    if (!minimized) homeClosed();
  }
  for (const key of reviewsSeen) arrived.delete(key);
  reviewsSeen.clear();
  if (!minimized) focus = null;
  const card = mode === "card" || (mode === "peek" && cardUp());
  // A click on the card keeps it armed; the talk keeps Rust telling of the click outside that puts it away.
  if (!card) setPinned(talkOpen);
  setClock(false);
  window.clearTimeout(sayTimer);
  window.clearTimeout(botTimer);
  sayTimer = undefined;
  // Under a card, what came speaks once the card is gone; its seconds count from when it is drawn (#258).
  const fresh = !card && arrivals.saying?.start === null;
  if (card) arrivals = covered(arrivals);
  else {
    arrivals = drawn(arrivals, Date.now());
    if (arrivals.saying && Number.isFinite(ends(arrivals.saying))) sayTimer = window.setTimeout(render, ends(arrivals.saying) - Date.now());
  }
  const phrase = card ? null : phraseNow(stand);
  // Nothing else out: now and then the mascot says something by itself (20/12).
  const idleFree = mode === "folded" && !phrase && !away && !standing() && isLively() && talksOn;
  if (!idleFree && idleUntil() !== null) idleHush(Date.now());
  const idle = idleFree ? idleSay(true, Date.now(), idleNow) : null;
  const idleNew = idle !== null && idle !== idleSeen;
  idleSeen = idle;
  if (fresh || idleNew) restSoon(true);
  // A phrase comes: the mascot turns to it, and hops only for what went well (#254).
  if (fresh && phrase) bounce = { tone: phrase.tone, good: phrase.notices.every((n) => n.github?.kind === "approved") || undefined };
  // Who works (#226): worked out once for this draw, its key included.
  refreshSigns(Date.now());
  const side = standing();
  const count = waiting.lines.length;
  const small = smallNow();
  const floats = small && position === "top";
  if (!floats) floatClear();
  if (mode !== "peek" || !small || !musicWingKey() || undoInTalk()) mini = miniWide = false;
  if (miniDrawn && !mini && talkOpen) talkFocus = true;
  miniDrawn = mini;
  setTurning(mode === "folded" && !away && !phrase && !side && !cutout && count > 1);
  if (mode === "folded") {
    // Same pill: paint nothing. Each paint with the screen locked keeps WebKit
    // retrying to free its buffers, which costs ~1% CPU until unlock (#51).
    // Nobody looking, it is drawn once more (a phrase goes) and then waits as
    // it is until somebody is back (#157).
    const key = `${phrase?.id ?? ""}|${idle ?? ""}|${floats ? `${floatKey()}|${sayNext ?? ""}` : ""}|${foldedKey(phrase, waiting)}`;
    if (away && folded !== null && (awayDrawn || folded === key)) {
      awayDrawn = true;
      return;
    }
    if (folded === key) return;
    awayDrawn = away;
    folded = key;
  } else folded = null;

  const before = sizeBefore();
  setClass(false);
  // The JiraBot at work (#313): its face, with what it does when nothing waits for you.
  const bot = jiraBusy();
  // What just came is said out of the island (19/12), by who tells it: a conversation's critter for its own, else the mascot. At the side the pill has its balloon.
  const said: Teller | null = floats ? null : phrase && !side ? teller(phrase.notices) : idle ? { kind: "mascot" } : null;
  const telling = said?.kind === "chat" ? snapshot.sessions.find((s) => sessionKey(s) === said.key) : undefined;
  // Its conversation gone from the list: the mascot says it.
  const who: Teller | null = said?.kind === "chat" && !telling ? { kind: "mascot" } : said;
  const cameOut = who !== null && !sameTeller(toldBy, who);
  const back = mascotBack(toldBy, who);
  toldBy = who;
  // One mascot: in the island, or out with what it says, its room kept.
  const mascotEl = mascotNode();
  if (cameOut && who?.kind === "mascot") comeTalk();
  // On the small island at the top (21/12) who tells comes out over the desktop, and the mascot's wing closes while it is out.
  const fl = floats ? floatNow(card, phrase) : null;
  const meOut = floats && fl?.out.who === "mascot";
  const wasAt = floats && root.contains(mascotEl) ? mascotEl.getBoundingClientRect() : null;
  const here = floats ? (meOut ? mascotGap(0) : mascotAway(mascotEl) ? mascotGap((mascotEl as HTMLElement).offsetWidth) : mascotEl)
    : who?.kind === "mascot" ? mascotGap(MASCOT_SIZE[mascotSize].width) : back ? backIn(mascotEl) : mascotEl;
  // Lying, its words: what waits in turns, or that all is good.
  const words = side || cutout ? []
    : count === 0 ? (bot ? [botSign(bot, true, goToJira)] : [el("span", "calm", t("needs.none"))])
    : mode === "folded" ? [turns(waiting.lines)] : [el("span", "calm", t("needs.count", count))];
  const node = el("div", side ? "side-pill" : words.length > 0 ? "notch notch--say" : "notch");
  // The small island keeps only the mascot and the music's cover: the rest comes under the pointer.
  const signs = small ? [] : [
    ...(count > 0 ? [waitingBadge(count, waiting.tone)] : []),
    ...(bot && (count > 0 || side || cutout) ? [botSign(bot, false, goToJira)] : []),
    // Who works (#226): their icons, or the mascot's dots.
    ...workNodes(),
    // Atlantis running (#173): a click opens its section.
    ...(atlantisRuns > 0 ? [atlantisSign(atlantisRuns, openFirstRun)] : []),
    ...(musicKey() ? [musicBars(goToMusic)] : []),
  ];
  // No number on the mascot (20/12): what waits comes out in a balloon, and what you set aside is not marked.
  if (small) {
    splitAtCamera(node, [seat(here, null), ...tinyRunning(bot)], musicWingKey() ? [musicWing(goToMusic, showMini)] : []);
    node.classList.toggle("no-music", !musicWingKey());
  }
  else if (cutout && !side) splitAtCamera(node, [here], signs);
  else node.append(here, ...words, ...signs);
  // Reading: eyes toward the dots, beside the mascot or, at the side, under it; the small island only shows who runs (21/12).
  setReading(readingNow() && !small, side);

  const top = el("div", side ? "side-row" : "closed");
  top.append(node);
  if (phrase && side) {
    // At the side, a balloon in its color (#183).
    const say = el("div", "side-balloon");
    say.style.setProperty("--tone", `var(--tone-${phrase.tone})`);
    say.append(...lineSaid(phrase));
    top.append(say);
  } else if (phrase && who) {
    const teller = telling ? sessionCritter(telling, chatNumber(telling), undefined, 33) : mascotEl;
    top.append(outBalloon(teller, lineSaid(phrase, telling !== undefined), `var(--tone-${phrase.tone})`, cameOut, arrivals.waiting.length, () => openPhrase(phrase), () => {
      const keys = new Set(activeNotices().map((n) => n.key));
      arrivals = skip(arrivals, Date.now(), (key) => keys.has(key));
      render();
    }));
  } else if (idle && who) {
    top.append(outBalloon(mascotEl, [el("span", "say-text", idle)], "var(--tone-blue)", cameOut, 0, () => {
      idleHush(Date.now());
      openIsland();
    }, () => {
      idleHush(Date.now());
      render();
    }));
    window.clearTimeout(idleTimer);
    idleTimer = window.setTimeout(render, Math.max(0, (idleUntil() ?? 0) - Date.now()) + 30);
  }
  const cards = mode === "card" && !floats ? cardsInView() : [];
  // A conversation's card: its critter comes out beside it (19/12).
  const asking = cards.length > 0 && !side ? cardsInOrder()[0] : undefined;
  if (!asking) cardOut = null;
  const jira = jiraUp();
  const ended = mode === "card" && cards.length === 0 && !undo?.closed && !jira && !prAsks() && !reminderUp() ? jiraSays(hovered) : null;
  const created = prAsks();
  const grown = mode === "card" && floats ? floatPanel()
    : mode === "card" ? panel(cards.length > 0 ? cards : undo?.closed ? undoToast() : jira ? [jiraCard(jira, jiraActions, () => {
    foldJira();
    foldNow();
    render();
  })] : created ? [askCard(created.pull, created.login, () => {
    foldNow();
    render();
  })] : ended ? [botEnded(ended)] : reminderNow(reminderUp(), () => {
    foldReminders(render);
    foldNow();
    render();
  }))
    : mode === "peek" && mini ? (floats ? null : musicMini(goToMusic))
    : mode === "peek" ? (floats ? smallPeek() : peek(waiting.lines, newsNow(waiting), openIsland, updatePills(), [talkLine(), ...(undo?.closed ? undoToast() : [])])) : null;
  if (grown && mode === "peek" && !mini && !floats) {
    const signsRow = small ? workRow() : null;
    if (signsRow) grown.prepend(signsRow);
    if (bot) grown.prepend(botRow(bot, goToJira));
    // With its cover on the small island, the music is that cover and its box (21/12): no row here.
    if (musicSays() && !(small && musicWingKey())) grown.append(musicRow(goToMusic));
  }
  // What grows under the pill, new: it comes in softly (the prototype's peek); the pill itself never fades.
  let newPart: HTMLElement | null = null;
  if (grown) {
    if (side) {
      const body = el("div", "side-grown");
      body.append(grown);
      top.append(body);
      newPart = body;
    } else {
      top.classList.add("closed--grown");
      if (floats && mode === "peek") top.classList.add("closed--small-peek");
      if (mini) top.classList.add("closed--mini");
      if (mini && miniWide) top.classList.add("closed--mini-wide");
      newPart = asking ? cardTeller(asking, grown) : grown;
      top.append(newPart);
    }
  }
  // A phrase comes in once (#258): its words slide in and the pill glows, once.
  // Opened from the peek, the mini player keeps the island as wide (21/12).
  if (floats && mini && miniWide) top.classList.add("closed--mini-wide");
  if (fresh && phrase && !floats) {
    top.classList.add("say-enter");
    node.classList.add("say-pulse");
  }
  // Grown into a card, only its pill opens the island: a click on the card is the card's.
  (mode === "card" ? node : top).addEventListener("click", () => {
    if (phrase && side) openPhrase(phrase);
    else clickClosed(mode);
  });
  const seatWas = seatOffset();
  keepScroll(() => root.replaceChildren(top));
  slideSeat(seatWas);
  if (floats) drawFloats(fl, mode, node, here, mascotEl, wasAt, idle, idleNew);
  else root.style.translate = root.style.transformOrigin = "";
  fieldsDrawn();
  // What grows under it is as wide as it at least: its end, the mascot's, would leave the pointer that came to it.
  if (mode === "folded") root.style.setProperty("--pill-w", `${node.offsetWidth}px`);
  if (newPart && drawnMode !== mode && !reducedMotion.matches) {
    newPart.animate([{ opacity: 0, transform: "translateY(-6px)" }, { opacity: 1, transform: "none" }], { duration: 280, delay: 100, easing: "ease", fill: "backwards" });
  }
  void fitWindowToContent(before, drawnMode === "open");
}

/** One of yours just opened, asking who reviews it (decision 64); with GitHub off, none. */
const prAsks = (): ReturnType<typeof askUp> => (github?.enabled ? askUp(shownAccounts(github.accounts)) : null);

/** The JiraBot's balloon (#313), for its seconds from when it is drawn; under the pointer it stays. */
function botEnded(item: JiraItem): HTMLElement {
  const { left, fresh } = jiraTelling();
  if (left > 0) botTimer = window.setTimeout(render, left + 20);
  return botBalloon(item, fresh, jiraActions, () => {
    jiraTold();
    foldNow();
    render();
  });
}

/** What comes out of the small island at the top (21/12), and how the mascot tells it when it is its own. */
interface FloatOut {
  out: Out;
  tell: Tell | null;
}
const CHAT_STATES: Partial<Record<Tone, ChatTells["state"]>> = { green: "done", amber: "wait", red: "fail" };

/** When each conversation last moved as its name was asked for. */
const namedAt = new Map<string, number>();
const MAX_NAMED = 200;
/** A conversation by its name: its title, or what you asked. The list is read again only once it moved, not at every draw. */
function chatName(session: SessionView): string {
  const { agent, session_id: id } = session.key;
  const key = sessionKey(session);
  const moved = namedAt.get(key) !== session.last_event_ms;
  if (namedAt.size > MAX_NAMED) namedAt.clear();
  if (moved) namedAt.set(key, session.last_event_ms);
  return firstLine(titleOf(session, moved ? listedOf(agent, id, render) : knownOf(agent, id)), 80);
}

/** What a conversation tells in its own words (28/12): one outside Ferlo by its session, one asked here by its request; `null`, not a conversation's. */
function chatTells(notice: ViewNotice): ChatTells | null {
  const state = CHAT_STATES[notice.tone];
  if (!state) return null;
  const { session } = notice;
  if (session) {
    const { receipt } = session;
    const step = state === "fail" && session.current ? stepSaid(fromRust(session.current)) : "";
    const sub = state === "wait" ? session.notification : step ? t("out.stoppedAt", step) : null;
    return { name: chatName(session), state, where: notice.detail, ...(sub ? { sub } : {}), ...(state === "done" && receipt ? { took: receipt.took_ms, files: receipt.files } : {}) };
  }
  const id = /^request:(.*)/.exec(notice.key)?.[1];
  const record = id === undefined ? undefined : requestById(id);
  if (!record) return null;
  return {
    name: chatOf(record.id)?.name ?? firstLine(record.prompt, 80),
    state,
    sub: state === "fail" ? failureText(record) : firstLine(record.answer, 120),
    where: notice.where ?? "",
    ...(record.ended_ms === null ? {} : { took: record.ended_ms - record.started_ms }),
    files: record.files.length,
  };
}

/** Its critter; its conversation gone from the list, its guide's. */
function tellerOf(notice: ViewNotice, state: ChatTells["state"]): HTMLElement {
  const session = notice.session ?? snapshot.sessions.find((s) => s.key.agent === notice.agent && s.key.session_id === notice.conversation);
  const agent = notice.agent ?? "";
  return session ? critter(guideKind(agent), state, agentColor(agent), 22, chatNumber(session), seedOf(session.key.session_id)) : critter(guideKind(agent), state, agentColor(agent), 22, 0, seedOf(agent));
}
const TELL_OF: Partial<Record<Tone, Tell>> = { green: "done", blue: "rev", amber: "warn", red: "fail" };
const warnedKey = (w: { about: string; title: string }): string => `${w.about}:${w.title}`;
/** What is out besides the phrase, for the folded island's key. */
const floatKey = (): string => `${cleanupWarned().filter((w) => !warnedAway.has(warnedKey(w))).map((w) => `${warnedKey(w)}:${w.small}:${w.rows ?? ""}`).join()}|${obsSaid && Date.now() < obsSaid.until ? obsSaid.item.id : ""}|${away ? "" : credNow()?.key ?? ""}`;

/** The credential out now: a sensitive one goes once its seconds pass; a critical one stays until answered. */
function credNow(): Found | null {
  while (creds[0] && credShown?.key === creds[0].key && Date.now() >= credShown.until) {
    creds.shift();
    credShown = null;
  }
  return creds[0] ?? null;
}

/** New ones a bot found: out of the small island, unless its own page is open on them. */
function credsCame(bot: Found["bot"], found: Found[]): void {
  const fresh = siftSeen(bot, found);
  if (fresh.length === 0 || (modeNow() === "open" && view === (bot === "obs" ? "notes" : "jira"))) return;
  creds = [...creds, ...fresh.filter((one) => !creds.some((c) => c.key === one.key))].sort((a, b) => Number(b.critical) - Number(a.critical));
  render();
}

/** Answered: "Ver ›" opens where it is listed; "Depois" leaves it there, said by the mascot. */
function credDone(found: Found, see: boolean): void {
  creds = creds.filter((one) => one.key !== found.key);
  credShown = null;
  if (!see) {
    sayNext = t(found.bot === "obs" ? "cred.laterNotes" : "cred.laterJira");
    render();
    return;
  }
  if (found.bot === "obs") openOn("notes");
  else goToJira();
  window.dispatchEvent(new CustomEvent(found.bot === "obs" ? "ferlo:notes-view" : "ferlo:jira-view", { detail: found.bot === "obs" ? "health" : "alerts" }));
  render();
}

/** What a phrase says and who tells it: a conversation in its own words, several by their names, a pull request by its title. */
function phraseSaid(phrase: Phrase & { id: string; tone: Tone }): FloatOut {
  const ignore = (): void => {
    const keys = new Set(activeNotices().map((n) => n.key));
    arrivals = skip(arrivals, Date.now(), (key) => keys.has(key));
    render();
  };
  // Under the pointer it stays; let go, a little more (21/12).
  const hold = (on: boolean): void => {
    arrivals = holdSaid(arrivals, on, Date.now());
    if (!on) render();
  };
  const more = arrivals.waiting.length;
  const go = (): void => openPhrase(phrase);
  const chats = phrase.many ? [] : phrase.notices.flatMap((n) => {
    const chat = chatTells(n);
    return chat ? [{ chat, who: tellerOf(n, chat.state), go: () => {
      quiet();
      goTo(n);
    } }] : [];
  });
  const [one] = chats;
  if (one && phrase.notices.length === 1) return { out: { ...chatOut(phrase.id, one.chat, more, go, ignore, hold), who: one.who, badge: one.chat.state }, tell: null };
  if (one && chats.length === phrase.notices.length) return { out: { ...chatsOut(phrase.id, chats, more, go, ignore, hold), who: "mascot" }, tell: "done" };
  const parts = sayLine(phrase, pullByUrl);
  const base = phraseOut(phrase.id, parts, `var(--tone-${phrase.tone})`, more, go, ignore, hold);
  const [first] = phrase.notices;
  // Approved is a joy, not a question.
  const joy = phrase.notices.every((n) => n.github?.kind === "approved");
  return { out: { ...(first && phrase.notices.length === 1 ? pullOut(base, first, parts) : base), who: "mascot" }, tell: joy ? "pr" : TELL_OF[phrase.tone] ?? "sent" };
}

/** The same on one line, for the bigger island and the side. */
const lineSaid = (phrase: Phrase & { id: string; tone: Tone }, alone = false): HTMLElement[] => outLine(phraseSaid(phrase).out, sayLine(phrase, pullByUrl), alone);

/** Out of the small island at the top (21/12): a card first (an approval, the JiraBot, your new PR, a reminder); else the phrase on screen, the ObsidianBot's answer, a warning. */
function floatNow(card: boolean, phrase: ReturnType<typeof phraseNow>): FloatOut | null {
  const hooks: OutHooks = {
    render,
    finish: (text) => {
      sayNext = text;
    },
    fold: () => {
      // The talk open over it stays (23/12).
      if (!talkOpen) foldNow();
      render();
    },
  };
  if (card) {
    const first = cardsInOrder().find((a) => !dismissed.has(a.request_id));
    if (first) {
      const { agent, session_id } = first.session;
      const session = snapshot.sessions.find((s) => s.key.agent === agent && s.key.session_id === session_id);
      // No conversation of its own: its model's face (P:4716).
      const who = session ? sessionCritter(session, chatNumber(session)) : agentIcon(agent, undefined, "wait", 22);
      const more = snapshot.approvals.filter((a) => !dismissed.has(a.request_id)).length - 1;
      // Not now: it keeps waiting, in Início and its conversation.
      const ignore = (): void => {
        dismissed.add(first.request_id);
        hooks.fold();
      };
      return { out: { ...approvalOut(first, session ? chatName(session) : "", more, () => goToCards(first.request_id), { ...hooks, fold: ignore }), who, badge: "wait", color: "var(--tone-amber)" }, tell: null };
    }
    const jira = jiraUp();
    if (jira) {
      return { out: jiraOut(jira, true, goToJira, { ...hooks, fold: () => {
        foldJira();
        hooks.fold();
      } }), tell: null };
    }
    const created = prAsks();
    if (created) return { out: { ...prOut(created.pull, created.login, hooks), who: "mascot" }, tell: "pr" };
    const said = jiraSays(hovered);
    if (said) {
      const { left } = jiraTelling();
      window.clearTimeout(botTimer);
      if (left > 0) botTimer = window.setTimeout(render, left + 20);
      return { out: jiraOut(said, false, jiraActions.go, { ...hooks, fold: () => {
        jiraTold();
        hooks.fold();
      } }), tell: null };
    }
    const task = reminderUp();
    if (task) {
      return { out: { ...reminderOut(task, dueTasks().length - 1, () => goToTask(task), { ...hooks, fold: () => {
        foldReminders(render);
        hooks.fold();
      } }), who: "mascot" }, tell: "warn" };
    }
    return null;
  }
  // A question stays for as long as it takes: what else comes out goes over it, and it comes back after.
  return (phrase && !arrivals.saying?.entry.stays ? null : warnNow(hooks)) ?? (phrase ? phraseSaid(phrase) : null);
}

/** A credential a bot found, the ObsidianBot's answer, memory or disk near the limit. */
function warnNow(hooks: OutHooks): FloatOut | null {
  const cred = away ? null : credNow();
  if (cred) {
    if (credShown?.key !== cred.key) {
      credShown = { key: cred.key, until: cred.critical ? Infinity : Date.now() + CRED_MS };
      // Once, as it comes (the plan's 18/12 rule).
      if (soundReady) playSound(cred.critical ? "red" : "amber");
    }
    if (Number.isFinite(credShown.until)) {
      window.clearTimeout(credTimer);
      credTimer = window.setTimeout(render, Math.max(0, credShown.until - Date.now()) + 30);
    }
    // Under the pointer a sensitive one stays; let go, its seconds again.
    const hold = (on: boolean): void => {
      if (!credShown || cred.critical || credShown.key !== cred.key) return;
      credShown.until = on ? Infinity : Date.now() + CRED_MS;
      if (!on) render();
    };
    return { out: credOut(cred, () => credDone(cred, true), () => credDone(cred, false), hold), tell: null };
  }
  if (obsSaid && Date.now() < obsSaid.until) {
    const { item } = obsSaid;
    const go = (): void => {
      obsSaid = null;
      openOn("notes");
    };
    return { out: obsOut(item, go, { ...hooks, fold: () => {
      obsSaid = null;
      render();
    } }), tell: null };
  }
  const warned = cleanupWarned().find((w) => !warnedAway.has(warnedKey(w)));
  if (warned) {
    return { out: { ...warnedOut(warned, () => goToCleanup(warned.about), () => pick("agents"), { ...hooks, fold: () => {
      warnedAway.add(warnedKey(warned));
      render();
    } }), who: "mascot" }, tell: "warn" };
  }
  return null;
}

/** The small island at the top (21/12): what is out over the desktop, the mascot's own line, the mini player, and the camera kept in the middle. */
function drawFloats(fl: FloatOut | null, mode: "folded" | "peek" | "card", node: HTMLElement, here: Element, mascotEl: Element, wasAt: DOMRect | null, idle: string | null, idleNew: boolean): void {
  const seatEl = node.querySelector(".mascot-seat");
  if (fl?.out.who === "mascot") mascotOut(mascotEl, wasAt, fl.tell);
  else if (mascotAway(mascotEl)) mascotHome(mascotEl, here);
  showOut(fl?.out ?? null, seatEl);
  miniOut(mode === "peek" && mini ? musicMini(goToMusic) : null, node.querySelector(".music-wing"));
  const idleLeft = Math.max(0, (idleUntil() ?? 0) - Date.now());
  const seatNow = (): Element | null => root.querySelector(".mascot-seat");
  if (seatEl && sayNext) speak(sayNext, seatNow, true);
  else if (seatEl && idle && idleLeft > 0) {
    // Its line under it, in the island; a little hop as it says it.
    speak(idle, seatNow, false, idleLeft);
    if (idleNew) moveNow("pip");
    window.clearTimeout(idleTimer);
    idleTimer = window.setTimeout(render, idleLeft + 30);
  }
  sayNext = null;
  // The camera stays in the middle (21/12): the island moves by half what its wings differ.
  const left = node.querySelector<HTMLElement>(".cutout-left")?.offsetWidth ?? 0;
  const right = node.querySelector<HTMLElement>(".cutout-right")?.offsetWidth ?? 0;
  const shift = cutout ? (right - left) / 2 : 0;
  root.style.translate = shift ? `${shift}px 0` : "";
  // It breathes round the camera, not round its own middle.
  root.style.transformOrigin = shift ? `calc(50% - ${shift}px) 0` : "";
}

/** A card on the small island at the top: only what is not out in a balloon (the rule saved, the undo). */
function floatPanel(): HTMLElement | null {
  const note = savedNote();
  const items = [...(note ? [note] : []), ...(undo?.closed ? undoToast() : [])];
  return items.length > 0 ? panel(items) : null;
}

/** The peek on the small island at the top (21/12): who runs, by its title; the line to Ferlo; "Ver tudo". */
function smallPeek(): HTMLElement {
  const node = el("div", "peek peek--small");
  const say = smallRunning();
  if (say) {
    const line = el("span", "peek-running", say[0]);
    line.title = say[1];
    node.append(line);
  }
  node.append(...updatePills(), talkLine(true), ...(undo?.closed ? undoToast() : []), button("peek-see", `${t("peek.all")} ›`, () => openOn("notices")));
  return node;
}

/** Who runs, by its title, in the small island's peek: its line and, whole, its title; none, nobody. */
function smallRunning(): [string, string] | null {
  const chats = byStart(snapshot.sessions.filter((s) => s.state === "working" || s.state === "thinking"));
  const names = chats.map((s) => `${s.cwd?.split(/[\\/]/).filter(Boolean).at(-1) ?? agentName(s.key.agent)} · ${s.prompt ?? sessionLabel(s)}`);
  const bot = jiraBusy();
  if (bot) names.push(`${t("tabs.jira")} · ${bot.ask}`);
  if (names.length === 0) return null;
  return [t("peek.running", names.slice(0, 2).join(", ")) + (names.length > 2 ? ` +${names.length - 2}` : ""), names.join(", ")];
}

/**
 * The small island, folded or under the pointer, and only steps came (22/12):
 * who runs says what it does and its critter up top looks it, where they are.
 * Drawn again whole, four times a second with agents at work, the peek lost
 * the pointer's hover and moved under it; folded, the critters kept the look
 * of their first step. `false` when that is not enough.
 */
function smallStepsInPlace(): boolean {
  if (away || !smallNow() || position !== "top" || (drawnMode !== "peek" && drawnMode !== "folded") || modeNow() !== drawnMode) return false;
  if (drawnMode === "peek") {
    const line = root.querySelector<HTMLElement>(".peek--small > .peek-running");
    const say = smallRunning();
    if (!root.querySelector(".peek--small") || (line === null) !== (say === null)) return false;
    if (line && say) {
      if (line.textContent !== say[0]) line.textContent = say[0];
      line.title = say[1];
    }
  }
  for (const box of root.querySelectorAll<HTMLElement>(".notch .tiny-run[data-run]")) {
    const session = snapshot.sessions.find((s) => sessionKey(s) === box.dataset.run);
    const tag = box.firstElementChild;
    if (!session || !(tag instanceof HTMLElement)) continue;
    const fresh = sessionCritter(session, chatNumber(session), undefined, 11);
    if (fresh.className !== tag.className) {
      tag.replaceWith(fresh);
      onBeat(fresh);
    } else {
      tag.title = fresh.title;
      tag.setAttribute("aria-label", fresh.title);
    }
  }
  return true;
}

/** The mascot back in the island, once (19/12). */
function backIn(mascotEl: Element): HTMLElement {
  const node = el("span", "mascot-back");
  node.append(mascotEl);
  return node;
}

/** A conversation's number under its guide, as the sidebar counts it: its critter's shape. */
function chatNumber(session: SessionView): number {
  return byUrgency(snapshot.sessions, toneOf).filter((s) => s.key.agent === session.key.agent).findIndex((s) => sessionKey(s) === sessionKey(session)) + 1;
}

/** A conversation's card with its critter out beside it, once per card (19/12). */
function cardTeller(approval: PendingApproval, card: HTMLElement): HTMLElement {
  const { agent, session_id } = approval.session;
  const session = snapshot.sessions.find((s) => s.key.agent === agent && s.key.session_id === session_id);
  const who = session ? sessionCritter(session, chatNumber(session), undefined, 33) : critter(guideKind(agent), "wait", agentColor(agent), 33, 0, seedOf(agent));
  const fresh = cardOut !== approval.request_id;
  cardOut = approval.request_id;
  return outCard(who, card, fresh, () => {
    // Not now (20/12): it keeps waiting, in Início and its conversation; the pointer on the island brings it back.
    for (const pending of snapshot.approvals) dismissed.add(pending.request_id);
    foldNow();
    render();
  });
}

/** Talk to Ferlo under the clicked island (19/12), where "nothing waits" was: one line; ↵ sends it as the box would. */
function talkLine(small = false): HTMLElement {
  const node = el("div", "peek-talk");
  const field = textField("talk", {
    placeholder: t("talk.ferlo"),
    label: t("talk.ferloLabel"),
    max: 20_000,
    // As the other chats' (23/12): ↵ sends, ⇧↵ breaks the line, and it grows with what you write.
    enterSends: true,
    onInput: () => {
      const was = field.offsetHeight;
      fitTalk(field);
      // Taller, or shorter: the window holds it, and what is out under it.
      if (field.offsetHeight !== was && drawnMode !== "open") void fitWindowToContent(undefined);
    },
    onSubmit: () => void talk(),
    // Esc clears the line and closes the talk; the conversation stays (23/12).
    onEscape: closeTalk,
  }, talkFocus);
  talkFocus = false;
  fitTalk(field);
  const send = button("btn btn-neutral peek-send", "↵", () => void talk());
  send.title = t("ask.send");
  send.setAttribute("aria-label", t("ask.send"));
  send.disabled = talking;
  // On the small island the line has no button (21/12): ↵ sends, as said under it.
  const files = attaches(field, "talk");
  node.append(...(small ? [] : [files.plus]), field, ...(small ? [] : [send]));
  // Its click is its own: not the island opening.
  node.addEventListener("click", (event) => event.stopPropagation());
  const said = heardNode(talkActions);
  // Its keys, once there is a talk to clear (21/12).
  if (small && said) {
    const foot = el("div", "peek-keys");
    const close = button("out-x peek-keys-x", "✕", closeTalk);
    close.title = t("common.close");
    close.setAttribute("aria-label", t("common.close"));
    foot.append(el("span", undefined, t("talk.keys")), close);
    const box = el("div", "peek-talkbox");
    box.append(...files.strip, node, said, foot);
    return box;
  }
  if (!said && files.strip.length === 0) return node;
  const box = el("div", "peek-talkbox");
  box.append(...files.strip, node, ...(said ? [said] : []));
  return box;
}

/** The line's rows: one to four, as many as what is written takes. */
function fitTalk(field: HTMLTextAreaElement | HTMLInputElement): void {
  if (field instanceof HTMLTextAreaElement) field.rows = Math.min(4, Math.max(1, field.value.split("\n").length + Math.floor(field.value.length / 60)));
}

/** The agents told to the model with a line, as `cortex_core::talk::MAX_AROUND`. */
const AROUND = 16;
/** What the line under the pointer does besides asking an agent (20/12). */
const talkActions: TalkActions = {
  redraw: () => render(),
  say: (text) => {
    if (!floatsNow()) return false;
    sayNext = text;
    foldNow();
    render();
    return true;
  },
  openTask: (id) => {
    openTask(id, taskActions);
    openOn("tasks");
  },
  toAgent: (prompt, agent, files, typed) => toAgent(prompt, agent, undefined, files, typed),
  jira: jiraActions,
  openBot: (conv) => {
    openBotChat(conv);
    openOn("notes");
  },
  organize: (text) => {
    openOn("notes");
    window.dispatchEvent(new CustomEvent("ferlo:bot-ask", { detail: text }));
  },
  openNote: (path) => {
    openOn("notes");
    void openNote(path);
  },
  clean: () => goToCleanup("disk"),
  toast,
  pr: (number, approve) => {
    const pull = number === null ? undefined : (github?.enabled ? shownAccounts(github.accounts) : []).flatMap(({ summary }) => [...summary.review_requests, ...summary.mine]).find((p) => p.number === number);
    if (pull) openPull(pull.url);
    else openOn("prs");
    if (approve) toast(t(pull ? "talk.approvePr" : "talk.approvePrs"));
  },
  open: (page) => (page === "ferlo" ? openFerlo() : openOn(page)),
  onTest,
  pulls: () => (github?.enabled ? shownAccounts(github.accounts) : []).flatMap(({ summary }) => [...summary.mine, ...summary.review_requests]),
  openPull: (url) => openPull(url),
  openSettings: (page) => void settingsAt(page),
  openAgent: (id) => {
    openPage(`guide ${id}`);
    openOn("agents");
  },
  openRule: (rule) => {
    openPage("security");
    spotRule(rule);
    openOn("agents");
  },
  around: () => snapshot.sessions.slice(0, AROUND).map((s) => {
    const mins = Math.max(0, Math.round((Date.now() - s.last_event_ms) / 60_000));
    const folder = s.cwd?.split(/[\\/]/).filter(Boolean).at(-1) ?? "";
    return [agentName(s.key.agent), folder, s.state, `${mins} min ago`].filter(Boolean).join(" | ");
  }),
  pull: (number) => {
    for (const { login, summary } of github?.enabled ? shownAccounts(github.accounts) : []) {
      const pull = summary.mine.find((p) => p.number === number) ?? summary.review_requests.find((p) => p.number === number);
      if (pull) return { pull, login, mine: summary.mine.includes(pull) };
    }
    return null;
  },
};

/** Sent: the island opens on the conversation, as after the box. Not sent: the box, open, says why, with what you wrote in it. */
async function talk(): Promise<void> {
  const words = fieldText("talk").trim();
  const prompt = withFiles("talk", words);
  if (!prompt || talking || !attachReady("talk", () => void talk())) return;
  const files = attached("talk");
  talking = true;
  render();
  // A reminder, the music, a question: Ferlo's own, under the line; work is asked first (21/12), sent only on a click.
  const handled = await hear(prompt, talkActions, talkModel === "none", files).catch(() => false);
  talking = false;
  if (handled) {
    attachSent("talk", files);
    if (fieldText("talk").trim() === words) dropField("talk");
  }
  render();
}

/** Work for an agent: the box sends it, as it would. `field`, the line it came from. */
/** `true` once it went to the agent. */
async function toAgent(prompt: string, agent?: RequestAgent, field?: string, files: Attached[] = [], typed = ""): Promise<boolean> {
  if (talking) return false;
  talking = true;
  const turn = ++talkTurn;
  render();
  const went = await askNow(prompt, requestsView(), sessionFolders(), agent, files, typed).finally(() => {
    talking = false;
  });
  // What you wrote meanwhile stays for the next one; so does what the box could not take.
  if (field && went !== "kept" && fieldText(field).trim() === prompt) dropField(field);
  // A click elsewhere meanwhile: the island stays folded and the keys where they went (ADR 0006); the box keeps it for later.
  if (turn !== talkTurn || went === "kept") {
    render();
    return went === "sent";
  }
  if (went === "sent") openOn("agents");
  else showBox();
  return went === "sent";
}

/** The folders the agents at work are in: the box offers them. */
function sessionFolders(): string[] {
  return [...new Set(snapshot.sessions.map((s) => s.cwd).filter((c): c is string => Boolean(c)))];
}

function panel(cards: HTMLElement[]): HTMLElement {
  const node = el("div", "panel");
  node.dataset.scroll = "panel";
  node.append(...cards);
  return node;
}

/** A phrase clicked: its notice's place, or, for several, the section that holds them (#179), each lit. */
function openPhrase(phrase: Phrase): void {
  const [one, ...more] = phrase.notices;
  quiet();
  if (one && more.length === 0) {
    goTo(one);
    return;
  }
  light(...phrase.notices.flatMap((n) => [n.key, ...(n.github ? [pullOf(n.github.url) ?? ""] : [])]));
  // Mentions, comments, assignments and merges (#260) are told only on Home.
  if (!one || phrase.many || (one.github && NOTICE_SWITCH[one.github.kind])) openOn("notices");
  else openOn(!one.github ? "agents" : isAtlantis(one) ? "atlantis" : "prs");
}

/** The open island: its sidebar and the section shown, the same size on each. */
function drawOpen(shown: Section, waiting: Waiting): void {
  // Open, nobody is out: closed again, the mascot is simply back.
  toldBy = null;
  folded = null;
  // Open, it is told there: a line on Home, a strip elsewhere.
  jiraTold();
  setTurning(false);
  // Open, the island says who works in its top line: no light round it, no reading.
  setReading(false);
  // You looked: the line empties and the groups close (#258); the phrase's color goes with it.
  quiet();
  // Told, and nothing to do about them: the day has them from now on.
  for (const map of [unseen, requestNotices]) for (const [key, notice] of map) if (!waits(notice)) map.delete(key);
  tone = colorNow(activeNotices());
  const before = sizeBefore();
  const scrolled = scrollsNow();
  const nodes = openNodes(shown, waiting);
  setClass(true);
  root.style.setProperty("--lit-since", `${litAt - Date.now()}ms`);
  // Settings' own node stays where it is: what is typed, picked or selected in it goes on.
  // So does the code beside a conversation (25/12): what you read or edit in it does not move.
  const kept = view === "settings" || codeOpen() ? nodes.find((node) => node.parentElement?.parentElement === root) : undefined;
  if (kept) {
    const body = kept.parentElement!;
    const at = nodes.indexOf(kept);
    keepScroll(() => {
      for (const old of [...body.children, ...root.children]) if (old !== kept && old !== body) old.remove();
      kept.before(...nodes.slice(0, at));
      kept.after(...nodes.slice(at + 1));
      body.after(gripNode());
    }, scrolled);
  } else {
    const body = el("div", "open-body");
    body.append(...nodes);
    keepSelection(root, () => keepScroll(() => root.replaceChildren(body, gripNode()), scrolled));
    if (view === "settings") settingsShown();
    // Opening, it comes in softly but at once: blank for a frame, the island seemed to blink (21/12).
    if (drawnMode !== "open" && !reducedMotion.matches) body.animate([{ opacity: 0.45 }, { opacity: 1 }], { duration: 220, easing: "ease-out" });
  }
  inStep(root.querySelector(".side"));
  if (!resizing) applySize();
  // Below in a long list you would not see it come, and a click outside puts it away.
  const card = view === "agents" ? (cardsInOrder()[0]?.request_id ?? null) : null;
  if (card !== null && card !== cardOnTop) root.querySelector(".main")?.scrollTo(0, 0);
  cardOnTop = card;
  // What a click led to comes into view (#255).
  if (scrollToLit) {
    scrollToLit = false;
    // The most inner one: a comment's box, in its pull request's row.
    [...root.querySelectorAll(".lit")].at(-1)?.scrollIntoView({ block: "nearest" });
  }
  if (scrollToPull) {
    scrollToPull = false;
    [...root.querySelectorAll<HTMLElement>(".pr-group")].find((row) => row.dataset.url === prOpen)?.scrollIntoView({ block: "nearest" });
  }
  if (scrollToFocus) {
    scrollToFocus = false;
    for (const card of root.querySelectorAll<HTMLElement>(".atl-card")) if (card.dataset.url === focus) card.scrollIntoView({ block: "nearest" });
  }
  setClock(!away && root.querySelector("[data-since]") !== null);
  askDrawn();
  fieldsDrawn();
  historyDrawn();
  // Answer from Home: once its history shows the reply box, the keys go there, after the history's own "‹ All".
  const reply = replyAt > Date.now() - REPLY_MS ? root.querySelector<HTMLElement>(".hist-reply .box-field") : null;
  if (reply) {
    replyAt = 0;
    queueMicrotask(() => reply.focus({ preventScroll: true }));
  }
  shellDrawn(view === "terminal" || (view === "agents" && codeTerminal()));
  if (view === "agents") codeDrawn();
  if (view === "jira") jiraDrawn(root.querySelector(".main"));
  docDrawn(root);
  musicDrawn(view === "music" || view === "notices" ? root : null, away);
  void fitWindowToContent(before);
}

/**
 * The mascot in the island's color, or a dot when the user hid it. The jump
 * is spent on the first mascot drawn after the color rose: a redraw never
 * starts it again, so it cannot loop. The mascot is one node across redraws,
 * so the lively mascot keeps its eyes (#145).
 */
function mascotNode(): Element {
  // Each design as big as the prototype's, whatever its drawing's shape (21/12).
  const width = islandWidth(mascot, MASCOT_SIZE[mascotSize].width / 30);
  const svg = livelyMascot(mascot, width);
  // On the small island it fits its wing (21/12): a wide design (the robot, 40) ran over who runs and the cover.
  // The cube takes only its middle (mascot.css): it fits as it is.
  root.style.setProperty("--seat-zoom", String(Math.min(1, (smallWing() - 2) / (mascot === "cube" ? width * CUBE_SEAT : width))));
  const node: Element = svg ?? el("span", "brand-dot");
  if (bounce) {
    const { tone: color, good } = bounce;
    bounce = null;
    if (svg) react(color, good);
    else node.classList.add("bounce");
  }
  return node;
}


/** The box open over Agents' list (#263), not over a conversation's history. */
function showBox(): void {
  justSent = null;
  if (historyOpen()) closeHistory(false);
  openOn("agents");
}

/** The conversation of the request the box just sent: Claude Code's takes the request's id until its session is told. */
const justSession = (): string | null => (justSent ? (requestById(justSent)?.session ?? justSent) : null);

/**
 * A click outside folds the island, cards included (the notch stays amber
 * while they wait), and an island opened by a click (#173).
 */
function foldAway(): void {
  // The system's folder picker took the focus: not a click elsewhere.
  if (askPicking() || attachPicking()) return;
  // A chat in use stays (23/12): an answer on its way, or a message not sent. "Minimize" folds it.
  const written = [...root.querySelectorAll<HTMLTextAreaElement>(".main textarea")].some((field) => field.value.trim() !== "" || attached(field.dataset.attach ?? "").length > 0);
  if (pinned && staysOpen(chatOpen(), chatAnswering(), written || codeUnsaved())) return;
  // Writing in the peek ends with a click elsewhere (19/12): the peek goes, what you wrote waits for the next one.
  talkTurn++;
  if (talkHeld() && document.activeElement instanceof HTMLElement) document.activeElement.blur();
  if (hovered && !pointerIn) setHovered(false);
  closeAsk();
  justSent = null;
  if (snapshot.approvals.length === 0 && !pinned) return;
  foldCards();
  foldNow();
  render();
}

/** "Minimize" (27/12): the same, from any screen, even a chat in use; an answer on its way goes on, and the next open comes back here. */
function minimize(): void {
  // What was just sent to an agent does not open it again by itself (ADR 0006).
  talkTurn++;
  closeAsk();
  foldCards();
  minimized = true;
  foldNow(true);
  render();
}

/** The cards in sight fold with the island. */
function foldCards(): void {
  // A card in another section was not seen: folded, the island grows into it.
  if (view === null || view === "agents") for (const approval of snapshot.approvals) dismissed.add(approval.request_id);
  // Under an agent's card a reminder was not in sight: it comes once that one is answered.
  if (view !== null || snapshot.approvals.length === 0) {
    // One under the other: what was in sight folds, the next one comes.
    if (jiraUp() && (view === null || view === "jira")) foldJira();
    else foldReminders(render);
  }
}

/** All reads again until it lists the conversation just started, so it comes at its top (#263): once it has one (waiting its turn, it has none), and not once it ended. */
function listJustSent(): void {
  const record = justSent ? requestById(justSent) : undefined;
  if (record?.session && record.state === "running" && !isListed(record.session)) staleAll();
}

function setHovered(inside: boolean): void {
  if (!inside) hoverTurn++;
  pointerIn = inside;
  restSoon();
  // Its grip held, it stays open though the pointer leaves it (#221).
  if (!inside && resizing) return;
  // Moved by hand, it opens once the pointer comes back to it (#184).
  if (inside && (press?.dragging || Date.now() < droppedUntil)) return;
  window.clearTimeout(hideTimer);
  hideTimer = undefined;
  if (inside) {
    // Come in over a balloon: the island breathes once the pointer is on it (21/12).
    if (!hovered && (fitting() || floatShown())) void openWhenOver();
    else if (!hovered) {
      hovered = true;
      // Come in on the small island's cover: its mini player at once (21/12).
      if (pointerFresh() && pointerSeen && over(".notch .music-wing", pointerSeen)) showMini();
      render();
      void watchCover();
    }
    return;
  }
  if (!hovered) return;
  // One short timer, only after the pointer left: brushing past the edge
  // must not fold the island, and a folded island runs no timers at all.
  const turn = hoverTurn;
  const check = async (): Promise<void> => {
    // The system says "left" when the window changes size under a still pointer (21/12):
    // folded only once the pointer is really off what is drawn, looked at again until it is.
    const at = await api.islandPointer().catch(() => null);
    if (pointerIn || turn !== hoverTurn || !hovered) return;
    if (at && overDrawn(at)) {
      hideTimer = window.setTimeout(() => void check(), HIDE_DELAY_MS);
      return;
    }
    hideTimer = undefined;
    hovered = false;
    mini = false;
    // Opened by a click, it stays as it is.
    if (modeNow() !== "open") render();
  };
  hideTimer = window.setTimeout(() => void check(), HIDE_DELAY_MS);
}

/** The window is on its way to another size: it may hold more than is drawn. */
const fitting = (): boolean => morph !== undefined || asking.length > 0;
/** The look at the pointer under way: a newer one, or a fold, ends it. */
let watchTurn = 0;
/** About three seconds of looks after the window fits. */
const AFTER_LOOKS = 15;
/** Where the web view last saw the pointer, where it sees it (not in the macOS panel, never key): when the system cannot say. */
let pointerSeen: [number, number] | null = null;
let pointerSeenAt = 0;
/** The pointer's comings and goings: a look at where it came in, answered after it left or the island folded, opens nothing. */
let hoverTurn = 0;
/** Seen just now: where the pointer comes in, not where it was last time. */
const pointerFresh = (): boolean => Date.now() - pointerSeenAt < 400;
function seePointer(at: [number, number]): void {
  pointerSeen = at;
  pointerSeenAt = Date.now();
}

/** The point is on what `selector` finds in the island. */
function over(selector: string, [x, y]: [number, number]): boolean {
  const box = root.querySelector(selector)?.getBoundingClientRect();
  return box !== undefined && x >= box.left && x <= box.right && y >= box.top && y <= box.bottom;
}

/** The look at the pointer for the cover under way: a newer one ends it. */
let coverTurn = 0;
/**
 * The macOS panel, never key, gives the page no pointer moves, so the
 * cover's and the mascot's own `pointerenter` wait for a click (21/12): while
 * the small island is under the pointer, a look now and then does it.
 */
async function watchCover(): Promise<void> {
  const turn = ++coverTurn;
  let left = 0;
  while (turn === coverTurn && hovered && smallNow() && musicWingKey() && modeNow() !== "open") {
    await new Promise((resolve) => setTimeout(resolve, COVER_LOOK_MS));
    const at = turn === coverTurn && hovered ? await api.islandPointer().catch(() => null) : null;
    if (at === null || turn !== coverTurn || !hovered) continue;
    const cover = over(".notch .music-wing", at);
    if (!mini && cover) showMini();
    // On the rest of the pill for two looks: it goes. Passing by on the way to it, it stays.
    left = mini && !cover && over(".notch", at) ? left + 1 : 0;
    if (left > 1) hideMini();
  }
}
const COVER_LOOK_MS = 150;
/**
 * The pointer came while the window holds more than the island (it shrinks,
 * and the window follows only at the end): it opens once over what is drawn,
 * looked at until the window fits again and the page has its size (20/12).
 * Then the window is the island, and the system tells when the pointer comes to it.
 */
async function openWhenOver(): Promise<void> {
  const turn = ++watchTurn;
  const still = (): boolean => turn === watchTurn && pointerIn && !hovered && !press?.dragging && Date.now() >= droppedUntil;
  // Once the window fits, a few more slow looks: the system may not say the pointer left and came back.
  let after = -1;
  while (still() && after < AFTER_LOOKS) {
    const at = (await api.islandPointer().catch(() => null)) ?? pointerSeen;
    if (!still()) return;
    if (at === null || overDrawn(at)) {
      hovered = true;
      render();
      void watchCover();
      return;
    }
    if (fitting()) await new Promise((resolve) => setTimeout(resolve, 60));
    else if (after++ < 0) {
      // The page takes the window's size a frame or so later.
      if (asked) await resized(asked);
    } else await new Promise((resolve) => setTimeout(resolve, 200));
  }
}

/** The point, in the window, is on the island. */
function overDrawn([x, y]: [number, number]): boolean {
  const box = root.getBoundingClientRect();
  return x >= box.left && x <= box.right && y >= box.top && y <= box.bottom;
}

/** You write in the peek: it stays though the pointer leaves, until the keys go elsewhere. */
const talkHeld = (): boolean => document.hasFocus() && document.activeElement instanceof Element && document.activeElement.closest(".peek-talk") !== null;

/** A click on the island keeps it open until a click outside, and takes the keys (#255); the box, open, keeps them. True when it took them. */
function pinByClick(): boolean {
  if (folded !== null || askOpen()) return false;
  setPinned(true);
  pinnedByItself = false;
  holdKeys("click", true);
  return true;
}

/** The small island's wings: the mascot and a little room, whatever the island's width. */
const smallWing = (): number => Math.round((28 * MASCOT_SIZE[mascotSize].width) / 30);

/** The mascot's size on the island (#254); true when it changed. */
function setMascotSize(size: MascotSize): boolean {
  const changed = size !== mascotSize;
  mascotSize = size;
  root.style.setProperty("--notch-height", `${MASCOT_SIZE[size].notch}px`);
  // The small island's wings: the mascot and a little room, whatever the island's width.
  root.style.setProperty("--small-wing", `${smallWing()}px`);
  return changed;
}

function setCutout(value: IslandCutout | null): void {
  cutout = value;
  if (value) {
    root.style.setProperty("--cutout-width", `${value.width}px`);
    root.style.setProperty("--cutout-height", `${value.height}px`);
  }
}

function splitAtCamera(node: HTMLElement, left: Element[], right: Element[]): void {
  const leftSide = el("div", "cutout-left");
  const rightSide = el("div", "cutout-right");
  leftSide.append(...left);
  rightSide.append(...right);
  node.classList.add("cutout-row");
  node.append(leftSide, rightSide);
}

/**
 * Who runs, beside the small island's mascot (20/12): each conversation's
 * critter, a pixel a point, and the bot's face; three at most, then "+N".
 */
function tinyRunning(bot: JiraItem | null): Element[] {
  const was = tinyShown;
  tinyShown = new Set();
  // Each pops in once (P:758), not at every draw.
  const tiny = (key: string, node: Element): HTMLElement => {
    const box = el("span", was.has(key) ? "tiny-run" : "tiny-run tiny-run--in");
    tinyShown.add(key);
    box.dataset.run = key;
    box.append(node);
    return box;
  };
  const chats = byStart(snapshot.sessions.filter((s) => s.state === "working" || s.state === "thinking"));
  const all: (() => Element)[] = [
    ...chats.map((s) => () => tiny(sessionKey(s), sessionCritter(s, chatNumber(s), undefined, 11))),
    // The bots show their filhote (P:4830).
    ...(bot ? [() => {
      const node = tiny(`jira ${bot.id}`, botKid("jira", bot.state === "changing" ? "edit" : "read", 11, bot.id));
      node.title = `${t("tabs.jira")} · ${botDoing(bot)}`;
      return node;
    }] : []),
    ...(botBusy() ? [() => {
      const node = tiny("obsidian", botKid("obs", "read", 11, 1));
      node.title = t("ag.obsidian");
      return node;
    }] : []),
  ];
  const shown = all.slice(0, MAX_TINY).map((draw) => draw());
  const more = all.length - shown.length;
  root.style.setProperty("--tiny-w", `${shown.length * TINY_W + (more > 0 ? 16 : 0)}px`);
  return more > 0 ? [...shown, el("span", "tiny-more", `+${more}`)] : shown;
}
const MAX_TINY = 3;
/** The tiny icons drawn last, by key: only a new one pops in. */
let tinyShown = new Set<string>();
/** A tiny icon and the room beside it (tags.css). */
const TINY_W = 14;

/** Where the small island's mascot is, from the island's middle: the camera's. */
function seatOffset(): number | null {
  const seatEl = root.querySelector(".mascot-seat");
  if (!seatEl) return null;
  const at = seatEl.getBoundingClientRect();
  const box = root.getBoundingClientRect();
  return at.left + at.width / 2 - (box.left + box.width / 2);
}

/** Moved (the island grew under the pointer, or who runs changed), the mascot walks there with a hop instead of jumping. */
function slideSeat(was: number | null): void {
  const now = seatOffset();
  const seatEl = root.querySelector(".mascot-seat");
  if (was === null || now === null || !seatEl || Math.abs(now - was) < 4 || reducedMotion.matches) return;
  const dx = was - now;
  seatEl.animate([
    { transform: `translateX(${dx}px)` },
    { transform: `translate(${dx / 2}px, -3px) scale(1.06, .94)`, offset: 0.55 },
    { transform: "none" },
  ], { duration: 460, easing: "cubic-bezier(.32,1.35,.48,1)" });
}

/** The small island's mascot, with how many wait on it; the pointer on it puts the mini player away. */
function seat(mascotEl: Element, badge: HTMLElement | null): HTMLElement {
  const node = el("span", "mascot-seat");
  node.append(mascotEl);
  if (badge) node.append(badge);
  node.addEventListener("pointerenter", hideMini);
  return node;
}

/** Under the small island's pointer: who runs, said in a line (their icons are up beside the mascot, 20/12), and Atlantis running. */
function workRow(): HTMLElement | null {
  const chats = byStart(snapshot.sessions.filter((s) => s.state === "working" || s.state === "thinking"));
  const names = chats.map((s) => `${s.cwd?.split(/[\\/]/).filter(Boolean).at(-1) ?? agentName(s.key.agent)} · ${sessionLabel(s)}`);
  const nodes: HTMLElement[] = [];
  if (names.length > 0) {
    const line = el("span", "peek-running", t("peek.running", names.slice(0, 2).join(", ")) + (names.length > 2 ? ` +${names.length - 2}` : ""));
    line.title = names.join(", ");
    nodes.push(line);
  }
  if (atlantisRuns > 0) nodes.push(atlantisSign(atlantisRuns, openFirstRun));
  if (nodes.length === 0) return null;
  const row = el("div", "peek-signs");
  row.append(...nodes);
  return row;
}

/** The pointer on the small island's cover: the mini player opens under it. */
function showMini(): void {
  // Something written to Ferlo in the talk, or an Undo under it: the pointer passing over the cover leaves them where they are.
  if (mini || undoInTalk() || (talkOpen && (fieldText("talk").trim() !== "" || attached("talk").length > 0))) return;
  // From the talk, the island keeps its width: the cover stays under the pointer (21/12).
  miniWide = talkOpen;
  mini = true;
  if (hovered) render();
  else setHovered(true);
}

function hideMini(): void {
  if (!mini) return;
  mini = miniWide = false;
  if (drawnMode === "peek") render();
}

function sessionLabel(session: SessionView): string {
  return session.current ?? fromRust(session.ticker.at(-1)?.label ?? stateLabel(session.state));
}

/** A ready update's pill (#265), never offered over a card: restarting would drop the agent's waiting request. */
function updatePills(): HTMLElement[] {
  if (cardIds().length > 0 || updates?.state !== "ready") return [];
  return [updatePill(updates, runningChats().length, updateClicked, () => void api.updatesWait(false).catch(() => { /* Still waiting: the × stays. */ }))];
}

/** The question has something to ask about: a ready update, no card first, and conversations or the Terminal it would stop. */
const updateAskable = (): boolean => updates?.state === "ready" && cardIds().length === 0 && (runningChats().length > 0 || shellLive());

/** The update pill's click: over the island's own conversations, or its Terminal, it asks first, on your click; else the update screen. */
function updateClicked(): void {
  if (updateAskable()) {
    updateAsk = true;
    openOn("notices");
    return;
  }
  void startUpdate(false);
}

/** Asked by Rust (#265): Settings' Update and restart, or a conversation that started as the pill was clicked. */
function askBeforeUpdating(): void {
  updateAsk = true;
  openByItself();
}

/** Open on Home without your click: it takes no keys, and lets go once what it opened for is closed, unless it was yours already. */
function openByItself(): void {
  if (!pinned) {
    setPinned(true);
    pinnedByItself = true;
  }
  openOn("notices", false);
}

function updateAnswered(): void {
  updateAsk = false;
  unpinOwn();
}

function updateQuestionBox(): HTMLElement {
  return updateQuestion(runningChats(), shellLive(), {
    now: () => {
      updateAnswered();
      void startUpdate(true);
      render();
    },
    whenDone: () => {
      updateAnswered();
      void api.updatesWait(true).catch(() => { /* No update is ready anymore: the pill went with it. */ });
      render();
    },
    notNow: () => {
      updateAnswered();
      render();
    },
  });
}

/** Opened by itself, the island lets go once what it opened for is closed: it folds once the pointer leaves. */
function unpinOwn(): void {
  if (pinnedByItself && !steps && !updateAsk) setPinned(false);
}

/** The cards as they came, the one a line led to first. */
const cardsInOrder = (): PendingApproval[] => [...snapshot.approvals].sort((a, b) => Number(b.request_id === cardFirst) - Number(a.request_id === cardFirst));

/** One card at a time; the ones after it wait in view below. "Rule saved" stays a moment on top (#256). */
function cardsInView(): HTMLElement[] {
  const note = savedNote();
  const top = note ? [note] : [];
  const [first, ...rest] = cardsInOrder();
  if (!first) return top;
  const asker = snapshot.sessions.find((s) => s.key.agent === first.session.agent && s.key.session_id === first.session.session_id);
  const card = first.questions.length > 0 ? questionCard(first, render) : approvalCard(first, mascot, render, asker ? chatName(asker) : "");
  return rest.length === 0 ? [...top, card] : [...top, card, nextUp(rest)];
}

function nextUp(rest: PendingApproval[]): HTMLElement {
  const node = el("div", "next-up");
  for (const approval of rest.slice(0, 3)) {
    const row = el("div", "next-row");
    row.append(agentIcon(approval.session.agent));
    // The agents without a glyph of their own share one: here its name tells them apart.
    if (!agentKnown(approval.session.agent)) row.append(el("span", "next-name", approval.session.agent));
    row.append(el("span", "next-text", approval.questions.length > 0 ? t("island.asks") : t("island.wants", approval.tool_name, approval.detail)));
    node.append(row);
  }
  if (rest.length > 3) node.append(el("div", "next-row next-more", t("island.more", rest.length - 3)));
  return node;
}

/** What a run's output changes in the requests' view and nothing draws while it runs: its answer so far, its step, its files (22/12). */
const OUTPUT: ReadonlySet<string> = new Set(["answer", "current", "files"]);
const drawnView = (of: RequestsView | null): string => JSON.stringify(of, (key, value: unknown) => (OUTPUT.has(key) ? undefined : value));

/** What the agents' steps leave as it was: who they are and how they stand (one marked done that asks again, in its color), the cards, what they wait on. */
const STEPS: ReadonlySet<string> = new Set(["ticker", "current", "changes", "doing", "last_event_ms"]);
const besidesSteps = (of: Snapshot): string => {
  // Rust puts the one that took the last step first: that order is no change (#316).
  const sessions = byStart(of.sessions);
  return sessions.map(toneOf).join() + JSON.stringify({ ...of, sessions }, (key, value: unknown) => (STEPS.has(key) ? undefined : value));
};

/** Home open, and only steps came: what each running one does changes in place (21/12). */
function homeStepsInPlace(): boolean {
  for (const row of root.querySelectorAll<HTMLElement>(".home-run[data-run]")) {
    const session = snapshot.sessions.find((s) => sessionKey(s) === row.dataset.run);
    const small = row.querySelector(".say-text > small");
    if (!session || !small) return false;
    const doing = agentWords(session).doing;
    if (small.textContent !== doing) small.textContent = doing;
  }
  return true;
}

/**
 * Agents open, and only steps came: in a guide's list its lines' times and
 * critters, in a conversation its "•••" line, change where they are, so
 * nothing blinks under the pointer (#316, 22/12). `false` when that is not
 * enough.
 */
function stepsInPlace(): boolean {
  if (historyOpen()) return historyStepsInPlace(liveNow(), root, render);
  if (agentsPage() === null && agentsView() !== "all") return listInPlace(agentsKit(), root);
  return false;
}

/**
 * A guide's face shows the most urgent of its conversations, in the sidebar
 * and atop its list: a step that changes it (reading, then editing) changes
 * that face alone (22/12). Drawn again whole, every agent's step blinked the
 * open island and moved what was under the pointer.
 */
function guideFacesInPlace(): void {
  for (const face of root.querySelectorAll<HTMLElement>(".model-face[data-guide]")) {
    const id = face.dataset.guide ?? "";
    const now = guideState(snapshot.sessions.filter((s) => !isTaken(s) && guideOf(s) === id).map(lookOf));
    if (face.classList.contains(`model-face--${now}`)) continue;
    const fresh = guideIcon(id, now, Number.parseFloat(face.style.getPropertyValue("--size")) || undefined);
    if (face.hasAttribute("aria-hidden")) fresh.setAttribute("aria-hidden", "true");
    face.replaceWith(fresh);
  }
}

/** Who works now, for the open island's top line. */
const atWorkNow = (): number => snapshot.sessions.filter((s) => s.state === "working" || s.state === "thinking").length;

/** "● 4 waiting for you · 3 working", or "● all good". */
function statusLine(waiting: Waiting): HTMLElement {
  const node = el("small");
  const count = waiting.lines.length;
  // Amber whatever waits (21/12): its color is in the lines themselves.
  node.append(el("span", `tone-${count > 0 ? "amber" : "green"}`, `● ${count > 0 ? t("needs.count", count) : t("needs.none")}`));
  const busy = atWorkNow();
  if (busy > 0) node.append(el("span", undefined, ` · ${t("side.working", busy)}`));
  // One line, cut when narrow: the whole of it on the pointer.
  node.title = node.textContent;
  return node;
}

/** The open island (its sidebar, its line, its section); only the section of what is not used is left out: no GitHub, no Atlantis. */
function openNodes(shown: Section, waiting: Waiting): HTMLElement[] {
  // Folded again, the tiny icons pop in again.
  tinyShown.clear();
  const accounts = github?.enabled ? shownAccounts(github.accounts) : [];
  const reviews = reviewsNow();
  const mine = accounts.reduce((n, { summary }) => n + Math.max(summary.mine_total, summary.mine.length), 0);
  const shownNow = snapshot.sessions.filter((s) => !isTaken(s));
  const agents: SideItem = { id: "agents", count: shownNow.filter((s) => critterState(s) === "wait").length, tone: "amber", live: shownNow.some((s) => s.state === "working" || s.state === "thinking") };
  // Tasks and Notes over the work's title, then Agents, PRs, Atlantis and Jira (21/12).
  const top: SideItem[] = [{ id: "tasks", count: tasksNow().tasks.filter((task) => task.when === "late" || task.when === "today").length }, { id: "notes", count: notesCount() }];
  const work: SideItem[] = [agents];
  if (accounts.length > 0) work.push({ id: "prs", count: reviews.count + mine });
  // Always there with GitHub on (21/12): its plans come in its comments.
  if (accounts.length > 0) work.push({ id: "atlantis", count: atlantisCards().length });
  const jira = jiraWaits();
  work.push({ id: "jira", count: jira ? 1 : 0, tone: jira?.state === "asking" ? "amber" : "blue", live: jiraBusy() !== null });
  agents.fold = { open: !agentsFolded(), toggle: () => foldAgents(render) };
  if (!agentsFolded()) agents.under = agentsBox(agentsKit(), shown === "agents");
  // Its section gone (GitHub turned off, say): Home, always there.
  const section = shown === "notices" || shown === "ferlo" || shown === "terminal" || shown === "cleanup" || ((shown === "catalog" || isNewSection(shown)) && onTest()) || shown === "settings" || (shown === "music" && musicThere()) || [...top, ...work].some((item) => item.id === shown) ? shown : "notices";
  view = section;
  const over: HTMLElement[] = [];
  // What happened is seen on its own page (19/12).
  if (section === "notices") homeAt = homeFeed() ? Date.now() : homeAt;
  else if (cameFrom && cameFrom !== section) {
    const to = cameFrom;
    over.push(keepFocus(button("main-back", `‹ ${t(`tabs.${to}`)}`, () => pick(to)), "main back"));
  }
  let body: HTMLElement;
  if (section === "settings") body = settingsNode([...over, ...stoppedLine(), ...reminderStrip()]);
  else {
    body = el("div", `main main--${section}`);
    body.dataset.scroll = `main ${section}`;
    body.append(...over, ...sectionItems(section, accounts, reviews, waiting));
  }
  // What is open shows beside the list (20/12): a task, or a step of it; a note; a Jira card or page.
  const beside = section === "tasks" ? taskPanel(taskActions) : section === "notes" ? notePanel(noteActions) : section === "jira" ? jiraPanel() : section === "catalog" ? catalogPanel(catalogFacts(), catalogActions) : section === "agents" && historyOpen() ? codePanel() : null;
  panelWide = !beside ? 0 : section === "agents" ? codeWidth() : PANEL_W;
  if (beside) body.classList.add("main--beside");
  else panelGone();
  // Drawn again while it comes in (what it reads arrives, a step), it goes on coming in from where it was:
  // without its motion, it showed whole at once, or blank for a frame first (22/12).
  if (entering) enteredAt = performance.now();
  entering = false;
  const since = Math.round(performance.now() - enteredAt);
  body.classList.toggle("main--enter", since < ENTER_MS);
  if (since < ENTER_MS) body.style.setProperty("--enter-since", `${-since}ms`);
  return [
    ...(onTest() ? [testBar(leaveTest)] : []),
    ...sidebar({
      fresh: onTest() ? [{ id: "catalog" }, { id: "sheets" }, { id: "flows" }, { id: "rooms" }] : [],
      mascot: mascotNode(),
      touch: () => {
        poke();
        openFerlo();
      },
      suggest: () => suggest(),
      status: statusLine(waiting),
      home: { id: "notices", count: waiting.lines.length, tone: waiting.tone },
      top,
      work,
      tools: [{ id: "terminal", live: shellLive() }, { id: "cleanup", say: cleanupSays() }],
      foot: musicThere() ? musicFoot(section === "music", () => pick("music")) : null,
      shown: section,
      width: sideNow,
      fixed: standing(),
      pick,
      dropped: render,
    }),
    body,
    ...(beside ? [beside] : []),
    minButton(minimize),
    ...undoToast(),
  ];
}

/** A section's name, and what it shows. */
function sectionHead(section: "agents" | "prs" | "atlantis", about = t(`side.about.${section}`)): HTMLElement {
  const words = el("div");
  words.append(el("h2", undefined, t(`tabs.${section}`)), el("p", undefined, about));
  const head = el("div", "main-head");
  head.append(words);
  if (section === "prs" && github?.enabled && github.accounts.some((a) => a.summary)) head.append(whoButton(render));
  return head;
}

/** An agent stopped on a card, seen from a section that does not show it. */
function stoppedLine(): HTMLElement[] {
  const [first] = snapshot.approvals;
  if (!first) return [];
  const line = button("stopped", "", () => goToCards(first.request_id));
  line.append(...cardLine(first), el("span", "say-act", `${t("needs.answer")} ›`));
  return [line];
}

/** What a notice's box and a pull request's row may do. */
const boxActions: BoxActions = { act: actOn, pull: pullByUrl, mine: ownPull, replier: replierOf, open: openLink };

/** The hidden ones open (#308), and the ones that merged before today, until the island starts again. */
let hiddenShown = false;
let beforeShown = false;

/** The title of a part of PRs behind a click. */
function foldLine(title: string, shown: boolean, key: string, toggle: () => void): HTMLElement {
  const line = el("div", "main-title", `${title} `);
  const show = keepFocus(button("btn-text", `${t(shown ? "prs.hideAgain" : "prs.see")} ${shown ? "▴" : "▾"}`, () => {
    toggle();
    render();
  }), `prs ${key}`);
  show.setAttribute("aria-expanded", String(shown));
  line.append(show);
  return line;
}

/** PRs (#305): what asks for your review, yours, the ones that ended, and what was said on any other. */
function pullItems(accounts: ReturnType<typeof shownAccounts>, reviews: ReturnType<typeof reviewsNow>, waiting: Waiting): HTMLElement[] {
  for (const row of reviews.rows) if (row.fresh) reviewsSeen.add(row.key);
  const stand = activeNotices();
  const actions: PullActions = {
    ...boxActions,
    redraw: render,
    writer: atlantisWriter,
    reader: readerOf,
    reviewer: reviewerOf,
    shown: prOpen,
    toggle: (url) => {
      prOpen = prOpen === url ? null : url;
      scrollToPull = prOpen !== null;
      render();
    },
    notices: (url) => stand.filter((n) => n.github && pullOf(n.github.url) === url),
    done: (url) => {
      const need = waiting.needs.find((n) => n.key === url);
      return need ? () => markDone(need) : null;
    },
    lit: isLit,
  };
  const mine = accounts.reduce((n, { summary }) => n + Math.max(summary.mine_total, summary.mine.length), 0);
  const ended = endedByDay(endedPulls(), Date.now());
  const openBefore = ended.before.some((pull) => pull.url === prOpen);
  // A click from elsewhere may lead to one of them: they stay open after it.
  if (openBefore) beforeShown = true;
  const endedList = (pulls: PullRequest[]): HTMLElement => endedRows(pulls, (pull) => merged.has(pull.url), actions);
  const { listed, hidden } = quietPulls();
  const merged = new Set(accounts.flatMap(({ summary }) => summary.approved_merged.map((p) => p.url)));
  const others = waiting.needs.flatMap((need) => need.notices).filter((n) => n.github && !isAtlantis(n) && !inPulls(n.github.url));
  return [
    ...(github ? whoPanel(accounts.map(({ summary }) => summary), github.people, render) : []),
    el("div", "main-title", t("prs.review", reviews.count)),
    reviewRows(reviews.rows, reviews.more, actions),
    ...(others.length > 0 ? [el("div", "main-title", t("prs.others")), ...others.map((n) => noticeBox(n, boxActions, isLit(n.key)))] : []),
    el("div", "main-title", t("prs.mine", mine)),
    ownRows(accounts, actions),
    ...(ended.today.length > 0 ? [el("div", "main-title", t("prs.endedToday", ended.today.length)), endedList(ended.today)] : []),
    ...(ended.before.length > 0 ? [foldLine(t("prs.endedBefore", ended.before.length), beforeShown, "before", () => {
      beforeShown = !beforeShown;
      if (openBefore) prOpen = null;
    }), ...(beforeShown ? [endedList(ended.before)] : [])] : []),
    ...(listed.length > 0 ? [el("div", "main-title", t(listed.every((pull) => pull.author_bot) ? "prs.quietBots" : "prs.quiet", listed.length)), quietRows(listed, actions)] : []),
    ...(hidden.length > 0 ? [foldLine(t("prs.hidden", hidden.length), hiddenShown, "hidden", () => (hiddenShown = !hiddenShown)), ...(hiddenShown ? [quietRows(hidden, actions)] : [])] : []),
  ];
}

/** What came since you last looked, without what still waits for you. */
const newsNow = (waiting: Waiting): number => newsCount(happenedNow(dayNow().entries, waitingKeys(waiting)), dayNow().seen_ms);
const waitingKeys = (waiting: Waiting): Set<string> => new Set(waiting.needs.flatMap((need) => need.notices.map(dayKey)));

/** Home (#305, 19/12): what matters now in four cards; what waits for you that none shows, above them; what happened, a page below. */
function homeItems(accounts: ReturnType<typeof shownAccounts>, reviews: ReturnType<typeof reviewsNow>, waiting: Waiting): HTMLElement[] {
  const now = Date.now();
  const { entries, seen_ms } = dayNow();
  const told = happenedNow(entries, waitingKeys(waiting));
  const news = newsCount(told, seen_ms);
  if (homeFeed()) {
    return happenedPage(entries, told, seen_ms, news, now, {
      go: goToEntry,
      place: (entry) => {
        const place = placeOf(entry);
        return place ? `${t(`tabs.${place}`)} ›` : "GitHub ↗";
      },
      seen: () => {
        sawDay(Date.now());
        render();
      },
      redraw: render,
    });
  }
  const runs = byUrgency(snapshot.sessions.filter((s) => s.state === "working" || s.state === "thinking" || toneOf(s) === "amber"), toneOf);
  const asked = (s: SessionView): PendingApproval | undefined => snapshot.approvals.find((a) => a.session.agent === s.key.agent && a.session.session_id === s.key.session_id);
  const soon = agenda(tasksNow().tasks);
  const pulls = waiting.needs.filter((need) => need.lead.github).map((need) => need.key);
  const cards = [
    agendaCard(soon, nowHere(), () => pick("tasks"), {
      open: goToTask,
      done: (task) => void setDone(task, true, taskActions),
      later: (task) => void changeTasks({ do: "later", id: task.id, minutes: 60 }).then(render),
    }),
    runningCard(runs.map((s): Run => {
      const card = asked(s);
      const folder = s.cwd?.split(/[\\/]/).filter(Boolean).at(-1) ?? agentName(s.key.agent);
      const waits = toneOf(s) === "amber";
      const open = (): void => {
        cameFrom = "notices";
        acknowledgeSession(s);
        openConversation(s.key.agent, s.key.session_id);
      };
      // Every one that waits gets Answer (21/12): its card, or its reply box when the island runs it.
      return {
        key: sessionKey(s),
        tone: toneOf(s),
        critter: sessionCritter(s, chatNumber(s)),
        say: s.prompt ? `${folder} · ${s.prompt}` : folder,
        // What it does now, as in Agents (21/12): a step changes these words in place (#316).
        small: waits ? t("home.waiting") : agentWords(s).doing,
        open,
        answer: card ? () => goToCards(card.request_id) : waits ? () => {
          replyAt = s.request ? Date.now() : 0;
          open();
        } : undefined,
      };
    }), () => pick("agents")),
  ];
  // Always there (21/12): without an account, it says nothing asks for you.
  {
    const own = accounts.reduce((n, { summary }) => n + Math.max(summary.mine_total, summary.mine.length), 0);
    // The plans and applies going now that no notice told yet.
    const plans = atlantisNow.filter((w) => runsForYou(w) && !pulls.includes(w.pull.url)).map((w) => planLine(w.pull, () => {
      cameFrom = "notices";
      openAtlantis(w.pull.url);
    }));
    cards.push(pullsCard([...waiting.lines.filter((line) => pulls.includes(line.key)), ...plans], reviews.count + own, () => pick("prs")));
  }
  return [
    homeHead(waiting.lines.length, now),
    ...(!steps && linkDown ? [healthBanner("link", () => void api.linkTry().catch(() => { /* The next try comes anyway. */ }))] : []),
    ...(!steps && !linkDown && (hooksInstalled === false || hooksOld) ? [healthBanner(hooksOld ? "old" : "deaf", () => void settingsAt("agents"))] : []),
    ...(updateAsk ? [updateQuestionBox()] : []),
    ...updatePills(),
    ...(steps ? [firstSteps()] : []),
    homeCards(cards),
    feedLink(news, render),
  ];
}

function sectionItems(section: Exclude<Section, "settings">, accounts: ReturnType<typeof shownAccounts>, reviews: ReturnType<typeof reviewsNow>, waiting: Waiting): HTMLElement[] {
  switch (section) {
    case "agents": {
      const page = pageItems(agentsKit());
      if (page) return [...reminderStrip(), ...cardsInView(), ...page];
      // The card of the conversation open shows in it, not over it (20/12).
      const inChat = chatCards();
      // A conversation open is the page (21/12): no section head over it.
      return [...reminderStrip(), ...(historyOpen() ? [] : [sectionHead(section)]), ...(inChat.length > 0 ? [] : cardsInView()), ...agentItems(snapshot.sessions.filter((s) => !isTaken(s)).length, inChat)];
    }
    case "prs":
      return [...stoppedLine(), ...reminderStrip(), sectionHead(section), ...pullItems(accounts, reviews, waiting)];
    case "tasks":
      return [...stoppedLine(), ...reminderNow(dueTasks()[0] ?? null), ...taskItems(taskActions)];
    case "jira":
      return [...stoppedLine(), ...reminderStrip(), ...jiraItems(requestsView(), jiraActions)];
    case "notes":
      return [...stoppedLine(), ...reminderStrip(), ...notesItems(noteActions)];
    case "atlantis": {
      const cards = atlantisCards();
      return [...stoppedLine(), ...reminderStrip(), sectionHead(section, atlantisAbout(cards)), cards.length > 0 ? atlantisList(cards) : sectionEmpty(section, mascot)];
    }
    case "terminal":
      return [...stoppedLine(), ...reminderStrip(), ...shellItems()];
    case "cleanup":
      return [...stoppedLine(), ...reminderStrip(), ...cleanupItems(render, () => pick("agents"))];
    case "catalog":
      return [...stoppedLine(), ...reminderStrip(), ...catalogItems(catalogFacts(), catalogActions)];
    case "sheets":
    case "flows":
    case "rooms":
      return [...stoppedLine(), ...reminderStrip(), ...newItems(section, catalogFacts(), catalogActions)];
    case "music":
      return [...stoppedLine(), ...reminderStrip(), ...musicItems(() => void settingsAt("music"))];
    case "ferlo":
      return [...stoppedLine(), ...reminderStrip(), ...ferloPage(talkActions, ferloKit())];
    default:
      return homeItems(accounts, reviews, waiting);
  }
}

/** Each conversation on the board, by its id, as Now and a conversation open draw it. */
const liveNow = (): Map<string, Live> => new Map(snapshot.sessions.map((s) => [s.key.session_id, { tone: toneOf(s), label: stateLabel(s.state), session: s, doing: agentWords(s).doing, face: () => sessionCritter(s, chatNumber(s), undefined, 33) }]));

/** Agents: the box to start a conversation (#263), over the ones at work now or every conversation on this computer (#262); a conversation open in place of both (21/12). */
function agentItems(count: number, inChat: HTMLElement[]): HTMLElement[] {
  const just = justSession();
  // A message from the box with no conversation yet, at the top of either list until it has one.
  const pending = pendingRecords().map((record) => {
    const row = pendingRow(record, stopRequest);
    if (record.id === justSent) row.classList.add("agent-just");
    return row;
  });
  const live = liveNow();
  // A conversation opened: its history, in place of the list ("‹ Agentes" goes back).
  openWaiting(render, askOpen());
  if (historyOpen()) {
    const items = historyItems(live, dismissReview, render);
    // After what it said, before your reply.
    items.splice(Math.min(2, items.length), 0, ...inChat);
    return items;
  }
  const kit = agentsKit();
  if (agentsView() === "all") return [...boxHeld(), talkBox(kit, null), viewSwitch(count, render), ...pending, ...allItems(live, render, just)];
  const top = [...boxHeld(), talkBox(kit, null), viewSwitch(count, render), ...pending];
  // Failed, and its conversation is over: it has no row, only what it had to say.
  const here = new Set(snapshot.sessions.map(sessionKey));
  top.push(...[...unseen.values()].filter((n) => n.tone === "red" && !here.has(n.key)).map((n) => noticeBox(n, boxActions, isLit(n.key))));
  // What waits for you, then each guide's conversations, three each (21/12); the rules last.
  return [...top, ...agentsList(kit)];
}

/** The card of the conversation open (20/12): in the conversation, when the first card is its. */
function chatCards(): HTMLElement[] {
  const open = historyShown();
  const [first] = cardsInOrder();
  // A session is its agent and its id together: another agent's may have the same id.
  const agent = first?.session.agent === "claude-code" ? "claude" : first?.session.agent;
  return open && agent === open.agent && first?.session.session_id === open.id ? cardsInView() : [];
}

/** What Agents' box and pages draw with (20/12). */
function agentsKit(): Kit {
  const bot = jiraBusy();
  return {
    sessions: byUrgency(snapshot.sessions.filter((s) => !isTaken(s)), toneOf),
    face: (session, i, size) => sessionCritter(session, i, undefined, size),
    tone: toneOf,
    // Its words change in place (#316): the click takes the session as it is then.
    seen: (session) => acknowledgeSession(snapshot.sessions.find((s) => sessionKey(s) === sessionKey(session)) ?? session),
    folders: sessionFolders(),
    box: showBox,
    jira: {
      face: (size) => botFrame(face(size, bot ? "thinks" : undefined), jiraLook(), size, seedOf("jira")),
      talk: () => guideLine("jira", t("talk.ask", t("tabs.jira")), t("talk.label", t("tabs.jira")), MAX_JIRA_ASK, () => void talkToJira()),
      now: () => (bot ? botRow(bot, goToJira) : null),
      open: goToJira,
      runs: bot ? 1 : 0,
      waits: jiraWaits()?.state === "asking" ? 1 : 0,
    },
    notes: notesBotOn() ? () => pick("notes") : null,
    look: lookOf,
    chat: openConversation,
    settings: (page) => void settingsAt(page),
    toast,
    redraw: render,
    show: () => openOn("agents"),
  };
}

/** A guide's line: one field, kept through redraws, and its ↵. */
function guideLine(id: string, placeholder: string, label: string, max: number, go: () => void): HTMLElement {
  const node = el("div", "peek-talk guide-talk");
  const field = textField(`talk ${id}`, {
    placeholder,
    label,
    max,
    line: true,
    onInput: () => undefined,
    onSubmit: go,
    onEscape: () => {
      if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    },
  });
  const send = keepFocus(button("btn btn-neutral peek-send", "↵", go), `guide send ${id}`);
  send.title = t("ask.send");
  send.setAttribute("aria-label", t("ask.send"));
  send.disabled = talking;
  node.append(field, send);
  return node;
}

/** The JiraBot's line: the question goes, and its answer shows in the JiraBot; not sent (one still open, an error there), the line keeps it. */
async function talkToJira(): Promise<void> {
  const text = fieldText("talk jira").trim();
  if (!text) return;
  goToJira();
  const went = (await askJira(text, jiraActions)) !== null;
  if (went && fieldText("talk jira").trim() === text) dropField("talk jira");
  render();
}

/** The same number for the same name: the critters do not blink together. */
function seedOf(name: string): number {
  let hash = 7;
  for (const char of name) hash = (hash * 31 + (char.codePointAt(0) ?? 0)) >>> 0;
  return hash;
}

/** What a conversation's critter shows: done or failed only until you saw it (P:1540). */
const lookOf = (session: SessionView): CritterState => critterState(session, toneOf(session) === "gray");

/** The JiraBot as its face shows it: at work, asking you, or how it ended until you saw it. */
function jiraLook(): CritterState {
  const busy = jiraBusy();
  if (busy) return busy.state === "changing" ? "edit" : "read";
  const waits = jiraWaits();
  return waits?.state === "asking" ? "wait" : waits?.state === "done" ? "done" : waits?.state === "failed" ? "fail" : "idle";
}

/** A conversation's critter, the `chat`-th of its guide, named for a screen reader as the tag was. */
function sessionCritter(session: SessionView, chat: number, color = agentColor(session.key.agent), size: 11 | 22 | 33 = 22): HTMLElement {
  const node = critter(guideKind(session.key.agent), lookOf(session), color, size, chat, seedOf(session.key.session_id));
  const label = `${agentName(session.key.agent)} · ${sessionLabel(session)}`;
  node.removeAttribute("aria-hidden");
  node.setAttribute("role", "img");
  node.setAttribute("aria-label", label);
  node.title = label;
  node.dataset.chat = String(chat);
  return node;
}

/** The box, with the folders the agents at work are in to pick from. */
function box(): HTMLElement {
  return askBox(requestsView(), sessionFolders(), [jiraPuck(goToJira)]);
}
/** Agents' box only while it holds something (19/12): each guide has its own line. */
const boxHeld = (): HTMLElement[] => (askHolds() ? [box()] : []);

/** Stop on a request: one waiting leaves the queue; one running ends. */
function stopRequest(id: string): void {
  void api.requestsStop(id).catch(() => { /* It ends on its own, or with Ferlo. */ });
}

/** A reviewer's points set aside: its notice goes too. */
function dismissReview(id: string): void {
  requestNotices.delete(`request-review:${id}`);
  void api.requestsDismissReview(id).catch(() => { /* It stays: a later click tries again. */ });
}

/** Atlantis (#173): a card per pull request, one open. */
function atlantisList(cards: Watched[]): HTMLElement {
  // A pick that left the list falls back to the first card; "" keeps them all closed.
  const open = focus === "" ? null : cards.some((w) => w.pull.url === focus) ? focus : (cards[0]?.pull.url ?? null);
  const list = el("div", "atl-cards");
  const actions = {
    open: openLink,
    toggle: (url: string) => {
      focus = url === open ? "" : url;
      render();
    },
    redraw: render,
    writer: atlantisWriter,
  };
  for (const watched of cards) {
    const card = atlantisCard(watched, watched.pull.url === open, actions);
    card.classList.toggle("lit", isLit(watched.pull.url));
    list.append(card);
  }
  return list;
}

const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
type Size = { width: number; height: number };
/** The island easing between two sizes, and where it is going. */
let morph: { animation: Animation; from: Size; to: Size; spring: boolean; between: boolean } | undefined;
/** Bumped by every fit: a newer one takes over a morph mid-way. */
let fitTurn = 0;
/** The size last fitted; none yet: the first fit shows the island at once. */
let lastFit: Size | undefined;
/** The size last asked of the window: the asks run in order, so it ends there. */
let asked: Size | undefined;
/** Asks not answered yet: until then the window may still pass through each. */
const asking: Size[] = [];
async function fitWindow(size: Size): Promise<void> {
  // The size it has, nothing on the way (a redraw that kept it): no ask. Each one sets the window's frame
  // and redraws it on the main thread, four times a second with agents at work in the peek (22/12).
  if (asked && sameSize(asked, size) && asking.length === 0) return;
  asked = size;
  asking.push(size);
  try {
    if (WINDOWS) await placeInTurn(size);
    else await api.islandFit(size.width, size.height);
    // No resize reaches a page that keeps its size: who follows it (the mascot's eyes) is told.
    if (MAC) window.dispatchEvent(new Event("resize"));
  } catch (error) {
    // Not taken: the next fit asks again.
    if (asked === size) asked = undefined;
    throw error;
  } finally {
    asking.splice(asking.indexOf(size), 1);
  }
}

/**
 * WebView2 draws the page at a new window size some frames after the window
 * took it, and meanwhile the old page shows from the window's new top-left
 * corner (#301). In a bottom corner that corner moves up or left, and the
 * island hanging from the bottom would show out of its place: it is hidden
 * until the page has the new size. The grip held there changes the window
 * only when held and let go.
 */
const WINDOWS = /Windows/.test(navigator.userAgent);
/** On macOS the page keeps its width and its place on the screen, whatever the window's size (23/12, `page_origin` in cortex-core): `innerWidth` is not the window's. */
const MAC = /Mac/.test(navigator.userAgent);
/** On Windows the asks run one after the other: one that hides the island first is never overtaken. */
let fits: Promise<void> = Promise.resolve();
/** The size the window took last; none yet. */
let windowSize: Size | undefined;
/** Asks under way that hide the island: it shows again when the last ends. */
let hiding = 0;

/** A frame drawn, or a moment if frames have stopped (a hidden window). */
const frame = (): Promise<void> => new Promise((resolve) => {
  requestAnimationFrame(() => resolve());
  setTimeout(resolve, 50);
});

/** The page has the size asked, or long enough passed: the screen may have bounded the window. */
function resized(to: Size): Promise<void> {
  // What it shows did not move with the window: nothing to wait for.
  if (MAC) return Promise.resolve();
  return new Promise((resolve) => {
    const done = (): void => {
      window.removeEventListener("resize", check);
      clearTimeout(timer);
      resolve();
    };
    // Within a point: a fractional scale rounds the window to whole pixels.
    const check = (): void => {
      if (Math.abs(window.innerWidth - to.width) <= 1 && Math.abs(window.innerHeight - to.height) <= 1) done();
    };
    const timer = setTimeout(done, 250);
    window.addEventListener("resize", check);
    check();
  });
}

function placeInTurn(to: Size): Promise<void> {
  const turn = fits.then(() => placeWindow(to));
  fits = turn.catch(() => { /* The next ask runs anyway. */ });
  return turn;
}

async function placeWindow(to: Size): Promise<void> {
  // A later ask came while this one waited: the window goes there instead.
  if (to !== asked) return;
  const from = windowSize;
  if (from === undefined || !cornerMoves(position, from, to)) {
    await api.islandFit(to.width, to.height);
    windowSize = to;
    return;
  }
  if (hiding++ === 0) root.style.opacity = "0";
  try {
    // Hidden on screen before the window moves; shown once the page is drawn at its new size.
    await frame();
    await frame();
    await api.islandFit(to.width, to.height);
    windowSize = to;
    await resized(to);
    await frame();
    await frame();
  } finally {
    if (--hiding === 0) root.style.opacity = "";
  }
}

/** Under the pointer the closed island only breathes (23/12): base.css scales it by 1.07, a little past it on the way; the window holds this much, for this long after it ends. */
const BREATH_ROOM = 1.1;
const BREATH_MS = 420;
/** It breathes in now; and the window holds that. */
let breathing = false;
let breathRoom = false;
let breathTimer: number | undefined;
function breathe(): void {
  const grown = drawnMode === "open" || miniWide || root.querySelector(".closed--grown, .side-grown") !== null;
  // WebView2 blinks when a bottom corner's window grows (#301).
  const on = hovered && !grown && !away && !reducedMotion.matches && !(WINDOWS && position.startsWith("bottom"));
  if (on === breathing) return;
  breathing = on;
  window.clearTimeout(breathTimer);
  if (!on) {
    root.classList.remove("island--near");
    breathTimer = window.setTimeout(() => {
      breathRoom = false;
      if (drawnMode !== "open") void fitWindowToContent(sizeBefore());
    }, BREATH_MS);
    return;
  }
  breathRoom = true;
  void fitWindowToContent(sizeBefore());
  // The window first, then the island in it.
  breathTimer = window.setTimeout(() => root.classList.add("island--near"), BREATH_AFTER_MS);
}
const BREATH_AFTER_MS = 40;
/** A size whatever the island breathes. */
function unscaled(node: Element = root): Size {
  const { width, height } = getComputedStyle(node);
  return { width: Number.parseFloat(width), height: Number.parseFloat(height) };
}
/** Where the island is, with the room it breathes in. */
function islandBox(): DOMRect {
  const now = root.getBoundingClientRect();
  if (!breathRoom) return now;
  const { width, height } = unscaled();
  // Opening, it breathes out: its own size, no room.
  if (root.classList.contains("island--open")) return new DOMRect(now.left, now.top, width, height);
  const [x = 0, y = 0] = getComputedStyle(root).transformOrigin.split(" ").map((at) => Number.parseFloat(at));
  const more = now.width / width - BREATH_ROOM;
  return new DOMRect(now.left + x * more, now.top + y * more, width * BREATH_ROOM, height * BREATH_ROOM);
}

const fitSize = (rect: { width: number; height: number }): Size => ({
  width: Math.ceil(rect.width),
  height: Math.min(shownSize()[1], Math.ceil(rect.height)),
});
/** Room kept round what is out over the desktop (21/12): its shadow. */
const FLOAT_SLACK = 12;
/** What the window holds: the island, and what is out of it. */
function drawnRect(): { width: number; height: number } {
  const island = islandBox();
  const floats = floatRects();
  if (floats.length > 0 || root.style.translate) {
    // Out over the desktop, or the island moved off the window's middle (21/12): the window stays centered on the camera, as wide each side.
    const all = [island, ...floats.map((r) => ({ left: r.left - FLOAT_SLACK, right: r.right + FLOAT_SLACK, bottom: r.bottom + 2 * FLOAT_SLACK }))];
    const mid = window.innerWidth / 2;
    return { width: 2 * Math.max(...all.map((r) => Math.max(mid - r.left, r.right - mid))), height: Math.max(...all.map((r) => r.bottom)) };
  }
  return island;
}
const sameSize = (a: Size, b: Size): boolean => a.width === b.width && a.height === b.height;
const holds = (a: Size, b: Size): boolean => a.width >= b.width && a.height >= b.height;
/** The island's own size, without what is out of it (21/12). */
const islandSize = (): Size => fitSize(breathRoom ? unscaled() : root.getBoundingClientRect());
/** The island's size at the last fit: an ease starts from it. */
let lastIsland: Size | undefined;
/** What the island shows before a redraw: measured only while it eases. */
const sizeBefore = (): Size | undefined => (morph ? islandSize() : lastIsland);

/** An ease under way stops where it is, and does not fit the window when it would have ended. */
function stopMorph(): void {
  fitTurn++;
  morph?.animation.cancel();
  morph = undefined;
  root.classList.remove("island--morphing");
}

/**
 * Size the window to what is drawn, so no invisible area eats clicks. A
 * change of size eases (#118): the window first grows to hold both sizes,
 * the island eases from `before` to its new size (its content already laid
 * out at the final width, so nothing rewraps), and the window then shrinks
 * to fit. A redraw that keeps the destination (an agent event mid-way)
 * carries on from where the ease was. Nothing animates at rest.
 */
async function fitWindowToContent(before: Size | undefined, fromOpen = false): Promise<void> {
  if (heldInCorner()) {
    // The size held shows at once.
    stopMorph();
    // The let-go eases from the size shown.
    lastFit = fitSize(drawnRect());
    lastIsland = islandSize();
    return;
  }
  const turn = ++fitTurn;
  const running = morph;
  const elapsed = running?.animation.currentTime;
  const started = running?.animation.startTime;
  running?.animation.cancel();
  morph = undefined;
  root.classList.remove("island--morphing");
  // The island eases between its own sizes; the window holds it and what is out over the desktop (21/12).
  const to = fitSize(drawnRect());
  const isl = islandSize();
  const carryOn = running !== undefined && sameSize(running.to, isl) && typeof elapsed === "number";
  const from = carryOn ? running.from : before;
  if (from === undefined || reducedMotion.matches || sameSize(from, isl)) {
    lastFit = to;
    lastIsland = isl;
    await fitWindow(to);
    return;
  }
  const inner = root.firstElementChild ? unscaled(root.firstElementChild).width : isl.width;
  root.style.setProperty("--morph-inner", `${inner}px`);
  root.classList.add("island--morphing");
  // The closed island grows and shrinks with a spring (21/12): past its size a little, then back.
  // Not from the open island: its whole height would take the pill far past its size (21/12).
  // A redraw mid-way keeps the ease it carries on.
  const open = root.classList.contains("island--open");
  const spring = carryOn ? running.spring : !open && !fromOpen;
  // Open and staying open (a panel comes or goes, 23/12): the sidebar goes with the island's edge, not at once to where it ends.
  const between = carryOn ? running.between : open && drawnMode === "open";
  root.classList.toggle("island--between", between);
  const animation = root.animate(
    [{ width: `${from.width}px`, height: `${from.height}px` }, { width: `${isl.width}px`, height: `${isl.height}px` }],
    spring ? { duration: SPRING_MS, easing: "cubic-bezier(0.32, 1.25, 0.48, 1)", fill: "both" } : { duration: MORPH_MS, easing: "cubic-bezier(0.32, 0.72, 0, 1)", fill: "both" },
  );
  const over = (a: number, b: number): number => (spring ? Math.ceil(Math.abs(a - b) * SPRING_OVER) : 0);
  const grown = {
    width: Math.max(from.width, to.width, isl.width + over(isl.width, from.width)),
    height: Math.max(from.height, to.height, isl.height + over(isl.height, from.height)),
  };
  // Held where it is until the window can show the new size. A window that
  // holds it already (a fold, a redraw mid-way), and is not on its way to a
  // smaller size, lets it run on: every hold costs a frame, and busy agents
  // redraw many times in one ease (#171).
  const ready =
    asked !== undefined &&
    holds(asked, grown) &&
    asking.every((size) => holds(size, grown)) &&
    holds({ width: window.innerWidth, height: window.innerHeight }, grown);
  if (!ready) animation.pause();
  // A new ease stands still for a frame before it moves: on the same start
  // it goes on as if it had never stopped.
  if (carryOn && ready && typeof started === "number") animation.startTime = started;
  else if (carryOn) animation.currentTime = elapsed;
  morph = { animation, from, to: isl, spring, between };
  try {
    if (!ready) {
      await fitWindow(grown);
      // The page learns its new size a frame or so after the window: easing
      // before that would push the island off its edge for a frame.
      for (let i = 0; i < 3 && (window.innerWidth < grown.width || window.innerHeight < grown.height); i++) {
        await new Promise(requestAnimationFrame);
      }
      if (turn !== fitTurn) return;
      animation.play();
    }
    await animation.finished;
  } catch {
    // Cancelled by a newer change, which then owns the window; or the IPC
    // failed, and the island must not stay held at its old size.
    if (turn !== fitTurn) return;
  }
  if (turn !== fitTurn) return;
  animation.cancel();
  morph = undefined;
  root.classList.remove("island--morphing");
  // What is out may have come or gone meanwhile.
  lastFit = fitSize(drawnRect());
  lastIsland = isl;
  await fitWindow(lastFit).catch(() => { /* The next redraw fits it again. */ });
}

// ---------------------------------------------------------------------------
// First steps (#264)

const stepsNow = (): Steps => ({ mascot, hooks: hooksInstalled, claude: onboarding, updates, updatesError, github });
const allDone = (): boolean => {
  const [done, of] = stepsDone(stepsNow());
  return done === of;
};

/** The box, drawn with what is done now; all done, it goes a moment later and the mascot is glad. */
function firstSteps(): HTMLElement {
  if (allDone() && stepsTimer === undefined) {
    stepsTimer = window.setTimeout(() => {
      stepsTimer = undefined;
      // A status that came meanwhile (the updates' own, say) may have left a step to do: then it stays.
      if (allDone()) closeSteps();
      else render();
    }, STEPS_DONE_MS);
    greet();
  }
  return stepsBox(stepsNow(), {
    review: () => {
      void openOnboarding();
    },
    install: (token) => void installHooks(token),
    cancel: () => {
      onboarding = { phase: "closed" };
      render();
    },
    answer: (enabled) => void answerUpdates(enabled),
    settings: (at) => void settingsAt(at),
    later: closeSteps,
  });
}

function closeSteps(): void {
  window.clearTimeout(stepsTimer);
  stepsTimer = undefined;
  steps = false;
  onboarding = { phase: "closed" };
  unpinOwn();
  render();
}

async function refreshHooksStatus(): Promise<void> {
  try {
    ({ installed: hooksInstalled, outdated: hooksOld } = await api.hooksStatus());
  } catch {
    hooksInstalled = null; // unknown: do not nag
    hooksOld = false;
  }
}

async function openOnboarding(): Promise<void> {
  try {
    const preview = await api.hooksPreview();
    if (preview.changes) onboarding = { phase: "review", preview };
    else {
      // Nothing to add: the hooks are there (put there outside Ferlo, or after the status was read).
      hooksInstalled = true;
      onboarding = { phase: "closed" };
    }
  } catch (error) {
    onboarding = { phase: "error", message: String(error) };
  }
  render();
}

/** A double click on "Install" ran it twice: the second, on a file the first had changed, failed. */
let installing = false;

async function installHooks(token: string): Promise<void> {
  if (installing) return;
  installing = true;
  try {
    const result = await api.hooksInstall(token);
    onboarding = { phase: "done", backupPath: result.backup_path };
    hooksInstalled = true;
  } catch (error) {
    onboarding = { phase: "error", message: String(error) };
  } finally {
    installing = false;
  }
  render();
}

// ---------------------------------------------------------------------------
// Updates

async function answerUpdates(enabled: boolean): Promise<void> {
  try {
    await api.updatesSetEnabled(enabled);
    updatesError = null;
  } catch (error) {
    updatesError = String(error);
  }
  render();
}

async function startUpdate(now: boolean): Promise<void> {
  try {
    await api.updatesStart(now);
  } catch {
    // Only refused over a card, and the pill is not offered then.
  }
}

// ---------------------------------------------------------------------------

async function start(): Promise<void> {
  // Before the first notice: what was marked done stays so, and what comes joins the day (#305).
  await loadDay();
  // What the relay blocked while Ferlo was closed is in the day too.
  void securityHeard().then(render);
  for (const key of dayNow().done) seenNotices.add(key);
  listenForDrags();
  listenForResizes();
  let awayChanged = false;
  await listen<ReplyTurn>(REPLY_EVENT, ({ payload }) => replyTurn(payload));
  await listen<boolean>(AWAY_EVENT, ({ payload }) => {
    awayChanged = true;
    away = payload;
    // Back to what came meanwhile: a napping mascot wakes for it (#145).
    if (!away && (cardWhileAway || cameAway)) stir();
    if (away) {
      // The notch is drawn once more without the phrase, then waits. An
      // island left open by a click folds: open, every event redraws it (#51).
      quiet();
      awayDrawn = false;
      foldNow();
    } else if (cardWhileAway) {
      cardWhileAway = false;
      // Back with an agent waiting: its card comes first, and rings once (#157).
      if (cardIds().length > 0 && soundReady) playSound("amber");
    }
    // Back: the first steps that waited for somebody to look open now (#264).
    if (!away && stepsOwed && revealed) reveal();
    render();
    // The reminders that came meanwhile (#307).
    if (!away) void tasksTick();
  });
  // Before any notice is heard: one that comes while nobody looks is kept (#157).
  const awayAtLaunch = await api.awayNow().catch(() => false);
  if (!awayChanged) away = awayAtLaunch;
  // The island starts hidden (index.html) and appears once this launch's
  // opening screen goes (#152); the event can come before the answer. That
  // screen waits for a click, a minute at most (#192), and Rust closes it
  // within 100 s of opening it (`splash_waits` in main.rs) if its page does
  // not: never hidden past that, whatever it does.
  let openingDone = false;
  await listen<boolean>(OPENING_CLOSED_EVENT, ({ payload: landed }) => {
    openingDone = true;
    // The opening's own way out ran (the assembly shrank toward the island, or the arrival's car
    // drove off, #265): it lands here (#192), and its mascot smiles (#264).
    if (landed && !revealed) {
      document.body.classList.add("arrive");
      window.setTimeout(() => {
        document.body.classList.remove("arrive");
        // Landed: the first steps open now (#264).
        if (stepsOwed) reveal();
      }, 800);
      window.setTimeout(greet, 350);
    }
    reveal();
  });
  const { shown: opening, first } = await api.openingShown().catch(() => ({ shown: false, first: false }));
  stepsOwed = first;
  // A new install has nothing new to be told: its first steps show the island (22/12).
  if (first) void api.islandSetNewsSeen(NEWS_ID).catch(() => { /* Told at its first open, then. */ });
  if (!opening || openingDone) reveal();
  else window.setTimeout(reveal, 110_000);
  let githubChanged = false;
  await listen<GithubStatus>(GITHUB_EVENT, (event) => {
    githubChanged = true;
    // A redraw under the pointer can lose a click: only for a change.
    const same = githubShown(github) === githubShown(event.payload);
    github = event.payload;
    // A review sent leaves with its request (#91); a reply, with its comment (#261).
    keepReviews(reviewsAsked());
    keepReplies(repliesRead());
    if (!same) render();
  });
  await listen<PullView>(PULL_EVENT, ({ payload }) => {
    if (pullCame(payload)) {
      const view = pullNotice(payload);
      if (view) {
        requestNotices.set(view.key, view);
        requestSpoken.push(view);
      }
      // What you wrote meanwhile waited for it.
      replyQueuesGo((agent, session) => staleHistory(agent, session), render);
      outsideQueuesGo(snapshot.sessions, render);
    }
    render();
  });
  void api.pullJobs().then((all) => all.forEach(pullCame)).catch(() => { /* None then. */ });
  await listen(PROTECTION_EVENT, () => void securityHeard().then(render));
  await listen<CleanupView>(CLEANUP_EVENT, ({ payload }) => {
    // Elsewhere, what it tells, and the sidebar's size once it is known.
    const says = (): string => JSON.stringify([cleanupWarned(), payload.measuring ? "" : cleanupSays()]);
    const before = says();
    setCleanup(payload);
    if (view === "cleanup" || says() !== before) render();
  });
  void api.cleanupView().then((now) => {
    setCleanup(now);
    if (cleanupWarned().length > 0) render();
  }).catch(() => { /* Nothing measured yet, then. */ });
  whenMusicChanges(render);
  // What Spotify answered, its list and its cover come together: drawn once (22/12).
  let musicFrame: number | undefined;
  const musicDraw = (): void => void (musicFrame ??= requestAnimationFrame(() => {
    musicFrame = undefined;
    render();
  }));
  let musicChanged = false;
  await listen<MusicView>(MUSIC_EVENT, ({ payload }) => {
    musicChanged = true;
    const before = `${musicKey()}|${musicWingKey()}`;
    const foot = musicFootKey();
    setMusic(payload, view === "music");
    // Closed, only what its bars or its cover say; folded with nobody looking, not even that.
    // Open on another page, only what its foot says (22/12): Spotify's memory, its place in the song, are the Music page's.
    const drawn = view === null ? drawnMode === "peek" || `${musicKey()}|${musicWingKey()}` !== before : view === "music" || musicFootKey() !== foot;
    if (drawn) musicDraw();
  });
  void api.musicView().then((now) => {
    if (musicChanged) return;
    setMusic(now);
    if (musicThere()) render();
  }).catch(() => { /* Nothing plays, then. */ });
  let siteChanged = false;
  await listen<MusicSite>(MUSIC_SITE_EVENT, ({ payload }) => {
    siteChanged = true;
    setMusicSite(payload);
    if (view === "music") musicDraw();
  });
  void api.musicSite().then((now) => {
    if (!siteChanged) setMusicSite(now);
  }).catch(() => { /* Not signed in, then. */ });
  await listen(CHATS_CLEARED_EVENT, () => {
    chatsCleared();
    jiraPastChanged();
    render();
  });
  let jiraChanged = false;
  await listen<JiraItem[]>(JIRA_EVENT, ({ payload }) => {
    jiraChanged = true;
    const ended = setJira(payload);
    seeProposals(payload, jiraDropped);
    if (ended && soundReady && !away && !(modeNow() === "open" && view === "jira")) playSound(ended === "done" ? "bot" : "botSad");
    render();
  });
  void api.jiraView().then((view) => {
    if (jiraChanged || view.length === 0) return;
    setJira(view);
    sawJira();
    render();
  }).catch(() => { /* Nothing asked yet, then. */ });
  let botChanged = false;
  await listen<BotItem[]>(OBSBOT_EVENT, ({ payload }) => {
    botChanged = true;
    const ended = setBot(payload);
    // The ObsidianBot answered (F38): out of the small island, its kid says so, unless you are on Notes.
    const answered = botItems().at(-1);
    // Asked from the line, its answer is under it while you look (21/12).
    if (ended && answered && !(modeNow() === "open" && view === "notes") && !(talkOpen && hearsBot(answered.conv))) {
      obsSaid = { item: answered, until: Date.now() + OBS_SAID_MS };
      window.setTimeout(render, OBS_SAID_MS + 30);
    }
    if (ended && soundReady && !away && !(modeNow() === "open" && view === "notes")) playSound(ended === "done" ? "bot" : "botSad");
    // "Abre a nota X" (21/12): in Ferlo's panel, beside the conversation, even when Obsidian opens the rest.
    if (ended === "done" && answered?.open && !lineDropped(answered)) void openNote(answered.open.path, false, undefined, true);
    render();
  });
  void api.obsbotView().then((now) => {
    if (!botChanged) setBot(now);
  }).catch(() => { /* Nothing asked yet, then. */ });
  // A bot found a credential (21/12): what was not seen before comes out.
  whenVaultRead((vault) => {
    if (!vault.error) credsCame("obs", fromNotes(vault.notes));
    if (view === "catalog") render();
  });
  await listen<JiraAlert[]>(JIRA_ALERTS_EVENT, ({ payload }) => credsCame("jira", fromAlerts(payload)));
  void api.jiraAlerts().then((all) => credsCame("jira", fromAlerts(all))).catch(() => { /* None seen yet, or not in this build. */ });
  let analysesChanged = false;
  await listen<AnalysisView[]>(ANALYSIS_EVENT, ({ payload }) => {
    analysesChanged = true;
    setAnalyses(payload);
    // It comes later than the notice, in silence.
    render();
  });
  void api.analysisView().then((view) => {
    if (analysesChanged) return;
    setAnalyses(view);
    render();
  }).catch(() => { /* The next one's event brings them all. */ });
  let photosChanged = false;
  await listen<Record<string, string>>(GITHUB_PHOTOS_EVENT, (event) => {
    photosChanged = true;
    setPhotos(event.payload);
    render();
  });
  // Settings' Update and restart over the island's conversations: the island asks (#265).
  await listen(UPDATE_ASK_EVENT, askBeforeUpdating);
  // What's new's "See where it is" (#265): open on that section, as a click would, but without the keys.
  await listen<IslandTab>(ISLAND_SHOW_EVENT, ({ payload }) => {
    if (!ISLAND_TABS.includes(payload)) return;
    // The user's now: the update question or the first steps closing no longer let it go.
    pinnedByItself = false;
    openOn(payload, false);
  });
  // The menu bar, Ferlo opened again, What's new and a failed update: its Settings, as a click would.
  // It cannot wait for the opening screen, as a card.
  await listen<Parameters<typeof settingsAt>[0]>(SETTINGS_AT_EVENT, ({ payload }) => {
    reveal();
    void settingsAt(payload).catch(() => { /* An empty suggestion, then. */ });
  });
  let updatesChanged = false;
  await listen<UpdateStatus>(UPDATES_EVENT, (event) => {
    updatesChanged = true;
    const was = onTest();
    updates = event.payload;
    // Back on Main, "‹ Catalog" would lead nowhere.
    if (!onTest() && (cameFrom === "catalog" || (cameFrom !== null && isNewSection(cameFrom)))) cameFrom = null;
    render();
    // After it: the screen is another one.
    if (onTest() !== was) buildChanged();
  });
  await listen<HooksStatus>(HOOKS_EVENT, (event) => {
    ({ installed: hooksInstalled, outdated: hooksOld } = event.payload);
    render();
  });
  let linkChanged = false;
  await listen<boolean>(LINK_EVENT, (event) => {
    linkChanged = true;
    linkDown = event.payload;
    render();
  });
  void api.linkState().then((down) => {
    if (linkChanged) return;
    linkDown = down;
    if (down) render();
  }).catch(() => { /* Up until the server says otherwise. */ });
  let islandChanged = false;
  await listen<IslandPrefs>(ISLAND_PREFS_EVENT, ({ payload }) => {
    islandChanged = true;
    applyLook(payload);
    // Not while the grip is held: the size it drags is the one shown.
    const size = payload.size ?? OPEN_SIZE;
    if (!resizing && (size[0] !== openSize[0] || size[1] !== openSize[1])) {
      openSize = size;
      applySize();
      render();
    }
    if (payload.side !== sideNow) {
      sideNow = payload.side;
      render();
    }
    setSoundPrefs(payload);
    setTaskPrefs(payload);
    setNotesPrefs(payload);
    if (view === "catalog") render();
    if (setCleanupPrefs(payload) && view === "cleanup") render();
    if (setMusicPrefs(payload)) render();
    if (setAgentsPrefs(payload)) render();
    if (setJiraFavs(payload)) render();
    if (setJiraModel(payload) && view === "jira") render();
    if (payload.small !== smallIsland) {
      smallIsland = payload.small;
      render();
    }
    joinNotices = payload.join_notices;
    setLively(payload.lively);
    talksOn = payload.talks;
    newsSeen = payload.news_seen;
    youMet = payload.you_met;
    talkModel = payload.talk_model;
    const relabel = payload.language !== language();
    setLanguage(payload.language);
    if (relabel) {
      // Notices kept from before carry their phrase: made again in this language.
      for (const map of [unseen, requestNotices]) for (const [key, view] of map) map.set(key, view.again());
    }
    const resized = setMascotSize(payload.mascot_size);
    if (!relabel && !resized && mascot === payload.mascot && position === payload.position) return;
    draggable = payload.drags;
    mascot = payload.mascot;
    // The camera is only on top; Rust's word on it comes apart from this one.
    if (payload.position !== "top" && cutout) setCutout(null);
    position = payload.position;
    render();
  });
  let cutoutChanged = false;
  await listen<IslandCutout | null>(ISLAND_CUTOUT_EVENT, ({ payload }) => {
    cutoutChanged = true;
    setCutout(payload);
    render();
  });
  await listen<boolean>(HOVER_EVENT, async (event) => {
    const turn = ++hoverTurn;
    // Where it comes in, as the system sees it: on the cover, the mini player opens (21/12).
    if (event.payload && !hovered) {
      const at = await api.islandPointer().catch(() => null);
      // Gone meanwhile: the newer event says so.
      if (turn !== hoverTurn) return;
      if (at) seePointer(at);
    }
    setHovered(event.payload);
  });
  setRestHook((on) => {
    setClass(drawnMode === "open");
    // Awake again: its motions start now, on the page's beat.
    if (!on && !away) onBeat(root);
    setResting(on);
  });
  await listen<Gaze>(GAZE_EVENT, ({ payload }) => {
    onGaze(payload);
    restSoon();
  });
  await listen(OUTSIDE_CLICK_EVENT, foldAway);
  // Windows / Linux: the island only learns of an outside click if it had focus.
  // The system's palette, picking a color in Settings, takes it too, and so does Spotify,
  // asked for a song, before it is sent back: not a click elsewhere.
  window.addEventListener("blur", () => {
    if (!settingsPicking() && !musicPicked()) foldAway();
  });
  // Esc folds an island a click kept open (#255); the box has its own.
  document.addEventListener("keydown", (event) => {
    if (event.defaultPrevented) return;
    // ↵ and esc answer the card a click went to (#256), before esc folds the island;
    // the box, open, keeps its keys.
    const inView = root.querySelector<HTMLElement>(".permission")?.dataset.card ?? null;
    if (!askOpen() && cardKey(event, inView)) return;
    if (view === "notices" && pinned && homeKey(event, root)) {
      event.preventDefault();
      return;
    }
    // Esc held down folds nothing more: its first press may have denied a card.
    if (event.key !== "Escape" || event.isComposing || event.repeat) return;
    // A balloon over the desktop, the keys elsewhere: Esc ignores it, never answers it (21/12).
    if (!pinned && escapeOut()) {
      event.preventDefault();
      return;
    }
    // A field's Esc is its own (a question's free answer); the box's, in it, too.
    if (!pinned || (event.target instanceof Element && event.target.closest("input, textarea, select, [contenteditable]"))) return;
    event.preventDefault();
    // In a conversation's history, Esc closes its reply's menu, then goes back to the list (#262).
    if (view === "agents" && historyOpen()) {
      if (!historyEscape() && !replyEscape()) closeHistory();
      render();
      return;
    }
    // A talk box's menu (21/12) closes first.
    if (view === "agents" && talkMenuOpen()) {
      setTalkMenu(null);
      return;
    }
    // In All, a question, a "…" open or "Select" goes first.
    if (view === "agents" && agentsView() === "all" && allEscape()) {
      render();
      return;
    }
    // The open task first (#307).
    if (view === "tasks" && closeTask(taskActions)) return;
    if (view === "notes" && notesEscape()) return;
    if (view === "jira" && closeDoc()) {
      render();
      return;
    }
    if (view === "settings" && settingsEscape()) return;
    // Ferlo's page: its model's menu, then back to where it was opened from (23/12).
    if (view === "ferlo") {
      if (!closeFerloMenu()) ferloBack();
      render();
      return;
    }
    if ((view === "cleanup" && cleanupEscape()) || (view === "catalog" && catalogEscape())) {
      render();
      return;
    }
    // Then the box open over the list (#263), what you wrote kept; out of sight (another tab), it closes with the island.
    if (askOpen()) {
      const inSight = root.querySelector(".ask") !== null;
      closeAsk();
      if (inSight) {
        render();
        return;
      }
    }
    foldNow();
    render();
  });
  // A click that moves about the island (its background, a section, a conversation
  // opened, its older messages, its reply's field) keeps it open until a click outside (#255); one that does
  // something (an answer, a link, the mascot's box) leaves it as it was, and the keyboard where it is.
  root.addEventListener("click", (event) => {
    const control = event.target instanceof Element ? event.target.closest("button, a, input, textarea, select, [role=button], .mascot, .brand-dot") : null;
    const took = !control || control.matches(".side-item, .conv-title, .hist-back, .hist-earlier, .convs-act, .hist-reply .box-field") ? pinByClick() : false;
    // A click that took the keys gives ↵ and esc to the card it went to (#256); any other takes them away.
    armCard(took ? event : null);
  }, { capture: true });
  // As does any click in the window past the island, or of another button anywhere (#256).
  window.addEventListener("click", (event) => {
    if (!(event.target instanceof Node && root.contains(event.target))) armCard(null);
  }, { capture: true });
  for (const type of ["auxclick", "contextmenu"] as const) window.addEventListener(type, () => armCard(null), { capture: true });
  // Another part asks the ObsidianBot (21/12): Notas opens on it, asking that.
  window.addEventListener("ferlo:bot-ask", (event) => {
    const text = event instanceof CustomEvent ? event.detail : null;
    if (typeof text !== "string" || !notesBotOn()) return;
    askFromAway(text, noteActions);
    pick("notes");
  });
  document.documentElement.addEventListener("mouseenter", (event) => {
    seePointer([event.clientX, event.clientY]);
    setHovered(true);
  });
  document.documentElement.addEventListener("mousemove", (event) => {
    const at: [number, number] = [event.clientX, event.clientY];
    seePointer(at);
    // From a balloon to the island, with no new mouseenter: it breathes.
    if (pointerIn && !hovered && floatShown() && !press?.dragging && Date.now() >= droppedUntil && overDrawn(at)) {
      hovered = true;
      render();
      void watchCover();
    }
  }, { passive: true });
  document.documentElement.addEventListener("mouseleave", () => setHovered(false));
  let snapshotChanged = false;
  // A terminal from before a reload has no box to show it: it ends (ADR 0006, 13).
  void api.terminalReset().catch(() => { /* It ends with Ferlo. */ });
  setFieldHooks(render);
  startAttaching(render, () => {
    if (modeNow() === "open") return;
    openIsland();
    render();
  });
  // Approve… or Request changes… clicked: the island stays open on it until a click outside (#91).
  setReviewHooks(render, () => setPinned(true));
  // From the small island the mascot says it, "terminou, fecha" (P:4909); the undo waits in the open island.
  setPullHooks((url) => openPull(url), (url) => {
    for (const { login, summary } of github?.enabled ? shownAccounts(github.accounts) : []) {
      const pull = summary.mine.find((p) => p.url === url);
      if (pull?.node_id) return { pull, login };
    }
    return null;
  });
  setReviewAskHooks(render, (say, back) => {
    if (view === null) sayNext = say;
    toast(say, back);
  });
  setDocHooks(render, goToJira, toast);
  await listen<JiraDocs>(JIRA_DOCS_EVENT, ({ payload }) => {
    setJiraDocs(payload);
    render();
  });
  await listen<JiraAlert[]>(JIRA_ALERTS_EVENT, ({ payload }) => {
    setJiraAlerts(payload);
    render();
  });
  void api.jiraAlerts().then((all) => {
    setJiraAlerts(all);
    render();
  }, () => undefined);
  // What is new, opened from General (27/12).
  window.addEventListener("ferlo:new", (event) => {
    const section: unknown = event instanceof CustomEvent ? event.detail : null;
    if (section === "catalog" || (typeof section === "string" && isNewSection(section))) pick(section);
  });
  // The JiraBot's start on a guide, asked from another place of the island (21/12).
  window.addEventListener("ferlo:jira-view", (event) => {
    const detail = event instanceof CustomEvent ? event.detail : null;
    showJiraHome(detail === "alerts" ? "alerts" : "favs", jiraActions);
  });
  setReplyHooks(render, () => setPinned(true));
  setShellHooks({
    redraw: render,
    open: () => openOn("terminal"),
    talk: ({ agent, id }) => openConversation(agent === "claude" ? "claude-code" : agent, id),
  });
  setAskHooks(render, (id) => {
    // Sent: the island stays open on the list, the new conversation outlined in it (#263), until a click elsewhere.
    justSent = id;
    staleAll();
    view = "agents";
    openPage(null);
    // Its conversation opens at once (21/12), before its agent lists it.
    openRequest(id);
  }, showBox);
  setReplyToast(toast);
  void readGuides(render);
  await listen<RequestsView>(REQUESTS_EVENT, ({ payload }) => {
    const before = drawnView(requestsView());
    setRequestsView(payload);
    // Messages written while it answered go once it is done (20/12).
    replyQueuesGo((agent, session) => staleHistory(agent, session), render);
    listJustSent();
    // Drawn again only when something drawn changed (22/12).
    if (drawnView(payload) !== before) render();
  });
  await listen<RequestRecord>(REQUEST_DONE_EVENT, ({ payload }) => {
    // Its conversation is written by now: All reads once more, past the last event that asked it to; its history, if open.
    const session = payload.session ?? chatOf(payload.id)?.session;
    if (payload.id === justSent && session) staleAll();
    if (session) staleHistory(payload.agent === "claude-code" ? "claude" : "codex", session);
    else if (payload.state === "failed") failedAlone.set(payload.id, payload);
    const view = doneNotice(payload);
    if (view) {
      requestNotices.set(view.key, view);
      requestSpoken.push(view);
    }
    render();
  });
  await listen<RequestRecord>(REQUEST_REVIEW_EVENT, ({ payload }) => {
    const view = reviewNotice(payload);
    if (!view) return;
    requestNotices.set(view.key, view);
    requestSpoken.push(view);
    render();
  });
  await listen<string>(REQUEST_UNANSWERED_EVENT, ({ payload }) => {
    const record = requestById(payload);
    if (!record) return;
    const view = unansweredNotice(record);
    requestNotices.set(view.key, view);
    requestSpoken.push(view);
    render();
  });
  void api.requestsView().then((view) => {
    setRequestsView(view);
    render();
  }).catch(() => { /* The box and the replies wait for the first request's view. */ });
  await listen<Snapshot>(STATE_EVENT, (event) => {
    snapshotChanged = true;
    const before = snapshot;
    snapshot = event.payload;
    // Messages for a conversation begun elsewhere go once it stopped there (21/12).
    outsideQueuesGo(snapshot.sessions, render);
    listJustSent();
    // Every step of every agent comes here, and only Agents shows them (#305), in its rows' words (#316).
    const onlySteps = besidesSteps(before) === besidesSteps(snapshot);
    if (onlySteps && smallStepsInPlace()) return;
    if (modeNow() === "open" && drawnMode === "open" && onlySteps && (view === "agents" ? stepsInPlace() : view !== "notices" || homeStepsInPlace())) {
      guideFacesInPlace();
      // A face or a critter it changed starts its motion on the page's beat, as a redraw does.
      onBeat(root);
      return;
    }
    render();
  });
  const [initialSnapshot] = await Promise.all([api.snapshot(), refreshHooksStatus(), api.githubStatus().then((value) => { if (!githubChanged) github = value; }).catch(() => { /* GitHub is optional. */ }), api.githubPhotos().then((urls) => { if (!photosChanged) setPhotos(urls); }).catch(() => { /* Initials meanwhile. */ }), api.updatesStatus().then((value) => { if (!updatesChanged) updates = value; }).catch(() => { /* Without a status the first steps leave updates out until the next event. */ }), api.islandPrefs().then((value) => { if (!islandChanged) { applyLook(value); openSize = value.size ?? OPEN_SIZE; applySize(); setMascotSize(value.mascot_size); sideNow = value.side; ({ mascot, position, drags: draggable, join_notices: joinNotices } = value); setSoundPrefs(value); setTaskPrefs(value); setNotesPrefs(value); setAgentsPrefs(value); setJiraFavs(value); setJiraModel(value); setCleanupPrefs(value); setMusicPrefs(value); smallIsland = value.small; setLively(value.lively); talksOn = value.talks; newsSeen = value.news_seen; youMet = value.you_met; talkModel = value.talk_model; setLanguage(value.language); } }).catch(() => { /* Keep the island defaults. */ }), api.islandCutout().then((value) => { if (!cutoutChanged) setCutout(value); }).catch(() => { /* Keep the regular layout. */ })]);
  if (!snapshotChanged) snapshot = initialSnapshot;
  render();
  // In the language just read.
  void api.crashLast().then((crash) => {
    if (!crash) return;
    requestNotices.set(CRASH, crashNotice(crash));
    render();
  }).catch(() => { /* Told at the next launch. */ });
  soundReady = true;
  void tasksTick();
  window.setInterval(() => void tasksTick(), TASKS_TICK_MS);
  // The mascot's own lines (20/12): drawn once their minutes come; folded and unchanged, the draw stops early.
  window.setInterval(() => {
    if (drawnMode === "folded" && !away) render();
  }, 60_000);
  // What came while Ferlo was closed may be in already (#157).
  if (welcomeOwed || cameAway) render();
}

void start();
