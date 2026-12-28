/**
 * The first conversation (23/12): once, on your first open of the island,
 * Ferlo asks what to call you and something about your work. Each question
 * can be passed over. It lies over the island as the tour does, before it.
 */

import { button, el } from "../../shared/dom";
import { fromRust, t } from "../../shared/i18n";
import { api } from "../../shared/ipc";
import { layeredMascot, play } from "../../shared/mascot-layers";
import type { Mascot } from "../../shared/mascots";
import { wholePaste } from "../../shared/ui/kit";
import { placeCard } from "./plan";

/** As `cortex_core::you`. */
const MAX_NAME = 40;
const MAX_ABOUT = 1_000;

export interface MeetHost {
  root: HTMLElement;
  mascot: Mascot;
  /** Both asked, or passed over. */
  done: () => void;
}

let run: { place: () => void; close: () => void } | null = null;
export const meeting = (): boolean => run !== null;
export const meetDrawn = (): void => run?.place();
/** The island closed, or a card that waits for you came: what is left is asked no more, or on your next open. */
export const endMeet = (): void => run?.close();

export function startMeet(host: MeetHost): void {
  if (run) return;
  const layer = el("div", "tour tour--plain");
  const card = el("div", "tour-card meet-card kit");
  card.tabIndex = -1;
  card.setAttribute("role", "dialog");
  card.setAttribute("aria-modal", "true");
  card.setAttribute("aria-label", t("meet.label"));
  const face = layeredMascot(host.mascot, { w: 40, island: true, float: "always", floatPx: 1, floatS: 3 }, "tour-mascot");
  const body = el("div", "tour-body");
  card.append(...(face ? [face.root] : []), body);
  layer.append(card);

  const place = (): void => {
    const area = host.root.getBoundingClientRect();
    Object.assign(layer.style, { left: `${area.left}px`, top: `${area.top}px`, width: `${area.width}px`, height: `${area.height}px`, borderRadius: getComputedStyle(host.root).borderRadius });
    const at = placeCard(null, area.width, area.height, { w: card.offsetWidth, h: card.offsetHeight });
    card.style.left = `${at.x}px`;
    card.style.top = `${at.y}px`;
  };
  const watch = new ResizeObserver(place);
  const close = (): void => {
    run = null;
    watch.disconnect();
    document.removeEventListener("keydown", onKey, true);
    layer.remove();
    host.root.inert = false;
  };

  let called = "";
  let go: () => void = () => undefined;
  let pass: () => void = () => undefined;
  /** One of the two questions: `keep` saves what was written; passed over, nothing is written, and it is not asked again. */
  const ask = (title: string, field: HTMLInputElement | HTMLTextAreaElement, keep: (text: string) => Promise<void>, next: () => void): void => {
    const error = el("p", "error-line");
    error.setAttribute("role", "alert");
    error.hidden = true;
    const say = (text: string): void => {
      error.textContent = text;
      error.hidden = false;
      place();
    };
    let sending = false;
    const send = (job: () => Promise<void>, then: () => void): void => {
      if (sending) return;
      sending = true;
      job().then(() => {
        if (run) then();
      }, (why: unknown) => {
        sending = false;
        say(fromRust(String(why)));
      });
    };
    wholePaste(field, () => say(t("you.tooLong", field.maxLength)));
    go = () => send(() => keep(field.value), next);
    // Not kept, it goes on all the same: it is asked again on another day.
    pass = () => send(() => api.youSet(null, null).catch(() => undefined), next);
    const foot = el("div", "tour-foot meet-foot");
    foot.append(button("btn-ghost", t("tour.skip"), () => pass()), button("btn-primary", t("meet.next"), () => go()));
    field.setAttribute("aria-label", title);
    body.replaceChildren(el("b", "tour-title", title), field, error, el("small", "meet-note", t("meet.note")), foot);
    place();
    field.focus({ preventScroll: true });
  };
  const askName = (): void => {
    const field = el("input", "text-input");
    field.type = "text";
    field.maxLength = MAX_NAME;
    field.placeholder = t("you.nameField");
    ask(t("meet.name"), field, async (text) => {
      await api.youSet(text, null);
      called = text.trim();
    }, askAbout);
  };
  const askAbout = (): void => {
    const field = el("textarea", "field");
    field.maxLength = MAX_ABOUT;
    field.rows = 3;
    field.placeholder = t("you.aboutField");
    ask(t("meet.about", called), field, (text) => api.youSet(null, text), sayDone);
  };
  const sayDone = (): void => {
    go = pass = () => {
      close();
      host.done();
    };
    const foot = el("div", "tour-foot meet-foot");
    foot.append(button("btn-primary", t("tour.end"), () => go()));
    body.replaceChildren(el("b", "tour-title", t("meet.done", called)), foot);
    place();
    card.focus({ preventScroll: true });
    if (face && !window.matchMedia("(prefers-reduced-motion: reduce)").matches) play(face, "pip");
  };

  /** Esc passes over; ↵ goes on, but breaks the line in the second one (⌘↵ goes on there). */
  function onKey(event: KeyboardEvent): void {
    if (event.isComposing) return;
    const enter = event.key === "Enter" && !event.repeat && !(event.target instanceof HTMLButtonElement) && (!(event.target instanceof HTMLTextAreaElement) || event.metaKey || event.ctrlKey);
    if (event.key === "Escape" || enter) {
      event.preventDefault();
      event.stopPropagation();
      if (enter) go();
      else pass();
    }
  }

  run = { place, close };
  document.body.append(layer);
  host.root.inert = true;
  watch.observe(host.root);
  document.addEventListener("keydown", onKey, true);
  askName();
  if (face && !window.matchMedia("(prefers-reduced-motion: reduce)").matches) play(face, "wave");
}
