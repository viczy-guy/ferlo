/**
 * Ferlo's page (23/12), opened from his face or his name at the top of the
 * sidebar: his face big, the model he thinks with (picked here, as in the
 * Agents' chats), the conversation full height with where you write under
 * it, and the ones kept beside it. The conversation is the closed island's
 * line's own (`./talk.ts`): one store, drawn in two places.
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type ModelInfo, type TalkModel } from "../../shared/ipc";
import { keepPace, type Layered, layeredMascot } from "../../shared/mascot-layers";
import type { Mascot } from "../../shared/mascots";
import { attaches } from "../attach/attach";
import { keepFocus } from "../history/history";
import { textField } from "../notices/field";
import { agentIcon } from "../notch";
import { pageParts, startChat, type TalkActions } from "./talk";

export interface PageKit {
  mascot: Mascot;
  /** The model in the preferences. */
  model: TalkModel;
  /** The Codex models you have, as Codex lists them; none without Codex. */
  codex: ModelInfo[];
  /** A line on its way: ↵ waits. */
  busy: boolean;
  send: () => void;
  back: () => void;
}

/** As `cortex_core::talk::DEFAULT_TALK_MODEL`. */
const DEFAULT = "haiku";
const CLAUDE = ["haiku", "sonnet", "opus"] as const;
/** The line's field: the same as the closed island's, so what you wrote follows you. */
const FIELD = "talk";

let menu = false;
/** Picked here, shown until the preferences say it. */
let picked: TalkModel | null = null;
/** The same face at each draw: a new one started its float over, a blink at each event. */
let face: Layered | null = null;

/** Esc closes the model's menu first. */
export function closeFerloMenu(): boolean {
  if (!menu) return false;
  menu = false;
  return true;
}

const isCodex = (model: TalkModel): model is `codex:${string}` => model.startsWith("codex:");

/** "Haiku", "GPT-5.2 Codex": as its menu names it; a Codex one not listed (yet), by its id. */
function modelName(model: TalkModel, codex: ModelInfo[]): string {
  if (!isCodex(model)) return t(`ai.model.${model}`);
  const id = model.slice("codex:".length);
  return codex.find((one) => one.id === id)?.name || id;
}

/** The model at the top of the chat, always in sight; its menu lists Claude's, then the Codex ones you have. */
function modelPick(kit: PageKit, redraw: () => void): HTMLElement {
  if (picked === kit.model) picked = null;
  const now = picked ?? kit.model;
  const wrap = el("div", "ferlo-pick");
  const chip = keepFocus(button(`ask-pick ask-opt${menu ? " on" : ""}`, "", () => {
    menu = !menu;
    redraw();
  }), "ferlo model");
  if (now !== "none") chip.append(agentIcon(isCodex(now) ? "codex" : "claude-code"));
  chip.append(el("b", undefined, modelName(now, kit.codex)));
  chip.title = t("ferlo.model");
  chip.setAttribute("aria-label", `${t("ferlo.model")}: ${modelName(now, kit.codex)}`);
  chip.setAttribute("aria-expanded", String(menu));
  wrap.append(chip);
  if (!menu) return wrap;
  const list = el("div", "ask-menu ferlo-menu");
  const row = (model: TalkModel, name: string, about = ""): HTMLElement => {
    const on = model === now;
    const item = keepFocus(button(`ask-item ask-rich${on ? " on" : ""}`, "", () => {
      menu = false;
      picked = model;
      redraw();
      void api.aiSetTalkModel(model).catch(() => {
        picked = null;
        redraw();
      });
    }), `ferlo model ${model}`);
    const text = el("span", "ask-rich-text");
    text.append(el("b", undefined, name), ...(about ? [el("small", undefined, about)] : []));
    item.append(text, el("span", "ask-check", on ? "✓" : ""));
    item.setAttribute("aria-pressed", String(on));
    return item;
  };
  list.append(el("div", "ask-menu-title", t("ai.claude")));
  for (const model of CLAUDE) list.append(row(model, model === DEFAULT ? `${t(`ai.model.${model}`)} · ${t("ask.modelDefault")}` : t(`ai.model.${model}`)));
  const codex = kit.codex.filter((one) => one.id !== "");
  if (codex.length > 0) {
    list.append(el("div", "ask-menu-title", t("ai.guide.codex")));
    for (const one of codex) list.append(row(`codex:${one.id}`, one.name || one.id, one.about));
  }
  list.append(row("none", t("ai.noAi")), el("p", "ferlo-menu-note", t("ferlo.modelNote")));
  wrap.append(list);
  return wrap;
}

/** His face, big: the cube unless you picked another mascot (none: the cube). */
function bigFace(mascot: Mascot): HTMLElement {
  const own = mascot === "none" ? "cube" : mascot;
  if (face?.mascot !== own) face = layeredMascot(own, { w: 64, island: true, float: "always", floatPx: 1.5, floatS: 4.6 }, "ferlo-face");
  if (!face) return el("span");
  keepPace(face.root);
  return face.root;
}

/** Where you write: ↵ sends, ⇧↵ breaks the line, Esc goes back. */
function line(kit: PageKit): HTMLElement {
  const node = el("div", "peek-talk ferlo-line");
  const field = textField(FIELD, {
    placeholder: t("talk.ferlo"),
    label: t("talk.ferloLabel"),
    max: 20_000,
    enterSends: true,
    onInput: () => fit(field),
    onSubmit: kit.send,
    onEscape: kit.back,
  });
  fit(field);
  const send = button("btn btn-neutral peek-send", "↵", kit.send);
  send.title = t("ask.send");
  send.setAttribute("aria-label", t("ask.send"));
  send.disabled = kit.busy;
  const files = attaches(field, FIELD);
  node.append(files.plus, field, send);
  const all = el("div", "ferlo-write");
  all.append(...files.strip, node);
  return all;
}

/** One to six rows, as many as what is written takes. */
function fit(field: HTMLTextAreaElement | HTMLInputElement): void {
  if (field instanceof HTMLTextAreaElement) field.rows = Math.min(6, Math.max(1, field.value.split("\n").length + Math.floor(field.value.length / 90)));
}

/** The page: his head, then the conversation and, beside it (over it when narrow), the ones kept. */
export function ferloPage(actions: TalkActions, kit: PageKit): HTMLElement[] {
  const parts = pageParts(actions);
  const head = el("div", "ferlo-head");
  const name = el("div", "ferlo-name");
  name.append(el("h2", undefined, "Ferlo"), el("p", undefined, t("ferlo.about")));
  head.append(bigFace(kit.mascot), name, modelPick(kit, actions.redraw));

  const chats = el("div", "ferlo-chats");
  chats.setAttribute("aria-label", t("ferlo.chats"));
  chats.append(el("div", "main-title", t("ferlo.chats")));
  if (parts.turns > 0) {
    chats.append(keepFocus(button("btn-neutral peek-chat-btn ferlo-new", `+ ${t("talk.chats.new")}`, () => {
      startChat();
      actions.redraw();
    }), "ferlo new"));
  }
  chats.append(parts.chats.childElementCount > 0 ? parts.chats : el("p", "ferlo-none", t("ferlo.none")));

  const talk = el("div", "ferlo-talk");
  talk.append(...parts.thread);
  if (parts.failed) talk.append(el("p", "ask-error", t("talk.chats.failed")));
  talk.append(line(kit), el("span", "ferlo-keys", t("ferlo.keys")));

  const body = el("div", "ferlo-body");
  body.append(chats, talk);
  const page = el("div", "ferlo-page");
  page.append(head, body);
  return [page];
}
