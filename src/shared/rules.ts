import { t } from "./i18n";
import type { AlwaysRule } from "./ipc";

const AGENTS: Record<string, string> = { "claude-code": "Claude Code", codex: "Codex" };

/** Exactly what an Always rule allows from now on, in words. */
export function alwaysScope(rule: AlwaysRule): string {
  const what = rule.tool_name === "Bash" ? t("rules.every", rule.pattern) : t("rules.exact", rule.tool_name, rule.pattern);
  return rule.agent && rule.folder ? `${what} · ${t("rules.where", AGENTS[rule.agent] ?? rule.agent, rule.folder)}` : `${what} · ${t("rules.anywhere")}`;
}
