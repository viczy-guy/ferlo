/**
 * The tour of what is new (22/12): the mascot comes to talk and walks through
 * the new island on the island itself, one place lit at a time, the rest
 * dimmed. It lies over the island, outside it: the island's redraws never
 * touch it, and the island takes no click nor key until it ends.
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { type Layered, layeredMascot, play } from "../../shared/mascot-layers";
import type { Mascot } from "../../shared/mascots";
import type { Section } from "../side/side";
import { type Box, nextStep, placeCard, type Step, STEPS, stepCount } from "./plan";

export interface TourHost {
  root: HTMLElement;
  mascot: Mascot;
  /** The section shown now. */
  shown: () => Section | null;
  /** Whether a section is there (Music may be off, GitHub not connected). */
  has: (section: Section) => boolean;
  /** As a click on the sidebar. */
  go: (section: Section) => void;
  /** A new install: nothing changed for it, it is a first look. */
  fresh: boolean;
  /** Not shown again. */
  seen: () => void;
}

/** Room around what is lit. */
const PAD = 4;
const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");

interface Run {
  host: TourHost;
  at: number;
  /** Where you were: the island goes back there at the end. */
  from: Section | null;
  layer: HTMLElement;
  hole: HTMLElement;
  card: HTMLElement;
  words: HTMLElement;
  foot: HTMLElement;
  face: Layered | null;
  watch: ResizeObserver;
}
let run: Run | null = null;

export const touring = (): boolean => run !== null;

const there = (host: TourHost) => (step: Step): boolean => !step.page || host.has(step.page);

export function startTour(host: TourHost): void {
  if (run) return;
  const layer = el("div", "tour");
  const hole = el("div", "tour-hole");
  const card = el("div", "tour-card kit");
  card.tabIndex = -1;
  card.setAttribute("role", "dialog");
  card.setAttribute("aria-modal", "true");
  card.setAttribute("aria-label", t(host.fresh ? "tour.first.title" : "tour.label"));
  const face = layeredMascot(host.mascot, { w: 40, island: true, float: "always", floatPx: 1, floatS: 3 }, "tour-mascot");
  const words = el("div", "tour-words");
  words.setAttribute("aria-live", "polite");
  const foot = el("div", "tour-foot");
  const body = el("div", "tour-body");
  body.append(words, foot);
  card.append(...(face ? [face.root] : []), body);
  layer.append(hole, card);
  document.body.append(layer);
  host.root.inert = true;
  const watch = new ResizeObserver(layout);
  watch.observe(host.root);
  run = { host, at: 0, from: host.shown(), layer, hole, card, words, foot, face, watch };
  document.addEventListener("keydown", onKey, true);
  show(0);
}

/** The island drawn again, open: what is lit may have moved. */
export const tourDrawn = (): void => layout();

/** Ended, skipped, or the island closed (`back` false: nothing to go back to). */
export function endTour(seen: boolean, back = true): void {
  if (!run) return;
  const { host, from, layer, watch } = run;
  run = null;
  watch.disconnect();
  document.removeEventListener("keydown", onKey, true);
  layer.remove();
  host.root.inert = false;
  if (seen) host.seen();
  if (!back) return;
  if (from !== null && host.shown() !== from) host.go(from);
  // The keys stay on the island: on the section you are on.
  host.root.querySelector<HTMLElement>(".side-item[aria-current=page]")?.focus({ preventScroll: true });
}

const next = (): void => show((run?.at ?? 0) + 1);
const skip = (): void => endTour(true);

function show(from: number): void {
  if (!run) return;
  const { host } = run;
  const at = nextStep(from, there(host));
  if (at === null) return endTour(true);
  const step = STEPS[at]!;
  run.at = at;
  if (step.page && host.shown() !== step.page) host.go(step.page);
  // The island closed, or a card came, on the way.
  if (!run) return;
  // Not there after all: the next one.
  if (step.target && !host.root.querySelector(step.target)) return show(at + 1);
  draw(step);
}

function draw(step: Step): void {
  const r = run!;
  const hello = r.host.fresh ? "tour.first" : "tour.hello";
  const title = step.id === "hello" ? t(`${hello}.title`) : step.id === "done" ? t("tour.done.title") : null;
  r.words.replaceChildren(...(title ? [el("b", "tour-title", title)] : []), el("p", "tour-text", t(step.id === "hello" ? hello : `tour.${step.id}`)));
  const count = stepCount(r.at, there(r.host));
  const buttons = step.id === "hello" ? [button("btn-ghost", t("tour.notNow"), skip), button("btn-primary", t("tour.show"), next)]
    : step.id === "done" ? [button("btn-primary", t("tour.end"), next)]
    : [button("btn-ghost", t("tour.skip"), skip), button("btn-primary", t("tour.next"), next)];
  r.foot.replaceChildren(el("small", "tour-count", count ? t("tour.count", count.at, count.of) : ""), ...buttons);
  layout();
  r.card.focus({ preventScroll: true });
  // It comes to talk with a wave, and hops to each place.
  if (r.face && !reduced.matches) play(r.face, r.at === 0 ? "wave" : "pip");
}

/** Over the island, the step's place lit and the card beside it, whole. */
function layout(): void {
  if (!run) return;
  const { host, layer, hole, card } = run;
  const area = host.root.getBoundingClientRect();
  Object.assign(layer.style, { left: `${area.left}px`, top: `${area.top}px`, width: `${area.width}px`, height: `${area.height}px`, borderRadius: getComputedStyle(host.root).borderRadius });
  const target = STEPS[run.at]!.target;
  const rect = target ? host.root.querySelector(target)?.getBoundingClientRect() : undefined;
  const lit: Box | null = rect ? { x: rect.left - area.left - PAD, y: rect.top - area.top - PAD, w: rect.width + 2 * PAD, h: rect.height + 2 * PAD } : null;
  layer.classList.toggle("tour--plain", !lit);
  if (lit) Object.assign(hole.style, { left: `${lit.x}px`, top: `${lit.y}px`, width: `${lit.w}px`, height: `${lit.h}px` });
  const at = placeCard(lit, area.width, area.height, { w: card.offsetWidth, h: card.offsetHeight });
  card.style.left = `${at.x}px`;
  card.style.top = `${at.y}px`;
}

/** Esc skips, ↵ goes on; ↵ on a button is that button's. */
function onKey(event: KeyboardEvent): void {
  if (!run || event.isComposing) return;
  const enter = event.key === "Enter" && !event.repeat && !(event.target instanceof HTMLButtonElement);
  if (event.key !== "Escape" && !enter) return;
  event.preventDefault();
  event.stopPropagation();
  if (enter) next();
  else skip();
}
