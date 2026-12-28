/** The critters' shapes and what they do: no drawing here, so the checks can run it in Node. */

import type { SessionView } from "../../shared/ipc";

/** B is the body, D its dark tone (antennas, ears, the visor), E an eye; legs come out of row 8. */
export const MAPS = {
  block: { legs: [2, 4, 6, 8], lit: false, m: ["..D.....D..", "..D.....D..", ".BBBBBBBBB.", ".BBBBBBBBB.", ".BBEBBBEBB.", ".BBEBBBEBB.", ".BBBBBBBBB.", ".BBBBBBBBB."] },
  visor: { legs: [3, 7], lit: true, m: ["...........", "...........", "..BBBBBBB..", ".BBBBBBBBB.", ".BDEDDDEDB.", ".BDEDDDEDB.", ".BBBBBBBBB.", "..BBBBBBB.."] },
  drop: { legs: [3, 7], lit: false, m: ["...........", "....BBB....", "..BBBBBBB..", ".BBBBBBBBB.", ".BBEBBBEBB.", ".BBEBBBEBB.", ".BBBBBBBBB.", "..BBBBBBB.."] },
  ears: { legs: [3, 5, 7], lit: false, m: [".D.......D.", ".DB.....BD.", ".BBBBBBBBB.", ".BBBBBBBBB.", ".BBEBBBEBB.", ".BBEBBBEBB.", ".BBBBBBBBB.", "..BBBBBBB.."] },
  low: { legs: [2, 4, 6, 8], lit: false, m: ["...........", "...........", "...........", "..BBBBBBB..", ".BBBBBBBBB.", ".BBEBBBEBB.", ".BBEBBBEBB.", ".BBBBBBBBB."] },
};
export type Kind = keyof typeof MAPS;
export const CHATS: Kind[] = ["drop", "ears", "low"];

/** `old`: stopped, or from before: greyed, its eyes shut (P:941). */
export type CritterState = "idle" | "read" | "run" | "edit" | "wait" | "done" | "fail" | "old";
/** A guide's critter: the block for Claude Code, the visor for Codex; any other, the block. The bots are never pixel (faces.ts). */
export const guideKind = (agent: string): Kind => (agent === "codex" ? "visor" : "block");

/** What a conversation is doing, as its critter shows it; `seen`: its end was read, so it rests (P:1540). */
export function critterState(session: SessionView, seen = false): CritterState {
  switch (session.state) {
    case "waiting_approval":
    case "waiting_input":
      return "wait";
    case "finished":
      return seen ? "idle" : "done";
    case "error":
      return seen ? "idle" : "fail";
    case "thinking":
      return "read";
    case "working": {
      const now = session.current ?? "";
      return /^(Edit|Write|MultiEdit|NotebookEdit)\b/.test(now) ? "edit" : /^(Read|Grep|Glob|WebFetch|WebSearch)\b/.test(now) ? "read" : "run";
    }
    default:
      return "idle";
  }
}


const AT_WORK: CritterState[] = ["read", "run", "edit"];
/** A guide's face shows the most urgent of its conversations (P:1543): waiting, failed, at work, done. */
export function guideState(states: readonly CritterState[]): CritterState {
  if (states.includes("wait")) return "wait";
  if (states.includes("fail")) return "fail";
  return states.find((s) => AT_WORK.includes(s)) ?? (states.includes("done") ? "done" : "idle");
}

/** Each family's tones by the color the guide paints in (tokens.css `--fam-*`): Claude Code's and the Codex's; any other has none. */
export const FAMILY: Record<string, "cc" | "cx"> = { "var(--agent-claude-code)": "cc", "var(--agent-codex)": "cx" };
