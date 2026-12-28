// The chat the island folded on (23/12), or any screen minimized (27/12), comes back; and what keeps a chat open.
// Run by `npm run check`; Node strips the types of the file it imports.
import assert from "node:assert/strict";

import { park, PARK_MS, staysOpen, unpark } from "../src/island/parked.ts";

const none = new Map();
assert.equal(unpark(0), null, "nothing folded yet: Home");

park("jira", new Map([["main 0", 120]]), 1000);
const back = unpark(1000 + PARK_MS);
assert.equal(back.section, "jira", "within its half hour: the chat");
assert.equal(back.scroll.get("main 0"), 120, "where it was scrolled");
assert.equal(unpark(1000), null, "once: then Home again");

park("notes", none, 0);
assert.equal(unpark(PARK_MS + 1), null, "past it: Home");

park("settings", new Map([["main settings 0", 90]]), 0);
const screen = unpark(PARK_MS);
assert.equal(screen.section, "settings", "minimized on a screen that is no chat: that screen");
assert.equal(screen.scroll.get("main settings 0"), 90, "where it was scrolled");

park("ferlo", none, 0);
park(null, none, 1);
assert.equal(unpark(2), null, "folded on another section since: Home");

assert.equal(staysOpen("jira", true, false), true, "an answer on its way");
assert.equal(staysOpen("agents", false, true), true, "a message not sent");
assert.equal(staysOpen("agents", false, false), false, "a chat at rest folds");
assert.equal(staysOpen(null, true, true), false, "no chat open: it folds as before");

console.log("parked: ok");
