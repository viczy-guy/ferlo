// The open island's sidebar: how wide its line and its keys leave it. Run by
// `npm run check`; Node strips the types of the file it imports.
import assert from "node:assert/strict";

import { critterState, guideKind, guideState, MAPS } from "../src/island/critter/shape.ts";
import { inOrder, moved } from "../src/island/side/order.ts";
import { SIDE_MAX, SIDE_MIN, SIDE_NORMAL, sideKey, sideWidth } from "../src/island/side/width.ts";

assert.equal(sideWidth(200.4, SIDE_NORMAL), 200);
assert.equal(sideWidth(900, SIDE_NORMAL), SIDE_MAX);
// Too narrow for the names: only the icons, and back only past a wider line, so it never flickers.
assert.equal(sideWidth(110, SIDE_NORMAL), 110);
assert.equal(sideWidth(109, SIDE_NORMAL), SIDE_MIN);
assert.equal(sideWidth(114, SIDE_MIN), SIDE_MIN);
assert.equal(sideWidth(118, SIDE_MIN), 118);

assert.equal(sideKey("ArrowRight", SIDE_NORMAL), SIDE_NORMAL + 12);
assert.equal(sideKey("ArrowLeft", SIDE_NORMAL), SIDE_NORMAL - 12);
assert.equal(sideKey("ArrowLeft", 115), SIDE_MIN);
assert.equal(sideKey("ArrowRight", SIDE_MIN), 118);
assert.equal(sideKey("Home", 200), SIDE_MIN);
assert.equal(sideKey("End", 200), SIDE_MAX);
assert.equal(sideKey("a", 200), null);

// The agents' critters (19/12): what each conversation shows, and maps that fit the 11 × 8 grid.
const session = (state, current = null) => ({ state, current });
assert.equal(critterState(session("waiting_approval")), "wait");
assert.equal(critterState(session("waiting_input")), "wait");
assert.equal(critterState(session("finished")), "done");
assert.equal(critterState(session("error")), "fail");
assert.equal(critterState(session("thinking")), "read");
assert.equal(critterState(session("working", "Edit src/app.ts")), "edit");
assert.equal(critterState(session("working", "Read src/queue.rs")), "read");
assert.equal(critterState(session("working", "Bash npm test")), "run");
assert.equal(critterState(session("working")), "run");
assert.equal(critterState(session("idle")), "idle");
// Done or failed only until it was read (P:1540); then it rests.
assert.equal(critterState(session("finished"), true), "idle");
assert.equal(critterState(session("error"), true), "idle");
assert.equal(critterState(session("waiting_input"), true), "wait");
// A guide's face: the most urgent of its conversations.
assert.equal(guideState(["idle", "done", "run", "wait"]), "wait");
assert.equal(guideState(["done", "edit", "read"]), "edit");
assert.equal(guideState(["idle", "done", "old"]), "done");
assert.equal(guideState(["old"]), "idle");
assert.equal(guideState([]), "idle");
assert.equal(guideKind("claude-code"), "block");
assert.equal(guideKind("codex"), "visor");
assert.equal(guideKind("my-tool"), "block");
for (const [name, map] of Object.entries(MAPS)) {
  assert.equal(map.m.length, 8, name);
  for (const row of map.m) assert.equal(row.length, 11, `${name}: ${row}`);
  assert.ok(map.m.some((row) => row.includes("E")), `${name} has eyes`);
  for (const x of map.legs) assert.ok(x > 0 && x < 10, `${name} leg ${x}`);
}

console.log("side: ok");

// The orders you dragged (20/12): yours first; one you never placed goes after the one before it in the factory's.
const factory = ["notices", "g:work", "tasks", "agents", "prs", "g:tools", "terminal"];
assert.deepEqual(inOrder(factory, []), factory);
assert.deepEqual(inOrder(factory, ["agents", "notices", "g:work", "tasks", "prs", "g:tools", "terminal"]), ["agents", "notices", "g:work", "tasks", "prs", "g:tools", "terminal"]);
// Notes came after the order was saved: right after Tasks, as in the factory's.
assert.deepEqual(inOrder([...factory.slice(0, 3), "notes", ...factory.slice(3)], ["tasks", "notices", "g:work", "agents", "prs", "g:tools", "terminal"]), ["tasks", "notes", "notices", "g:work", "agents", "prs", "g:tools", "terminal"]);
// A section gone (no GitHub) is left out; a name twice counts once.
assert.deepEqual(inOrder(["notices", "agents"], ["prs", "agents", "agents", "notices"]), ["agents", "notices"]);
assert.deepEqual(moved(["a", "b", "c"], "a", 2), ["b", "c", "a"]);
assert.deepEqual(moved(["a", "b", "c"], "c", 0), ["c", "a", "b"]);
assert.deepEqual(moved(["a", "b", "c"], "b", 9), ["a", "c", "b"]);
