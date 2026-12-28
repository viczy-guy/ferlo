import { button, el } from "../../shared/dom";
import type { TaskLink } from "../../shared/ipc";
import { t } from "../../shared/i18n";
import { savedNote } from "../cards/cards";
import { shownAccounts } from "../github/github";
import { stir } from "../mascot/lively";
import { homeFeed } from "../home/home";
import { jiraLine, jiraUp, jiraWaits } from "../jira/jira";
import { dueTasks, loadTasks, nowHere, type SeenTask, tasksFailed, tasksStale } from "./store";
import { recentNotes } from "../notes/notes";
import { reminderCard, reminderLine, reminderUp, ringReminder, settleSeen } from "./reminder";
import { TONE } from "./words";
import { isle, type Mode } from "../state";
import { cardUp } from "../mode";
import { taskActions } from "../actions";
import { atlantisNow, revealed, render } from "../draw";
import { goToJira, goToTask } from "../go";
import { undo } from "../toast";
import { reviewPulls, prAsks } from "../github/now";

/** What a task can be tied to now: the pull requests in sight, their plans, the conversations at work and the notes opened last. */
export function linksNow(): TaskLink[] {
  const mine = isle.github?.enabled ? shownAccounts(isle.github.accounts).flatMap(({ summary }) => summary.mine) : [];
  const pulls = new Map([...mine, ...reviewPulls().values()].map((pull) => [pull.url, pull]));
  return [
    ...[...pulls.values()].map((pull): TaskLink => ({ kind: "pr", to: pull.url, label: `#${pull.number} ${pull.title}` })),
    ...atlantisNow.map(({ pull }): TaskLink => ({ kind: "plan", to: pull.url, label: `#${pull.number}${pull.plan?.env ? ` ${pull.plan.env}` : ""}` })),
    ...isle.snapshot.sessions.map((s): TaskLink => ({ kind: "session", to: `${s.key.agent} ${s.key.session_id}`, label: s.prompt ?? s.cwd?.split(/[\\/]/).filter(Boolean).at(-1) ?? s.key.agent })),
    ...recentNotes().slice(0, 5).map((note): TaskLink => ({ kind: "note", to: note.path, label: note.title })),
  ];
}

/** What the JiraBot asks or answered, and a reminder, seen from a section that does not show them. */
export function reminderStrip(): HTMLElement[] {
  const [first] = dueTasks();
  const jira = isle.view === "jira" ? null : jiraWaits();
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
export function reminderNow(task: SeenTask | null, fold?: () => void): HTMLElement[] {
  return task ? [reminderCard(task, dueTasks().length - 1, taskActions, () => goToTask(task), fold)] : [];
}

/** The reminders this draw shows: all of them on Home (none on its "what happened" page), the first as a card or over another section. The pill's turns, or its number alone, do not count. */
export function remindersDrawn(mode: Mode): SeenTask[] {
  if (mode === "card" || (mode === "peek" && cardUp())) return isle.snapshot.approvals.length > 0 || savedNote() || undo || jiraUp() || prAsks() ? [] : [reminderUp() ?? []].flat();
  if (mode !== "open") return [];
  if (isle.view === "notices") return homeFeed() ? [] : dueTasks();
  return dueTasks().slice(0, 1);
}

/** Often enough for a reminder to come on its minute; at rest, two texts compared. */
export const TASKS_TICK_MS = 10_000;
let minuteDrawn = "";
export async function tasksTick(): Promise<void> {
  const failed = tasksFailed();
  let changed = tasksStale() && ((await loadTasks()) !== null || tasksFailed() !== failed);
  if (isle.soundReady && revealed) {
    const rang = ringReminder(isle.away);
    if (rang && !isle.away) {
      stir();
      isle.bounce = { tone: rang };
    }
    changed ||= rang !== null;
  }
  changed = (await settleSeen(isle.hovered || isle.away)) || changed;
  // "In 10 min" is 9 now, and the agenda's line went down.
  const minute = nowHere();
  changed ||= !isle.away && minute !== minuteDrawn && (dueTasks().length > 0 || isle.view === "tasks" || isle.view === "notices");
  minuteDrawn = minute;
  if (changed) render();
}
