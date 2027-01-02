/**
 * The island. Dumb by design: it draws the latest snapshot from Rust and
 * forwards clicks back. The only state kept here is view state (which tab
 * is open, which options are ticked, where the first steps are).
 */

// The bare imports keep every module loading in the order it did while this file held the whole island; its parts come last.
import { listen } from "@tauri-apps/api/event";

import "../shared/dom";
import { api, AWAY_EVENT, REPLY_EVENT, type ReplyTurn, HOOKS_EVENT, LINK_EVENT, GAZE_EVENT, type Gaze, GITHUB_EVENT, ANALYSIS_EVENT, CLEANUP_EVENT, PROTECTION_EVENT, PULL_EVENT, type CleanupView, MUSIC_EVENT, MUSIC_SITE_EVENT, type MusicSite, type MusicView, type AnalysisView, GITHUB_PHOTOS_EVENT, githubShown, type GithubStatus, HOVER_EVENT, type HooksStatus, ISLAND_CUTOUT_EVENT, JIRA_ALERTS_EVENT, CHATS_CLEARED_EVENT, JIRA_EVENT, JIRA_DOCS_EVENT, type JiraAlert, type JiraDocs, type JiraItem, OBSBOT_EVENT, type BotItem, type IslandCutout, ISLAND_PREFS_EVENT, ISLAND_SHOW_EVENT, SETTINGS_AT_EVENT, ISLAND_TABS, type IslandPrefs, type IslandTab, OPENING_CLOSED_EVENT, OUTSIDE_CLICK_EVENT, type PullView, REQUEST_DONE_EVENT, REQUEST_REVIEW_EVENT, REQUEST_UNANSWERED_EVENT, type RequestRecord, REQUESTS_EVENT, type RequestsView, type Snapshot, STATE_EVENT, UPDATE_ASK_EVENT, UPDATES_EVENT, type UpdateStatus } from "../shared/ipc";
import { language, setLanguage } from "../shared/i18n";
import { applyLook } from "../shared/look";
import { playSound, setSoundPrefs } from "../shared/sounds";
import "./atlantis/atlantis";
import { onBeat } from "./beat";
import { asking as askOpen, closeAsk, setAskHooks, setTalkMenu, talkMenuOpen } from "./box/ask";
import "./box/typed";
import { openPage, readGuides, setAgentsPrefs } from "./agents/agents";
import { armCard, cardKey } from "./cards/cards";
import { actionsBack } from "./github/actions";
import { codeBack } from "./github/code";
import { setPins } from "./github/home";
import { leaveRepo } from "./github/repos";
import { closeReview, keepReviews, setReviewHooks } from "./github/approve";
import { setReviewAskHooks } from "./github/ask";
import { keepReplies, replyTurn, setReplyHooks } from "./github/reply";
import { setPhotos } from "./github/faces";
import { shownAccounts } from "./github/github";
import { setAnalyses } from "./github/analysis";
import "./github/people";
import "./github/ended";
import "./github/pulls";
import "./notch";
import { greet, onGaze, setLively, setResting, stir } from "./mascot/lively";
import "../shared/mascot-layers";
import "../shared/mascot-cube";
import "./mascot/idle";
import "./critter/critter";
import { setWorkHooks } from "./working";
import "./notices/boxes";
import "./home/count";
import { dayNow, loadDay } from "./home/day";
import { homeKey } from "./home/home";
import { musicFootKey, musicKey, musicPicked, musicThere, musicWingKey, setMusic, setMusicPrefs, setMusicSite, whenMusicChanges } from "./music/music";
import { catalogEscape, isNewSection } from "./catalog/catalog";
import { cleanupEscape, cleanupSays, cleanupWarned, setCleanup, setCleanupPrefs } from "./cleanup/cleanup";
import { securityHeard, setSecurityToast } from "./security/security";
import { jiraPastChanged, sawJira, setJira, setJiraModel, showJiraHome } from "./jira/jira";
import "./jira/face";
import "./jira/live";
import { closeHistory, historyEscape, historyOpen, openRequest, staleHistory } from "./history/history";
import { outsideQueuesGo, replyEscape, replyQueuesGo, setReplyToast } from "./history/reply";
import "./agents/page";
import { allEscape, agentsView, staleAll } from "./history/list";
import { startAttaching } from "./attach/attach";
import { setFieldHooks } from "./notices/field";
import "./out/out";
import "./out/balloons";
import { fromAlerts, fromNotes } from "./out/creds";
import { escapeOut, floatShown, onSettle } from "./out/float";
import "./out/step";
import "./out/who";
import { setRestHook } from "./rest";
import "../settings/pages/suggestion";
import { setSettingsHooks, settingsAt, settingsEscape, settingsPicking } from "./settings/settings";
import { CRASH, crashNotice } from "./notices/notices";
import "./notices/arrivals";
import "./steps/count";
import "./steps/steps";
import "./github/reviews";
import { chatOf, doneNotice, requestById, requestsView, reviewNotice, setRequestsView, unansweredNotice } from "./conversations/conversations";
import { pullCame, pullNotice, setPullHooks } from "./code/pr";
import "./code/panel";
import { setShellHooks } from "./box/shell";
import "./updates/updates";
import "./fit/fit";
import "./needs/needs";
import "./pill/pill";
import "./minimize";
import "./parked";
import "./press";
import "./selection";
import "./tasks/store";
import { closeTask } from "./tasks/tasks";
import { closeDoc, seeProposals, setDocHooks, setJiraDocs } from "./jira/doc";
import { setJiraAlerts } from "./jira/alerts";
import { setJiraFavs } from "./jira/favs";
import "./panel/panel";
import { closeFerloMenu } from "./talk/page";
import { chatsCleared, hearsBot, jiraDropped, lineDropped } from "./talk/talk";
import { askFromAway, notesBotOn, notesEscape, openNote, setNotesPrefs, whenVaultRead } from "./notes/notes";
import { botItems, setBot } from "./notes/bot";
import { setTaskPrefs } from "./tasks/reminder";
import "./tasks/words";
import "./side/side";
import "./side/width";
import { FIRST_LOOK } from "./tour/plan";
import "./tour/meet";
import "./tour/tour";
import { setTour } from "../settings/state";
import { isle, requestNotices, seenNotices, requestSpoken, onTest, OPEN_SIZE, unseen, root, failedAlone } from "./state";
import { toneOf, cardIds, modeNow } from "./mode";
import { taskActions, noteActions, jiraActions } from "./actions";
import { render, drawnMode, revealed, reveal, setClass, restSoon, drawnView, besidesSteps, stepsInPlace, homeStepsInPlace, guideFacesInPlace } from "./draw";
import { openOn, foldNow, pinned, tourOn, foldAway, ferloBack, pick, openIsland, setPinned, openPull, goToJira, openConversation, showBox, listJustSent } from "./go";
import { toast } from "./toast";
import { cameAway, quiet } from "./notices/stand";
import { reviewsAsked, repliesRead } from "./github/now";
import { tasksTick, TASKS_TICK_MS } from "./tasks/strip";
import { smallStepsInPlace } from "./closed/closed";
import { credsCame } from "./closed/floats";
import { setMascotSize, cutout, setCutout } from "./closed/small";
import { buildChanged } from "./talk/ferlo";
import { askBeforeUpdating } from "./updates/ask";
import { refreshHooksStatus } from "./steps/first";
import { listenForDrags, press, droppedUntil } from "./window/drag";
import { listenForResizes, resizing, applySize } from "./window/resize";
import { seePointer, setHovered, pinByClick, pointerIn, overDrawn, watchCover } from "./window/pointer";
import { fitWindowToContent, sizeBefore } from "./window/fit";

const OBS_SAID_MS = 5000;

// Who works on the closed island (#226): its ties to the island, before any draw.
setWorkHooks({
  sessions: () => isle.snapshot.sessions,
  tone: toneOf,
  reviewStands: (id) => requestNotices.has(`request-review:${id}`),
  redraw: render,
  mascot: () => isle.mascot,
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

setSecurityToast(toast);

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
    isle.away = payload;
    // Back to what came meanwhile: a napping mascot wakes for it (#145).
    if (!isle.away && (isle.cardWhileAway || cameAway)) stir();
    if (isle.away) {
      // The notch is drawn once more without the phrase, then waits. An
      // island left open by a click folds: open, every event redraws it (#51).
      quiet();
      isle.awayDrawn = false;
      foldNow();
    } else if (isle.cardWhileAway) {
      isle.cardWhileAway = false;
      // Back with an agent waiting: its card comes first, and rings once (#157).
      if (cardIds().length > 0 && isle.soundReady) playSound(isle.snapshot.approvals.some((card) => card.destructive) ? "red" : "amber");
    }
    // Back: the first steps that waited for somebody to look open now (#264).
    if (!isle.away && isle.stepsOwed && revealed) reveal();
    render();
    // The reminders that came meanwhile (#307).
    if (!isle.away) void tasksTick();
  });
  // Before any notice is heard: one that comes while nobody looks is kept (#157).
  const awayAtLaunch = await api.awayNow().catch(() => false);
  if (!awayChanged) isle.away = awayAtLaunch;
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
        if (isle.stepsOwed) reveal();
      }, 800);
      window.setTimeout(greet, 350);
    }
    reveal();
  });
  const { shown: opening, first } = await api.openingShown().catch(() => ({ shown: false, first: false }));
  isle.stepsOwed = first;
  // A new install is not told what changed: after its first steps, the tour is a first look (28/12).
  if (first) void api.islandSetNewsSeen(FIRST_LOOK).catch(() => { /* Told as what is new, then. */ });
  if (!opening || openingDone) reveal();
  else window.setTimeout(reveal, 110_000);
  let githubChanged = false;
  await listen<GithubStatus>(GITHUB_EVENT, (event) => {
    githubChanged = true;
    // A redraw under the pointer can lose a click: only for a change.
    const same = githubShown(isle.github) === githubShown(event.payload);
    isle.github = event.payload;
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
      outsideQueuesGo(isle.snapshot.sessions, render);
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
    if (isle.view === "cleanup" || says() !== before) render();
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
    setMusic(payload, isle.view === "music");
    // Closed, only what its bars or its cover say; folded with nobody looking, not even that.
    // Open on another page, only what its foot says (22/12): Spotify's memory, its place in the song, are the Music page's.
    const drawn = isle.view === null ? drawnMode === "peek" || `${musicKey()}|${musicWingKey()}` !== before : isle.view === "music" || musicFootKey() !== foot;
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
    if (isle.view === "music") musicDraw();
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
    if (ended && isle.soundReady && !isle.away && !(modeNow() === "open" && isle.view === "jira")) playSound(ended === "done" ? "bot" : "botSad");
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
    if (ended && answered && !(modeNow() === "open" && isle.view === "notes") && !(isle.talkOpen && hearsBot(answered.conv))) {
      isle.obsSaid = { item: answered, until: Date.now() + OBS_SAID_MS };
      window.setTimeout(render, OBS_SAID_MS + 30);
    }
    if (ended && isle.soundReady && !isle.away && !(modeNow() === "open" && isle.view === "notes")) playSound(ended === "done" ? "bot" : "botSad");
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
    if (isle.view === "catalog") render();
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
    isle.pinnedByItself = false;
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
    isle.updates = event.payload;
    // Back on Main, "‹ Catalog" would lead nowhere.
    if (!onTest() && (isle.cameFrom === "catalog" || (isle.cameFrom !== null && isNewSection(isle.cameFrom)))) isle.cameFrom = null;
    render();
    // After it: the screen is another one.
    if (onTest() !== was) buildChanged();
  });
  await listen<HooksStatus>(HOOKS_EVENT, (event) => {
    ({ installed: isle.hooksInstalled, outdated: isle.hooksOld } = event.payload);
    render();
  });
  let linkChanged = false;
  await listen<boolean>(LINK_EVENT, (event) => {
    linkChanged = true;
    isle.linkDown = event.payload;
    render();
  });
  void api.linkState().then((down) => {
    if (linkChanged) return;
    isle.linkDown = down;
    if (down) render();
  }).catch(() => { /* Up until the server says otherwise. */ });
  let islandChanged = false;
  await listen<IslandPrefs>(ISLAND_PREFS_EVENT, ({ payload }) => {
    islandChanged = true;
    applyLook(payload);
    // Not while the grip is held: the size it drags is the one shown.
    const size = payload.size ?? OPEN_SIZE;
    if (!resizing && (size[0] !== isle.openSize[0] || size[1] !== isle.openSize[1])) {
      isle.openSize = size;
      applySize();
      render();
    }
    if (payload.side !== isle.sideNow) {
      isle.sideNow = payload.side;
      render();
    }
    setSoundPrefs(payload);
    setTaskPrefs(payload);
    setNotesPrefs(payload);
    if (isle.view === "catalog") render();
    if (setCleanupPrefs(payload) && isle.view === "cleanup") render();
    if (setMusicPrefs(payload)) render();
    if (setAgentsPrefs(payload)) render();
    if (setJiraFavs(payload)) render();
    if (setPins(payload)) render();
    if (setJiraModel(payload) && isle.view === "jira") render();
    if (payload.small !== isle.smallIsland) {
      isle.smallIsland = payload.small;
      render();
    }
    isle.joinNotices = payload.join_notices;
    setLively(payload.lively);
    isle.talksOn = payload.talks;
    isle.newsSeen = payload.news_seen;
    isle.youMet = payload.you_met;
    isle.talkModel = payload.talk_model;
    const relabel = payload.language !== language();
    setLanguage(payload.language);
    if (relabel) {
      // Notices kept from before carry their phrase: made again in this language.
      for (const map of [unseen, requestNotices]) for (const [key, view] of map) map.set(key, view.again());
    }
    const resized = setMascotSize(payload.mascot_size);
    if (!relabel && !resized && isle.mascot === payload.mascot && isle.position === payload.position) return;
    isle.draggable = payload.drags;
    isle.mascot = payload.mascot;
    // The camera is only on top; Rust's word on it comes apart from this one.
    if (payload.position !== "top" && cutout) setCutout(null);
    isle.position = payload.position;
    render();
  });
  let cutoutChanged = false;
  await listen<IslandCutout | null>(ISLAND_CUTOUT_EVENT, ({ payload }) => {
    cutoutChanged = true;
    setCutout(payload);
    render();
  });
  await listen<boolean>(HOVER_EVENT, async (event) => {
    const turn = ++isle.hoverTurn;
    // Where it comes in, as the system sees it: on the cover, the mini player opens (21/12).
    if (event.payload && !isle.hovered) {
      const at = await api.islandPointer().catch(() => null);
      // Gone meanwhile: the newer event says so.
      if (turn !== isle.hoverTurn) return;
      if (at) seePointer(at);
    }
    setHovered(event.payload);
  });
  setRestHook((on) => {
    setClass(drawnMode === "open");
    // Awake again: its motions start now, on the page's beat.
    if (!on && !isle.away) onBeat(root);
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
    if (isle.view === "notices" && pinned && homeKey(event, root)) {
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
    if (!pinned || (event.target instanceof Element && event.target.closest("input:not([type=radio]), textarea, select, [contenteditable]"))) return;
    event.preventDefault();
    // In a conversation's history, Esc closes its reply's menu, then goes back to the list (#262).
    if (isle.view === "agents" && historyOpen()) {
      if (!historyEscape() && !replyEscape()) closeHistory();
      render();
      return;
    }
    // A talk box's menu (21/12) closes first.
    if (isle.view === "agents" && talkMenuOpen()) {
      setTalkMenu(null);
      return;
    }
    // In All, a question, a "…" open or "Select" goes first.
    if (isle.view === "agents" && agentsView() === "all" && allEscape()) {
      render();
      return;
    }
    // The open task first (#307).
    if (isle.view === "tasks" && closeTask(taskActions)) return;
    if (isle.view === "notes" && notesEscape()) return;
    if (isle.view === "jira" && closeDoc()) {
      render();
      return;
    }
    if (isle.view === "prs" && isle.prOpen === null && (codeBack() || actionsBack() || leaveRepo())) {
      render();
      return;
    }
    // The review being written first, then the pull request's page (#324).
    if (isle.view === "prs" && isle.prOpen !== null && root.querySelector(".gh-head")) {
      if (!root.querySelector(".gh-pop") || !closeReview()) isle.prOpen = null;
      render();
      return;
    }
    if (isle.view === "settings" && settingsEscape()) return;
    // Ferlo's page: its model's menu, then back to where it was opened from (23/12).
    if (isle.view === "ferlo") {
      if (!closeFerloMenu()) ferloBack();
      render();
      return;
    }
    if ((isle.view === "cleanup" && cleanupEscape()) || (isle.view === "catalog" && catalogEscape())) {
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
    if (pointerIn && !isle.hovered && floatShown() && !press?.dragging && Date.now() >= droppedUntil && overDrawn(at)) {
      isle.hovered = true;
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
    for (const { login, summary } of isle.github?.enabled ? shownAccounts(isle.github.accounts) : []) {
      const pull = summary.mine.find((p) => p.url === url);
      if (pull?.node_id) return { pull, login };
    }
    return null;
  });
  setReviewAskHooks(render, (say, back) => {
    if (isle.view === null) isle.sayNext = say;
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
    isle.justSent = id;
    staleAll();
    isle.view = "agents";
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
    if (payload.id === isle.justSent && session) staleAll();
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
    const before = isle.snapshot;
    isle.snapshot = event.payload;
    // Messages for a conversation begun elsewhere go once it stopped there (21/12).
    outsideQueuesGo(isle.snapshot.sessions, render);
    listJustSent();
    // Every step of every agent comes here, and only Agents shows them (#305), in its rows' words (#316).
    const onlySteps = besidesSteps(before) === besidesSteps(isle.snapshot);
    if (onlySteps && smallStepsInPlace()) return;
    if (modeNow() === "open" && drawnMode === "open" && onlySteps && (isle.view === "agents" ? stepsInPlace() : isle.view !== "notices" || homeStepsInPlace())) {
      guideFacesInPlace();
      // A face or a critter it changed starts its motion on the page's beat, as a redraw does.
      onBeat(root);
      return;
    }
    render();
  });
  const [initialSnapshot] = await Promise.all([api.snapshot(), refreshHooksStatus(), api.githubStatus().then((value) => { if (!githubChanged) isle.github = value; }).catch(() => { /* GitHub is optional. */ }), api.githubPhotos().then((urls) => { if (!photosChanged) setPhotos(urls); }).catch(() => { /* Initials meanwhile. */ }), api.updatesStatus().then((value) => { if (!updatesChanged) isle.updates = value; }).catch(() => { /* Without a status the first steps leave updates out until the next event. */ }), api.islandPrefs().then((value) => { if (!islandChanged) { applyLook(value); isle.openSize = value.size ?? OPEN_SIZE; applySize(); setMascotSize(value.mascot_size); isle.sideNow = value.side; ({ mascot: isle.mascot, position: isle.position, drags: isle.draggable, join_notices: isle.joinNotices } = value); setSoundPrefs(value); setTaskPrefs(value); setNotesPrefs(value); setAgentsPrefs(value); setJiraFavs(value); setPins(value); setJiraModel(value); setCleanupPrefs(value); setMusicPrefs(value); isle.smallIsland = value.small; setLively(value.lively); isle.talksOn = value.talks; isle.newsSeen = value.news_seen; isle.youMet = value.you_met; isle.talkModel = value.talk_model; setLanguage(value.language); } }).catch(() => { /* Keep the island defaults. */ }), api.islandCutout().then((value) => { if (!cutoutChanged) setCutout(value); }).catch(() => { /* Keep the regular layout. */ })]);
  if (!snapshotChanged) isle.snapshot = initialSnapshot;
  render();
  // In the language just read.
  void api.crashLast().then((crash) => {
    if (!crash) return;
    requestNotices.set(CRASH, crashNotice(crash));
    render();
  }).catch(() => { /* Told at the next launch. */ });
  isle.soundReady = true;
  void tasksTick();
  window.setInterval(() => void tasksTick(), TASKS_TICK_MS);
  // The mascot's own lines (20/12): drawn once their minutes come; folded and unchanged, the draw stops early.
  window.setInterval(() => {
    if (drawnMode === "folded" && !isle.away) render();
  }, 60_000);
  // What came while Ferlo was closed may be in already (#157).
  if (isle.welcomeOwed || cameAway) render();
}

void start();
