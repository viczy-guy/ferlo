/** A task's moments and choices in words (#307), in the language shown. */

import { language, t } from "../../shared/i18n";
import type { Task } from "../../shared/ipc";
import type { Tone } from "../notch";
import { dateOf, daysTo, minutesTo } from "./when";

export const TONE: Record<Task["priority"], Exclude<Tone, "gray">> = { normal: "green", important: "amber", urgent: "red" };

const format = (day: string, options: Intl.DateTimeFormatOptions): string =>
  new Intl.DateTimeFormat(language() === "pt" ? "pt-BR" : "en-GB", options).format(dateOf(day)).replace(/\./g, "");

export const weekday = (day: string): string => format(day, { weekday: "short" });

/** "hoje", "amanhã", "ontem", "sexta-feira", "seg, 21 de dez". */
export function dayWords(day: string, now: string): string {
  const days = daysTo(day, now);
  if (days === 0) return t("tasks.today");
  if (days === 1) return t("tasks.tomorrow");
  if (days === -1) return t("tasks.yesterday");
  return days > 1 && days < 7 ? format(day, { weekday: "long" }) : format(day, { weekday: "short", day: "numeric", month: "short" });
}

/** How long before it the island tells: "30 min", "1 h". */
export const leadWords = (minutes: number): string =>
  minutes === 0 ? t("tasks.lead.none") : t("tasks.lead.before", minutes % 1440 === 0 ? t("tasks.days", minutes / 1440) : minutes % 60 === 0 ? `${minutes / 60} h` : `${minutes} min`);

/** "adiada para amanhã 15:00": put off to today without an hour, said as today. */
const putOff = (later: string, timed: boolean, now: string): string =>
  t("tasks.putOff", [daysTo(later, now) === 0 ? "" : dayWords(later, now), timed ? later.slice(11) : ""].filter(Boolean).join(" ") || t("tasks.today"));

/** The task in one line: when, how it is told, how it repeats, its steps. */
export function metaWords(task: Task, now: string): string {
  if (task.done) return t("tasks.doneOn", dayWords(task.done, now));
  const steps = task.steps.filter((step) => step.done).length;
  return [
    task.day ? dayWords(task.day, now) : "",
    task.time ?? "",
    task.later ? putOff(task.later, task.time !== null, now) : task.time && task.lead > 0 ? leadWords(task.lead) : "",
    task.repeat ? t(`tasks.repeat.${task.repeat}`) : "",
    task.steps.length > 0 ? t("tasks.stepsOf", steps, task.steps.length) : "",
    task.note ? t("tasks.hasNote") : "",
  ].filter(Boolean).join(" · ");
}

/** A task's line in the list (21/12): its day first, its hour, ⏰ how long before, ↻ how it repeats, ≡ a description, ☑ its steps. */
export function rowWords(task: Task, now: string): string[] {
  if (task.done) return [t("tasks.doneOn", dayWords(task.done, now))];
  const steps = task.steps.filter((step) => step.done).length;
  return [
    task.day ? dayWords(task.day, now) : "",
    task.time ?? "",
    task.later ? putOff(task.later, task.time !== null, now) : task.time ? `⏰${task.lead > 0 ? ` ${leadWords(task.lead)}` : ""}` : "",
    task.repeat ? `↻ ${t(`tasks.repeat.${task.repeat}`)}` : "",
    task.note ? "≡" : "",
    task.steps.length > 0 ? `☑ ${steps}/${task.steps.length}` : "",
  ].filter(Boolean);
}

/** On the reminder: "começa em 10 min", "agora", "era às 14:00". */
export function startWords(task: Task, now: string): string {
  const minutes = minutesTo(task, now);
  if (minutes === null || !task.day || !task.time) return "";
  if (minutes > 0) return t("tasks.startsIn", minutes < 60 ? `${minutes} min` : minutes < 1440 ? `${Math.floor(minutes / 60)} h${minutes % 60 ? ` ${minutes % 60}` : ""}` : t("tasks.days", Math.round(minutes / 1440)));
  if (minutes > -2) return t("tasks.now");
  return daysTo(task.day, now) === 0 ? t("tasks.was", task.time) : t("tasks.wasOn", dayWords(task.day, now), task.time);
}
