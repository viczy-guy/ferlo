/**
 * What comes out of the small island at the top (21/12), each in its
 * balloon (float.ts): a phrase, an approval (the same answer as its card,
 * never more), the PR you just opened, an urgent reminder, a warning of
 * memory or disk, and what a bot answered or asks. Main says what is up and
 * where each goes; here only how it reads.
 */

import { api, type BotItem, type JiraItem, type PendingApproval, type PullRequest } from "../../shared/ipc";
import { el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { cardLine, detailBox, folderOf, lightUp, notePresses, settled } from "../cards/cards";
import { firstLine } from "../conversations/conversations";
import { heavyNote, heavyRows, type Warned } from "../cleanup/cleanup";
import { askCard } from "../github/ask";
import { botKid } from "../critter/critter";
import { changeTasks } from "../tasks/store";
import type { SeenTask } from "../tasks/store";
import { reminderLine } from "../tasks/reminder";
import type { ViewNotice } from "../notices/notices";
import type { Found } from "./creds";
import { type Out, outButton } from "./float";

/** Of an answer, what a balloon says. */
const SAID_MAX = 120;

/** Where a balloon's buttons go, and what the mascot says once it is done. */
export interface OutHooks {
  render: () => void;
  /** The mascot says it under itself, in green. */
  finish: (text: string) => void;
  /** Put away for now: it stays where it was. */
  fold: () => void;
}

/** A phrase: its words as the pill had them, its place under, its button. */
export function phraseOut(key: string, parts: HTMLElement[], color: string, more: number, go: () => void, ignore: () => void, hold: (on: boolean) => void): Omit<Out, "who"> {
  const act = parts.at(-1);
  const label = act?.classList.contains("say-act") ? act.textContent ?? "" : "";
  return { key, color, head: label ? parts.slice(0, -1) : parts, buttons: label ? [outButton(label, go, true)] : [], more, ignore, open: go, hold };
}

/** The same words on a line, where no balloon with buttons fits (the bigger island, the side): its name, how it went and what to know; `parts`, the line it had; `alone`, its critter is beside it: no sign of its own. */
export function outLine(out: Omit<Out, "who">, parts: HTMLElement[], alone: boolean): HTMLElement[] {
  const name = out.head.at(-1);
  if (typeof name !== "string") return parts;
  const words = el("span", "say-text say-text--two");
  const small = el("small");
  small.style.setProperty("--said", out.color);
  const about = out.sub ?? out.line ?? out.where;
  small.append(...(out.say ? [el("b", undefined, out.say), ...(about ? [" · "] : [])] : []), about ?? "");
  words.append(el("b", undefined, name), small);
  const [sign] = parts;
  const act = out.buttons.at(-1)?.textContent;
  return [...(!alone && sign && !sign.classList.contains("say-text") ? [sign] : []), words, ...(act ? [el("span", "say-act", act)] : [])];
}

/** What one conversation tells (28/12): its name first, what to know of it, then how it went, how long and where. */
export interface ChatTells {
  name: string;
  state: "done" | "wait" | "fail";
  /** Its question, the step it stopped at, or its answer's first line. */
  sub?: string;
  took?: number;
  files?: number;
  where: string;
}
const CHAT_TONE = { done: "green", wait: "amber", fail: "red" } as const;

/** "4 min", as its box says it. */
const tookWords = (ms: number): string => t("box.took", Math.floor(ms / 60_000));

/** A conversation says it itself, in its own words: the border tells how it went, its critter who it is. */
export function chatOut(key: string, chat: ChatTells, more: number, go: () => void, ignore: () => void, hold: (on: boolean) => void): Omit<Out, "who"> {
  const { state, took, files } = chat;
  return {
    key,
    color: `var(--tone-${CHAT_TONE[state]})`,
    head: [chat.name],
    ...(chat.sub ? { sub: chat.sub } : {}),
    asks: state === "wait",
    say: state === "done" ? (took === undefined ? t("out.say.done") : t("out.say.doneIn", tookWords(took))) : t(state === "wait" ? "out.say.wait" : "out.say.fail"),
    where: [chat.where, ...(state === "done" && files ? [t("box.files", files)] : [])].filter(Boolean).join(" · "),
    buttons: [outButton(`${t(state === "done" ? "box.see" : state === "wait" ? "out.answer" : "box.seeError")} ›`, go, true)],
    more,
    ignore,
    open: go,
    hold,
  };
}

/** Several done while you did not look: each by its name, one click from it. */
export function chatsOut(key: string, chats: { chat: ChatTells; who: Element; go: () => void }[], more: number, go: () => void, ignore: () => void, hold: (on: boolean) => void): Omit<Out, "who"> {
  const body = el("div", "fl-rows");
  for (const { chat, who, go: open } of chats.slice(0, MOST_ROWS)) {
    const row = outButton("", open);
    row.className = "btn fl-row";
    row.append(who, el("span", undefined, chat.name), el("small", undefined, chat.took === undefined ? "" : tookWords(chat.took)));
    body.append(row);
  }
  const rest = chats.length - MOST_ROWS;
  return {
    key,
    color: "var(--tone-green)",
    head: [t("out.chatsDone", chats.length)],
    body,
    line: chats.map(({ chat }) => chat.name).join(", "),
    where: [...new Set(chats.map(({ chat }) => chat.where).filter(Boolean))].join(", ") + (rest > 0 ? ` · ${t("island.more", rest)}` : ""),
    buttons: [outButton(`${t("box.see")} ›`, go, true)],
    more,
    ignore,
    open: go,
    hold,
  };
}
const MOST_ROWS = 3;
/** The letters that leave room for where, beside the button. */
const SAY_BESIDE = 26;

/** GitHub's and Atlantis's, one alone: the pull request by its title, then who did what, and where. */
export function pullOut(base: Omit<Out, "who">, notice: ViewNotice, parts: HTMLElement[]): Omit<Out, "who"> {
  const github = notice.github;
  if (!github?.title) return base;
  const words = parts[1]?.querySelector("b")?.textContent ?? notice.say;
  const said = github.kind === "approved" && !github.by ? t("box.approvedPr", github.number) : words === t("notice.review") ? t("out.say.review") : words;
  const at = parts[1]?.querySelector("small")?.textContent ?? notice.detail;
  // Its number once.
  const where = said.includes(`#${github.number}`) ? at.replace(` #${github.number}`, "") : at;
  // Too long to stand beside it, where goes over it.
  return { ...base, head: [...(parts[0] ? [parts[0]] : []), github.title], say: said, ...(said.length > SAY_BESIDE ? { sub: where } : { where }) };
}

/** An approval (#78): who asks and for what, and the two answers its card has; "Sempre…" only on the card, in the island. */
export function approvalOut(approval: PendingApproval, name: string, more: number, go: () => void, h: OutHooks): Omit<Out, "who" | "color"> {
  const id = approval.request_id;
  const [icon, words] = cardLine(approval);
  const title = words?.querySelector("b")?.textContent ?? "";
  const body = detailBox(approval);
  const risks = [approval.outside_project && t("card.outsideProject"), approval.outside_sandbox && t("card.outsideSandbox")].filter((r): r is string => Boolean(r));
  const buttons = approval.questions.length > 0
    ? [outButton(`${t("out.answer")} ›`, go, true)]
    : [
      outButton(t("card.deny"), settled(id, () => {
        void api.respond(id, "deny");
        h.finish(t("out.denied"));
        h.fold();
      })),
      outButton(t("card.allow"), settled(id, () => {
        void api.respond(id, "allow");
        h.finish(t("out.allowed"));
        h.fold();
      }), true),
    ];
  return {
    key: `card:${id}`,
    head: [...(icon ? [icon] : []), title],
    // Which conversation, too: several may work in one folder.
    sub: [...risks, name, folderOf(approval)].filter(Boolean).join(" · "),
    ...(body ? { body } : {}),
    buttons,
    more,
    ignore: h.fold,
    open: go,
    // The card's own guard: a press before it settled, or dragged onto a button, answers nothing.
    arm: (node) => {
      // Seen, for the card's clock (draw.ts: cardsOutOfSight).
      node.classList.add("fl-balloon--card");
      notePresses(node, id);
      lightUp(node, id);
    },
  };
}

/** The PR you just opened, with who reviews it (decision 64): the panel of its card, under its line. */
export function prOut(pull: PullRequest, login: string, h: OutHooks): Omit<Out, "who"> {
  const card = askCard(pull, login, h.fold);
  card.classList.add("fl-ask");
  // The card's own fold ("–") puts it away for good: the balloon's × is that.
  const fold = (): void => card.querySelector<HTMLButtonElement>(".card-head .task-x")?.click();
  return { key: `pr:${pull.url}`, color: "var(--tone-green)", head: [t("prs.created")], body: card, buttons: [], more: 0, ignore: fold, open: () => {} };
}

/** An urgent reminder: its title, when it was, an hour later or open it. */
export function reminderOut(task: SeenTask, more: number, open: () => void, h: OutHooks): Omit<Out, "who"> {
  const [clock, words] = reminderLine(task);
  const title = words?.querySelector("b")?.textContent ?? task.title;
  const sub = words?.querySelector("small")?.textContent ?? "";
  return {
    key: `task:${task.id}`,
    color: "var(--tone-amber)",
    head: [...(clock ? [clock] : []), title],
    sub,
    buttons: [
      outButton(t("out.snooze"), () => {
        void changeTasks({ do: "later", id: task.id, minutes: 60 }).then(h.render);
        h.finish(t("out.snoozed"));
      }),
      outButton(`${t("tasks.open")} ›`, open, true),
    ],
    more,
    ignore: h.fold,
    open,
  };
}

/** Memory or disk near the limit: what to see, and for the memory who weighs (23/12); it stays until put away. `agents`, the conversations. */
export function warnedOut(warned: Warned, go: () => void, agents: () => void, h: OutHooks): Omit<Out, "who"> {
  const rows = warned.about === "memory" ? heavyRows(h.render, agents, (label, press) => outButton(label, press)) : [];
  const body = el("div", "out-heavy");
  body.append(...rows, ...(rows.length > 0 ? heavyNote() : []));
  return {
    key: `warn:${warned.about}:${warned.title}`,
    color: "var(--tone-amber)",
    head: [warned.title],
    sub: warned.small,
    ...(rows.length > 0 ? { body } : {}),
    buttons: warned.about === "memory"
      ? [outButton(t("cleanup.notNow"), () => void api.cleanupWarned("memory").catch(h.fold)), outButton(`${t("cleanup.seeAll")} ›`, go, true)]
      : [outButton(`${t("out.seeClean")} ›`, go, true)],
    more: 0,
    ignore: h.fold,
    open: go,
  };
}

/** The JiraBot asking for your Permitir, or done: its kid comes out with it (F38). */
export function jiraOut(item: JiraItem, asking: boolean, go: () => void, h: OutHooks): Out {
  const failed = item.state === "failed";
  const answer = firstLine((item.after.length > 0 ? item.after : item.answer).map((line) => line.pieces.map((piece) => piece.text).join("")).join("\n"), SAID_MAX);
  return {
    key: `jira:${item.id}:${asking}`,
    who: botKid("jira", asking ? "wait" : failed ? "fail" : "done", 22, item.id),
    badge: asking ? "wait" : failed ? "fail" : "done",
    color: `var(--tone-${asking ? "amber" : failed ? "red" : "green"})`,
    ...(asking ? { head: [t("jira.asks")], sub: item.ask } : { head: [item.ask], sub: failed ? item.error ?? "" : answer, say: t(failed ? "out.say.unanswered" : item.changes.length > 0 ? "out.say.done" : "out.say.answered"), where: "JiraBot" }),
    buttons: [outButton(`${asking ? t("tasks.open") : t("jira.seeAnswer")} ›`, go, true)],
    more: 0,
    ignore: h.fold,
    open: go,
  };
}

/** The ObsidianBot answered (or could not): its kid comes out with it (F38). */
export function obsOut(item: BotItem, go: () => void, h: OutHooks): Out {
  const failed = item.state === "failed";
  return {
    key: `obs:${item.id}`,
    who: botKid("obs", failed ? "fail" : "done", 22, item.conv),
    badge: failed ? "fail" : "done",
    color: `var(--tone-${failed ? "red" : "green"})`,
    head: [item.ask],
    ...(failed ? {} : { sub: firstLine(item.answer, SAID_MAX) }),
    say: t(failed ? "out.say.unanswered" : "out.say.answered"),
    where: "ObsidianBot",
    buttons: [outButton(`${t("jira.seeAnswer")} ›`, go, true)],
    more: 0,
    ignore: h.fold,
    open: go,
  };
}

/** A bot found a credential (21/12): its kid says where and what kind, never the value; red when critical. */
export function credOut(found: Found, see: () => void, later: () => void, hold: (on: boolean) => void): Out {
  const bot = found.bot === "jira" ? "JiraBot" : "ObsidianBot";
  const head = found.count
    ? t(found.bot === "jira" ? "cred.manyJira" : "cred.manyNotes", found.count)
    : t("cred.found", bot, t(`cred.kind.${found.kind}`));
  const sub = found.count
    ? [found.critical ? t("cred.someCritical") : "", t("cred.hiddenMany")]
    : [t(`cred.${found.place}`, found.where), t(found.critical ? "cred.critical" : "cred.sensitive"), t("cred.hidden")];
  return {
    key: `cred:${found.key}`,
    who: botKid(found.bot, "wait", 22, 1),
    badge: "wait",
    color: `var(--tone-${found.critical ? "red" : "amber"})`,
    head: [`🔐 ${head}`],
    sub: sub.filter(Boolean).join(" · "),
    buttons: [outButton(t("cred.later"), later), outButton(`${t("cred.see")} ›`, see, true)],
    more: 0,
    ignore: later,
    open: see,
    hold,
  };
}
