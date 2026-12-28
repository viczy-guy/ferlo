// Who comes out of the island to say what came (19/12). Run by `npm run check`;
// Node strips the types of the file it imports.
import assert from "node:assert/strict";

import { mascotBack, sameTeller, teller } from "../src/island/out/who.ts";
import { stepSaid } from "../src/island/out/step.ts";
import { IDLE_SAY_MS, idleHush, idleSay } from "../src/island/mascot/idle.ts";
import { fromAlerts, fromNotes, MAX_SEEN, sift } from "../src/island/out/creds.ts";

const chat = (agent, id) => ({ session: { key: { agent, session_id: id } } });
const github = { key: "github:review" };

// A conversation alone tells its own; anything else, the mascot.
assert.deepEqual(teller([chat("claude-code", "a1")]), { kind: "chat", key: "claude-code/a1" });
assert.deepEqual(teller([github]), { kind: "mascot" });
assert.deepEqual(teller([chat("claude-code", "a1"), chat("codex", "b2")]), { kind: "mascot" }, "several: the mascot");
assert.deepEqual(teller([chat("claude-code", "a1"), github]), { kind: "mascot" });
assert.deepEqual(teller([]), { kind: "mascot" });

// Drawn again, the same one does not come out again; another one does.
const a = teller([chat("claude-code", "a1")]);
assert.ok(sameTeller(a, teller([chat("claude-code", "a1")])));
assert.ok(!sameTeller(a, teller([chat("claude-code", "a2")])));
assert.ok(!sameTeller(a, { kind: "mascot" }));
assert.ok(sameTeller({ kind: "mascot" }, { kind: "mascot" }));
assert.ok(sameTeller(null, null));
assert.ok(!sameTeller(null, a), "nobody out, then one: it comes out");

// The mascot goes back once it is no longer out: not when a critter was out, not while it stays out.
assert.ok(mascotBack({ kind: "mascot" }, null));
assert.ok(mascotBack({ kind: "mascot" }, a), "a critter takes its turn: the mascot is back in");
assert.ok(!mascotBack({ kind: "mascot" }, { kind: "mascot" }));
assert.ok(!mascotBack(a, null));
assert.ok(!mascotBack(null, null));

// The mascot's own lines (20/12): minutes apart, never the same twice in a row.
const quiet = () => ["a", "b"];
assert.equal(idleSay(true, Date.now(), quiet), null);
const at = Date.now() + 16 * 60_000;
const first = idleSay(true, at, quiet);
assert.ok(first);
assert.equal(idleSay(false, at + 1000, quiet), first);
assert.equal(idleSay(true, at + IDLE_SAY_MS + 1, quiet), null);
idleHush(at);
const second = idleSay(true, at + 16 * 60_000, quiet);
assert.ok(second && second !== first);
// A bot found a credential (21/12): only what was not seen comes out, and several at once are one balloon.
const note = (path, kind, critical) => ({ path, title: path.replace(".md", ""), credential: kind ? { kind, critical, line: 3 } : null });
const vault = fromNotes([note("Cognito.md", "aws", true), note("Plain.md", null, false), note("Wiki.md", "bearer", false)]);
assert.deepEqual(vault.map((f) => [f.key, f.where, f.place]), [["Cognito.md\naws", "Cognito", "note"], ["Wiki.md\nbearer", "Wiki", "note"]]);
assert.ok(vault.every((f) => !JSON.stringify(f).includes("line")), "where and what kind, never more");
const firstLook = sift(vault, null);
assert.equal(firstLook.fresh.length, 1, "the first look floods nothing");
assert.equal(firstLook.fresh[0].count, 2);
assert.equal(firstLook.fresh[0].critical, true, "critical when one is");
assert.deepEqual(sift(vault, firstLook.seen).fresh, [], "seen: nothing comes out again");
const later = sift([...vault, ...fromNotes([note("Db.md", "url_password", true)])], firstLook.seen);
assert.deepEqual(later.fresh.map((f) => [f.where, f.count]), [["Db", undefined]], "one new: that one, by itself");
assert.equal(sift(fromNotes([note("Cognito.md", "github", true)]), later.seen).fresh.length, 1, "another kind in the same note is new");
assert.ok(sift(vault, Array.from({ length: MAX_SEEN + 5 }, (_, i) => `k${i}`)).seen.length <= MAX_SEEN);
const alerts = fromAlerts([
  { id: "a1", title: "Deploy", url: "u", key: null, page: true, where: "Espaço DevOps", kind: "github", critical: true, line: 2, done: false },
  { id: "a2", title: "Fix", url: "u2", key: "PROJ-4", page: false, where: "", kind: "aws", critical: true, line: null, done: true },
]);
assert.deepEqual(alerts.map((f) => [f.key, f.where, f.place]), [["a1", "Deploy", "page"]], "one you said you changed does not come out");
// A failed conversation's step over the desktop: never a command's arguments.
assert.equal(stepSaid("$ npm test"), "npm test");
assert.equal(stepSaid("$ npm run build && npm test"), "npm run build");
assert.equal(stepSaid("$ curl -H 'Authorization: Bearer abc' https://x"), "curl");
assert.equal(stepSaid("$ mysql -u root -psecret"), "mysql");
assert.equal(stepSaid("$ TOKEN=abc npm test"), "");
assert.equal(stepSaid("$ echo secret | docker login --password-stdin"), "echo");
assert.equal(stepSaid("$ dotnet run secret"), "dotnet run");
assert.equal(stepSaid("$ docker login -u ana -p secret"), "docker login");
assert.equal(stepSaid("Edit login.ts"), "Edit login.ts");

console.log("out: ok");
