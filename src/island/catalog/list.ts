/**
 * The catalog's list: what Ferlo can use, in its groups, and whether each is
 * connected, from what the rest of Ferlo already knows. Nothing is asked of
 * anyone here. Types only imported: `scripts/check-catalog.mjs` runs it in Node.
 */

import type { GithubStatus, MusicView, SettingsPage } from "../../shared/ipc";

export type ConnId = "sheets" | "flows" | "claude" | "codex" | "caipe" | "github" | "atlantis" | "jira" | "obsidian" | "backstage" | "grafana" | "docker" | "kubernetes" | "mcp" | "spotify";
export type Group = "agents" | "code" | "work" | "platform" | "place" | "other";
/** What it is good for: a small label on its card. */
export type Gives = "agent" | "tools" | "notices" | "knowledge" | "place";
/** Connected; connected, with something for you to fix; not; not known until it is used; to try before it is finished; not built yet. */
export type ConnState = "on" | "look" | "off" | "ask" | "try" | "soon";
/** Why it is not simply connected, a text each (`catalog.why.…`). */
export type Why = "hooks" | "hooksOld" | "noCli" | "noGh" | "signedOut" | "githubFailed" | "noAccount" | "needsGithub" | "needsClaude" | "atlassian" | "askJira" | "noVault" | "vaultLost" | "noSpotify" | "musicHidden" | "musicAsk" | "musicDenied";

export interface Conn {
  id: ConnId;
  group: Group;
  gives: readonly Gives[];
}

/** In the order they show. */
export const CONNS: readonly Conn[] = [
  { id: "sheets", group: "agents", gives: ["agent"] },
  { id: "flows", group: "agents", gives: ["agent"] },
  { id: "claude", group: "agents", gives: ["agent"] },
  { id: "codex", group: "agents", gives: ["agent"] },
  { id: "caipe", group: "agents", gives: ["agent", "knowledge"] },
  { id: "github", group: "code", gives: ["tools", "notices"] },
  { id: "atlantis", group: "code", gives: ["tools", "notices"] },
  { id: "jira", group: "work", gives: ["tools", "knowledge"] },
  { id: "obsidian", group: "work", gives: ["knowledge"] },
  { id: "backstage", group: "platform", gives: ["knowledge", "tools"] },
  { id: "grafana", group: "platform", gives: ["tools"] },
  { id: "docker", group: "place", gives: ["place"] },
  { id: "kubernetes", group: "place", gives: ["place"] },
  { id: "mcp", group: "other", gives: ["tools"] },
  { id: "spotify", group: "other", gives: ["notices"] },
];
export const GROUPS: readonly Group[] = ["agents", "code", "work", "platform", "place", "other"];

/** What Ferlo knows now; `null`: not told yet. */
export interface Facts {
  /** Whether each agent's program was found on this computer. */
  claude: boolean | null;
  codex: boolean | null;
  hooks: "on" | "old" | "off" | null;
  github: GithubStatus["state"] | null;
  /** GitHub accounts shown. */
  accounts: number;
  /** What the last question to the JiraBot that ended said of the Atlassian connector: only one tells. */
  atlassian: boolean | null;
  /** The folder of notes: none picked, being read, not readable now, read. */
  vault: "none" | "reading" | "lost" | "ok";
  spotify: { installed: boolean; shown: boolean; access: MusicView["access"] };
}

export interface Standing {
  state: ConnState;
  why?: Why;
  /** Where it is connected or fixed: a page of Settings, or its own section. */
  fix?: SettingsPage | "section";
}

export function standing(id: ConnId, facts: Facts): Standing {
  switch (id) {
    case "claude":
      if (facts.claude === false) return { state: "off", why: "noCli", fix: "agents" };
      if (facts.claude === null || facts.hooks === null) return { state: "ask" };
      if (facts.hooks === "off") return { state: "look", why: "hooks", fix: "agents" };
      return facts.hooks === "old" ? { state: "look", why: "hooksOld", fix: "agents" } : { state: "on", fix: "agents" };
    case "codex":
      if (facts.codex === null) return { state: "ask" };
      return facts.codex ? { state: "on", fix: "agents" } : { state: "off", why: "noCli", fix: "agents" };
    case "github":
      switch (facts.github) {
        case "ok": return facts.accounts > 0 ? { state: "on", fix: "github" } : { state: "look", why: "noAccount", fix: "github" };
        case "no_gh": return { state: "off", why: "noGh", fix: "github" };
        case "signed_out": return { state: "off", why: "signedOut", fix: "github" };
        case "error": return { state: "look", why: "githubFailed", fix: "github" };
        case "off": return { state: "off", fix: "github" };
        default: return { state: "ask", fix: "github" };
      }
    case "atlantis": {
      // Its plans come in GitHub's comments: it has nothing of its own to connect.
      const github = standing("github", facts);
      if (github.state === "off") return { state: "off", why: "needsGithub", fix: "github" };
      return github.state === "look" ? github : { state: github.state };
    }
    case "jira":
      if (facts.claude === false) return { state: "off", why: "needsClaude", fix: "agents" };
      if (facts.atlassian === null) return { state: "ask", why: "askJira" };
      return facts.atlassian ? { state: "on" } : { state: "off", why: "atlassian" };
    case "obsidian":
      switch (facts.vault) {
        case "ok": return { state: "on", fix: "notes" };
        case "lost": return { state: "look", why: "vaultLost", fix: "notes" };
        case "none": return { state: "off", why: "noVault", fix: "notes" };
        default: return { state: "ask", fix: "notes" };
      }
    case "spotify": {
      const { installed, shown, access } = facts.spotify;
      if (!installed) return { state: "off", why: "noSpotify" };
      if (!shown) return { state: "off", why: "musicHidden", fix: "music" };
      if (access === "allowed") return { state: "on", fix: "music" };
      // The system is asked from Music itself, not from its page in Settings.
      return { state: "look", why: access === "denied" ? "musicDenied" : "musicAsk", fix: "section" };
    }
    default:
      return { state: "soon" };
  }
}

/** Not finished: to try, or still coming. */
export const isNew = (state: ConnState): boolean => state === "soon" || state === "try";

export type Show = "all" | "on" | "try" | "soon";
/** Whether one shows under what is picked. "Connected" keeps the ones with something to fix: they are yours. */
export const passes = (show: Show, state: ConnState): boolean => show === "all" || (show === "on" ? state === "on" || state === "look" : state === show);
