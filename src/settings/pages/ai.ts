/**
 * Settings → Intelligence (20/12, 21/12): which model thinks for Ferlo, the
 * ObsidianBot and the Reviewer, the one a new conversation with each agent
 * starts with, and what spends none.
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, BOT_MODELS, CHATS_DAYS, type RequestAgent, TALK_MODELS, type TalkModel } from "../../shared/ipc";
import { momentMascot } from "../../shared/mascot-moments";
import { errorLine, group, pageTitle, row, section, sectionFoot, setText } from "../../shared/ui/kit";
import { apply, S } from "../state";

let draw: () => void = () => undefined;

/** As `cortex_core::talk::DEFAULT_TALK_MODEL` and `notes::bot::DEFAULT_BOT_MODEL`. */
const TALK_DEFAULT = "haiku";
const BOT_DEFAULT = "sonnet";
const GUIDES: readonly RequestAgent[] = ["claude-code", "codex"];
/** The option for "the last one picked in the box": a model id is never empty-bracketed. */
const LAST = "[last]";

/** The faces the island has, given by it (`src/island/settings`). */
interface Faces {
  bot: () => Node;
  jira: () => Node;
  reviewer: () => Node;
  agent: (agent: RequestAgent) => Node;
}
let faces: Faces | null = null;
export const setAiFaces = (given: Faces): void => {
  faces = given;
};

function withFace(root: HTMLElement, face: Node | null | undefined): HTMLElement {
  if (!face) return root;
  const tile = el("span", "row-icon ai-face");
  tile.append(face);
  root.prepend(tile);
  return root;
}

/** A model to pick, under its agent's name. */
function picker(label: string): HTMLSelectElement {
  const node = el("select", "ai-pick");
  node.setAttribute("aria-label", label);
  return node;
}

function option(value: string, text: string): HTMLOptionElement {
  const node = el("option", undefined, text);
  node.value = value;
  return node;
}

/** A Codex model for Ferlo (23/12), as `cortex_core::talk::CODEX_MODEL` keeps it. */
const isCodex = (value: string): value is `codex:${string}` => value.startsWith("codex:");

/** "Haiku · padrão": the one used until another is picked. */
const named = (name: string, isDefault: boolean): string => (isDefault ? `${name} · ${t("ask.modelDefault")}` : name);

export function aiPart(page: HTMLElement): void {
  const loadError = errorLine();
  const error = errorLine();
  const talk = picker(t("ai.ferlo"));
  talk.addEventListener("change", () => {
    const value = talk.value;
    const model: TalkModel | undefined = TALK_MODELS.find((m) => m === value) ?? (isCodex(value) ? value : undefined);
    if (model) void apply(() => api.aiSetTalkModel(model), error, draw);
  });
  const bot = picker(t("ai.bot"));
  const botGroup = el("optgroup");
  botGroup.label = t("ai.claude");
  botGroup.append(...BOT_MODELS.map((m) => option(m, named(t(`ai.model.${m}`), m === BOT_DEFAULT))));
  bot.append(botGroup);
  bot.addEventListener("change", () => {
    const model = BOT_MODELS.find((m) => m === bot.value);
    if (model) void apply(() => api.aiSetBotModel(model), error, draw);
  });
  const jira = picker(t("ai.jira"));
  jira.addEventListener("change", () => void apply(() => api.aiSetJiraModel(jira.value), error, draw));
  const guides = GUIDES.map((agent) => {
    const pick = picker(t(agent === "claude-code" ? "ai.guide.claude" : "ai.guide.codex"));
    pick.addEventListener("change", () => {
      void apply(() => api.aiSetGuideModel(agent, pick.value === LAST ? null : pick.value), error, draw);
    });
    return { agent, pick };
  });

  const reviewerName = el("span", undefined, t("ai.reviewer"));
  const reviewerRow = row(t("ai.reviewer"), t("ai.reviewerNote"), el("span", "row-desc", t("ai.reviewerModel")));
  reviewerRow.title.replaceChildren(reviewerName, " ", el("span", "set-tag", t("ask.reviewer.experimental")));
  const who = section(t("card.ai"));
  who.append(
    group(
      withFace(row(t("ai.ferlo"), t("ai.ferloNote"), talk).root, faces ? momentMascot("pill") : null),
      withFace(row(t("ai.bot"), t("ai.botNote"), bot).root, faces?.bot()),
      withFace(row(t("ai.jira"), t("ai.jiraNote"), jira).root, faces?.jira()),
      withFace(reviewerRow.root, faces?.reviewer()),
      ...guides.map(({ agent, pick }) => withFace(row(t(agent === "claude-code" ? "ai.guide.claude" : "ai.guide.codex"), t("ai.guideNote"), pick).root, faces?.agent(agent))),
      error,
    ),
    sectionFoot(t("ai.free")),
  );
  // The conversations kept on this computer (23/12).
  const stay = picker(t("ai.chatsDays"));
  stay.append(...CHATS_DAYS.map((days) => option(String(days), days === 0 ? t("ai.chatsNever") : named(t("ai.chatsDaysN", days), days === 30))));
  stay.addEventListener("change", () => void apply(() => api.chatsSetDays(Number(stay.value)), chatsError, draw));
  const clear = button("btn-neutral", t("ai.chatsAsk"), () => {
    if (!sure) {
      sure = true;
      clear.textContent = t("ai.chatsSure");
      return;
    }
    sure = false;
    void apply(() => api.chatsClear(), chatsError).then((done) => {
      clear.textContent = t(done ? "ai.chatsDone" : "ai.chatsAsk");
    });
  });
  // Away from it, it asks again.
  clear.addEventListener("blur", () => {
    sure = false;
    clear.textContent = t("ai.chatsAsk");
  });
  let sure = false;
  const chatsError = errorLine();
  const chats = section(t("ai.chats"));
  chats.append(group(row(t("ai.chatsDays"), t("ai.chatsNote"), stay).root, row(t("ai.chatsAll"), t("ai.chatsAllNote"), clear).root, chatsError));
  page.append(pageTitle(t("nav.ai"), t("page.ai")), loadError, who, chats);

  draw = () => {
    const prefs = S.island;
    setText(loadError, prefs ? "" : S.islandError ?? "");
    who.hidden = chats.hidden = !prefs;
    if (!prefs) return;
    // Claude's, then the Codex ones you have (23/12); one Codex no longer lists stays, as its id.
    const claude = el("optgroup");
    claude.label = t("ai.claude");
    claude.append(...TALK_MODELS.filter((m) => m !== "none").map((m) => option(m, named(t(`ai.model.${m}`), m === TALK_DEFAULT))));
    const chosen = prefs.talk_model;
    const codexModels = (S.requests?.agents.find((a) => a.id === "codex")?.models ?? []).filter((m) => m.id !== "");
    const codex = el("optgroup");
    codex.label = t("ai.guide.codex");
    codex.append(...codexModels.map((m) => option(`codex:${m.id}`, m.name || m.id)));
    if (isCodex(chosen) && !codexModels.some((m) => `codex:${m.id}` === chosen)) codex.append(option(chosen, chosen.slice("codex:".length)));
    talk.replaceChildren(claude, ...(codex.childElementCount > 0 ? [codex] : []), option("none", t("ai.noAi")));
    talk.value = chosen;
    bot.value = prefs.bot_model;
    // Claude Code's own menu, as the JiraBot's; the three names until it comes, or for one of them kept so.
    const menu = (S.requests?.agents.find((a) => a.id === "claude-code")?.models ?? []).filter((m) => m.id !== "");
    const picked = menu.find((m) => m.id === prefs.jira_model) ?? menu.find((m) => m.id.includes(prefs.jira_model));
    const claudes = menu.length > 0 ? menu.map((m) => option(m.id, m.name || m.id)) : BOT_MODELS.map((m) => option(m, t(`ai.model.${m}`)));
    const jiraNow = picked?.id ?? prefs.jira_model;
    if (!claudes.some((one) => one.value === jiraNow)) claudes.push(option(jiraNow, jiraNow));
    jira.replaceChildren(...claudes);
    jira.value = jiraNow;
    stay.value = String(prefs.chats_days);
    for (const { agent, pick } of guides) {
      const chosen = agent === "claude-code" ? prefs.new_claude_model : prefs.new_codex_model;
      // The agent's own menu, its default first; the default alone until it comes.
      const models = S.requests?.agents.find((a) => a.id === agent)?.models ?? [];
      const listed = models.length > 0 ? models : [{ id: "", name: "" }];
      const options = [option(LAST, t("ai.guideLast")), ...listed.map((m) => option(m.id, m.id ? m.name || m.id : t("ask.modelDefaultLong")))];
      // One the menu no longer lists stays, as its name.
      if (chosen !== null && !listed.some((m) => m.id === chosen)) options.push(option(chosen, chosen));
      pick.replaceChildren(...options);
      pick.value = chosen ?? LAST;
    }
  };
  draw();
}

export const drawAi = (): void => draw();
