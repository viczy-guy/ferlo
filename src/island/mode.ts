import type { JiraItem, SessionView } from "../shared/ipc";
import { savedNote } from "./cards/cards";
import { sessionKey, sessionTone, type Tone } from "./notch";
import { musicWingKey } from "./music/music";
import { jiraAsking, jiraCardId, jiraSays, jiraUp } from "./jira/jira";
import { hearsJira } from "./talk/talk";
import { reminderUp } from "./tasks/reminder";
import { type Mode, isle, smallNow, floatsNow, seen } from "./state";
import { dismissed } from "./draw";
import { pinned } from "./go";
import { undo } from "./toast";
import { prAsks } from "./github/now";

export function modeNow(): Mode {
  if (isle.view !== null && (pinned || isle.hovered)) return "open";
  if (savedNote() || (undo?.closed && !undoInTalk())) return "card";
  // The cover gone (the music ended), so is its player.
  const player = isle.mini && isle.hovered && smallNow() && Boolean(musicWingKey());
  // On the small island at the top a card comes out under what is open, which stays (23/12).
  if (cardUp()) return (isle.talkOpen || player) && floatsNow() ? "peek" : "card";
  if (player) return "peek";
  if (!isle.talkOpen) return "folded";
  // Cards a click outside folded away are back on a click; on the small island at the top, the ones you ignored are not (21/12).
  return isle.snapshot.approvals.length > 0 && !floatsNow() ? "card" : "peek";
}

/** The talk open stays, the word and its Undo under it (23/12). */
export const undoInTalk = (): boolean => undo !== null && undo.closed && isle.talkOpen;

/** A card waits for you: an agent's first; the others only with somebody there (#307). */
export function cardUp(): boolean {
  if (!nothingWaits()) return true;
  if (isle.away || isle.snapshot.approvals.length > 0) return false;
  // Its answer under the line you asked it on, no card (21/12).
  const says = (item: JiraItem | null): boolean => item !== null && !(isle.talkOpen && hearsJira(item.id));
  return Boolean(jiraUp() || reminderUp() || prAsks() || says(jiraSays(isle.hovered)));
}

/** No card to show: each was folded away, or there is none. */
function nothingWaits(): boolean {
  return isle.snapshot.approvals.every((a) => dismissed.has(a.request_id));
}

export const toneOf = (session: SessionView): Tone =>
  sessionTone(session, (seen.get(sessionKey(session)) ?? -1) >= session.last_event_ms);

/** Every card that waits on you: the agents' and the Jira bot's (#309). */
export function cardIds(): string[] {
  const jira = jiraAsking();
  return [...isle.snapshot.approvals.map((a) => a.request_id), ...(jira ? [jiraCardId(jira)] : [])];
}

/** Who works now, for the open island's top line. */
export const atWorkNow = (): number => isle.snapshot.sessions.filter((s) => s.state === "working" || s.state === "thinking").length;
