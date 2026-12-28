import { button, el } from "../../shared/dom";
import { MASCOT_SIZE } from "../../shared/ipc";
import { language, t } from "../../shared/i18n";
import { atlantisSign } from "../atlantis/atlantis";
import { onBeat } from "../beat";
import { askCard } from "../github/ask";
import { agentName, byStart, sessionKey } from "../notch";
import { comeTalk, isLively, setReading } from "../mascot/lively";
import { idleHush, idleSay, idleUntil } from "../mascot/idle";
import { readingNow, refreshSigns, signsKey, workNodes } from "../working";
import { sawDay } from "../home/day";
import { homeClosed } from "../home/home";
import { musicBars, musicKey, musicMini, musicRow, musicSays, musicWing, musicWingKey } from "../music/music";
import { foldJira, jiraBusy, jiraCard, jiraSays, jiraUp } from "../jira/jira";
import { botDoing, botRow, botSign } from "../jira/live";
import { attaches } from "../attach/attach";
import { fieldsDrawn, textField } from "../notices/field";
import { mascotGap, outBalloon } from "../out/out";
import { floatClear, mascotAway } from "../out/float";
import { mascotBack, sameTeller, type Teller, teller } from "../out/who";
import type { Phrase, ViewNotice } from "../notices/notices";
import { covered, drawn, ends, skip } from "../notices/arrivals";
import { peek, turns, waitingBadge } from "../pill/pill";
import { tasksClosed } from "../tasks/tasks";
import { heardNode } from "../talk/talk";
import { botBusy } from "../notes/bot";
import { foldReminders, reminderUp } from "../tasks/reminder";
import { isle, smallNow, reviewsSeen, arrived, standing, root } from "../state";
import { cardUp, undoInTalk, modeNow } from "../mode";
import { jiraActions, talkActions } from "../actions";
import { atlantisRuns, render, restSoon, setTurning, setClass, keepScroll, drawnMode } from "../draw";
import { minimized, setPinned, setClock, goToJira, goToMusic, openIsland, foldNow, clickClosed, openOn, closeTalk } from "../go";
import { undo, undoToast } from "../toast";
import { type Waiting, lineKey, phraseNow, activeNotices } from "../notices/stand";
import { openFirstRun, prAsks } from "../github/now";
import { reminderNow } from "../tasks/strip";
import { chatTells, botTimer, idleNow, floatKey, floatNow, lineSaid, chatNumber, floatPanel, botEnded, cardTeller, drawFloats } from "./floats";
import { mascotSize, cutout, splitAtCamera, seat, tinyRunning, showMini, workRow, seatOffset, slideSeat, sessionLabel } from "./small";
import { mascotNode, openPhrase, panel } from "../open/open";
import { newsNow } from "../open/home";
import { sessionCritter, cardsInView, cardsInOrder } from "../open/agents";
import { talk, talking } from "../talk/ferlo";
import { updatePills } from "../updates/ask";
import { sizeBefore, reducedMotion, fitWindowToContent } from "../window/fit";

/** It was there at the last draw: gone, the talk under it takes the keys back. */
let miniDrawn = false;

let idleSeen: string | null = null;

/** Everything the folded pill shows: the same key means nothing to repaint. */
function foldedKey(phrase: Phrase | null, waiting: Waiting): string {
  // A conversation's name comes with its list, after its notice.
  const say = phrase ? phrase.notices.map((n) => `${lineKey(n)}|${JSON.stringify(chatTells(n))}`).join() : "";
  // The Atlantis sign turns until nobody looks (#173): then it is drawn once more, still.
  const atlantis = atlantisRuns > 0 ? `${atlantisRuns}${isle.away ? " still" : ""}` : "";
  // Who works (#226), as drawn.
  const signs = `${signsKey()}${isle.away ? " still" : ""}`;
  const bot = jiraBusy();
  return `${bot ? botDoing(bot) : ""}|${botBusy()}|${isle.tone}|${isle.mascot}|${mascotSize}|${isle.position}|${isle.bounce?.tone}|${waiting.key}|${waiting.lines.length}|${cutout?.width}|${cutout?.height}|${say}|${language()}|${atlantis}|${signs}|${musicKey()}|${smallNow() ? `small ${musicWingKey()}` : ""}`;
}

/** The closed island: its pill and, under it, the peek or the card it grew into. */
export function drawClosed(mode: "folded" | "peek" | "card", stand: ViewNotice[], waiting: Waiting): void {
  // Opened again, it starts anew.
  isle.view = null;
  // The update's question was for that look (#265): the pill asks again.
  isle.updateAsk = false;
  isle.lit = new Set();
  if (!minimized) isle.prOpen = isle.cameFrom = null;
  if (!undo?.closed) undo?.end();
  if (!minimized) tasksClosed();
  if (isle.homeAt !== null) {
    sawDay(isle.homeAt);
    isle.homeAt = null;
    if (!minimized) homeClosed();
  }
  for (const key of reviewsSeen) arrived.delete(key);
  reviewsSeen.clear();
  if (!minimized) isle.focus = null;
  const card = mode === "card" || (mode === "peek" && cardUp());
  // A click on the card keeps it armed; the talk keeps Rust telling of the click outside that puts it away.
  if (!card) setPinned(isle.talkOpen);
  setClock(false);
  window.clearTimeout(isle.sayTimer);
  window.clearTimeout(botTimer);
  isle.sayTimer = undefined;
  // Under a card, what came speaks once the card is gone; its seconds count from when it is drawn (#258).
  const fresh = !card && isle.arrivals.saying?.start === null;
  if (card) isle.arrivals = covered(isle.arrivals);
  else {
    isle.arrivals = drawn(isle.arrivals, Date.now());
    if (isle.arrivals.saying && Number.isFinite(ends(isle.arrivals.saying))) isle.sayTimer = window.setTimeout(render, ends(isle.arrivals.saying) - Date.now());
  }
  const phrase = card ? null : phraseNow(stand);
  // Nothing else out: now and then the mascot says something by itself (20/12).
  const idleFree = mode === "folded" && !phrase && !isle.away && !standing() && isLively() && isle.talksOn;
  if (!idleFree && idleUntil() !== null) idleHush(Date.now());
  const idle = idleFree ? idleSay(true, Date.now(), idleNow) : null;
  const idleNew = idle !== null && idle !== idleSeen;
  idleSeen = idle;
  if (fresh || idleNew) restSoon(true);
  // A phrase comes: the mascot turns to it, and hops only for what went well (#254).
  if (fresh && phrase) isle.bounce = { tone: phrase.tone, good: phrase.notices.every((n) => n.github?.kind === "approved") || undefined };
  // Who works (#226): worked out once for this draw, its key included.
  refreshSigns(Date.now());
  const side = standing();
  const count = waiting.lines.length;
  const small = smallNow();
  const floats = small && isle.position === "top";
  if (!floats) floatClear();
  if (mode !== "peek" || !small || !musicWingKey() || undoInTalk()) isle.mini = isle.miniWide = false;
  if (miniDrawn && !isle.mini && isle.talkOpen) isle.talkFocus = true;
  miniDrawn = isle.mini;
  setTurning(mode === "folded" && !isle.away && !phrase && !side && !cutout && count > 1);
  if (mode === "folded") {
    // Same pill: paint nothing. Each paint with the screen locked keeps WebKit
    // retrying to free its buffers, which costs ~1% CPU until unlock (#51).
    // Nobody looking, it is drawn once more (a phrase goes) and then waits as
    // it is until somebody is back (#157).
    const key = `${phrase?.id ?? ""}|${idle ?? ""}|${floats ? `${floatKey()}|${isle.sayNext ?? ""}` : ""}|${foldedKey(phrase, waiting)}`;
    if (isle.away && isle.folded !== null && (isle.awayDrawn || isle.folded === key)) {
      isle.awayDrawn = true;
      return;
    }
    if (isle.folded === key) return;
    isle.awayDrawn = isle.away;
    isle.folded = key;
  } else isle.folded = null;

  const before = sizeBefore();
  setClass(false);
  // The JiraBot at work (#313): its face, with what it does when nothing waits for you.
  const bot = jiraBusy();
  // What just came is said out of the island (19/12), by who tells it: a conversation's critter for its own, else the mascot. At the side the pill has its balloon.
  const said: Teller | null = floats ? null : phrase && !side ? teller(phrase.notices) : idle ? { kind: "mascot" } : null;
  const telling = said?.kind === "chat" ? isle.snapshot.sessions.find((s) => sessionKey(s) === said.key) : undefined;
  // Its conversation gone from the list: the mascot says it.
  const who: Teller | null = said?.kind === "chat" && !telling ? { kind: "mascot" } : said;
  const cameOut = who !== null && !sameTeller(isle.toldBy, who);
  const back = mascotBack(isle.toldBy, who);
  isle.toldBy = who;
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
    top.append(outBalloon(teller, lineSaid(phrase, telling !== undefined), `var(--tone-${phrase.tone})`, cameOut, isle.arrivals.waiting.length, () => openPhrase(phrase), () => {
      const keys = new Set(activeNotices().map((n) => n.key));
      isle.arrivals = skip(isle.arrivals, Date.now(), (key) => keys.has(key));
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
    window.clearTimeout(isle.idleTimer);
    isle.idleTimer = window.setTimeout(render, Math.max(0, (idleUntil() ?? 0) - Date.now()) + 30);
  }
  const cards = mode === "card" && !floats ? cardsInView() : [];
  // A conversation's card: its critter comes out beside it (19/12).
  const asking = cards.length > 0 && !side ? cardsInOrder()[0] : undefined;
  if (!asking) isle.cardOut = null;
  const jira = jiraUp();
  const ended = mode === "card" && cards.length === 0 && !undo?.closed && !jira && !prAsks() && !reminderUp() ? jiraSays(isle.hovered) : null;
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
    : mode === "peek" && isle.mini ? (floats ? null : musicMini(goToMusic))
    : mode === "peek" ? (floats ? smallPeek() : peek(waiting.lines, newsNow(waiting), openIsland, updatePills(), [talkLine(), ...(undo?.closed ? undoToast() : [])])) : null;
  if (grown && mode === "peek" && !isle.mini && !floats) {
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
      if (isle.mini) top.classList.add("closed--mini");
      if (isle.mini && isle.miniWide) top.classList.add("closed--mini-wide");
      newPart = asking ? cardTeller(asking, grown) : grown;
      top.append(newPart);
    }
  }
  // A phrase comes in once (#258): its words slide in and the pill glows, once.
  // Opened from the peek, the mini player keeps the island as wide (21/12).
  if (floats && isle.mini && isle.miniWide) top.classList.add("closed--mini-wide");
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
  const chats = byStart(isle.snapshot.sessions.filter((s) => s.state === "working" || s.state === "thinking"));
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
export function smallStepsInPlace(): boolean {
  if (isle.away || !smallNow() || isle.position !== "top" || (drawnMode !== "peek" && drawnMode !== "folded") || modeNow() !== drawnMode) return false;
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
    const session = isle.snapshot.sessions.find((s) => sessionKey(s) === box.dataset.run);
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
  }, isle.talkFocus);
  isle.talkFocus = false;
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
