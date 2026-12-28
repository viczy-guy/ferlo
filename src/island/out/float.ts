/**
 * Over the desktop (21/12): on the small island at the top, who tells
 * something flies out of the island to under it, its balloon beside it, and
 * the island stays small. The mascot itself, a conversation's critter or a
 * bot's kid; the mascot's own lines in a little bubble under it; the mini
 * player under the music's cover. All of it in one layer outside the island
 * (the island's ease clips what it holds), placed from the window's center,
 * which Rust keeps on the camera. View only: closed/floats.ts says what is out.
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { keepPace, type Move } from "../../shared/mascot-layers";
import { hold, type Mood, moveNow, placed } from "../mascot/lively";

const FLY_MS = 550;
const FLY = "cubic-bezier(0.32, 1.35, 0.48, 1)";
const OUT_SCALE = 1.55;
/** The teller's center and the balloon's left edge, from the window's center (the prototype's place). */
const OUT_X = -194;
const OUT_Y = 50;
const BALLOON_X = -159;
const BALLOON_Y = 46;
/** Under a taller island, or the mini player, what is out goes this far from its foot. */
const UNDER_GAP = 8;
const BYE_MS = 220;
/** How long the mascot's own line stays under it. */
export const SPEAK_MS = 3400;

/** What comes out, and its balloon. */
export interface Out {
  /** The same key: the same balloon, its words drawn again in place. */
  key: string;
  /** Who tells it: the mascot (moved out by `mascotOut`), or a critter or a kid drawn by the caller. */
  who: Element | "mascot";
  /** On a critter: done, waiting for you, failed. */
  badge?: "done" | "wait" | "fail";
  /** The border's color. */
  color: string;
  head: (Node | string)[];
  sub?: string;
  /** `sub` is a question for you: it reads as what matters. */
  asks?: boolean;
  /** At the foot, beside the buttons: how it went, in the balloon's color, and where. */
  say?: string;
  where?: string;
  /** What `body` says, in words, where the balloon is only a line. */
  line?: string;
  /** Under the lines: the reviewer picker. */
  body?: HTMLElement;
  buttons: HTMLElement[];
  more: number;
  /** × and Esc: back into the island; what it tells stays where it was. */
  ignore: () => void;
  /** A click on who tells it. */
  open: () => void;
  /** The pointer on it keeps it out; leaving gives it a little more. */
  hold?: (on: boolean) => void;
  /** Once, on the balloon made: an approval's guard against an early press. */
  arm?: (node: HTMLElement) => void;
}

let layer: HTMLElement | null = null;
let settle: () => void = () => {};
const calm = (): boolean => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Told when something has gone from the layer: the window shrinks back to the island. */
export function onSettle(next: () => void): void {
  settle = next;
}

function host(): HTMLElement {
  if (!layer) {
    layer = el("div", "float");
    document.body.append(layer);
    const island = document.getElementById("island");
    if (island) new ResizeObserver(goUnder).observe(island);
  }
  return layer;
}

/** How far what is out is moved down now. */
let down = 0;
/** How far it goes with the island and the mini player as they are drawn. */
function downNow(): number {
  const island = document.getElementById("island")?.getBoundingClientRect().bottom ?? 0;
  const foot = Math.max(island, player ? player.offsetTop + player.offsetHeight : 0);
  return Math.max(0, Math.round(foot + UNDER_GAP - BALLOON_Y));
}
/** Who tells something and its balloon: not what is on its way back. */
const outNow = (): HTMLElement[] => [buddy?.classList.contains("fl-buddy--out") ? buddy : null, teller?.node, balloon?.node].filter((node) => node instanceof HTMLElement);
/** They go under what is open (23/12): the line you write to Ferlo in, the mini player. With the island's ease, frame by frame. */
function goUnder(): void {
  if (!layer?.childElementCount) return;
  const next = downNow();
  if (next === down) return;
  down = next;
  layer.style.setProperty("--down", `${down}px`);
}
/** What slides now, and how far over where it ends up it still has to be held. */
const slides = new Map<HTMLElement, { ease: Animation; below: number }>();
/** Its slide ends here: how far it was from its place. */
function endSlide(node: HTMLElement): number {
  const slide = slides.get(node);
  if (!slide) return 0;
  const y = Number.parseFloat(getComputedStyle(node).translate.split(" ")[1] ?? "") || 0;
  slides.delete(node);
  slide.ease.cancel();
  return y;
}
/** The mini player comes, goes and changes at once: they slide. */
function slideUnder(): void {
  const was = down;
  goUnder();
  if (was === down || calm()) return;
  for (const node of outNow()) {
    const from = was - down + endSlide(node);
    const ease = node.animate([{ translate: `0 ${from}px` }, { translate: "0 0" }], { duration: 260, easing: "ease" });
    slides.set(node, { ease, below: Math.max(0, from) });
    ease.onfinish = () => {
      slides.delete(node);
      // The window held it all the way: it shrinks now.
      if (slides.size === 0) settle();
    };
  }
}

/** Placed from the window's center: a resize keeps it where it is on the screen. */
function place(node: HTMLElement, x: number, y: number): void {
  node.style.left = `calc(50% + ${Math.round(x)}px)`;
  node.style.top = `${Math.round(y)}px`;
}
/** As `place`, under what is open. */
function placeOut(node: HTMLElement, x: number, y: number): void {
  goUnder();
  place(node, x, y);
  node.style.top = `calc(${y}px + var(--down, 0px))`;
}
const centerX = (): number => window.innerWidth / 2;

/** Going, it goes from where it is, whatever opens or folds meanwhile. */
function stay(node: HTMLElement): void {
  node.style.top = `${node.offsetTop + endSlide(node)}px`;
}

/** Goes softly, then is removed. */
function bye(node: HTMLElement, done?: () => void): void {
  stay(node);
  // Going, it takes no more clicks: an approval's buttons included.
  node.inert = true;
  node.classList.add("fl-bye");
  window.setTimeout(() => {
    node.remove();
    done?.();
    settle();
  }, calm() ? 0 : BYE_MS);
}

/** From `from` (on the screen) to where it is now, scaled from its untransformed width; `end`, its transform there. */
function fly(node: HTMLElement, from: DOMRect, end: number): Animation | null {
  if (calm() || from.width === 0) return null;
  const w = node.offsetWidth || from.width;
  const left = node.offsetLeft;
  const top = node.offsetTop;
  const dx = from.left + from.width / 2 - (left + w / 2);
  const dy = from.top - top;
  return node.animate([{ transform: `translate(${dx}px, ${dy}px) scale(${from.width / w})` }, { transform: `scale(${end})` }], { duration: FLY_MS, easing: FLY });
}

// ---- The mascot -----------------------------------------------------------

/** What the mascot tells, out of the island: its face, its move and what shows over it (the prototype's reactions). */
export type Tell = "done" | "pr" | "rev" | "fail" | "appr" | "warn" | "sent";
type Fx = "warn" | "bad" | "ask" | "confetti" | null;
const TELLS: Record<Tell, [Mood, Move, Fx]> = {
  done: ["happy", "joy", null],
  pr: ["happy", "flip", "confetti"],
  rev: ["curious", "tilt", "ask"],
  fail: ["wide", "jump", "bad"],
  appr: ["wide", "call", "warn"],
  warn: ["wide", "jump", "warn"],
  sent: ["happy", "pip", null],
};
/** The jump out lands, then the face; checks failed turn sad after. */
const REACT_AT_MS = 430;
/** The cube's arrival (mascot.css, 22/12) is longer: it drops in, squashes and turns, then tells. */
const CUBE_ARRIVES_MS = 1100;
const SAD_AFTER_MS = 800;
let tellTimers: number[] = [];
/** What the mascot out tells now. */
let told: Tell | null = null;

/** `arrive`, just out of the island: it comes onto the screen first. */
function tellNow(tell: Tell, arrive: boolean): void {
  const [mood, move, fx] = TELLS[tell];
  moveNow(arrive ? "arrive" : "jump");
  const at = arrive && buddy?.querySelector(".m-cube") ? CUBE_ARRIVES_MS : REACT_AT_MS;
  tellTimers.push(window.setTimeout(() => {
    hold(mood, move);
    mascotFx(fx);
    if (tell === "fail") tellTimers.push(window.setTimeout(() => hold("sad", "sulk"), SAD_AFTER_MS));
  }, calm() ? 0 : at));
}
function untell(): void {
  for (const timer of tellTimers) window.clearTimeout(timer);
  tellTimers = [];
  told = null;
  hold(null);
  moveNow(null);
  mascotFx(null);
}

/** Its colour, face and move for `tell`, whatever it told before. */
function tellAs(tell: Tell | null, arrive = false): void {
  untell();
  told = tell;
  // Red or amber only when it tells that itself (21/12).
  buddy?.classList.toggle("fl-buddy--red", tell === "fail");
  buddy?.classList.toggle("fl-buddy--amber", tell === "appr" || tell === "warn");
  if (tell) tellNow(tell, arrive);
}

let buddy: HTMLElement | null = null;
let flight: Animation | null = null;
/** Where it lands, flying back: its place in the island. */
let home: Element | null = null;

/** The mascot is out here, or on its way back. */
export const mascotAway = (mascot: Element | null): boolean => mascot !== null && buddy?.firstElementChild === mascot;

/** The mascot flies out of the island to under it (`from`, where it was) and tells it its way. */
export function mascotOut(mascot: Element, from: DOMRect | null, tell: Tell | null): void {
  if (!buddy) {
    buddy = el("div", "fl-buddy");
    host().append(buddy);
  }
  const was = buddy.firstElementChild === mascot && buddy.isConnected ? buddy.getBoundingClientRect() : from;
  const landing = home !== null;
  home = null;
  if (buddy.firstElementChild === mascot && buddy.classList.contains("fl-buddy--out") && !landing) {
    // Already out, something else to tell: it tells that instead.
    if (tell !== told) tellAs(tell);
    return;
  }
  hush();
  flight?.cancel();
  if (buddy.firstElementChild !== mascot) buddy.replaceChildren(mascot);
  tellAs(tell, true);
  buddy.classList.add("fl-buddy--out");
  // The buddy's own width: the cube takes only its middle (mascot.css).
  const w = buddy.offsetWidth || 22;
  placeOut(buddy, OUT_X - w / 2, OUT_Y);
  flight = was ? fly(buddy, was, OUT_SCALE) : null;
  if (flight) flight.onfinish = () => placed();
  else placed();
}

/** The mascot flies back to `seat` (its place in the island, drawn where it lands) and waves. */
export function mascotHome(mascot: Element, seat: Element): void {
  if (!buddy || buddy.firstElementChild !== mascot) return;
  const flyingHome = home !== null;
  home = seat;
  if (flyingHome) return;
  const was = buddy.getBoundingClientRect();
  endSlide(buddy);
  const to = seat.getBoundingClientRect();
  flight?.cancel();
  untell();
  buddy.classList.remove("fl-buddy--out", "fl-buddy--red", "fl-buddy--amber");
  place(buddy, to.left - centerX(), to.top);
  flight = fly(buddy, was, 1);
  const land = (): void => {
    flight = null;
    const at = home;
    home = null;
    if (at?.isConnected) {
      keepPace(mascot);
      at.replaceWith(mascot);
    }
    buddy?.remove();
    buddy = null;
    placed();
    moveNow("wave");
    settle();
  };
  if (flight) flight.onfinish = land;
  else land();
}

// ---- What it says ----------------------------------------------------------

let teller: { key: string; node: HTMLElement; badge: Out["badge"] } | null = null;
let balloon: { key: string; node: HTMLElement; out: Out } | null = null;

/** Something is drawn over the desktop. */
export const floatShown = (): boolean => (layer?.childElementCount ?? 0) > 0;

/** Esc with the keys elsewhere in the window: the balloon out is ignored, as its ×. True when there was one. */
export function escapeOut(): boolean {
  if (!balloon || balloon.node.inert) return false;
  balloon.out.ignore();
  return true;
}

function dress(node: HTMLElement, who: Element, badge: Out["badge"]): void {
  node.className = `fl-critter${badge ? ` fl-critter--${badge}` : ""}`;
  node.replaceChildren(who, ...(badge ? [el("span", "fl-badge", badge === "done" ? "✓" : "!")] : []));
}

/** Draws what is out (`null`: it goes back); `seat`, where a critter comes from and goes back to. */
export function showOut(out: Out | null, seat: Element | null): void {
  const from = seat?.getBoundingClientRect() ?? null;
  if (!out || out.key !== balloon?.key) {
    if (balloon) bye(balloon.node);
    balloon = null;
  }
  const critterKey = out && out.who !== "mascot" ? out.key : null;
  if (teller && teller.key !== critterKey) {
    const going = teller.node;
    teller = null;
    goBack(going, from);
  }
  if (!out) return;
  if (out.who !== "mascot" && !teller) {
    const node = el("button");
    node.type = "button";
    dress(node, out.who, out.badge);
    node.addEventListener("click", (event) => {
      event.stopPropagation();
      balloon?.out.open();
    });
    host().append(node);
    placeOut(node, OUT_X - 11, OUT_Y);
    const flown = from ? fly(node, from, OUT_SCALE) : null;
    if (flown) node.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 250 });
    teller = { key: out.key, node, badge: out.badge };
  } else if (out.who !== "mascot" && teller && teller.badge !== out.badge) {
    // The same conversation tells something else: it finished, now it asks.
    dress(teller.node, out.who, out.badge);
    teller.badge = out.badge;
  }
  if (!balloon) {
    const node = el("div", "fl-balloon");
    node.setAttribute("role", "group");
    node.addEventListener("keydown", (event) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      out.ignore();
    });
    node.addEventListener("mouseenter", () => out.hold?.(true));
    node.addEventListener("mouseleave", () => out.hold?.(false));
    // A click on it opens what it tells, as on who tells it; an approval's answers only to its buttons.
    node.addEventListener("click", (event) => {
      event.stopPropagation();
      if (!out.arm && !(event.target as Element).closest("button, a, input, textarea, select, .fl-ask")) balloon?.out.open();
    });
    node.classList.toggle("fl-balloon--opens", !out.arm && !out.body?.classList.contains("fl-ask"));
    out.arm?.(node);
    host().append(node);
    placeOut(node, BALLOON_X, BALLOON_Y);
    balloon = { key: out.key, node, out };
  }
  balloon.out = out;
  fill(balloon.node, out);
}

/** A critter going back to where it came from. */
function goBack(node: HTMLElement, to: DOMRect | null): void {
  stay(node);
  // On its way back it answers nothing, the keyboard's Enter included.
  node.inert = true;
  if (calm() || !to) {
    bye(node);
    return;
  }
  const here = node.getBoundingClientRect();
  const dx = to.left + to.width / 2 - (here.left + here.width / 2);
  const dy = to.top - here.top;
  const anim = node.animate([{ transform: `scale(${OUT_SCALE})`, opacity: 1 }, { transform: `translate(${dx}px, ${dy}px) scale(0.45)`, opacity: 0 }], { duration: FLY_MS, easing: FLY, fill: "forwards" });
  anim.onfinish = () => {
    node.remove();
    settle();
  };
}

function fill(node: HTMLElement, out: Out): void {
  // Drawn again while it is read: each text stays where it was scrolled to.
  const texts = (): NodeListOf<HTMLElement> => node.querySelectorAll(".fl-sub, .detail, .say-text > small");
  const at = [...texts()].map((n) => n.scrollTop);
  node.style.setProperty("--bt", out.color);
  const head = el("div", "fl-head");
  const title = el("b", "fl-title");
  title.append(...out.head);
  head.append(title);
  if (out.more > 0) head.append(el("span", "fl-more", t("out.more", out.more)));
  const off = button("fl-x", "×", out.ignore);
  off.title = t("out.ignore");
  off.setAttribute("aria-label", t("out.ignoreLabel"));
  head.append(off);
  node.replaceChildren(head);
  if (out.sub) node.append(el("span", `fl-sub${out.asks ? " fl-sub--asks" : ""}`, out.sub));
  if (out.body) node.append(out.body);
  if (out.buttons.length > 0 || out.say || out.where) {
    const row = el("div", "fl-btns");
    if (out.say || out.where) {
      const foot = el("span", "fl-foot");
      if (out.say) foot.append(el("b", undefined, out.say));
      if (out.where) foot.append(el("small", undefined, out.where));
      foot.title = [out.say, out.where].filter(Boolean).join(" · ");
      row.append(foot);
    }
    row.append(...out.buttons);
    node.append(row);
  }
  texts().forEach((n, i) => (n.scrollTop = at[i] ?? 0));
}

/** A button of the balloon's row; the last of them, `main`, is green. */
export function outButton(label: string, go: () => void, main = false): HTMLButtonElement {
  return button(`fl-btn ${main ? "btn-allow" : "btn-neutral"}`, label, go);
}

// ---- The fx over the mascot out -------------------------------------------

/** Over the mascot out: "!" in amber or red, a blue "?", or confetti; `null` takes them off. */
export function mascotFx(kind: "warn" | "bad" | "ask" | "confetti" | null): void {
  buddy?.querySelector(".fl-fx")?.remove();
  if (!buddy || !kind || calm()) return;
  const fx = el("span", `fl-fx fl-fx--${kind}`);
  if (kind === "confetti") {
    for (let i = 0; i < 14; i++) {
      const a = (i / 14) * Math.PI * 2;
      const bit = el("i");
      bit.style.setProperty("--x", `${Math.round(Math.cos(a) * 28)}px`);
      bit.style.setProperty("--y", `${Math.round(Math.sin(a) * 24 - 10)}px`);
      bit.style.setProperty("--r", `${(i * 67) % 360}deg`);
      bit.style.setProperty("--c", `var(--confetti-${i % 4})`);
      fx.append(bit);
    }
  } else fx.append(el("b", "", kind === "ask" ? "?" : "!"));
  buddy.append(fx);
}

// ---- The mascot's own line, under it in the island ------------------------

/** The bubble's top under the closed island; under a taller one, this far from its foot. */
const SPEAK_Y = 41;
const SPEAK_GAP = 5;
let speech: { text: string; node: HTMLElement; at: () => Element | null; timer: number } | null = null;

/** A little bubble under the mascot (`at`, its place in the island now) for `ms`; `ok`, the green of a thing done. */
export function speak(text: string, at: () => Element | null, ok = false, ms = SPEAK_MS): void {
  if (speech?.text === text) return;
  hush();
  // Out telling something else: its balloon says that, and its place here is empty.
  if (buddy?.classList.contains("fl-buddy--out")) return;
  const node = el("div", `fl-speak${ok ? " fl-speak--ok" : ""}`);
  if (ok && text.startsWith("✓")) node.append(el("b", "", "✓"), text.slice(1));
  else node.textContent = text;
  node.setAttribute("role", "status");
  host().append(node);
  speech = { text, node, at, timer: window.setTimeout(hush, ms) };
  follow(speech);
}

/** The bubble goes where the mascot goes (23/12), frame by frame while it is up: the island grows, folds and moves it. */
function follow(said: NonNullable<typeof speech>): void {
  if (speech !== said) return;
  underMascot();
  requestAnimationFrame(() => follow(said));
}
function underMascot(): void {
  const seat = speech?.at();
  if (!speech || !seat) return;
  const foot = seat.closest(".island")?.getBoundingClientRect().bottom ?? 0;
  place(speech.node, Math.max(8, seat.getBoundingClientRect().left - 8) - centerX(), Math.max(SPEAK_Y, foot + SPEAK_GAP));
}

/** The bubble goes. */
export function hush(): void {
  if (!speech) return;
  window.clearTimeout(speech.timer);
  bye(speech.node);
  speech = null;
}

// ---- The mini player under the cover --------------------------------------

let player: HTMLElement | null = null;
let playerX = 0;
const PLAYER_NUDGE = 14;
/** Its width (float.css). */
const PLAYER_W = 206;

/** The mini player under the cover (`cover`, on the island), or none. */
export function showMini(box: HTMLElement | null, cover: Element | null): void {
  if (!box || !cover) {
    if (!player) return;
    bye(player);
    player = null;
    slideUnder();
    return;
  }
  const fresh = player === null;
  player ??= host().appendChild(el("div", "fl-mini"));
  if (!fresh) player.classList.add("fl-still");
  const focused = player.contains(document.activeElement) ? (document.activeElement as HTMLElement | null)?.dataset.mini : undefined;
  player.replaceChildren(box);
  const r = cover.getBoundingClientRect();
  // Right under the cover, its middle on the cover's (23/12); near the screen's edge the window that holds it moves in. The island breathes over it: it stays where it opened, unless the cover really went elsewhere.
  const x = r.left + r.width / 2 - centerX() - PLAYER_W / 2;
  if (fresh || Math.abs(x - playerX) > PLAYER_NUDGE) {
    place(player, x, 38);
    playerX = x;
  }
  slideUnder();
  if (focused) player.querySelector<HTMLElement>(`[data-mini="${focused}"]`)?.focus({ preventScroll: true });
}

// ---- All of it --------------------------------------------------------------

/** What the layer shows, on the screen: the window holds it. */
export function floatRects(): DOMRect[] {
  underMascot();
  if (!layer) return [];
  // Where each one ends up, not where its spring in is now, nor where the island's ease has it: the layer is the whole window, at its corner.
  const by = downNow() - down;
  const out = outNow();
  return [...layer.children].map((n) => (n instanceof HTMLElement ? new DOMRect(n.offsetLeft, n.offsetTop + (out.includes(n) ? by : 0), n.offsetWidth, n.offsetHeight + (slides.get(n)?.below ?? 0)) : n.getBoundingClientRect()));
}

/** Everything goes at once (the island opened, or it is not the small one at the top); the mascot back in `seat` when given. */
export function floatClear(seat?: Element | null): void {
  if (buddy) untell();
  flight?.cancel();
  flight = null;
  const mascot = buddy?.firstElementChild;
  if (mascot && seat?.isConnected) seat.replaceWith(mascot);
  else if (mascot && home?.isConnected) home.replaceWith(mascot);
  home = null;
  buddy = null;
  teller = null;
  balloon = null;
  if (speech) window.clearTimeout(speech.timer);
  speech = null;
  player = null;
  slides.clear();
  layer?.replaceChildren();
}
