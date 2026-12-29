import { t } from "../shared/i18n";
import { openPage } from "./agents/agents";
import { shownAccounts } from "./github/github";
import { agentName } from "./notch";
import type { BoxActions } from "./notices/boxes";
import type { CatalogActions } from "./catalog/catalog";
import { spotRule } from "./security/security";
import type { JiraActions } from "./jira/jira";
import { settingsAt } from "./settings/settings";
import { openTask, type TaskActions } from "./tasks/tasks";
import type { TalkActions } from "./talk/talk";
import { type NoteActions, openBotChat, openNote } from "./notes/notes";
import { isle, floatsNow, onTest } from "./state";
import { render } from "./draw";
import { pick, goToJira, followLink, foldNow, openOn, goToCleanup, openPull, openPulls, openFerlo, actOn, openLink } from "./go";
import { toast, light, isLit, nextLine } from "./toast";
import { pullByUrl, ownPull, replierOf } from "./github/now";
import { linksNow } from "./tasks/strip";
import { suggest, toAgent } from "./talk/ferlo";

/** From the catalog to where one is used or connected; "‹ Catálogo" goes back. */
export const catalogActions: CatalogActions = {
  redraw: render,
  suggest,
  settings: (page) => {
    void settingsAt(page);
    isle.cameFrom = "catalog";
    render();
  },
  go: (section) => {
    pick(section);
    isle.cameFrom = "catalog";
    render();
  },
};

export const jiraActions: JiraActions = { redraw: render, go: goToJira, toast };

export const noteActions: NoteActions = { redraw: render, toast, settings: () => void settingsAt("notes") };

// ---------------------------------------------------------------------------
// Tasks (#307)

export const taskActions: TaskActions = {
  redraw: render,
  toast,
  light: (id) => light(`task ${id}`),
  lit: (id) => isLit(`task ${id}`),
  follow: followLink,
  links: linksNow,
  onward: nextLine,
};

/** The agents told to the model with a line, as `ferlo_core::talk::MAX_AROUND`. */
const AROUND = 16;
/** What the line under the pointer does besides asking an agent (20/12). */
export const talkActions: TalkActions = {
  redraw: () => render(),
  say: (text) => {
    if (!floatsNow()) return false;
    isle.sayNext = text;
    foldNow();
    render();
    return true;
  },
  openTask: (id) => {
    openTask(id, taskActions);
    openOn("tasks");
  },
  toAgent: (prompt, agent, files, typed) => toAgent(prompt, agent, undefined, files, typed),
  jira: jiraActions,
  openBot: (conv) => {
    openBotChat(conv);
    openOn("notes");
  },
  organize: (text) => {
    openOn("notes");
    window.dispatchEvent(new CustomEvent("ferlo:bot-ask", { detail: text }));
  },
  openNote: (path) => {
    openOn("notes");
    void openNote(path);
  },
  clean: () => goToCleanup("disk"),
  toast,
  pr: (number, approve) => {
    const pull = number === null ? undefined : (isle.github?.enabled ? shownAccounts(isle.github.accounts) : []).flatMap(({ summary }) => [...summary.review_requests, ...summary.mine]).find((p) => p.number === number);
    if (pull) openPull(pull.url);
    else openPulls();
    if (approve) toast(t(pull ? "talk.approvePr" : "talk.approvePrs"));
  },
  open: (page) => (page === "ferlo" ? openFerlo() : openOn(page)),
  onTest,
  pulls: () => (isle.github?.enabled ? shownAccounts(isle.github.accounts) : []).flatMap(({ summary }) => [...summary.mine, ...summary.review_requests]),
  openPull: (url) => openPull(url),
  openSettings: (page) => void settingsAt(page),
  openAgent: (id) => {
    openPage(`guide ${id}`);
    openOn("agents");
  },
  openRule: (rule) => {
    openPage("security");
    spotRule(rule);
    openOn("agents");
  },
  around: () => isle.snapshot.sessions.slice(0, AROUND).map((s) => {
    const mins = Math.max(0, Math.round((Date.now() - s.last_event_ms) / 60_000));
    const folder = s.cwd?.split(/[\\/]/).filter(Boolean).at(-1) ?? "";
    return [agentName(s.key.agent), folder, s.state, `${mins} min ago`].filter(Boolean).join(" | ");
  }),
  pull: (number) => {
    for (const { login, summary } of isle.github?.enabled ? shownAccounts(isle.github.accounts) : []) {
      const pull = summary.mine.find((p) => p.number === number) ?? summary.review_requests.find((p) => p.number === number);
      if (pull) return { pull, login, mine: summary.mine.includes(pull) };
    }
    return null;
  },
};

/** What a notice's box and a pull request's row may do. */
export const boxActions: BoxActions = { act: actOn, pull: pullByUrl, mine: ownPull, replier: replierOf, open: openLink };
