import { t } from "../../shared/i18n";
import { api, type NoteDoc, type NoteSpan, type TalkChat, type TalkTurn } from "../../shared/ipc";
import { plain } from "../jira/plain";
import { errorWords as jiraError } from "../jira/words";
import { errorWords as botError } from "../notes/bot";
import { pastCount } from "./own";
import { changesTask, deleting, type Heard, held, type JiraAsk, jiraOf, type ObsAsk, obsOf, opensFound, pending, type Run, type Talk, type TalkActions } from "./talk";
import { fresh, state } from "./state";

const spans = (all: NoteSpan[]): string => all.map((span) => span.text).join("");

/** The ObsidianBot's answer as plain lines: its links and marks as their words. */
function docText(doc: NoteDoc): string {
  return doc.blocks.map(({ block }) => {
    switch (block.kind) {
      case "heading":
      case "text": return spans(block.spans);
      case "item": return `• ${spans(block.spans)}`;
      case "quote": return block.lines.map(spans).join("\n");
      case "code": return block.text;
      default: return "";
    }
  }).filter(Boolean).join("\n");
}

/** The JiraBot's answer in words, for the file and the model: `""` while it works. */
function jiraText(jira: JiraAsk): string {
  const item = jiraOf(jira);
  if (!jira.went) return jira.went === false ? t("talk.jiraBusy") : "";
  if (!item || item.state === "reading" || item.state === "changing") return "";
  if (item.state === "asking") return t("talk.jiraWaits");
  if (item.state === "failed") return jiraError(item.error ?? "");
  if (item.state === "refused") return t("jira.refused");
  if (item.state === "stopped") return t("jira.stopped");
  return `${t("talk.jiraSaid")} ${plain([...item.answer, ...item.after])}`;
}

function obsText(obs: ObsAsk): string {
  if (obs.error !== null) return botError(obs.error);
  const item = obsOf(obs);
  if (!item || item.state === "reading") return "";
  if (item.state === "failed") return botError(item.error ?? "");
  return `${t("talk.obsSaid")} ${docText(item.said) || item.answer}`;
}

/** A step in words: its line, or its card and what your click did. */
function runText(run: Run): string {
  const step = run.step;
  if (run.jira && !run.lost) return jiraText(run.jira);
  if (run.obs && !run.lost) return obsText(run.obs);
  if (run.did) return `${run.did.mark} ${run.did.title} · ${run.did.sub}`;
  if (run.past && run.ok) return [t("own.chatsAsk", pastCount(run.past)), run.made ?? ""].filter(Boolean).join(" · ");
  if (step.do === "task" || step.do === "note" || step.do === "agent" || ((changesTask(step) || step.do === "agent_delete") && run.ok)) return [step.text, run.made ?? ""].filter(Boolean).join(" · ");
  // One of several opened on your click: that one.
  if (opensFound(step) && run.made) return run.made;
  return run.said;
}

/** A turn as it is kept and as the model reads it (23/12). */
export function turnOf(turn: Heard): TalkTurn {
  const does = turn.does;
  const did = turn.did ?? (does?.kind === "chain" ? does.runs.filter((run) => run.state !== "wait").map(runText)
    : does?.kind === "jira" ? [jiraText(does.jira)]
    : does?.kind === "obs" ? [obsText(does.obs)]
    : does?.kind === "task" ? [does.title || does.text]
    : []);
  return { me: turn.me, said: turn.said ?? "", did: did.filter(Boolean), files: turn.files };
}

/** The file's saves, reads and deletes, one at a time in order: an older copy never lands on a newer one, nor a save after its delete, nor a read before a delete asked first. */
let saving: Promise<void> = Promise.resolve();
export function queue<T>(job: () => Promise<T>): Promise<T> {
  const done = saving.then(job);
  saving = done.then(() => undefined, () => undefined);
  return done;
}

/** Kept in the file, unless `still` no longer holds when its turn comes; `kept`, whether it was. A failure is said under the conversation. */
function save(kept: TalkChat, still: () => boolean, after: (ok: boolean) => void = () => undefined): Promise<void> {
  return queue(async () => {
    if (!still()) return;
    const list = await api.talkChatSave(kept).catch(() => null);
    if (list) state.listed = list;
    after(list !== null);
    // Drawn again only when that changes: a redraw sends a failed one again.
    if (state.failed === (list === null)) return;
    state.failed = list === null;
    state.redraw();
  });
}

/** A conversation saved when it changed: on this computer only, masked by Rust; emptied, Rust takes it out. Its turns as they are now. */
export function persist(talk: Talk): string {
  const turns = talk.turns.map(turnOf);
  const json = JSON.stringify(turns);
  if (talk.gone || json === talk.sent) return json;
  talk.sent = json;
  void save({ id: talk.id, at_ms: Date.now(), turns }, () => !talk.gone, (ok) => {
    if (ok) talk.saved = json;
    // Not kept, and nothing newer on its way: sent again.
    else if (talk.sent === json) talk.sent = talk.saved;
  });
  return json;
}

/** Each one held saved when it changed; one not open, with nothing on its way and kept as it is, leaves memory: opened again, it is read from the file. */
export function persistAll(): void {
  for (const talk of [...held.values()]) {
    const json = persist(talk);
    if (talk !== state.chat && talk.saved === json && !pending(talk)) held.delete(talk.id);
  }
}

export async function loadChats(actions: TalkActions): Promise<void> {
  state.listed = [];
  state.listed = await api.talkChats().catch(() => []);
  actions.redraw();
}

/** "Nova conversa": the bots start anew on their next question too. */
export function newChat(): void {
  state.opening++;
  persist(state.chat);
  state.chat = fresh();
  held.set(state.chat.id, state.chat);
  state.listing = false;
  state.pinned = true;
}

/** A conversation as kept: its turns in words. */
function talkOf(kept: TalkChat): Talk {
  const talk: Talk = { id: kept.id, turns: [], sent: "", saved: "", gone: false, busy: 0 };
  talk.turns = kept.turns.map((turn) => ({ me: turn.me, typed: "", files: turn.files ?? [], said: turn.said, tag: "", work: false, task: null, did: turn.did, owner: talk }));
  talk.sent = talk.saved = JSON.stringify(talk.turns.map(turnOf));
  return talk;
}

/** An earlier one, back: as held, with what is still on its way, else as kept; never one being deleted. */
export async function openChat(id: number, actions: TalkActions): Promise<void> {
  if (deleting.has(id)) return;
  const turn = ++state.opening;
  const kept = held.get(id) ?? await queue(() => api.talkChat(id).catch(() => null)).then((one) => (one ? talkOf(one) : null));
  // Another asked meanwhile, or this one deleted: it does not open.
  if (!kept || turn !== state.opening || deleting.has(id)) return;
  persist(state.chat);
  state.chat = held.get(id) ?? kept;
  held.set(id, state.chat);
  state.listing = false;
  state.pinned = true;
  actions.redraw();
}

/** 🗑: out of the file at once, back with Desfazer. */
export async function deleteChat(id: number, actions: TalkActions): Promise<void> {
  if (deleting.has(id)) return;
  deleting.add(id);
  const live = held.get(id);
  // Before its delete is queued: a save still waiting is not sent after it.
  if (live) live.gone = true;
  held.delete(id);
  // The open one, deleted on Ferlo's page (23/12): a new one in its place at once, so nothing more goes to it.
  const wasOpen = live !== undefined && live === state.chat;
  if (wasOpen) newChat();
  const gone = await queue(() => api.talkChatDelete(id).catch(() => null));
  deleting.delete(id);
  const back = (): void => {
    if (!live) return;
    live.gone = false;
    live.sent = live.saved = "";
    held.set(id, live);
  };
  if (!gone) {
    back();
    // Not deleted: open again, unless something was said in the new one meanwhile.
    if (wasOpen && live && state.chat.turns.length === 0) {
      held.delete(state.chat.id);
      state.chat = live;
      actions.redraw();
    }
    return;
  }
  state.listed = (state.listed ?? []).filter((one) => one.id !== id);
  actions.toast(t("talk.chats.deleted"), () => {
    back();
    // As it was kept, with its star; held, with what came for it meanwhile.
    void save(gone, () => true);
    if (live) persist(live);
    void queue(async () => actions.redraw());
  });
  actions.redraw();
}
