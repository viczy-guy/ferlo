import { api, type RequestAgent, type Attached } from "../../shared/ipc";
import { fromRust, t } from "../../shared/i18n";
import { askNow } from "../box/ask";
import { shownAccounts } from "../github/github";
import { musicFacts } from "../music/music";
import { isNewSection } from "../catalog/catalog";
import type { Facts } from "../catalog/list";
import { jiraLinked } from "../jira/jira";
import { attached, attachReady, attachSent, withFiles } from "../attach/attach";
import { dropField, fieldText } from "../notices/field";
import { writeIdea } from "../../settings/pages/suggestion";
import { settingsAt } from "../settings/settings";
import { requestsView } from "../conversations/conversations";
import { ferloPage } from "./page";
import { hear } from "./talk";
import { vaultState } from "../notes/notes";
import { isle, root } from "../state";
import { talkActions } from "../actions";
import { render } from "../draw";
import { ferloBack, openOn, showBox } from "../go";
import { toast } from "../toast";
import { reducedMotion } from "../window/fit";

/** What you wrote in the peek is on its way (19/12). */
export let talking = false;

/** What the catalog tells of each connection: what the rest of the island already knows. */
export function catalogFacts(): Facts {
  const there = (id: "claude-code" | "codex"): boolean | null => {
    const agents = requestsView()?.agents;
    return agents ? agents.some((agent) => agent.id === id && agent.path !== null) : null;
  };
  return {
    claude: there("claude-code"),
    codex: there("codex"),
    hooks: isle.hooksInstalled === null ? null : !isle.hooksInstalled ? "off" : isle.hooksOld ? "old" : "on",
    github: isle.github && (isle.github.enabled ? isle.github.state : "off"),
    accounts: isle.github ? shownAccounts(isle.github.accounts).length : 0,
    atlassian: jiraLinked(),
    vault: vaultState(),
    spotify: musicFacts(),
  };
}

/** The other build came in, what is new shown or gone: from the top of the sidebar, softly. */
export function buildChanged(): void {
  root.querySelector(".side-scroll")?.scrollTo(0, 0);
  if (!reducedMotion.matches) root.querySelector(".open-body")?.animate([{ opacity: 0.2 }, { opacity: 1 }], { duration: 320, easing: "ease-out" });
}

/** Back to the main build. Nothing is installed: what is new no longer shows. */
export function leaveTest(): void {
  void api.updatesSetTesting(false).catch((error: unknown) => toast(fromRust(String(error))));
}

/** The suggestion's page, from anywhere; from what is new, "‹ …" goes back. */
export function suggest(about?: string): void {
  const from = isle.view === "catalog" || (isle.view !== null && isNewSection(isle.view)) ? isle.view : null;
  void settingsAt("suggestion").then(() => {
    if (about) writeIdea(t("test.about", about));
  });
  isle.cameFrom = from;
  render();
}

/** What Ferlo's page draws with. */
export const ferloKit = (): Parameters<typeof ferloPage>[1] => ({
  mascot: isle.mascot,
  model: isle.talkModel,
  codex: requestsView()?.agents.find((agent) => agent.id === "codex")?.models ?? [],
  busy: talking,
  send: () => void talk(),
  back: ferloBack,
});

/** Sent: the island opens on the conversation, as after the box. Not sent: the box, open, says why, with what you wrote in it. */
export async function talk(): Promise<void> {
  const words = fieldText("talk").trim();
  const prompt = withFiles("talk", words);
  if (!prompt || talking || !attachReady("talk", () => void talk())) return;
  const files = attached("talk");
  talking = true;
  render();
  // A reminder, the music, a question: Ferlo's own, under the line; work is asked first (21/12), sent only on a click.
  const handled = await hear(prompt, talkActions, isle.talkModel === "none", files).catch(() => false);
  talking = false;
  if (handled) {
    attachSent("talk", files);
    if (fieldText("talk").trim() === words) dropField("talk");
  }
  render();
}

/** Work for an agent: the box sends it, as it would. `field`, the line it came from. */
/** `true` once it went to the agent. */
export async function toAgent(prompt: string, agent?: RequestAgent, field?: string, files: Attached[] = [], typed = ""): Promise<boolean> {
  if (talking) return false;
  talking = true;
  const turn = ++isle.talkTurn;
  render();
  const went = await askNow(prompt, requestsView(), sessionFolders(), agent, files, typed).finally(() => {
    talking = false;
  });
  // What you wrote meanwhile stays for the next one; so does what the box could not take.
  if (field && went !== "kept" && fieldText(field).trim() === prompt) dropField(field);
  // A click elsewhere meanwhile: the island stays folded and the keys where they went (ADR 0006); the box keeps it for later.
  if (turn !== isle.talkTurn || went === "kept") {
    render();
    return went === "sent";
  }
  if (went === "sent") openOn("agents");
  else showBox();
  return went === "sent";
}

/** The folders the agents at work are in: the box offers them. */
export function sessionFolders(): string[] {
  return [...new Set(isle.snapshot.sessions.map((s) => s.cwd).filter((c): c is string => Boolean(c)))];
}
