import { api, type GithubNotice, NOTICE_SWITCH } from "../../shared/ipc";
import { t } from "../../shared/i18n";
import { hears, playSound } from "../../shared/sounds";
import { cardLine, cardTone } from "../cards/cards";
import { askCame } from "../github/ask";
import { heldReplies, letGo } from "../github/reply";
import { photoKey } from "../github/faces";
import { shownAccounts } from "../github/github";
import { rank, sessionKey, type Tone, topTone } from "../notch";
import { stir } from "../mascot/lively";
import { happened, keepDone } from "../home/day";
import { cleanupWarned, warnedLine } from "../cleanup/cleanup";
import { jiraAsking, jiraCardId, jiraKey, jiraLine, jiraWaits, sawJira } from "../jira/jira";
import { act, agentNotice, facedBy, githubNotice, joinKind, noticeLine, type Phrase, type ViewNotice } from "./notices";
import { arrive, EMPTY, members, next as moveOn } from "./arrivals";
import { isReview } from "../github/reviews";
import { type Need, needsOf } from "../needs/needs";
import type { Line } from "../pill/pill";
import { dueTasks } from "../tasks/store";
import { setDone } from "../tasks/tasks";
import { reminderKey, reminderLine, reminderTones } from "../tasks/reminder";
import { TONE } from "../tasks/words";
import { isle, unseen, requestNotices, seenNotices, knownNotices, hiddenNotices, offBefore, hushedBefore, arrived, previousStates, seen, rungCards, requestSpoken } from "../state";
import { toneOf, cardIds, modeNow } from "../mode";
import { taskActions } from "../actions";
import { render } from "../draw";
import { goToCards, goToJira, goToTask, goToCleanup, goTo } from "../go";
import { markDone } from "../toast";
import { replierOf, pullByUrl } from "../github/now";

/** GitHub's notices of the shown accounts, worked out once per render. */
let githubNow: ViewNotice[] = [];

/** Something came while nobody was looking, or while Ferlo was closed. */
export let cameAway = false;

/** Every GitHub notice of the shown accounts, once each, clicked away or not; and the boxes kept for replies sent (#261). */
function allGithubNotices(): ViewNotice[] {
  if (!isle.github?.enabled) return [];
  const byKey = new Map<string, ViewNotice>();
  for (const { summary } of shownAccounts(isle.github.accounts)) {
    for (const notice of summary.notices) {
      const view = githubNotice(notice);
      if (!byKey.has(view.key)) byKey.set(view.key, view);
    }
  }
  const views = [...byKey.values()];
  const shown = new Set(shownAccounts(isle.github.accounts).map((a) => a.login.toLowerCase()));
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
export function letReplyGo(view: ViewNotice): void {
  const login = view.github?.reply ? (view.replier ?? replierOf(view.github)) : undefined;
  if (login && view.github) letGo(login, view.github);
}

/** A reply's box as it was sent, kept while GitHub's answer moved its notice on: a key of its own, beside a newer comment's, and its reply's account. */
function keptBox(login: string, notice: GithubNotice): ViewNotice {
  return { ...githubNotice(notice), key: `github:${notice.key} ${notice.url} ${login.toLowerCase()}`, replier: login, again: () => keptBox(login, notice) };
}

/** Every notice standing, the most urgent first: agents', gone sessions' and GitHub's. */
export function activeNotices(): ViewNotice[] {
  const live = new Set(isle.snapshot.sessions.map(sessionKey));
  const notices = [
    ...isle.snapshot.sessions.filter((s) => !s.request).map((s) => agentNotice(s, toneOf(s))),
    ...[...unseen.values()].filter((n) => !live.has(n.key)),
    ...requestNotices.values(),
    ...githubNow.filter((n) => !seenNotices.has(n.key)),
  ].filter((n): n is ViewNotice => n !== null);
  return notices.sort((a, b) => rank(b.tone) - rank(a.tone));
}

/** You looked, or nobody looks: nothing waits to be said and the groups close (#258). */
export function quiet(): void {
  window.clearTimeout(isle.sayTimer);
  isle.sayTimer = undefined;
  isle.arrivals = EMPTY;
}

/** The phrase on screen (#258): its notices still standing, or `null`. */
export function phraseNow(standing: ViewNotice[]): (Phrase & { id: string; tone: Exclude<Tone, "gray"> }) | null {
  const said = isle.arrivals.saying;
  if (!said) return null;
  const byKey = new Map(standing.map((n) => [n.key, n]));
  const notices = members(isle.arrivals, said.entry).flatMap((key) => byKey.get(key) ?? []);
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
  const accounts = isle.github?.enabled ? shownAccounts(isle.github.accounts) : [];
  for (const [login, keys] of knownNotices) {
    if (accounts.some((a) => a.login === login)) continue;
    knownNotices.delete(login);
    hiddenNotices.set(login, keys);
  }
  for (const login of hiddenNotices.keys()) {
    // Shown again, or signed out.
    if (accounts.some((a) => a.login === login) || (isle.github?.enabled && !isle.github.accounts.some((a) => a.login === login))) hiddenNotices.delete(login);
  }
  // Only once every account answered: one that failed for a moment would bring back what you marked done.
  if (accounts.length > 0 && isle.github?.accounts.every((a) => !a.shown || (a.state === "ok" && a.summary !== null))) {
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
export function updateTone(): void {
  const live = new Set<string>();
  const spoken: ViewNotice[] = [];
  for (const session of isle.snapshot.sessions) {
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
  const cardRing = topTone(isle.snapshot.approvals.filter((card) => !rungCards.has(card.request_id)).map(cardTone));
  for (const id of rungCards) if (!cards.has(id)) rungCards.delete(id);
  for (const id of cards) rungCards.add(id);
  spoken.push(...requestSpoken.splice(0));
  const came = [...spoken, ...freshGithubNotices()].sort((a, b) => rank(b.tone) - rank(a.tone));
  for (const view of came) happened(view);
  keepDone(seenNotices);
  let ring: Tone = newCard ? topTone(["amber", cardRing]) : "gray";
  if (isle.away) {
    // Nobody is looking (#157): what came waits on Home, without a sound or a phrase.
    isle.cardWhileAway ||= newCard;
    cameAway ||= came.length > 0;
  } else {
    if (cameAway) {
      cameAway = false;
      isle.welcomeOwed = true;
    }
    // A nap ends for what is new, not for what stands (#145).
    if (came.length > 0 || newCard) stir();
    let review = false;
    let tic = false;
    if (isle.soundReady) {
      const now = Date.now();
      const there = new Set(activeNotices().map((n) => n.key));
      for (const view of came) {
        // One of yours just opened (decision 64) comes out as a card, with who reviews it.
        if (askCame(view.github)) {
          ring = topTone([ring, view.tone]);
          continue;
        }
        const { state, joined } = arrive(isle.arrivals, { key: view.key, tone: view.tone, kind: isle.joinNotices ? joinKind(view) : null, stays: view.session?.state === "waiting_input" }, now, (key) => there.has(key));
        isle.arrivals = state;
        tic ||= joined;
        if (joined) continue;
        ring = topTone([ring, view.tone]);
        review ||= isReview(view);
      }
    }
    if (isle.soundReady && ring !== "gray") {
      const rang = playSound(ring);
      // Under a louder sound, a moment later: a new review always rings (#179).
      if (review && (!rang || ring !== "blue") && hears("blue")) window.setTimeout(() => !isle.away && playSound("blue"), 2500);
    } else if (tic) playSound("join");
  }
  const stand = activeNotices();
  const keys = new Set(stand.map((n) => n.key));
  // On the pill, the line moves on: the phrase ended, or its notices went. Open or grown into a card, it waits.
  if (["folded", "peek"].includes(modeNow())) isle.arrivals = moveOn(isle.arrivals, Date.now(), (key) => keys.has(key));
  const color = colorNow(stand);
  if (color !== "gray" && rank(color) > rank(isle.tone)) isle.bounce = { tone: color };
  isle.tone = color;
}

/** The island's color (#258): amber and red while they stand, the others while their phrase speaks. */
export function colorNow(stand: ViewNotice[]): Tone {
  const urgent = (t: Tone): Tone => (rank(t) >= rank("amber") ? t : "gray");
  return topTone([...isle.snapshot.approvals.map(cardTone), ...(jiraAsking() ? ["amber" as const] : []), ...reminderTones(), ...cleanupWarned().map((): Tone => "amber"), ...isle.snapshot.sessions.map((s) => urgent(toneOf(s))), ...stand.map((n) => urgent(n.tone)), phraseNow(stand)?.tone ?? "gray"]);
}

/** What a notice's line shows: who, their photo as it is now (#90), what and where. */
export function lineKey(notice: ViewNotice): string {
  const faced = facedBy(notice, pullByUrl);
  // Who asks for a review comes with GitHub's next answer, after the notice.
  const asks = notice.github?.kind === "review" ? pullByUrl(notice.github.url, true)?.requested_by ?? "" : "";
  return `${notice.key}|${notice.tone}|${notice.say}|${notice.detail}|${notice.github?.title ?? ""}|${asks}|${faced ? `${faced}:${photoKey(faced)}` : ""}`;
}

/** What waits for you, as the pill, the peek and Home say it: each once, the agents stopped on a card first. */
export interface Waiting {
  lines: Line[];
  /** The most urgent one's color. */
  tone: Tone;
  /** What they say: the same, nothing to draw again. */
  key: string;
  needs: Need[];
}

export function waitingNow(stand: ViewNotice[]): Waiting {
  const cards = isle.snapshot.approvals;
  const jira = jiraWaits();
  const jiraTone = jira?.state === "asking" ? "amber" : "blue";
  const reminders = dueTasks();
  const warned = cleanupWarned();
  const needs = needsOf(stand);
  return {
    lines: [
      ...cards.map((card): Line => ({ key: card.request_id, tone: cardTone(card), parts: () => cardLine(card), act: t("needs.answer"), go: () => goToCards(card.request_id) })),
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
    tone: topTone([...cards.map(cardTone), ...(jira ? [jiraTone] as const : []), ...reminders.map((task) => TONE[task.priority]), ...warned.map((): Tone => "amber"), ...needs.map((n) => n.tone)]),
    key: [...cards.map((c) => c.request_id), ...(jira ? [jiraKey(jira)] : []), ...reminders.map(reminderKey), ...warned.map((one) => `${one.about} ${one.small}`), ...needs.map((n) => lineKey(n.lead))].join(),
    needs,
  };
}
