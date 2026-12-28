import { api } from "../../shared/ipc";
import { runningChats } from "../conversations/conversations";
import { shellLive } from "../box/shell";
import { updatePill, updateQuestion } from "./updates";
import { isle } from "../state";
import { cardIds } from "../mode";
import { render } from "../draw";
import { openOn, pinned, setPinned } from "../go";
import { startUpdate } from "../steps/first";

/** A ready update's pill (#265), never offered over a card: restarting would drop the agent's waiting request. */
export function updatePills(): HTMLElement[] {
  if (cardIds().length > 0 || isle.updates?.state !== "ready") return [];
  return [updatePill(isle.updates, runningChats().length, updateClicked, () => void api.updatesWait(false).catch(() => { /* Still waiting: the × stays. */ }))];
}

/** The question has something to ask about: a ready update, no card first, and conversations or the Terminal it would stop. */
export const updateAskable = (): boolean => isle.updates?.state === "ready" && cardIds().length === 0 && (runningChats().length > 0 || shellLive());

/** The update pill's click: over the island's own conversations, or its Terminal, it asks first, on your click; else the update screen. */
function updateClicked(): void {
  if (updateAskable()) {
    isle.updateAsk = true;
    openOn("notices");
    return;
  }
  void startUpdate(false);
}

/** Asked by Rust (#265): Settings' Update and restart, or a conversation that started as the pill was clicked. */
export function askBeforeUpdating(): void {
  isle.updateAsk = true;
  openByItself();
}

/** Open on Home without your click: it takes no keys, and lets go once what it opened for is closed, unless it was yours already. */
export function openByItself(): void {
  if (!pinned) {
    setPinned(true);
    isle.pinnedByItself = true;
  }
  openOn("notices", false);
}

export function updateAnswered(): void {
  isle.updateAsk = false;
  unpinOwn();
}

export function updateQuestionBox(): HTMLElement {
  return updateQuestion(runningChats(), shellLive(), {
    now: () => {
      updateAnswered();
      void startUpdate(true);
      render();
    },
    whenDone: () => {
      updateAnswered();
      void api.updatesWait(true).catch(() => { /* No update is ready anymore: the pill went with it. */ });
      render();
    },
    notNow: () => {
      updateAnswered();
      render();
    },
  });
}

/** Opened by itself, the island lets go once what it opened for is closed: it folds once the pointer leaves. */
export function unpinOwn(): void {
  if (isle.pinnedByItself && !isle.steps && !isle.updateAsk) setPinned(false);
}
