import { button, el } from "../../shared/dom";
import { MASCOT_SIZE, NOTICE_SWITCH, type Watched } from "../../shared/ipc";
import { t } from "../../shared/i18n";
import { atlantisAbout, atlantisCard } from "../atlantis/atlantis";
import { askDrawn } from "../box/ask";
import { agentsBox, agentsFolded, foldAgents, isTaken, pageItems } from "../agents/agents";
import { cardLine } from "../cards/cards";
import { shownAccounts } from "../github/github";
import { whoButton } from "../github/people";
import { livelyMascot, poke, react, setReading } from "../mascot/lively";
import { islandWidth } from "../../shared/mascot-layers";
import { CUBE_SEAT } from "../../shared/mascot-cube";
import { critterState } from "../critter/critter";
import { homeFeed } from "../home/home";
import { musicDrawn, musicFoot, musicItems, musicThere } from "../music/music";
import { catalogItems, catalogPanel, isNewSection, newItems } from "../catalog/catalog";
import { cleanupItems, cleanupSays } from "../cleanup/cleanup";
import { jiraBusy, jiraDrawn, jiraItems, jiraTold, jiraWaits } from "../jira/jira";
import { historyDrawn, historyOpen, keepFocus } from "../history/history";
import { fieldsDrawn } from "../notices/field";
import { settingsAt, settingsNode, settingsShown } from "../settings/settings";
import { isAtlantis, type Phrase } from "../notices/notices";
import { requestsView } from "../conversations/conversations";
import { codeDrawn, codeOpen, codePanel, codeTerminal, codeWidth } from "../code/panel";
import { shellDrawn, shellItems, shellLive } from "../box/shell";
import { pullOf, waits } from "../needs/needs";
import { minButton } from "../minimize";
import { keepSelection } from "../selection";
import { dueTasks, tasksNow } from "../tasks/store";
import { taskItems, taskPanel } from "../tasks/tasks";
import { docDrawn, jiraPanel } from "../jira/doc";
import { panelGone } from "../panel/panel";
import { PULL_W } from "../github/beside";
import { pullPanel } from "../github/pulls";
import { ferloPage } from "../talk/page";
import { notePanel, notesCount, notesItems } from "../notes/notes";
import { type Section, sectionEmpty, sidebar, testBar, type SideItem } from "../side/side";
import { isle, unseen, requestNotices, root, REPLY_MS, onTest, PANEL_W, ENTER_MS, standing } from "../state";
import { atWorkNow } from "../mode";
import { taskActions, noteActions, catalogActions, jiraActions, talkActions } from "../actions";
import { setTurning, scrollsNow, setClass, keepScroll, drawnMode, render } from "../draw";
import { goTo, openOn, setClock, pick, openFerlo, minimize, goToCards, openLink } from "../go";
import { light, litAt, undoToast, isLit } from "../toast";
import { quiet, type Waiting, colorNow, activeNotices } from "../notices/stand";
import { reviewsNow, atlantisCards, atlantisWriter } from "../github/now";
import { reminderStrip, reminderNow } from "../tasks/strip";
import { mascotSize, smallWing, tinyShown } from "../closed/small";
import { homeItems } from "./home";
import { pullItems } from "./pulls";
import { cardsInOrder, agentsKit, cardsInView, chatCards, agentItems } from "./agents";
import { catalogFacts, leaveTest, suggest, ferloKit } from "../talk/ferlo";
import { gripNode, resizing, applySize } from "../window/resize";
import { sizeBefore, reducedMotion, fitWindowToContent } from "../window/fit";

/** By how much, in the section shown: 0 while none is open. */
export let panelWide = 0;

/** The card on top as last drawn in Agents: another one comes into view. */
let cardOnTop: string | null = null;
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

export function panel(cards: HTMLElement[]): HTMLElement {
  const node = el("div", "panel");
  node.dataset.scroll = "panel";
  node.append(...cards);
  return node;
}

/** A phrase clicked: its notice's place, or, for several, the section that holds them (#179), each lit. */
export function openPhrase(phrase: Phrase): void {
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
export function drawOpen(shown: Section, waiting: Waiting): void {
  // Open, nobody is out: closed again, the mascot is simply back.
  isle.toldBy = null;
  isle.folded = null;
  // Open, it is told there: a line on Home, a strip elsewhere.
  jiraTold();
  setTurning(false);
  // Open, the island says who works in its top line: no light round it, no reading.
  setReading(false);
  // You looked: the line empties and the groups close (#258); the phrase's color goes with it.
  quiet();
  // Told, and nothing to do about them: the day has them from now on.
  for (const map of [unseen, requestNotices]) for (const [key, notice] of map) if (!waits(notice)) map.delete(key);
  isle.tone = colorNow(activeNotices());
  const before = sizeBefore();
  const scrolled = scrollsNow();
  const nodes = openNodes(shown, waiting);
  setClass(true);
  root.style.setProperty("--lit-since", `${litAt - Date.now()}ms`);
  // Settings' own node stays where it is: what is typed, picked or selected in it goes on.
  // So does the code beside a conversation (25/12): what you read or edit in it does not move.
  const kept = isle.view === "settings" || codeOpen() ? nodes.find((node) => node.parentElement?.parentElement === root) : undefined;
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
    if (isle.view === "settings") settingsShown();
    // Opening, it comes in softly but at once: blank for a frame, the island seemed to blink (21/12).
    if (drawnMode !== "open" && !reducedMotion.matches) body.animate([{ opacity: 0.45 }, { opacity: 1 }], { duration: 220, easing: "ease-out" });
  }
  inStep(root.querySelector(".side"));
  if (!resizing) applySize();
  // Below in a long list you would not see it come, and a click outside puts it away.
  const card = isle.view === "agents" ? (cardsInOrder()[0]?.request_id ?? null) : null;
  if (card !== null && card !== cardOnTop) root.querySelector(".main")?.scrollTo(0, 0);
  cardOnTop = card;
  // What a click led to comes into view (#255).
  if (isle.scrollToLit) {
    isle.scrollToLit = false;
    // The most inner one: a comment's box, in its pull request's row.
    [...root.querySelectorAll(".lit")].at(-1)?.scrollIntoView({ block: "nearest" });
  }
  if (isle.scrollToPull) {
    isle.scrollToPull = false;
    [...root.querySelectorAll<HTMLElement>(".pr-group")].find((row) => row.dataset.url === isle.prOpen)?.scrollIntoView({ block: "nearest" });
  }
  if (isle.scrollToFocus) {
    isle.scrollToFocus = false;
    for (const card of root.querySelectorAll<HTMLElement>(".atl-card")) if (card.dataset.url === isle.focus) card.scrollIntoView({ block: "nearest" });
  }
  setClock(!isle.away && root.querySelector("[data-since]") !== null);
  askDrawn();
  fieldsDrawn();
  historyDrawn();
  // Answer from Home: once its history shows the reply box, the keys go there, after the history's own "‹ All".
  const reply = isle.replyAt > Date.now() - REPLY_MS ? root.querySelector<HTMLElement>(".hist-reply .box-field") : null;
  if (reply) {
    isle.replyAt = 0;
    queueMicrotask(() => reply.focus({ preventScroll: true }));
  }
  shellDrawn(isle.view === "terminal" || (isle.view === "agents" && codeTerminal()));
  if (isle.view === "agents") codeDrawn();
  if (isle.view === "jira") jiraDrawn(root.querySelector(".main"));
  docDrawn(root);
  musicDrawn(isle.view === "music" || isle.view === "notices" ? root : null, isle.away);
  void fitWindowToContent(before);
}

/**
 * The mascot in the island's color, or a dot when the user hid it. The jump
 * is spent on the first mascot drawn after the color rose: a redraw never
 * starts it again, so it cannot loop. The mascot is one node across redraws,
 * so the lively mascot keeps its eyes (#145).
 */
export function mascotNode(): Element {
  // Each design as big as the prototype's, whatever its drawing's shape (21/12).
  const width = islandWidth(isle.mascot, MASCOT_SIZE[mascotSize].width / 30);
  const svg = livelyMascot(isle.mascot, width);
  // On the small island it fits its wing (21/12): a wide design (the robot, 40) ran over who runs and the cover.
  // The cube takes only its middle (mascot.css): it fits as it is.
  root.style.setProperty("--seat-zoom", String(Math.min(1, (smallWing() - 2) / (isle.mascot === "cube" ? width * CUBE_SEAT : width))));
  const node: Element = svg ?? el("span", "brand-dot");
  if (isle.bounce) {
    const { tone: color, good } = isle.bounce;
    isle.bounce = null;
    if (svg) react(color, good);
    else node.classList.add("bounce");
  }
  return node;
}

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
  const accounts = isle.github?.enabled ? shownAccounts(isle.github.accounts) : [];
  const reviews = reviewsNow();
  const mine = accounts.reduce((n, { summary }) => n + Math.max(summary.mine_total, summary.mine.length), 0);
  const shownNow = isle.snapshot.sessions.filter((s) => !isTaken(s));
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
  isle.view = section;
  const over: HTMLElement[] = [];
  // What happened is seen on its own page (19/12).
  if (section === "notices") isle.homeAt = homeFeed() ? Date.now() : isle.homeAt;
  else if (isle.cameFrom && isle.cameFrom !== section) {
    const to = isle.cameFrom;
    over.push(keepFocus(button("main-back", `‹ ${t(`tabs.${to}`)}`, () => pick(to)), "main back"));
  }
  let body: HTMLElement;
  if (section === "settings") body = settingsNode([...over, ...stoppedLine(), ...reminderStrip()]);
  else {
    body = el("div", `main main--${section}`);
    body.dataset.scroll = `main ${section}`;
    body.append(...over, ...sectionItems(section, accounts, reviews, waiting));
  }
  // What is open shows beside the list (20/12): a task, or a step of it; a note; a Jira card or page; a pull request.
  const beside = section === "tasks" ? taskPanel(taskActions) : section === "notes" ? notePanel(noteActions) : section === "jira" ? jiraPanel() : section === "prs" ? pullPanel() : section === "catalog" ? catalogPanel(catalogFacts(), catalogActions) : section === "agents" && historyOpen() ? codePanel() : null;
  panelWide = !beside ? 0 : section === "agents" ? codeWidth() : section === "prs" ? PULL_W : PANEL_W;
  if (beside) body.classList.add("main--beside");
  else panelGone();
  // Drawn again while it comes in (what it reads arrives, a step), it goes on coming in from where it was:
  // without its motion, it showed whole at once, or blank for a frame first (22/12).
  if (isle.entering) enteredAt = performance.now();
  isle.entering = false;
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
      width: isle.sideNow,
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
  if (section === "prs" && isle.github?.enabled && isle.github.accounts.some((a) => a.summary)) head.append(whoButton(render));
  return head;
}

/** An agent stopped on a card, seen from a section that does not show it. */
function stoppedLine(): HTMLElement[] {
  const [first] = isle.snapshot.approvals;
  if (!first) return [];
  const line = button("stopped", "", () => goToCards(first.request_id));
  line.append(...cardLine(first), el("span", "say-act", `${t("needs.answer")} ›`));
  return [line];
}

function sectionItems(section: Exclude<Section, "settings">, accounts: ReturnType<typeof shownAccounts>, reviews: ReturnType<typeof reviewsNow>, waiting: Waiting): HTMLElement[] {
  switch (section) {
    case "agents": {
      const page = pageItems(agentsKit());
      if (page) return [...reminderStrip(), ...cardsInView(), ...page];
      // The card of the conversation open shows in it, not over it (20/12).
      const inChat = chatCards();
      // A conversation open is the page (21/12): no section head over it.
      return [...reminderStrip(), ...(historyOpen() ? [] : [sectionHead(section)]), ...(inChat.length > 0 ? [] : cardsInView()), ...agentItems(isle.snapshot.sessions.filter((s) => !isTaken(s)).length, inChat)];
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
      return [...stoppedLine(), ...reminderStrip(), sectionHead(section, atlantisAbout(cards)), cards.length > 0 ? atlantisList(cards) : sectionEmpty(section, isle.mascot)];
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

/** Atlantis (#173): a card per pull request, one open. */
function atlantisList(cards: Watched[]): HTMLElement {
  // A pick that left the list falls back to the first card; "" keeps them all closed.
  const open = isle.focus === "" ? null : cards.some((w) => w.pull.url === isle.focus) ? isle.focus : (cards[0]?.pull.url ?? null);
  const list = el("div", "atl-cards");
  const actions = {
    open: openLink,
    toggle: (url: string) => {
      isle.focus = url === open ? "" : url;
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
