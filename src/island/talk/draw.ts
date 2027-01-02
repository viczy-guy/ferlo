import { attachedNode } from "../attach/attach";
import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type RequestAgent, type TalkListed } from "../../shared/ipc";
import { dropGuide, keepGuide, myGuides } from "../agents/agents";
import { jiraTold, lines as jiraLines } from "../jira/jira";
import { botDoing } from "../jira/live";
import { errorWords as jiraError } from "../jira/words";
import { errorWords as botError } from "../notes/bot";
import { drawDoc } from "../notes/markdown";
import { fillField } from "../notices/field";
import { pullWhere } from "../notices/notices";
import { changeTasks, nowHere } from "../tasks/store";
import { dayWords } from "../tasks/words";
import { chatList } from "./chats";
import { type Did, pastCount } from "./own";
import { changesTask, type Does, drop, type Heard, held, HELP, type JiraAsk, jiraOf, latest, lineConvs, lineJira, lost, namesOwn, type ObsAsk, obsOf, opensFound, type Run, type TalkActions, TRY, waitJira } from "./talk";
import { fresh, state } from "./state";
import { addNote, addTask, askReview, changeEach, changeNamed, deletePast, goes, handles, lined, made, make, openFound, pickButton, taskTo, together, undoOwn } from "./steps";
import { deleteChat, loadChats, newChat, openChat, persist, persistAll, queue } from "./kept";

interface Live {
  /** `null` while it works: `thinks` says what it does. */
  said: string | null;
  thinks?: string;
  tag: string;
  go: HTMLElement[];
  /** Its answer whole, with its links (23/12). */
  body?: HTMLElement[];
}

/** The JiraBot's question asked from here, as it stands now. */
function jiraNow(jira: JiraAsk, turn: Heard, actions: TalkActions): Live {
  const open = (kind: string): HTMLButtonElement => button(kind, `${t("talk.inJira")} ›`, () => {
    // Taken to the JiraBot: what it names opens there.
    if (jira.id !== null) lineJira.delete(jira.id);
    actions.jira.go();
  });
  if (jira.waiting) return { said: null, thinks: t("talk.jiraWaiting"), tag: t("talk.jiraTag"), go: [open("btn-neutral")] };
  if (jira.went === false) {
    if (!jira.busy) return { said: t("talk.jiraBusy"), tag: t("talk.jiraTag"), go: [open("btn-allow")] };
    // On another question: yours goes once it ends.
    return { said: t("talk.jiraOther"), tag: t("talk.jiraTag"), go: [open("btn-neutral"), button("btn-allow", t("talk.jiraWait"), () => void waitJira(jira, turn, actions))] };
  }
  const item = jiraOf(jira);
  if (!item) return { said: null, thinks: `${t("talk.jiraSaid")} ${t("jira.thinking")}`, tag: t("talk.jiraTag"), go: [] };
  const tag = item.changes.length > 0 ? t("talk.jiraTagChange") : t("talk.jiraTag");
  if (item.state === "reading" || item.state === "changing") return { said: null, thinks: `${t("talk.jiraSaid")} ${botDoing(item)}`, tag, go: [open("btn-allow")] };
  if (item.state === "asking") return { said: t("talk.jiraWaits"), tag, go: [open("btn-allow")] };
  // Ended, and seen here: its own balloon does not come after.
  if (latest(turn)) jiraTold(item.id);
  if (item.state === "failed") return { said: jiraError(item.error ?? ""), tag, go: [open("btn-allow")] };
  if (item.state === "refused") return { said: t("jira.refused"), tag, go: [open("btn-allow")] };
  if (item.state === "stopped") return { said: t("jira.stopped"), tag, go: [open("btn-allow")] };
  return { said: t("talk.jiraSaid"), tag, go: [open("btn-allow")], body: jiraLines([...item.answer, ...item.after]) };
}

/** The ObsidianBot's question asked from here. */
function obsNow(obs: ObsAsk, actions: TalkActions): Live {
  if (obs.error !== null) return { said: botError(obs.error), tag: t("talk.obsTag"), go: [] };
  const item = obsOf(obs);
  const open = button("btn-allow", `${t("talk.open")} ›`, () => {
    if (obs.conv === null) return;
    lineConvs.delete(obs.conv);
    actions.openBot(obs.conv);
  });
  if (!item || item.state === "reading") return { said: null, thinks: t("talk.obsAsked"), tag: t("talk.obsTag"), go: [] };
  const tag = item.read.length > 0 ? t("talk.obsRead", item.read.length) : t("talk.obsTag");
  if (item.state === "failed") return { said: botError(item.error ?? ""), tag, go: [open] };
  // Its [[links]] open their note, as in Notas.
  const body = item.said.blocks.length > 0 ? drawDoc(item.said, { link: actions.openNote }) : [el("p", undefined, item.answer)];
  if (!item.from_notes) body.push(el("p", "obs-hero-hint", t("obsbot.notFromNotes")));
  return { said: t("talk.obsSaid"), tag, go: [open], body };
}

/** A bot's whole answer, drawn as on its page. */
function bodyNode(body: HTMLElement[]): HTMLElement {
  const node = el("div", "jira-said peek-bot");
  node.append(...body);
  return node;
}

/** The task as the tasks read it: made only on "Criar a tarefa". */
function taskCard(does: Pick<Extract<Does, { kind: "task" }>, "text" | "title" | "priority" | "day" | "time">): HTMLElement {
  const node = el("div", "peek-card");
  const when = [does.day ? dayWords(does.day, nowHere()) : "", does.time ?? ""].filter(Boolean).join(" · ");
  node.append("✓ ", el("b", undefined, does.title || does.text), ...(when ? [` · ${when}`] : []));
  if (does.priority !== "normal") node.append(el("span", `peek-pri peek-pri--${does.priority}`, t(`tasks.priority.${does.priority}`)));
  return node;
}

/** What it does from here, and the examples a click puts on the line. */
function helpList(actions: TalkActions): HTMLElement[] {
  const list = el("ul", "peek-does");
  for (const [what, how] of HELP) {
    const row = el("li");
    row.append(el("b", undefined, t(what)), ...(how ? [t(how)] : []));
    list.append(row);
  }
  const chips = el("div", "peek-chips");
  for (const key of TRY) {
    const text = t(key);
    chips.append(button("jira-chip", text, () => {
      fillField("talk", text, text.length);
      actions.redraw();
    }));
  }
  return [list, chips];
}

/** The steps that ran, and the one running; then, once all ran, the cards that wait for your click. */
function chainNodes(runs: Run[], turn: Heard, change: () => HTMLButtonElement, actions: TalkActions): { body: HTMLElement[]; go: HTMLElement[] } {
  const list = el("ul", "peek-steps");
  const go: HTMLElement[] = [];
  for (const run of runs) {
    if (run.state === "wait" || !lined(run)) continue;
    const step = run.step;
    const seen = run.lost ? null : run.jira ? jiraNow(run.jira, turn, actions) : run.obs ? obsNow(run.obs, actions) : null;
    // Ended, and its bot's answer never seen (its conversation cleared meanwhile): it does not think again.
    if (seen && seen.said === null && run.state === "ran" && !(run.jira?.item ?? run.obs?.item)) lost(run);
    const live = run.lost ? null : seen;
    const running = live ? live.said === null : run.state === "run";
    const text = live ? (live.said ?? live.thinks ?? "") : running ? (step.do === "review" && step.number !== null ? t("talk.step.looking", step.number) : t("talk.thinking")) : run.said;
    const item = el("li", `peek-step${running ? " peek-step--run" : run.ok ? "" : " peek-step--off"}`);
    const mark = el("span", "peek-step-mark", running ? "•••" : run.ok ? "✓" : "–");
    mark.setAttribute("aria-hidden", "true");
    const words = el("div", "peek-step-words");
    words.append(el("span", undefined, text), ...(live?.body ? [bodyNode(live.body)] : []));
    item.append(mark, words);
    list.append(item);
    if (live && run.state === "ran") go.push(...live.go);
    const lead = run.state === "ran" ? goes(run) : null;
    if (lead) go.push(button("btn-neutral", `${lead.label} ›`, () => lead.go(actions)));
  }
  const body: HTMLElement[] = list.childElementCount > 0 ? [list] : [];
  if (runs.every((run) => run.state === "ran")) {
    body.push(...runs.flatMap((run) => cardOf(run, turn, change, actions) ?? []));
    const all = runs.filter(together);
    if (all.length > 1) go.push(button("btn-allow", t("talk.task.all", all.length), () => void changeEach(all, actions)));
  }
  return { body, go };
}

/** A step that changes something, on its card: done only on your click. */
function cardOf(run: Run, turn: Heard, change: () => HTMLButtonElement, actions: TalkActions): HTMLElement | null {
  const step = run.step;
  const ask = run.ask;
  if (run.did) return didCard(run, run.did, actions);
  let card: HTMLElement;
  let buttons: HTMLElement[];
  if (run.past && run.ok && step.do === "chats_delete") {
    const past = run.past;
    const count = pastCount(past);
    card = el("div", "peek-card peek-card--red peek-did");
    const whose = [["JiraBot", past.jira.length], ["ObsidianBot", past.obsidian.length], ["Ferlo", past.ferlo.length]] as const;
    card.append(el("b", undefined, t("own.chatsAsk", count)), el("small", undefined, whose.filter(([, n]) => n > 0).map(([name, n]) => `${name} ${n}`).join(" · ")), el("small", undefined, t("own.chatsForever")));
    buttons = [button("btn-deny", t("talk.task.go.task_delete"), () => void make(run, async () => {
      const gone = await deletePast(past, step);
      return gone === count ? `✓ ${t("own.chatsGone", gone)}` : t("own.chatsSome", gone, count);
    }, actions))];
  } else if (namesOwn(step) && run.ok && run.found && run.found.length > 0) {
    const [it] = run.found;
    if (it && run.sure && step.do === "agent_delete") {
      card = el("div", "peek-card peek-card--red peek-did");
      card.append(el("b", undefined, t("own.agentAsk", it.label)), el("small", undefined, it.about));
      buttons = [button("btn-deny", t("talk.task.go.task_delete"), () => void deleteAgent(run, it.id, actions))];
    } else {
      card = el("div", "peek-card", t("talk.step.which"));
      buttons = run.found.map((one) => pickButton(one, () => {
        run.found = [one];
        run.sure = true;
        void changeNamed(run, step).then(() => {
          persistAll();
          actions.redraw();
        });
        actions.redraw();
      }));
    }
  } else if (step.do === "task") {
    card = taskCard(step);
    buttons = [change(), button("btn-allow", t("talk.createTask"), () => void make(run, () => addTask(step.text), actions))];
  } else if (step.do === "note") {
    card = el("div", "peek-card peek-said--bot", step.text);
    buttons = [button("btn-allow", t("talk.keepNote"), () => void make(run, () => addNote(step.text), actions))];
  } else if (step.do === "agent") {
    card = el("div", "peek-card peek-said--bot", step.text);
    const send = (agent: RequestAgent) => () => void make(run, () => actions.toAgent(step.text, agent, turn.files).then((sent) => (sent ? `✓ ${t("talk.agentSent")}` : t("talk.agentKept")), () => t("talk.failed")), actions);
    buttons = [button("btn-neutral", t("talk.inCodex"), send("codex")), button("btn-allow", t("talk.inClaude"), send("claude-code"))];
  } else if (ask) {
    card = el("div", "peek-card", t("prs.ask.confirm", handles(ask.who), pullWhere(ask.pull), ask.login));
    buttons = [button("btn-allow", t("prs.ask.send"), () => void make(run, () => askReview(ask), actions))];
  } else if (changesTask(step) && run.found && run.found.length > 0) {
    const [one] = run.found;
    if (one && run.sure) {
      // The one: its name, when it is, and the change's button (red for a delete).
      const red = step.do === "task_delete";
      card = el("div", `peek-card${red ? " peek-card--red" : ""}`);
      card.append(t(`talk.task.ask.${step.do}`), " ", el("b", undefined, one.label), ...(one.about ? [" · ", el("small", undefined, one.about)] : []), ...(taskTo(step) ? [" → ", el("b", undefined, taskTo(step))] : []));
      buttons = [button(red ? "btn-deny" : "btn-allow", t(`talk.task.go.${step.do}`), () => void changeEach([run], actions))];
    } else {
      // Which one first, never guessed: picking only shows that one's card, with the change and its button.
      card = el("div", "peek-card", t("talk.task.which", step.text));
      buttons = run.found.map((it) => pickButton(it, () => {
        run.found = [it];
        run.sure = true;
        actions.redraw();
      }));
    }
  } else if (opensFound(step) && run.found && run.found.length > 0 && !run.sure) {
    card = el("div", "peek-card", t("talk.step.which"));
    buttons = run.found.map((one) => pickButton(one, () => void make(run, async () => {
      openFound(step, one.id, actions);
      return `✓ ${one.label}`;
    }, actions)));
  } else return null;
  const box = el("div", "peek-step-card");
  if (step.do === "agent") box.append(el("p", "peek-said", t("talk.agentAsk")));
  box.append(card);
  if (run.made !== null) {
    box.append(el("p", "peek-said", run.made || t("talk.making")));
    if (run.back) box.append(footOf(button("btn-neutral", t("talk.undo"), run.back)));
  } else {
    box.append(footOf(...buttons));
  }
  return box;
}

function footOf(...buttons: HTMLElement[]): HTMLElement {
  const foot = el("div", "peek-step-foot");
  foot.append(...buttons);
  return foot;
}

/** What it did to Ferlo itself: what, where it is or how it was, and Desfazer. */
function didCard(run: Run, did: Did, actions: TalkActions): HTMLElement {
  const box = el("div", "peek-step-card");
  const card = el("div", "peek-card peek-did");
  card.append(el("b", undefined, `${did.mark} ${did.title}`), el("small", undefined, did.sub));
  const go = did.go;
  const buttons = [
    ...(go ? [button("btn-neutral", `${t("talk.open")} ›`, () => ("agent" in go ? actions.openAgent(go.agent) : actions.openRule(go.rule)))] : []),
    ...(did.undo ? [button("btn-neutral", t("talk.undo"), () => void undoOwn(run, actions))] : []),
  ];
  box.append(card, ...(buttons.length > 0 ? [footOf(...buttons)] : []));
  return box;
}

/** An agent of yours deleted, on your click; its conversations stay, and Desfazer on its card keeps it again. */
async function deleteAgent(run: Run, id: string, actions: TalkActions): Promise<void> {
  const guide = myGuides().find((one) => one.id === id);
  await make(run, async () => {
    if (!guide || !(await dropGuide(id).then(() => true, () => false))) return t("own.failed");
    run.back = () => {
      run.back = null;
      void keepGuide(guide).then(() => { run.made = null; }, () => { run.made = t("own.undoFailed"); }).then(() => {
        persistAll();
        actions.redraw();
      });
      actions.redraw();
    };
    return `✓ ${t("ag.removed", guide.name)}`;
  }, actions);
}

/** A turn read back from the file: what you said, Ferlo's answer and what it did, in words. The bots' links are not kept: each would have to be checked again against your sites and the vault, as the live ones are. */
function keptNode(said: string, did: string[]): HTMLElement {
  const node = el("div", "peek-heard");
  if (said) node.append(el("p", "peek-said peek-said--bot", said));
  if (did.length > 0) {
    const list = el("ul", "peek-steps");
    for (const line of did) {
      const item = el("li", "peek-step");
      const mark = el("span", "peek-step-mark", "✓");
      mark.setAttribute("aria-hidden", "true");
      item.append(mark, el("span", undefined, line));
      list.append(item);
    }
    node.append(list);
  }
  return node;
}

/** Ferlo's answer to one turn; its tag only under the newest. */
function saidNode(now: Heard, actions: TalkActions): HTMLElement {
  if (now.did) return keptNode(now.said ?? "", now.did);
  const does = now.does;
  const live = does?.kind === "jira" ? jiraNow(does.jira, now, actions) : does?.kind === "obs" ? obsNow(does.obs, actions) : null;
  const words = live ? live.said : now.said;
  const node = el("div", "peek-heard");
  const said = el("p", `peek-said${words === null ? " peek-said--thinking" : ""}${live ? " peek-said--bot" : ""}`, words ?? live?.thinks ?? t("talk.thinking"));
  const foot = el("div", "peek-heard-foot");
  if (latest(now)) foot.append(el("span", "peek-tag", live?.tag ?? now.tag));
  const done = (): void => {
    drop(now);
    // Its only turn undone: saved empty, Rust takes it out of the file.
    persist(now.owner);
    actions.redraw();
  };
  if (now.task) {
    const id = now.task;
    foot.append(
      button("btn-neutral", t("talk.undo"), () => {
        void changeTasks({ do: "delete", id }).then(done);
      }),
      button("btn-neutral", `${t("talk.openTask")} ›`, () => actions.openTask(id)),
    );
  }
  const change = (): HTMLButtonElement => {
    const me = now.me;
    return button("btn-neutral", t("talk.change"), () => {
      done();
      fillField("talk", me, me.length);
      actions.redraw();
    });
  };
  const chain = does?.kind === "chain" ? chainNodes(does.runs, now, change, actions) : null;
  if (chain) foot.append(...chain.go);
  if (now.remind) foot.append(change(), button("btn-allow", t("talk.create"), () => void made(now, now.me, t("talk.remindSet"), "⏰", actions)));
  if (does?.kind === "task") foot.append(change(), button("btn-allow", t("talk.createTask"), () => void made(now, does.text, t("talk.taskSet"), "✓", actions)));
  if (live) foot.append(...live.go);
  if (does?.kind === "organize") {
    const me = now.me;
    foot.append(button("btn-allow", `${t("talk.inObs")} ›`, () => actions.organize(me)));
  }
  if (does?.kind === "note") {
    const path = does.path;
    foot.append(button("btn-allow", `${t("talk.open")} ›`, () => actions.openNote(path)));
  }
  if (now.work) {
    const me = now.me;
    foot.append(
      button("btn-neutral", t("talk.inCodex"), () => actions.toAgent(me, "codex", now.files, now.typed)),
      button("btn-allow", t("talk.inClaude"), () => actions.toAgent(me, "claude-code", now.files, now.typed)),
    );
  }
  const body = does?.kind === "task" ? [taskCard(does)]
    : does?.kind === "help" ? [said, ...helpList(actions)]
    : chain ? [...(words ? [said] : []), ...chain.body]
    : [said, ...(live?.body ? [bodyNode(live.body)] : [])];
  node.append(...body, ...(foot.childElementCount > 0 ? [foot] : []));
  return node;
}

/** The turns one under the other, as the other chats: yours at the right; it stays at the last until you scroll up. */
function threadNode(actions: TalkActions): HTMLElement {
  const thread = el("div", "peek-thread");
  thread.setAttribute("role", "log");
  thread.setAttribute("aria-label", t("talk.ferloLabel"));
  for (const turn of state.chat.turns) {
    const mine = el("div", "jira-mine");
    mine.append(...attachedNode(turn.files), el("div", "hist-you jira-you", turn.me));
    thread.append(mine, saidNode(turn, actions));
  }
  thread.addEventListener("scroll", () => {
    state.pinned = thread.scrollHeight - thread.scrollTop - thread.clientHeight < 12;
    state.scrolled = thread.scrollTop;
  });
  // Drawn anew on every redraw: put back before it is painted.
  requestAnimationFrame(() => {
    thread.scrollTop = state.pinned ? thread.scrollHeight : state.scrolled;
  });
  return thread;
}

/** "Conversas": the earlier ones, each with its ☆ and 🗑. */
const listNode = (others: TalkListed[], actions: TalkActions): HTMLElement =>
  chatList("talk", others.map((one) => ({
    ...one,
    on: one.id === state.chat.id,
    open: () => void openChat(one.id, actions),
    setStar: (on) => void starChat(one.id, on, actions),
    remove: () => void deleteChat(one.id, actions),
  })));

async function starChat(id: number, on: boolean, actions: TalkActions): Promise<void> {
  const list = await queue(() => api.talkChatStar(id, on).catch(() => null));
  if (list) state.listed = list;
  actions.redraw();
}

/** Every one deleted in Settings: nothing held here is saved again. */
export function chatsCleared(): void {
  for (const one of held.values()) one.gone = true;
  held.clear();
  state.chat = fresh();
  held.set(state.chat.id, state.chat);
  state.opening++;
  state.listed = [];
  state.listing = false;
}

/** Drawn: the list read once, and the bots' answers, which come with their events, saved in whichever conversation asked. */
function keepUp(actions: TalkActions): void {
  state.redraw = actions.redraw;
  if (state.listed === null) void loadChats(actions);
  persistAll();
}

/**
 * Ferlo's page (23/12): the same conversation as the line's, whole (or what
 * it does, before the first turn); every one kept beside it, the open one
 * marked; and a new one. One store for both: nothing here is its own.
 */
export function pageParts(actions: TalkActions): { thread: HTMLElement[]; chats: HTMLElement; failed: boolean; turns: number } {
  keepUp(actions);
  state.listing = false;
  const thread = state.chat.turns.length > 0 ? [threadNode(actions)] : [el("p", "peek-said", t("talk.help.intro")), ...helpList(actions)];
  return { thread, chats: listNode(state.listed ?? [], actions), failed: state.failed, turns: state.chat.turns.length };
}

/** "Nova conversa", from the page. */
export const startChat = (): void => newChat();

/** The conversation under the line (23/12): its turns, or the earlier ones; "Conversas" and "Nova conversa" under them. `null` with nothing to show. */
export function heardNode(actions: TalkActions): HTMLElement | null {
  keepUp(actions);
  const others = (state.listed ?? []).filter((one) => one.id !== state.chat.id);
  if (others.length === 0) state.listing = false;
  if (state.chat.turns.length === 0 && others.length === 0) return null;
  const node = el("div", "peek-chat");
  if (state.listing) node.append(listNode(others, actions));
  else if (state.chat.turns.length > 0) node.append(threadNode(actions));
  if (state.failed) node.append(el("p", "ask-error", t("talk.chats.failed")));
  const bar = el("div", "peek-chat-bar");
  if (others.length > 0) {
    const list = button(`btn-neutral peek-chat-btn${state.listing ? " on" : ""}`, t("talk.chats.list", others.length), () => {
      state.listing = !state.listing;
      actions.redraw();
    });
    list.setAttribute("aria-expanded", String(state.listing));
    bar.append(list);
  }
  if (state.chat.turns.length > 0) {
    bar.append(button("btn-neutral peek-chat-btn", `+ ${t("talk.chats.new")}`, () => {
      newChat();
      actions.redraw();
    }));
  }
  node.append(bar);
  node.addEventListener("click", (event) => event.stopPropagation());
  return node;
}
