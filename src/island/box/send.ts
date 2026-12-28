import { attached, attachError, attachFits, attachPut, attachReady, attachSent, withFiles } from "../attach/attach";
import { t } from "../../shared/i18n";
import { api, type RequestAgent, type RequestsView, type Attached } from "../../shared/ipc";
import { agentName } from "../notch";
import { emptied, putIn, typedIn, wroteIt } from "./typed";
import { closeAsk, foldersOf, MAX_PROMPT, openAsk, type Pending, rerender, seed, sent, state } from "./ask";
import { BOX } from "./field";
import { chosenModel, effortFor, ultracodeOn } from "./menus";

/** What Rust answers when a request does not start, worded for you (the box's, or a reply's to `who`, #263); anything else is the CLI's own. */
export function errorText(code: string, who: RequestAgent = state.who): string {
  switch (code) {
    case "missing-agent":
      return t("ask.err.missing", agentName(who));
    case "busy":
      return t("ask.err.busy");
    case "invalid":
      return t("ask.err.invalid");
    case "no-folder":
      return t("ask.err.folder");
    case "codex-mcp":
      return t("ask.err.codexMcp");
    case "closing":
      return t("ask.err.closing");
    case "folder-moved":
      return t("ask.err.folderMoved");
    case "chat-busy":
      return t("ask.err.chatBusy");
    case "queue-full":
      return t("ag.queueFull");
    default:
      return attachError(code) ?? code;
  }
}

/**
 * Talk to the agent from the peek or under its guide (19/12): what you wrote goes alone, as the
 * box sends it, to its agent, in its folder, with its model ("sent"). Not
 * sent, the box holds it above what it had, open on why: no folder, a folder
 * to trust, an error ("boxed"); too long for the box with it, the peek keeps it ("kept").
 */
export async function askNow(prompt: string, view: RequestsView | null, sessionFolders: string[], agent?: RequestAgent, files: Attached[] = [], typed = ""): Promise<"sent" | "boxed" | "kept"> {
  state.lastView = view;
  seed(view, foldersOf(view, sessionFolders));
  const who = agent ?? state.who;
  const asked = state.trust;
  if (state.folder && (await send(pendingOf(prompt, typed, state.folder, who, files)))) return "sent";
  // The box holds another agent's words, or would be too long with them: the line keeps it.
  const kept = state.draft.trim() ? `${prompt}\n\n${state.draft}` : prompt;
  if (kept.length > MAX_PROMPT || !attachFits(BOX, files) || (who !== state.who && (state.draft.trim() || attached(BOX).length > 0))) return "kept";
  const why = state.folder ? state.error : "no-folder";
  // Only this one's folder to trust: one asked before was for other words.
  const trust = state.trust === asked ? null : state.trust;
  // Under a guide in Agents: that guide answers it, in the box.
  state.who = who;
  if (agent) state.chosen = true;
  openAsk();
  state.draft = kept;
  putIn(BOX, prompt, typed);
  if (state.area) state.area.value = kept;
  state.focus = { start: prompt.length, end: prompt.length };
  state.error = why;
  state.trust = trust;
  attachPut(BOX, files);
  return "boxed";
}

/** Your Enter: the request goes, or the box says why not. */
export async function submit(): Promise<void> {
  if (state.sending) return;
  const prompt = withFiles(BOX, state.draft);
  if (!prompt || !attachReady(BOX, () => void submit())) return;
  if (!state.folder) {
    state.error = "no-folder";
    rerender();
    return;
  }
  await send(pendingOf(prompt, typedIn(BOX, state.draft), state.folder, state.who, attached(BOX)));
}

/** A request with the box's choices: its agent, model, mode and effort. */
function pendingOf(prompt: string, typed: string, folder: string, agent: RequestAgent, files: Attached[]): Pending {
  const model = chosenModel(state.lastView, agent);
  return { agent, model: model.id, mode: state.modes[agent], effort: effortFor(model, agent), ultracode: ultracodeOn(state.lastView, agent), folder, prompt, typed, resume: null, files };
}

/** One request, exactly as it was sent; true once it went. */
export async function send(pending: Pending): Promise<boolean> {
  if (state.sending) return false;
  state.sending = true;
  state.error = null;
  rerender();
  try {
    const id = await api.requestsStart(pending);
    wroteIt(id, pending.typed);
    attachSent(BOX, pending.files);
    // What you wrote since, if anything, stays; so does what was there before a message from the peek put above it.
    const kept = state.draft.trim() === pending.prompt ? "" : state.draft.startsWith(`${pending.prompt}\n\n`) ? state.draft.slice(pending.prompt.length + 2) : null;
    if (kept !== null) {
      state.draft = kept;
      if (!kept) emptied(BOX);
      if (state.area) state.area.value = kept;
    }
    state.sending = false;
    closeAsk();
    sent(id);
    rerender();
    return true;
  } catch (error) {
    state.sending = false;
    const code = typeof error === "string" ? error : String(error);
    if (code.startsWith("untrusted:")) state.trust = { ...pending, folder: code.slice("untrusted:".length) };
    else state.error = code;
  }
  rerender();
  return false;
}
