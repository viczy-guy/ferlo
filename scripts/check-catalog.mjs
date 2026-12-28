// The catalog (27/12): what it says is connected, from what Ferlo knows, and
// what its filter keeps. Run by `npm run check`; Node strips the types of the
// file it imports.
import assert from "node:assert/strict";

import { CONNS, GROUPS, isNew, passes, standing } from "../src/island/catalog/list.ts";

const all = { claude: true, codex: true, hooks: "on", github: "ok", accounts: 1, atlassian: true, vault: "ok", spotify: { installed: true, shown: true, access: "allowed" } };
const state = (id, more = {}) => standing(id, { ...all, ...more }).state;
const why = (id, more) => standing(id, { ...all, ...more }).why;

// Everything here: the ones that exist are connected, the others are coming.
const soon = ["sheets", "flows", "caipe", "backstage", "grafana", "docker", "kubernetes", "mcp"];
for (const { id } of CONNS) assert.equal(state(id), soon.includes(id) ? "soon" : "on", id);
assert.ok(CONNS.every((conn) => GROUPS.includes(conn.group)), "each one shows in a group");
assert.equal(new Set(CONNS.map((conn) => conn.id)).size, CONNS.length);

// Not told yet is never "not connected".
assert.deepEqual([state("claude", { claude: null }), state("codex", { codex: null }), state("claude", { hooks: null }), state("github", { github: null }), state("github", { github: "checking" }), state("atlantis", { github: null }), state("jira", { atlassian: null })], Array(7).fill("ask"));

assert.deepEqual([state("claude", { claude: false }), state("claude", { hooks: "off" }), state("claude", { hooks: "old" })], ["off", "look", "look"]);
assert.deepEqual([state("github", { github: "off" }), state("github", { github: "no_gh" }), state("github", { github: "error" }), state("github", { accounts: 0 })], ["off", "off", "look", "look"]);
// Atlantis lives in GitHub's comments.
assert.deepEqual([state("atlantis", { github: "error" }), why("atlantis", { github: "error" })], ["look", "githubFailed"]);
assert.deepEqual([state("atlantis", { github: "off" }), why("atlantis", { github: "signed_out" })], ["off", "needsGithub"]);
// The JiraBot goes through Claude Code: without it, that is what is missing.
assert.deepEqual([state("jira", { atlassian: false }), why("jira", { claude: false, atlassian: null })], ["off", "needsClaude"]);
assert.deepEqual(["none", "reading", "lost"].map((vault) => state("obsidian", { vault })), ["off", "ask", "look"], "a folder that cannot be read is not connected");
const music = (more) => ({ spotify: { ...all.spotify, ...more } });
assert.deepEqual([why("spotify", music({ installed: false })), why("spotify", music({ shown: false })), why("spotify", music({ access: "denied" }))], ["noSpotify", "musicHidden", "musicDenied"]);
// The system is asked from Music: Settings has no button for it.
assert.equal(standing("spotify", { ...all, ...music({ access: "ask" }) }).fix, "section");

// "Connected" keeps what has something to fix: it is yours all the same.
assert.deepEqual(["on", "look", "off", "ask", "soon"].filter((s) => passes("on", s)), ["on", "look"]);
const states = ["on", "look", "off", "ask", "try", "soon"];
assert.deepEqual(states.filter(isNew), ["try", "soon"]);
assert.deepEqual([states.filter((s) => passes("try", s)), states.filter((s) => passes("soon", s))], [["try"], ["soon"]]);
