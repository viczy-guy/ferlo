import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type Guide, type RequestAgent, type RequestsView } from "../../shared/ipc";
import { settingsAt } from "../settings/settings";
import { asItCame, seed, state } from "./ask";
import { chosenModel, effortFor, effortName, type Menu, modeAbout, modelChip, modelMenu, modelName, modeMenu, option, ownChip, ultracodeOn } from "./menus";

/** The reviewer on: its name, that it only reads, what it looks at; and what it misses to run. "Adjust…" opens its settings. */
export function reviewerBadge(view: RequestsView): HTMLElement {
  const reviewer = view.reviewer;
  const runs = view.agents.some((a) => a.id === "claude-code" && a.path !== null);
  const badge = el("div", runs ? "ask-reviewer" : "ask-reviewer ask-reviewer--warn");
  badge.style.setProperty("--reviewer", reviewer.color);
  badge.append(el("b", undefined, reviewer.name), el("span", "ask-chip", t("ask.reviewer.experimental")));
  if (runs) {
    const looks = reviewer.looks.map((look) => t(`reviewer.look.${look}`).toLowerCase()).join(", ");
    badge.append(el("span", undefined, t("ask.reviewer.reads")), el("span", undefined, t(asItCame(reviewer) ? "ask.reviewer.looksDefault" : "ask.reviewer.looks", looks)));
  } else {
    badge.append(el("span", "ask-reviewer-missing", t("ask.reviewer.noClaude")));
  }
  badge.append(button("ask-reviewer-adjust", t("ask.reviewer.adjust"), () => void settingsAt("reviewer")));
  return badge;
}

/** The model, the mode and the reviewer's switch: under a reply (#263). */
function agentOptions(view: RequestsView | null, agent: RequestAgent, open: string | null, toggle: (menu: Menu) => void): HTMLElement[] {
  const chosen = chosenModel(view, agent);
  const effort = effortFor(chosen, agent);
  const label = [modelName(chosen, false), ...(effort ? [effortName(effort)] : []), ...(ultracodeOn(view, agent) ? [t("ask.ultracode")] : [])];
  const mode = state.modes[agent];
  const pick = option("mode", t("ask.mode.title"), t(`ask.mode.${mode}`), open, toggle);
  pick.title = modeAbout(agent, mode);
  const out: HTMLElement[] = [option("model", t("ask.model.title"), label.join(" · "), open, toggle), pick];
  // Ferlo remembers the reviewer's last choice.
  if (view && agent === "claude-code") {
    const reviewer = view.reviewer;
    const switched = button(`ask-pick ask-reviewer-pick${reviewer.on ? " on" : ""}`, t(reviewer.on ? "ask.reviewer.on" : "ask.reviewer.off", reviewer.name), () => {
      void api.requestsReviewerOn(!reviewer.on).catch(() => { /* Unchanged: the switch shows it. */ });
    });
    switched.style.setProperty("--reviewer", reviewer.color);
    switched.setAttribute("aria-pressed", String(reviewer.on));
    switched.title = `${t("ask.reviewer.reads")} ${t("ask.reviewer.looks", reviewer.looks.map((look) => t(`reviewer.look.${look}`).toLowerCase()).join(", "))}`;
    out.push(switched);
  }
  return out;
}

/**
 * Under a conversation's history, its reply (#263): the folder is the
 * conversation's (another one is a new conversation); the model, the mode and
 * the reviewer are the box's, remembered for both. `open`: the reply's menu.
 */
export function replyOptions(view: RequestsView | null, agent: RequestAgent, folder: string, open: Menu | null, setOpen: (menu: Menu | null, picked?: true) => void, guide?: Guide): { picks: HTMLElement[]; menus: HTMLElement[] } {
  // Opened from a notice, before the box was ever drawn: the last choices still come first.
  seed(view, []);
  const [, mode, ...rest] = agentOptions(view, agent, open, (menu) => setOpen(open === menu ? null : menu));
  // Its value says it (25/12): "Ask first", "Edit alone".
  mode?.firstChild?.remove();
  mode?.setAttribute("aria-label", `${t("ask.mode.title")}: ${mode.textContent ?? ""}`);
  const picks = [guide?.read_only ? ownChip(t("ag.readOnly")) : mode!, modelChip(view, agent, open, setOpen, guide), ...rest];
  picks[0]!.title += ` · ${folder} · ${t("convs.replyFolder")}`;
  const menus: HTMLElement[] = [];
  if (open === "model") menus.push(modelMenu(view, agent, () => setOpen(null, true)));
  if (open === "mode") menus.push(modeMenu(view, agent, () => setOpen(null, true)));
  return { picks, menus };
}
