/**
 * What Ferlo changes of itself when you ask in words (23/12, decision 65): a
 * setting, a favorite, an agent of yours, a stricter security rule. Each is
 * done at once, by the same call as its page's click, and says what it did
 * and how it goes back. Which settings there are, and what each takes, is
 * Rust's (`cortex_core::talk::settings`): here, how each one is read, set and
 * named.
 */

import { t } from "../../shared/i18n";
import { api, type Chatty, DISK_UNDER, type Dress, type GuideDraft, type Guide, GUIDE_COLORS, type IslandPrefs, type JiraFav, type LookColor, MEETING_LEADS, type MusicChoice, type NoticeSwitch, type RequestAgent, type SecKind, type SecLevel, type SettingsPage, SOUND_FAMILIES, SOUND_SCOPES, TALK_MODELS, type TalkModel, type TalkTold, URGENT_AGAIN } from "../../shared/ipc";
import { HATS } from "../../shared/mascot-hats";
import { MASCOTS, mascotName } from "../../shared/mascots";
import { dropGuide, keepGuide, myGuides } from "../agents/agents";
import { requestsView } from "../conversations/conversations";
import { jiraFavs } from "../jira/favs";
import { agentName } from "../notch";
import { botConv } from "../notes/bot";
import { askRule } from "../security/security";
import { savedOrder, saveOrder } from "../side/sort";

/** What a step did, on its card: `undo`, back as it was; none, nothing changed. */
export interface Did {
  mark: "✓" | "★" | "☆" | "↩" | "🛡";
  title: string;
  sub: string;
  undo: (() => Promise<unknown>) | null;
  /** Where it goes on, by your click. */
  go?: { agent: string } | { rule: SecKind };
}

/** How the app is now, for reading a setting. */
interface Now {
  prefs: IslandPrefs;
  noticesOff: readonly NoticeSwitch[];
  atLogin: boolean;
}

interface Setting {
  page: SettingsPage;
  label: () => string;
  get: (now: Now) => string;
  set: (value: string) => Promise<unknown>;
  /** A value as its page words it; none, a switch. */
  word?: (value: string) => string;
}

/** The one of `all` that `value` writes: Rust checked it, so none is this table's own mistake. */
function one<T extends string | number>(all: readonly T[], value: string): T {
  const found = all.find((each) => String(each) === value);
  if (found === undefined) throw new Error(value);
  return found;
}

const turn = (page: SettingsPage, label: () => string, get: (now: Now) => boolean, set: (on: boolean) => Promise<unknown>): Setting => ({
  page,
  label,
  get: (now) => (get(now) ? "on" : "off"),
  set: (value) => set(value === "on"),
});

const music = (what: MusicChoice, label: () => string, get: (prefs: IslandPrefs) => boolean): Setting => turn("music", label, ({ prefs }) => get(prefs), (on) => api.musicSet(what, on));

const notice = (kind: NoticeSwitch): Setting => turn("github", () => t(`github.mark.${kind}`), (now) => !now.noticesOff.includes(kind), (on) => api.githubSetNotice(kind, on));

const COLOR = (value: string): string => (value === "default" ? t("own.default") : value);

const color = (which: LookColor, picked: (prefs: IslandPrefs) => string | null): Setting => ({
  page: "look",
  label: () => t(`look.${which}`),
  get: ({ prefs }) => picked(prefs) ?? "default",
  set: (value) => api.lookSetColor(which, value === "default" ? null : value),
  word: COLOR,
});

const dress = (piece: Exclude<keyof Dress, "hat">): Setting => ({
  page: "look",
  label: () => t(`studio.${piece}`),
  get: ({ prefs }) => prefs.dress[piece] ?? "default",
  set: (value) => api.lookDress({ [piece]: value === "default" ? null : value }),
  word: COLOR,
});

/** Haiku, Sonnet or Opus by name; another, as its agent's menu names it. */
function modelWord(value: string, agent: RequestAgent): string {
  if (value === "haiku" || value === "sonnet" || value === "opus") return t(`ai.model.${value}`);
  return modelsOf(agent).find((model) => model.id === value)?.name || value;
}

const modelsOf = (agent: RequestAgent) => requestsView()?.agents.find((one) => one.id === agent)?.models ?? [];

/** The id in its agent's menu of the model `said` names; `null` when it has none like it. Its menu not read yet, as said. */
export function modelNamed(said: string, agent: RequestAgent): string | null {
  const key = said.toLowerCase();
  const all = modelsOf(agent).filter((model) => model.id !== "");
  if (all.length === 0) return said;
  const found = all.find((model) => model.id.toLowerCase() === key || model.name.toLowerCase() === key)
    ?? all.find((model) => model.id.toLowerCase().includes(key) || model.name.toLowerCase().includes(key));
  return found?.id ?? null;
}

function modelMust(said: string, agent: RequestAgent): string {
  const id = modelNamed(said, agent);
  if (id === null) throw new Error("model");
  return id;
}

/** The model a new conversation of `agent` starts with: "last", the last one picked; "default", its own. */
const newModel = (agent: RequestAgent, get: (prefs: IslandPrefs) => string | null): Setting => ({
  page: "ai",
  label: () => t(agent === "codex" ? "ai.guide.codex" : "ai.guide.claude"),
  get: ({ prefs }) => {
    const id = get(prefs);
    return id === null ? "last" : id || "default";
  },
  set: async (value) => api.aiSetGuideModel(agent, value === "last" ? null : value === "default" ? "" : modelMust(value, agent)),
  word: (value) => (value === "last" ? t("ai.guideLast") : value === "default" ? t("ask.modelDefaultLong") : modelWord(modelNamed(value, agent) ?? value, agent)),
});

const CODEX = "codex:";
const talkModel = (value: string): TalkModel => (value.startsWith(CODEX) ? `${CODEX}${modelMust(value.slice(CODEX.length), "codex")}` : one(TALK_MODELS, value));

const minutes = (value: string): string => (value === "0" ? t("tasks.lead.none") : `${value} min`);

/** As `SETTINGS` in cortex_core::talk::settings: a key of its list missing here fails `scripts/check-settings.mjs`. */
const SETTINGS: Record<string, Setting> = {
  small_island: turn("island", () => t("island.small"), ({ prefs }) => prefs.small, (on) => api.islandSetSmall(on)),
  position: {
    page: "island",
    label: () => t("island.position"),
    get: ({ prefs }) => prefs.position,
    set: (value) => api.islandSetPosition(one(["top", "left", "right", "bottom-left", "bottom-right"], value)),
    word: (value) => t(`position.${one(["top", "left", "right", "bottom-left", "bottom-right"], value)}`),
  },
  mascot: {
    page: "look",
    label: () => t("look.mascot"),
    get: ({ prefs }) => prefs.mascot,
    set: (value) => api.islandSetMascot(one(MASCOTS, value)),
    word: (value) => mascotName(one(MASCOTS, value)),
  },
  mascot_size: {
    page: "island",
    label: () => t("island.mascotSize"),
    get: ({ prefs }) => prefs.mascot_size,
    set: (value) => api.islandSetMascotSize(one(["small", "medium", "large"], value)),
    word: (value) => t(`island.mascotSize.${one(["small", "medium", "large"], value)}`),
  },
  hat: {
    page: "look",
    label: () => t("studio.hats"),
    get: ({ prefs }) => prefs.dress.hat ?? "none",
    set: (value) => api.lookDress({ hat: value === "none" ? null : one(HATS, value) }),
    word: (value) => t(value === "none" ? "hat.none" : `hat.${one(HATS, value)}`),
  },
  hat_color: dress("hat_color"),
  cube_body: dress("body"),
  cube_screen: dress("screen"),
  cube_eyes: dress("eyes"),
  color_main: color("main", (prefs) => (prefs.main_picked ? prefs.color_main : null)),
  color_body: color("body", (prefs) => (prefs.color_body === prefs.own_colors.body ? null : prefs.color_body)),
  lively: turn("island", () => t("island.lively"), ({ prefs }) => prefs.lively, (on) => api.islandSetLively(on)),
  talks: turn("island", () => t("island.talks"), ({ prefs }) => prefs.talks, (on) => api.islandSetTalks(on)),
  opening: turn("look", () => t("look.opening.animation"), ({ prefs }) => prefs.opening, (on) => api.lookSetOpening("animation", on)),
  opening_sound: turn("look", () => t("look.opening.sound"), ({ prefs }) => prefs.opening_sound, (on) => api.lookSetOpening("sound", on)),
  language: {
    page: "general",
    label: () => t("language.row"),
    get: ({ prefs }) => prefs.language_choice ?? "system",
    set: (value) => api.languageSet(value === "system" ? null : one<"en" | "pt">(["en", "pt"], value)),
    word: (value) => (value === "en" ? "English" : value === "pt" ? "Português" : t("language.system")),
  },
  open_at_login: turn("general", () => t("block.startup"), (now) => now.atLogin, (on) => api.autostartSet(on)),
  sound: turn("notices", () => t("block.sounds"), ({ prefs }) => prefs.sound, (on) => api.islandSetSound(on)),
  sound_volume: {
    page: "notices",
    label: () => t("notices.volume"),
    get: ({ prefs }) => String(prefs.sound_volume),
    set: (value) => api.islandSetSoundVolume(Number(value)),
    word: (value) => `${value}%`,
  },
  sound_family: {
    page: "notices",
    label: () => t("notices.family"),
    get: ({ prefs }) => prefs.sound_family,
    set: (value) => api.islandSetSoundFamily(one(SOUND_FAMILIES, value)),
    word: (value) => t(`notices.family.${one(SOUND_FAMILIES, value)}`),
  },
  sound_for: {
    page: "notices",
    label: () => t("notices.for"),
    get: ({ prefs }) => prefs.sound_for,
    set: (value) => api.islandSetSoundFor(one(SOUND_SCOPES, value)),
    word: (value) => t(`notices.for.${one(SOUND_SCOPES, value)}`),
  },
  quiet_hours: turn("notices", () => t("notices.quiet"), ({ prefs }) => prefs.quiet_hours, (on) => api.islandSetQuietHours(on)),
  join_notices: turn("notices", () => t("notices.join"), ({ prefs }) => prefs.join_notices, (on) => api.islandSetJoinNotices(on)),
  notice_mention: notice("mention"),
  notice_comment: notice("comment"),
  notice_changes_requested: notice("changes_requested"),
  notice_assigned: notice("assigned"),
  notice_merged: notice("merged"),
  task_lead: {
    page: "tasks",
    label: () => t("tasks.setLead"),
    get: ({ prefs }) => String(prefs.task_lead),
    set: (value) => api.tasksSetLead(one(MEETING_LEADS, value)),
    word: minutes,
  },
  task_again: {
    page: "tasks",
    label: () => t("tasks.setAgain"),
    get: ({ prefs }) => String(prefs.task_again),
    set: (value) => api.tasksSetAgain(one(URGENT_AGAIN, value)),
    word: minutes,
  },
  task_quiet: turn("tasks", () => t("tasks.setQuiet"), ({ prefs }) => prefs.task_quiet, (on) => api.tasksSetQuiet(on)),
  warn_memory: turn("cleanup", () => t("cleanup.warn.memory"), ({ prefs }) => prefs.warn_memory, (on) => api.cleanupWarn("memory", on)),
  warn_disk: turn("cleanup", () => t("cleanup.warn.disk"), ({ prefs }) => prefs.warn_disk, (on) => api.cleanupWarn("disk", on)),
  warn_left: turn("cleanup", () => t("cleanup.warn.left"), ({ prefs }) => prefs.warn_left, (on) => api.cleanupWarn("left", on)),
  warn_disk_under: {
    page: "cleanup",
    label: () => t("cleanup.warn.under"),
    get: ({ prefs }) => String(prefs.warn_disk_under),
    set: (value) => api.cleanupWarnUnder(one(DISK_UNDER, value)),
    word: (value) => `${value} GB`,
  },
  music: music("shown", () => t("music.shown"), (prefs) => prefs.music),
  music_bars: music("bars", () => t("music.bars"), (prefs) => prefs.music_bars),
  // Its page's switch says the opposite: "without showing the window".
  music_window: music("window", () => t("own.musicWindow"), (prefs) => prefs.music_window),
  music_closes: music("closes", () => t("music.closes"), (prefs) => prefs.music_closes),
  obsidianbot: turn("notes", () => "ObsidianBot", ({ prefs }) => prefs.notes_bot, (on) => api.notesSetBot(on)),
  notes_in_obsidian: {
    page: "notes",
    label: () => t("notes.setOpens"),
    get: ({ prefs }) => (prefs.notes_obsidian ? "on" : "off"),
    set: (value) => api.notesSetObsidian(value === "on"),
    word: (value) => t(value === "on" ? "notes.setInObsidian" : "notes.setHere"),
  },
  obsidianbot_model: {
    page: "ai",
    label: () => t("ai.bot"),
    get: ({ prefs }) => prefs.bot_model,
    set: (value) => api.aiSetBotModel(one(["haiku", "sonnet", "opus"], value)),
    word: (value) => modelWord(value, "claude-code"),
  },
  jirabot_model: {
    page: "ai",
    label: () => t("ai.jira"),
    get: ({ prefs }) => prefs.jira_model,
    set: (value) => api.aiSetJiraModel(value),
    word: (value) => modelWord(value, "claude-code"),
  },
  ferlo_model: {
    page: "ai",
    label: () => t("ai.ferlo"),
    get: ({ prefs }) => prefs.talk_model,
    set: async (value) => api.aiSetTalkModel(talkModel(value)),
    word: (value) => (value === "none" ? t("ai.model.none") : value.startsWith(CODEX) ? modelWord(value.slice(CODEX.length), "codex") : modelWord(value, "claude-code")),
  },
  claude_model: newModel("claude-code", (prefs) => prefs.new_claude_model),
  codex_model: newModel("codex", (prefs) => prefs.new_codex_model),
  name: {
    page: "you",
    label: () => t("you.name"),
    get: ({ prefs }) => prefs.you_name,
    set: (value) => api.youSet(value, null),
    word: (value) => value || t("own.nothing"),
  },
};

async function nowOf(): Promise<Now> {
  const [prefs, github, login] = await Promise.all([
    api.islandPrefs(),
    api.githubStatus().catch(() => null),
    api.autostartStatus().catch(() => null),
  ]);
  return { prefs, noticesOff: github?.notices_off ?? [], atLogin: login?.enabled ?? false };
}

/** What goes to the model with a line: how each setting is, your agents, and what the others do now. */
export async function toldNow(around: string[]): Promise<TalkTold> {
  const now = await nowOf().catch(() => null);
  return {
    settings: now ? Object.fromEntries(Object.entries(SETTINGS).map(([key, setting]) => [key, setting.get(now)])) : {},
    guides: myGuides().map((guide) => guide.name),
    around,
  };
}

const placeOf = (page: SettingsPage): string => `${t("tabs.settings")} › ${t(`nav.${page}`)}`;

/** "Small island: on", "JiraBot: Sonnet". */
const say = (setting: Setting, value: string): string => (setting.word ? `${setting.label()}: ${setting.word(value)}` : t(value === "on" ? "own.on" : "own.off", setting.label()));

/** A setting as you asked, at once. */
export async function setOwn(key: string, value: string): Promise<Did> {
  const setting = SETTINGS[key];
  if (!setting) throw new Error(key);
  const was = setting.get(await nowOf());
  await setting.set(value);
  // Read back: a model named in words is kept by its id, and some refuse in silence.
  const now = setting.get(await nowOf());
  const place = placeOf(setting.page);
  if (now === was && say(setting, value) !== say(setting, now)) throw new Error("refused");
  if (now === was) return { mark: "✓", title: say(setting, now), sub: `${place} · ${t("own.same")}`, undo: null };
  return {
    mark: "✓",
    title: say(setting, now),
    sub: setting.word ? `${place} · ${t("own.before", setting.word(was))}` : place,
    undo: async () => {
      // Changed again since, on its page: that one stands.
      if (setting.get(await nowOf()) !== now) throw new Error("changed");
      await setting.set(was);
    },
  };
}

/** Where it was, among the ones there are now. */
const putBack = (now: string[], was: string[], one: string): string[] => (now.includes(one) ? now : [...now.slice(0, was.indexOf(one)), one, ...now.slice(was.indexOf(one))]);

/** A note into your favorites, at their end, or out of them; back, in its place. */
export async function favNote(path: string, title: string, on: boolean): Promise<Did> {
  const was = [...savedOrder("notes")];
  if (was.includes(path) === on) return { mark: on ? "★" : "☆", title, sub: t(on ? "own.favAlready" : "own.favNot"), undo: null };
  await saveOrder("notes", on ? [...was, path] : was.filter((each) => each !== path));
  return { mark: on ? "★" : "☆", title, sub: t(on ? "own.favNotes" : "own.favOut"), undo: () => saveOrder("notes", on ? savedOrder("notes").filter((each) => each !== path) : putBack([...savedOrder("notes")], was, path)) };
}

/** The same for a card or a page, in the JiraBot's. */
export async function favCard(fav: JiraFav, on: boolean): Promise<Did> {
  const was = jiraFavs().map((each) => each.url);
  const title = fav.page ? fav.title : [fav.key, fav.title].filter(Boolean).join(" ");
  if (was.includes(fav.url) === on) return { mark: on ? "★" : "☆", title, sub: t(on ? "own.favAlready" : "own.favNot"), undo: null };
  await api.jiraFav(fav, on);
  return {
    mark: on ? "★" : "☆",
    title,
    sub: t(on ? "own.favJira" : "own.favOut"),
    undo: async () => {
      // Put in or taken out again since: that one stands.
      if (jiraFavs().some((each) => each.url === fav.url) !== on) throw new Error("changed");
      await api.jiraFav(fav, !on);
      if (!on) await api.islandSetOrder("jira", putBack(jiraFavs().map((each) => each.url).filter((url) => url !== fav.url), was, fav.url));
    },
  };
}

/** "Claude Code · Opus · Violet · read only". */
export function guideSay(guide: Guide): string {
  return [agentName(guide.base), guide.model ? modelWord(guide.model, guide.base) : "", t(`ag.color.${guide.color}`), guide.read_only ? t("ag.readOnly") : ""].filter(Boolean).join(" · ");
}

/** The draft over `was`: only what the line said changes. A model it names must be in its agent's menu. */
function drafted(was: Guide, draft: GuideDraft): Guide {
  const base = draft.base ?? was.base;
  const model = draft.model !== null ? modelMust(draft.model, base) : base === was.base ? was.model : "";
  return { ...was, name: draft.name ?? was.name, base, model, color: draft.color ?? was.color, read_only: draft.read_only ?? was.read_only, instructions: draft.instructions ?? was.instructions };
}

/** An agent of yours as it is kept now; to see that nothing changed since. */
const asKept = (id: string): string => JSON.stringify(myGuides().find((guide) => guide.id === id) ?? null);
const back = (id: string, job: () => Promise<void>) => {
  const made = asKept(id);
  return async (): Promise<void> => {
    if (asKept(id) !== made) throw new Error("changed");
    await job();
  };
};

/** "Claude Code · Opus", and the instructions the line gave it: they go with each conversation. */
const guideDid = (guide: Guide, draft: GuideDraft): string => [guideSay(guide), draft.instructions ? `“${draft.instructions.slice(0, 160)}”` : ""].filter(Boolean).join(" · ");

/** An agent of yours, as the form would make it. */
export async function makeAgent(name: string, draft: GuideDraft): Promise<Did> {
  if (myGuides().some((guide) => guide.name.toLowerCase() === (draft.name ?? name).toLowerCase())) throw new Error("taken");
  // The first color none of yours has.
  const color = GUIDE_COLORS.find((each) => !myGuides().some((guide) => guide.color === each)) ?? "violet";
  const guide = drafted({ id: `g-${Date.now().toString(36)}`, name, base: "claude-code", model: "", color, instructions: "", read_only: false }, draft);
  await keepGuide(guide);
  return { mark: "✓", title: t("own.agentMade", guide.name), sub: guideDid(guide, draft), undo: back(guide.id, () => dropGuide(guide.id)), go: { agent: guide.id } };
}

export async function changeAgent(id: string, draft: GuideDraft): Promise<Did> {
  const was = myGuides().find((guide) => guide.id === id);
  if (!was) throw new Error("gone");
  // Letting one that only reads change files is yours, on its form.
  if (was.read_only && draft.read_only === false) return { mark: "🛡", title: `${was.name} · ${t("ag.readOnly")}`, sub: t("own.agentLoose"), undo: null, go: { agent: id } };
  const next = drafted(was, draft);
  await keepGuide(next);
  return { mark: "✓", title: t("own.agentChanged", next.name), sub: guideDid(next, draft), undo: back(id, () => keepGuide(was)), go: { agent: id } };
}

/** A security rule of the Base: stricter, at once; looser is yours, on its page. */
export async function protect(rule: SecKind, level: SecLevel): Promise<Did> {
  const { was, undo } = await askRule(rule, level);
  const place = `${t("card.protection")} › ${t(`sec.kind.${rule}`)}`;
  const now = t("own.ruleNow", t(`sec.level.${was}`).toLowerCase());
  if (undo) return { mark: "✓", title: `${t(`sec.kind.${rule}`)}: ${t(`sec.level.${level}`)}`, sub: `${t("card.protection")} · ${t("own.before", t(`sec.level.${was}`).toLowerCase())}`, undo, go: { rule } };
  return { mark: "🛡", title: place, sub: was === level ? `${now} · ${t("own.same")}` : now, undo: null, go: { rule } };
}

/** Conversations to delete, by whose: the ids Rust deletes them by. */
export type Past = Record<Chatty, number[]>;
export const pastCount = (past: Past): number => past.jira.length + past.obsidian.length + past.ferlo.length;

const DAY_MS = 86_400_000;
/** The bots' conversations put away, older than `days` when given; a starred one stays, and so does the one on screen. */
export async function pastBots(of: Chatty[], days: number | null): Promise<Pick<Past, "jira" | "obsidian">> {
  const old = (at: number): boolean => days === null || at < Date.now() - days * DAY_MS;
  const jira = of.includes("jira") ? (await api.jiraPast()).past.filter((one) => !one.star && old(one.at_ms)).map((one) => one.id) : [];
  const convs = new Map<number, { at: number; stays: boolean }>();
  for (const item of of.includes("obsidian") ? await api.obsbotView() : []) {
    const seen = convs.get(item.conv);
    convs.set(item.conv, { at: Math.max(seen?.at ?? 0, item.at_ms), stays: (seen?.stays ?? false) || item.star || item.state === "reading" || item.conv === botConv() });
  }
  return { jira, obsidian: [...convs].filter(([, conv]) => !conv.stays && old(conv.at)).map(([id]) => id) };
}
