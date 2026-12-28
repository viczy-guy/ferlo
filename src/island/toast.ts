import { button, el } from "../shared/dom";
import { api } from "../shared/ipc";
import { t } from "../shared/i18n";
import { CRASH, noticeLine } from "./notices/notices";
import type { Need } from "./needs/needs";
import { isle, LIT_MS, arrived, seenNotices, requestNotices, seen, unseen, failedAlone, UNDO_MS, root } from "./state";
import { render } from "./draw";
import { letReplyGo } from "./notices/stand";
import { pullByUrl } from "./github/now";

export let litAt = 0;

/** Just marked done: Undo brings it back for a moment; `end`, once it cannot. `closed`: on the closed island, from a reminder's card. */
export let undo: { say: string; back: (() => void) | undefined; end: () => void; timer: number; closed: boolean } | null = null;

/** What a click led to lights up for a moment, in sight. */
export function light(...keys: string[]): void {
  isle.lit = new Set(keys);
  litAt = Date.now();
  isle.scrollToLit = true;
}

export const isLit = (key: string): boolean => isle.lit.has(key) && Date.now() - litAt < LIT_MS;

/** Done (#305): everything that need stands for goes, with an Undo for a moment; `said`, in other words than "Done: …". */
export function markDone(need: Need, said?: string): void {
  undo?.end();
  const back: (() => void)[] = [];
  for (const { key, ...notice } of need.notices) {
    if (notice.github) {
      const fresh = arrived.delete(key);
      seenNotices.add(key);
      back.push(() => {
        seenNotices.delete(key);
        if (fresh) arrived.add(key);
      });
    } else if (requestNotices.delete(key)) back.push(() => requestNotices.set(key, { key, ...notice }));
    else {
      const before = seen.get(key);
      const gone = unseen.get(key);
      if (notice.session) seen.set(key, notice.session.last_event_ms);
      unseen.delete(key);
      back.push(() => {
        if (before === undefined) seen.delete(key);
        else seen.set(key, before);
        if (gone) unseen.set(key, gone);
      });
    }
  }
  const end = (): void => {
    // Not before: the words of a reply you were writing come back with it.
    for (const notice of need.notices) {
      letReplyGo(notice);
      failedAlone.delete(notice.key.replace(/^request(-wait)?:/, ""));
      if (notice.key === CRASH) void api.crashSeen().catch(() => { /* Told again at the next launch. */ });
    }
  };
  const say = said ?? t("needs.doneSay", noticeLine(need.lead, pullByUrl)[1]?.querySelector("b")?.textContent ?? need.lead.say);
  const onward = nextLine();
  toast(say, () => {
    for (const one of back) one();
    render();
  }, end);
  onward();
}

/** A word over the section's foot, for a moment; `back`, its Undo; `gone`, once there is no way back. Draws. */
export function toast(say: string, back?: () => void, gone: () => void = () => undefined): void {
  undo?.end();
  const clear = (): void => {
    window.clearTimeout(undo?.timer);
    undo = null;
  };
  const end = (): void => {
    clear();
    gone();
  };
  undo = {
    say,
    back: back && (() => {
      clear();
      back();
      // What it undoes may draw nothing: the word goes with its click, or Undo looks dead (23/12).
      render();
    }),
    end,
    timer: window.setTimeout(() => {
      end();
      render();
    }, UNDO_MS),
    closed: isle.view === null,
  };
  render();
}

/** A line of Home with the keys on it may go: once it did, they go on to the next one. */
export function nextLine(): () => void {
  const lines = (): HTMLElement[] => [...root.querySelectorAll<HTMLElement>(".home-go, .task-go")];
  const held = document.activeElement?.closest(".home-need, .task");
  const rows = lines();
  const at = rows.findIndex((row) => held?.contains(row));
  const [mine, next] = [rows[at], rows[at + 1] ?? rows[at - 1]].map((row) => row?.dataset.focus);
  return () => {
    const now = lines();
    if (mine && !now.some((row) => row.dataset.focus === mine)) now.find((row) => row.dataset.focus === next)?.focus({ preventScroll: true });
  };
}

/** "Done: ana asks for your review · Undo", over the section's foot. */
export function undoToast(): HTMLElement[] {
  if (!undo) return [];
  const node = el("div", "toast");
  node.setAttribute("role", "status");
  // Its click is its own: under the talk, not the island opening.
  node.addEventListener("click", (event) => event.stopPropagation());
  node.append(el("span", undefined, undo.say), ...(undo.back ? [button("btn-text", t("reply.undo"), undo.back)] : []));
  return [node];
}
