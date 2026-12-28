// What Home counts of the day. Run by `npm run check`; Node strips the types
// of the file it imports.
import assert from "node:assert/strict";

import { agenda, dueTone, happenedNow, midnight, newsCount, span, startsAt, today, withEntry } from "../src/island/home/count.ts";

const NOW = new Date(2026, 11, 16, 15, 0).getTime();
const HOUR = 3_600_000;
const entry = (key, area, hoursAgo, more = {}) => ({ key, area, at_ms: NOW - hoursAgo * HOUR, came_ms: NOW - hoursAgo * HOUR, tone: "blue", say: key, place: "", ...more });

const entries = [
  entry("yesterday", "prs", 16, { url: "https://github.com/acme/api/pull/1" }),
  entry("a", "prs", 3, { url: "https://github.com/acme/api/pull/7" }),
  entry("b", "prs", 2, { url: "https://github.com/acme/api/pull/7#issuecomment-1" }),
  entry("c", "infra", 2),
  entry("d", "infra", 1.5),
  entry("e", "agents", 1, { tone: "green", session: "s1" }),
  entry("f", "agents", 0.5, { tone: "green", session: "s1" }),
  entry("g", "agents", 0.2, { tone: "red", session: "s2" }),
];

assert.equal(midnight(NOW), new Date(2026, 11, 16).getTime());
// A pull request told twice, and a conversation that finished twice, count once; one that failed did not finish.
assert.deepEqual(today(entries, NOW), { talks: 1, pulls: 1, steps: 2 });
assert.deepEqual(today([], NOW), { talks: 0, pulls: 0, steps: 0 });

assert.deepEqual(happenedNow(entries, new Set(["g", "b"])).map((e) => e.key), ["f", "e", "d", "c", "a", "yesterday"]);
assert.equal(newsCount(entries, NOW - 1.5 * HOUR), 3);
// GitHub told it only now: new, though it happened before you last looked.
assert.equal(newsCount([entry("late", "prs", 5, { came_ms: NOW })], NOW - HOUR), 1);

// Told again, it is there once, in its new place; one from before goes where its time says.
assert.deepEqual(withEntry(entries, entry("c", "infra", 0), 99).at(-1).key, "c");
assert.equal(withEntry(entries, entry("c", "infra", 0), 99).length, entries.length);
assert.deepEqual(withEntry(entries, entry("z", "prs", 2.5), 99).map((e) => e.key).slice(0, 4), ["yesterday", "a", "z", "b"]);
assert.equal(withEntry(entries, entry("z", "prs", 0), 3).length, 3);

// The agenda: what has an hour and is not done, the soonest first; one put off is where it was put.
const task = (id, day, time, more = {}) => ({ id, day, time, later: null, done: null, ...more });
const tasks = [
  task("tomorrow", "2026-12-17", "09:00"),
  task("no hour", "2026-12-16", null),
  task("no day", null, null),
  task("done", "2026-12-16", "10:00", { done: "2026-12-16" }),
  task("put off", "2026-12-16", "14:00", { later: "2026-12-16T16:00" }),
  task("late", "2026-12-15", "18:00"),
  task("soon", "2026-12-16", "15:30"),
];
assert.deepEqual(agenda(tasks).map((t) => [t.id, t.at]), [["late", "2026-12-15T18:00"], ["soon", "2026-12-16T15:30"], ["put off", "2026-12-16T16:00"], ["tomorrow", "2026-12-17T09:00"]]);
assert.deepEqual(agenda([]), []);
// Put off with no hour of its own (a repeating one, to tomorrow), it is still not on the agenda.
assert.equal(startsAt(task("x", "2026-12-16", null, { later: "2026-12-17T00:00" })), null);
assert.deepEqual([-1, 0, 59, 60].map(dueTone), ["red", "amber", "amber", "green"]);
// How far: minutes, then hours and the minutes left, the same late or ahead; a day or more, in days.
assert.deepEqual([0, 45, -45, 60, 492, -492, 1439, 1440].map(span), ["0 min", "45 min", "45 min", "1 h", "8 h 12", "8 h 12", "23 h 59", null]);
assert.equal(span(-125), "2 h 05");

console.log("home: ok");
