import { api, type DayEntry, type CleanupWarning, type GithubNotice, type PullRequest, type SessionView, type TaskLink } from "../shared/ipc";
import { t } from "../shared/i18n";
import { tick } from "./atlantis/atlantis";
import { waitInBox } from "./agents/page";
import { askPicking, holdKeys } from "./box/ask";
import { wroteOf } from "./box/typed";
import { openPage } from "./agents/agents";
import { armCard } from "./cards/cards";
import { shownAccounts } from "./github/github";
import { openRun } from "./github/actions";
import { toHome } from "./github/repos";
import { openAt, type PullTab } from "./github/pull";
import { sessionKey } from "./notch";
import { homeClosed, showFeed } from "./home/home";
import { musicOpened, musicThere } from "./music/music";
import { cleanupOpened, cleanupTab } from "./cleanup/cleanup";
import { foldJira, jiraAsking, jiraBusy, jiraOpened, jiraTalking, jiraUp, warmJira } from "./jira/jira";
import { closeHistory, historyBusy, historyOpen } from "./history/history";
import { isListed, openListed, showNow, staleAll } from "./history/list";
import { attached, attachPicking } from "./attach/attach";
import { dropField } from "./notices/field";
import { settingsAt, settingsBack, settingsList } from "./settings/settings";
import { CRASH, isAtlantis, type ViewNotice } from "./notices/notices";
import { chatOf, failureText, requestById } from "./conversations/conversations";
import { PULL_NOTICE } from "./code/pr";
import { codeUnsaved } from "./code/panel";
import { shellOpened } from "./box/shell";
import { pullOf } from "./needs/needs";
import { park, type Parked, staysOpen, unpark } from "./parked";
import { loadTasks, type SeenTask, tasksNow } from "./tasks/store";
import { openTask, tasksClosed } from "./tasks/tasks";
import { closeFerloMenu } from "./talk/page";
import { talkPending } from "./talk/talk";
import { loadNotes, notesTalking, openNote } from "./notes/notes";
import { botAnswering } from "./notes/bot";
import { foldReminders, reminderUp, told } from "./tasks/reminder";
import type { Section } from "./side/side";
import { FIRST_LOOK, NEWS_ID, tourDue } from "./tour/plan";
import { startMeet } from "./tour/meet";
import { startTour } from "./tour/tour";
import { isle, root, type Mode, floatsNow, requestNotices, failedAlone, seenNotices, arrived, unseen, seen } from "./state";
import { cardIds, modeNow, toneOf } from "./mode";
import { taskActions } from "./actions";
import { render, scrollKeys, scrollsNow, dismissed } from "./draw";
import { light, toast } from "./toast";
import { letReplyGo } from "./notices/stand";
import { prAsks, atlantisCards, pullByUrl, reviewPulls } from "./github/now";
import { liveNow } from "./open/agents";
import { talking } from "./talk/ferlo";
import { refreshHooksStatus } from "./steps/first";
import { talkHeld, pointerIn, setHovered } from "./window/pointer";

/** Where Ferlo's page was opened from: Esc goes back there. */
let ferloFrom: Section = "notices";

/** Opened by a click: open until a click outside (#173). */
export let pinned = false;
/** The card a line led to: it goes before the ones that came earlier. */
export let cardFirst: string | null = null;

/** Ticks the running clocks while they are in sight (#173). */
let clockTimer: number | undefined;

/** The island open on a section until a click outside; `keys`: on your click, it takes the keyboard too. */
export function openOn(section: Section, keys = true): void {
  // Opened elsewhere than where it was minimized: they start over, as at any close; what you are led to was picked just before.
  if (minimized) {
    minimized = false;
    if (section !== "prs") isle.prOpen = null;
    if (section !== "atlantis") isle.focus = null;
    tasksClosed();
    homeClosed();
  }
  setPinned(true);
  if (keys) {
    // Yours now: the first steps or the update's question closing no longer let it go (#264).
    isle.pinnedByItself = false;
    // Beside the box's own: closed with Esc, the island keeps them for the next one.
    holdKeys("click", true);
  }
  isle.entering ||= isle.view !== section;
  if (section === "terminal") shellOpened();
  if (section === "jira" && keys) jiraOpened();
  if (section === "jira" && isle.view !== section) warmJira();
  // The file is yours too: what you changed in it shows.
  if (section === "tasks" && isle.view !== section) void loadTasks().then(render);
  if (section === "notes" && isle.view !== section) void loadNotes();
  if (section === "cleanup" && isle.view !== section) cleanupOpened();
  // From the closed island, the page is just there: no list coming in (22/12).
  if (section === "music" && isle.view !== section) musicOpened(isle.view === null);
  // Changed outside Ferlo, the hooks are read again: Home and the catalog tell when they went.
  if ((section === "notices" || section === "catalog") && isle.view !== section) {
    const was = `${isle.hooksInstalled} ${isle.hooksOld}`;
    void refreshHooksStatus().then(() => {
      if (`${isle.hooksInstalled} ${isle.hooksOld}` !== was) render();
    });
  }
  isle.view = section;
  render();
}

/** A section of the sidebar clicked: the island opens on it for ten minutes. */
export function pick(section: Section): void {
  // Clicked again, its cards.
  if (section === "settings" && isle.view === section) settingsList();
  if (section === "notices" && isle.view === section) showFeed(false);
  if (section === "agents") openPage(null);
  isle.lit = new Set();
  isle.cameFrom = null;
  openOn(section);
}

/** Ferlo's face or name at the top of the sidebar (23/12): his page; Esc goes back to where it was. */
export function openFerlo(): void {
  if (isle.view !== null && isle.view !== "ferlo") ferloFrom = isle.view;
  pick("ferlo");
}

export function ferloBack(): void {
  closeFerloMenu();
  pick(ferloFrom === "ferlo" ? "notices" : ferloFrom);
}

/** The pill clicked: where it folded in the last half hour, else on Home (21/12); the first time after 0.13 came, Ferlo asks who you are (23/12) and the mascot walks you through it (22/12). */
export function openIsland(): void {
  // Any card waiting for you goes first: an agent's, the Jira bot's, a reminder, a PR to create, the first steps, the update's question.
  const waits = cardIds().length > 0 || (jiraUp() ?? prAsks() ?? reminderUp()) !== null || isle.steps || isle.updateAsk;
  const back = unpark(Date.now());
  if (back && !waits && isle.youMet && !tourDue(isle.newsSeen, false)) {
    goBack(back);
    return;
  }
  openOn("notices");
  const tour = (): void => {
    if (tourDue(isle.newsSeen, waits)) tourOn();
  };
  if (isle.youMet || waits) tour();
  else startMeet({ root, mascot: isle.mascot, done: tour });
}

/** "Minimize" folded it: Home, Tasks, PRs and Atlantis keep where they were, until it opens again (27/12). */
export let minimized = false;

/** What it folded on, where it was scrolled. */
function goBack({ section, scroll }: Parked): void {
  if (section === "settings") settingsBack();
  minimized = false;
  openOn(section as Section);
  for (const [n, key] of scrollKeys(root)) n.scrollTop = scroll.get(key) ?? n.scrollTop;
}

export function tourOn(): void {
  startTour({
    root,
    mascot: isle.mascot,
    shown: () => isle.view,
    has: (section) => (section === "music" ? musicThere() : section !== "prs" || (isle.github?.enabled === true && shownAccounts(isle.github.accounts).length > 0)),
    go: pick,
    fresh: isle.newsSeen === FIRST_LOOK,
    seen: () => {
      if (isle.newsSeen === NEWS_ID) return;
      isle.newsSeen = NEWS_ID;
      void api.islandSetNewsSeen(NEWS_ID).catch(() => { /* Shown again at the next open. */ });
    },
  });
}

/** The section whose chat is in sight: a bot's conversation, Ferlo's page, or an agent's (23/12). */
function chatOpen(): Section | null {
  if (isle.view === "ferlo") return isle.view;
  if (isle.view === "jira") return jiraTalking() ? isle.view : null;
  if (isle.view === "notes") return notesTalking() ? isle.view : null;
  return isle.view === "agents" && historyOpen() ? isle.view : null;
}

/** That chat waits for an answer. */
function chatAnswering(): boolean {
  switch (isle.view) {
    case "ferlo": return talking || talkPending();
    case "jira": return (jiraBusy() ?? jiraAsking()) !== null;
    case "notes": return botAnswering();
    default: return historyBusy(liveNow());
  }
}

/** The island closes to its pill, until the pointer comes back. */
export function foldNow(here = false): void {
  // Folded already, what it folded on stays the one to come back to.
  if (modeNow() === "open") park(here ? isle.view : chatOpen(), scrollsNow(), Date.now());
  setPinned(false);
  isle.view = null;
  window.clearTimeout(isle.hideTimer);
  isle.hideTimer = undefined;
  isle.hovered = false;
  isle.talkOpen = false;
  // A look at the pointer under way must not open it again (a drag folds it).
  isle.watchTurn++;
  isle.hoverTurn++;
}

/** The closed island clicked (23/12): the talk with Ferlo first, the whole island on the next. Straight to it for the first steps, the update's question, the first conversation and the tour. */
export function clickClosed(mode: Mode): void {
  if (isle.talkOpen || (mode === "card" && !floatsNow()) || isle.steps || isle.updateAsk || !isle.youMet || tourDue(isle.newsSeen, false)) {
    openIsland();
    return;
  }
  isle.talkOpen = isle.talkFocus = true;
  isle.mini = isle.miniWide = false;
  // A click elsewhere closes it, and is told only while pinned.
  setPinned(true);
  isle.pinnedByItself = false;
  holdKeys("click", true);
  render();
}

/** Esc or ×: back to the pill, what was written gone with them. */
export function closeTalk(): void {
  dropField("talk");
  isle.talkOpen = false;
  render();
}

/** Opened by a click, the island stays open until a click outside; Rust reports that click (#173). */
export function setPinned(on: boolean): void {
  if (pinned === on) return;
  pinned = on;
  // A click's keys go with the pin; a field keeps its own.
  if (!on) {
    isle.pinnedByItself = false;
    holdKeys("click", false);
    armCard(null);
  }
  // Unpinned in Rust, an outside click would never come: fold on hover out instead.
  void api.islandPin(on).catch(() => {
    if (!on || !pinned) return;
    pinned = isle.talkOpen = false;
    holdKeys("click", false);
    armCard(null);
    render();
  });
}

/** The Atlantis section on a pull request's card (#173). */
export function openAtlantis(url: string | null): void {
  isle.focus = url;
  isle.scrollToFocus = true;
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
export function goTo(notice: ViewNotice): void {
  isle.cameFrom = isle.view === "notices" && pinned ? "notices" : null;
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
  else if (!openAction(notice)) openPull(notice.github.url, notice.key, notice.github.kind === "review" ? "files" : "talk");
}

/** A failed action's run, in its repository's Actions, the notice staying; `false`, only GitHub has it. */
function openAction(notice: ViewNotice): boolean {
  if (notice.github?.kind !== "action" || !openRun(notice.github.url)) return false;
  isle.prOpen = null;
  openOn("prs");
  return true;
}

/** The page of that pull request, at `tab`; `key`, the notice that has a box of its own there, lit. */
export function openPull(url: string, key = "", tab: PullTab = "talk"): void {
  isle.prOpen = pullOf(url) ?? url;
  toHome("mine");
  // No page of its own here: its notice is in the whole list.
  if (!inPulls(url)) isle.prFilter = "all";
  openAt(tab);
  light(isle.prOpen, key);
  openOn("prs");
}

/** The list of yours and what asks for you. */
export function openPulls(): void {
  isle.prOpen = null;
  toHome("mine");
  openOn("prs");
}

/** Whether PRs shows it: among the reviews asked, yours, or the ones that ended. */
export const inPulls = (url: string): boolean => {
  const pull = pullOf(url);
  return pull !== null && (pullByUrl(pull, true) ?? pullByUrl(pull, false) ?? endedPulls().find((p) => p.url === pull)) !== undefined;
};

/** The pull requests that ended lately: the ones you approved, and yours Atlantis still tells of. */
export function endedPulls(): PullRequest[] {
  const open = new Set([...reviewPulls().keys()]);
  const ended = new Map<string, PullRequest>();
  for (const { summary } of isle.github?.enabled ? shownAccounts(isle.github.accounts) : []) {
    for (const pull of summary.mine) open.add(pull.url);
    for (const pull of [...summary.approved_merged, ...summary.atlantis.filter((w) => w.merged).map((w) => w.pull)]) ended.set(pull.url, pull);
  }
  return [...ended.values()].filter((pull) => !open.has(pull.url));
}

/** Where a line of what happened leads (#305): in Ferlo while it still shows it, else its page on GitHub. */
export function placeOf(entry: DayEntry): Section | null {
  if (entry.area === "agents") return "agents";
  const pull = entry.url ? pullOf(entry.url) : null;
  if (entry.area === "infra" && atlantisCards(pull).some((w) => w.pull.url === pull)) return "atlantis";
  return entry.url && inPulls(entry.url) ? "prs" : null;
}

export function goToEntry(entry: DayEntry): void {
  const place = placeOf(entry);
  if (place === null) {
    if (entry.url) openLink(entry.url);
    return;
  }
  isle.cameFrom = "notices";
  if (place === "agents") openConversation(entry.agent ?? "", entry.session ?? null);
  else if (place === "atlantis") openAtlantis(pullOf(entry.url ?? ""));
  else openPull(entry.url ?? "");
}

/** A conversation's history (#263), once listed; without one, the list. */
export function openConversation(agent: string, session: string | null): void {
  const known = agent === "claude-code" ? "claude" : agent === "codex" ? "codex" : null;
  openListed(known && session ? { agent: known, id: session } : null);
  openPage(null);
  if (historyOpen()) closeHistory(false);
  openOn("agents");
}

/** A link in an Atlantis card: the pull request, its plan's comment, a live log. */
export function openLink(url: string): void {
  void api.openUrl(url).catch(() => { /* Nothing to undo. */ });
}

/** The running clocks tick only while in sight and somebody looks (#51). */
export function setClock(on: boolean): void {
  if (on && clockTimer === undefined) clockTimer = window.setInterval(() => tick(root), 1000);
  if (!on && clockTimer !== undefined) {
    window.clearInterval(clockTimer);
    clockTimer = undefined;
  }
}

/** What only a change on GitHub ends, or your Done: opened, it still waits for you (#305). */
const STAYS: ReadonlySet<GithubNotice["kind"]> = new Set(["review", "failed", "action", "changes_requested", "plan_destroys", "plan_failed", "apply_failed"]);

/** A notice's own button: what was only to read goes, and GitHub's open. */
export function actOn(notice: ViewNotice): void {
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
    // Failed before its agent started a conversation: no history; your message goes back in the box, with why. No room there: its notice stays.
    const alone = failedAlone.get(id);
    if (alone) {
      if (waitInBox({ agent: alone.agent, folder: alone.folder, prompt: alone.prompt, typed: wroteOf(id), files: [], why: failureText(alone) })) failedAlone.delete(id);
      else requestNotices.set(notice.key, notice);
      showBox();
      return;
    }
    const record = requestById(id);
    const session = record?.session ?? chatOf(id)?.session;
    openConversation(record?.agent ?? notice.agent ?? "", session ?? notice.conversation ?? null);
    return;
  }
  if (openAction(notice)) return;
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
  const session = isle.snapshot.sessions.find((s) => sessionKey(s) === notice.key);
  if (session) {
    acknowledgeSession(session);
  } else {
    unseen.delete(notice.key);
    render();
  }
}

/** A click on a session's card: that session goes back to gray. */
export function acknowledgeSession(session: SessionView): void {
  const before = toneOf(session);
  const key = sessionKey(session);
  seen.set(key, session.last_event_ms);
  unseen.delete(key);
  // A redraw for nothing would drop a text selection or cut the mascot's jump.
  if (toneOf(session) !== before) render();
}

/** Agents, on that card: the others wait under it. */
export function goToCards(id: string): void {
  cardFirst = id;
  isle.cameFrom = isle.view === "notices" && pinned ? "notices" : null;
  if (historyOpen()) closeHistory(false);
  openOn("agents");
}

export const goToMusic = (): void => openOn("music");

/** Cleanup, on what that warning is about (#312). */
export function goToCleanup(about: CleanupWarning): void {
  isle.cameFrom = isle.view === "notices" && pinned ? "notices" : null;
  cleanupTab(about);
  openOn("cleanup");
}

/** JiraBot, the keys where you ask. */
export function goToJira(): void {
  isle.cameFrom = isle.view === "notices" && pinned ? "notices" : null;
  openOn("jira");
}

/** Tasks, with that one open; its reminder is answered by it. */
export function goToTask(task: SeenTask): void {
  isle.cameFrom = isle.view === "notices" && pinned ? "notices" : null;
  openTask(task.id, taskActions);
  if (tasksNow().due.includes(task.id)) void told(task.id).then(render);
  openOn("tasks");
}

/** Where a task's pull request, plan or conversation is now. */
export function followLink({ kind, to }: TaskLink): void {
  const space = to.indexOf(" ");
  if (kind === "session") {
    isle.cameFrom = "tasks";
    openConversation(to.slice(0, space), to.slice(space + 1));
  } else if (kind === "note") {
    // Read only through the notes' own reading, inside the vault; never as an address.
    isle.cameFrom = "tasks";
    void openNote(to);
    openOn("notes");
  } else if (kind === "plan" && atlantisCards(to).some((w) => w.pull.url === to)) {
    isle.cameFrom = "tasks";
    openAtlantis(to);
  } else if (inPulls(to)) {
    isle.cameFrom = "tasks";
    openPull(to);
  } else void api.openUrl(to).catch(() => toast(t("tasks.tieGone")));
}


/** Agents' list, with its box: not a conversation's history nor a guide's page. */
export function showBox(): void {
  isle.justSent = null;
  openPage(null);
  if (historyOpen()) closeHistory(false);
  openOn("agents");
}

/** The conversation of the request the box just sent: Claude Code's takes the request's id until its session is told. */
export const justSession = (): string | null => (isle.justSent ? (requestById(isle.justSent)?.session ?? isle.justSent) : null);

/**
 * A click outside folds the island, cards included (the notch stays amber
 * while they wait), and an island opened by a click (#173).
 */
export function foldAway(): void {
  // The system's folder picker took the focus: not a click elsewhere.
  if (askPicking() || attachPicking()) return;
  // A chat in use stays (23/12): an answer on its way, or a message not sent. "Minimize" folds it.
  const written = [...root.querySelectorAll<HTMLTextAreaElement>(".main textarea")].some((field) => field.value.trim() !== "" || attached(field.dataset.attach ?? "").length > 0);
  if (pinned && staysOpen(chatOpen(), chatAnswering(), written || codeUnsaved())) return;
  // Writing in the peek ends with a click elsewhere (19/12): the peek goes, what you wrote waits for the next one.
  isle.talkTurn++;
  if (talkHeld() && document.activeElement instanceof HTMLElement) document.activeElement.blur();
  if (isle.hovered && !pointerIn) setHovered(false);
  isle.justSent = null;
  if (isle.snapshot.approvals.length === 0 && !pinned) return;
  foldCards();
  foldNow();
  render();
}

/** "Minimize" (27/12): the same, from any screen, even a chat in use; an answer on its way goes on, and the next open comes back here. */
export function minimize(): void {
  // What was just sent to an agent does not open it again by itself (ADR 0006).
  isle.talkTurn++;
  foldCards();
  minimized = true;
  foldNow(true);
  render();
}

/** The cards in sight fold with the island. */
function foldCards(): void {
  // A card in another section was not seen: folded, the island grows into it.
  if (isle.view === null || isle.view === "agents") for (const approval of isle.snapshot.approvals) dismissed.add(approval.request_id);
  // Under an agent's card a reminder was not in sight: it comes once that one is answered.
  if (isle.view !== null || isle.snapshot.approvals.length === 0) {
    // One under the other: what was in sight folds, the next one comes.
    if (jiraUp() && (isle.view === null || isle.view === "jira")) foldJira();
    else foldReminders(render);
  }
}

/** All reads again until it lists the conversation just started, so it comes at its top (#263): once it has one (waiting its turn, it has none), and not once it ended. */
export function listJustSent(): void {
  const record = isle.justSent ? requestById(isle.justSent) : undefined;
  if (record?.session && record.state === "running" && !isListed(record.session)) staleAll();
}
