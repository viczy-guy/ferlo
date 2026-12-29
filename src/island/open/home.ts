import { api, type PendingApproval, type SessionView } from "../../shared/ipc";
import { t } from "../../shared/i18n";
import { agentWords } from "../cards/cards";
import { shownAccounts } from "../github/github";
import { agentName, byUrgency, sessionKey } from "../notch";
import { agenda, happenedNow, newsCount } from "../home/count";
import { dayKey, dayNow, sawDay } from "../home/day";
import { agendaCard, feedLink, happenedPage, healthBanner, homeCards, homeFeed, homeHead, planLine, pullsCard, type Run, runningCard } from "../home/home";
import { settingsAt } from "../settings/settings";
import { changeTasks, nowHere, tasksNow } from "../tasks/store";
import { setDone } from "../tasks/tasks";
import { isle } from "../state";
import { toneOf } from "../mode";
import { taskActions } from "../actions";
import { render, atlantisNow } from "../draw";
import { goToEntry, placeOf, pick, goToTask, acknowledgeSession, openConversation, goToCards, openAtlantis } from "../go";
import type { Waiting } from "../notices/stand";
import { reviewsNow, runsForYou } from "../github/now";
import { toHome } from "../github/repos";
import { chatNumber } from "../closed/floats";
import { sessionCritter } from "./agents";
import { updateQuestionBox, updatePills } from "../updates/ask";
import { firstSteps } from "../steps/first";

/** What came since you last looked, without what still waits for you. */
export const newsNow = (waiting: Waiting): number => newsCount(happenedNow(dayNow().entries, waitingKeys(waiting)), dayNow().seen_ms);
const waitingKeys = (waiting: Waiting): Set<string> => new Set(waiting.needs.flatMap((need) => need.notices.map(dayKey)));

/** Home (#305, 19/12): what matters now in four cards; what waits for you that none shows, above them; what happened, a page below. */
export function homeItems(accounts: ReturnType<typeof shownAccounts>, reviews: ReturnType<typeof reviewsNow>, waiting: Waiting): HTMLElement[] {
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
  const runs = byUrgency(isle.snapshot.sessions.filter((s) => s.state === "working" || s.state === "thinking" || toneOf(s) === "amber"), toneOf);
  const asked = (s: SessionView): PendingApproval | undefined => isle.snapshot.approvals.find((a) => a.session.agent === s.key.agent && a.session.session_id === s.key.session_id);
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
        isle.cameFrom = "notices";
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
          isle.replyAt = s.request ? Date.now() : 0;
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
      isle.cameFrom = "notices";
      openAtlantis(w.pull.url);
    }));
    cards.push(pullsCard([...waiting.lines.filter((line) => pulls.includes(line.key)), ...plans], reviews.count + own, () => {
      isle.prOpen = null;
      toHome("mine");
      pick("prs");
    }));
  }
  return [
    homeHead(waiting.lines.length, now),
    ...(!isle.steps && isle.linkDown ? [healthBanner("link", () => void api.linkTry().catch(() => { /* The next try comes anyway. */ }))] : []),
    ...(!isle.steps && !isle.linkDown && (isle.hooksInstalled === false || isle.hooksOld) ? [healthBanner(isle.hooksOld ? "old" : "deaf", () => void settingsAt("agents"))] : []),
    ...(isle.updateAsk ? [updateQuestionBox()] : []),
    ...updatePills(),
    ...(isle.steps ? [firstSteps()] : []),
    homeCards(cards),
    feedLink(news, render),
  ];
}
