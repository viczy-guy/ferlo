import type { NoteSecret } from "./notes";
import type { Attached } from "./talk";

/** The Jira bot's conversation (#309), as `ferlo_core::jira` keeps it. */
export interface JiraStep {
  did: "card" | "cards" | "comments" | "moves" | "projects" | "page" | "pages";
  /** The card's key, or the words it looked for; empty when neither. */
  what: string;
  /** `null` while it runs. */
  ok: boolean | null;
}
export interface JiraLine {
  /** An item of a list. */
  item: boolean;
  /** `url`: a page on a site of yours. */
  pieces: { text: string; strong: boolean; code: boolean; url: string | null }[];
}
export interface JiraChange {
  /** `other`: any other operation (23/12), its name in `key`, its inputs as `rows`. */
  kind: "comment" | "move" | "edit" | "create" | "other";
  /** The card, or a new one's project. */
  key: string;
  /** The site it goes to, when you have more than one. */
  site: string | null;
  /** Its name; empty when it was not read. */
  title: string;
  url: string | null;
  /** The comment, or a new card's description. */
  text: string | null;
  /** `name` empty: where the card stands. `before` `null`: not read. */
  rows: { name: string; before: string | null; after: string }[];
  /** It deletes, removes or archives: its card is red. */
  destructive: boolean;
  made: boolean | null;
}
/** A question the JiraBot took (`jira_ask`): its id, and its conversation's (its first question's id). */
export interface JiraAsked {
  id: number;
  conv: number;
}
export interface JiraItem {
  id: number;
  ask: string;
  files: Attached[];
  state: "reading" | "asking" | "changing" | "done" | "refused" | "stopped" | "failed";
  steps: JiraStep[];
  answer: JiraLine[];
  changes: JiraChange[];
  /** What it said once they were made. */
  after: JiraLine[];
  /** Its rewrites of a card's description or a page, shown beside (20/12). */
  proposals: JiraProposal[];
  /** The card or page you asked it to open beside (21/12). */
  open: string | null;
  error: string | null;
}
export const JIRA_EVENT = "ferlo://jira";
/** A conversation "+" put away (21/12), as `ferlo_core::jira::past::Past`. */
export interface JiraPast {
  /** Its first question's id. */
  id: number;
  ask: string;
  state: JiraItem["state"];
  at_ms: number;
  star: boolean;
}
/** The ones put away, the newest first; `star`, the one on screen's. */
export interface JiraPastView {
  star: boolean;
  past: JiraPast[];
}

/**
 * A credential Ferlo saw, with no AI, in a card, comment or page that passed
 * through the JiraBot or its panel (21/12): where and what kind, never the
 * value. Kept in memory; `done` once you said you changed it.
 */
export interface JiraAlert {
  /** Stable for one place and kind: the url and the kind. */
  id: string;
  title: string;
  url: string;
  /** A card's key (PROJ-4); none for a page. */
  key: string | null;
  page: boolean;
  /** Who wrote the comment it is in (`line` null); else the card's project or the page's space, "" when unknown. `alertWhere` (island/jira/alerts.ts) words it. */
  where: string;
  kind: NoteSecret["kind"];
  critical: boolean;
  /** Its line in the description or page, from 0; none in a comment. */
  line: number | null;
  done: boolean;
}
/** The alerts changed: the whole list. */
export const JIRA_ALERTS_EVENT = "ferlo://jira-alerts";
/** A card or page starred in the JiraBot, as `ferlo_core::jira::favs::Fav`: kept in the preferences. */
export interface JiraFav {
  url: string;
  /** A card's key, or a page's id. */
  key: string;
  title: string;
  page: boolean;
}

/** The JiraBot's rewrite, as `ferlo_core::jira::doc::Proposal`: its blocks as Markdown. */
export interface JiraProposal {
  kind: "card" | "page";
  site: string;
  key: string;
  title: string | null;
  texts: string[];
}
/** A card or page beside the JiraBot (20/12), as `ferlo_core::jira::doc::Doc`. */
export interface JiraDoc {
  /** "card:acme.atlassian.net:PROJ-9". */
  id: string;
  kind: "card" | "page";
  key: string;
  site: string;
  url: string;
  title: string;
  status: string | null;
  tone: "gray" | "blue" | "green" | null;
  /** A card's by Jira's name: assignee, reporter, priority, issuetype, labels; a page's: author, updated, labels. */
  fields: [string, string][];
  /** The project, or the space. */
  place: string | null;
  blocks: JiraBlock[];
  comments: { who: string; at: string; lines: JiraLine[] }[];
  /** Its text came whole and can be changed. */
  editable: boolean;
}
export interface JiraBlock {
  kind: "heading" | "paragraph" | "bullets" | "numbers" | "code" | "quote" | "panel" | "table" | "rule" | "expand" | "media" | "other";
  level: number;
  lines: JiraLine[];
  rows: string[][];
  label: string | null;
  /** In Markdown: what its field shows. */
  text: string;
  editable: boolean;
}
/** What the panel's run is doing, or did. */
export interface JiraWork {
  doc: string;
  /** It sends a change; else it reads. */
  send: boolean;
  state: JiraItem["state"];
  made: boolean | null;
  error: string | null;
}
export interface JiraDocs {
  docs: JiraDoc[];
  work: JiraWork | null;
}
export const JIRA_DOCS_EVENT = "ferlo://jira-docs";
