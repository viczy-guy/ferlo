// The tasks' clock on the island: what rings, when, and the agenda's columns.
// Run by `npm run check`; Node strips the types of the file it imports.
import assert from "node:assert/strict";

import { named } from "../src/island/talk/find.ts";
import { columns, daysTo, hourAt, minutesTo, moment, toRing } from "../src/island/tasks/when.ts";

const NOW = "2026-12-16T15:00";
assert.equal(moment(new Date(2026, 0, 5, 7, 3, 59).getTime()), "2026-01-05T07:03");
assert.deepEqual(["2026-12-15", "2026-12-16", "2026-12-17T00:00", "2027-01-01"].map((day) => daysTo(day, NOW)), [-1, 0, 1, 16]);
assert.equal(minutesTo({ day: "2026-12-16", time: "15:10" }, NOW), 10);
assert.equal(minutesTo({ day: "2026-12-16", time: "14:00" }, NOW), -60);
assert.equal(minutesTo({ day: "2026-12-16", time: null }, NOW), null);

// Each reminder once; an urgent one again every 5 minutes, until it is answered.
const normal = { id: "n", priority: "normal" };
const urgent = { id: "u", priority: "urgent" };
const MIN = 60_000;
let rings = { heard: new Map() };
const ring = (due, min, away = false) => toRing(due, rings, min * MIN, 5, away)?.id ?? null;
assert.equal(ring([normal], 0), "n");
assert.equal(ring([normal], 60), null);
assert.equal(ring([urgent, normal], 61), "u");
assert.equal(ring([urgent, normal], 65), null);
assert.equal(ring([urgent, normal], 66), "u");
// Put off, then back: it rings anew.
assert.equal(ring([], 67), null);
assert.equal(ring([normal], 77), "n");
// With nobody looking: the urgent one once, then both as somebody is back.
rings = { heard: new Map() };
assert.equal(ring([normal], 0, true), null);
assert.equal(ring([urgent, normal], 1, true), "u");
assert.equal(ring([urgent, normal], 30, true), null);
assert.equal(ring([urgent, normal], 31), "u");
assert.equal(ring([urgent, normal], 32), null);

assert.equal(hourAt("07:00"), 0);
assert.equal(hourAt("05:00"), 0);
assert.equal(hourAt("14:30"), 7.5);
assert.equal(hourAt("23:30"), 14);
// One alone has the whole width; two at once, half each; a third later goes back to the first column.
assert.deepEqual(columns(["09:00", "14:00", "14:30", "15:10", "18:00"], 1), [
  { at: 0, of: 1 },
  { at: 0, of: 2 },
  { at: 1, of: 2 },
  { at: 0, of: 2 },
  { at: 0, of: 1 },
]);

// A task Ferlo's line names in words (23/12): its whole name wins; else each word that tells; several are asked about, never guessed.
const titles = ["Pagar o boleto", "Pagar o aluguel", "Deploy sexta-feira", "Ligar pra Ana", "PR 812", "Deploy de produção", "ticket 123"].map((title, id) => ({ id, title }));
const ids = (said) => named(titles, said, (one) => one.title).found.map((one) => one.id);
const sure = (said) => named(titles, said, (one) => one.title).sure;
assert.deepEqual(ids("pagar o boleto"), [0]);
assert.deepEqual(ids("o boleto"), [0]);
assert.deepEqual(ids("pagar"), [0, 1]);
assert.deepEqual(ids("deploy de sexta"), [2]);
assert.deepEqual(ids("LIGAR pra ána"), [3]);
assert.deepEqual(ids("812"), [4]);
assert.deepEqual(ids("o de"), []);
assert.deepEqual(ids("  "), []);
assert.deepEqual(ids("reunião"), []);
// "QA" as written tells; a number is only itself.
assert.deepEqual(ids("deploy QA"), []);
assert.deepEqual(ids("ticket 12"), []);
assert.deepEqual(ids("ticket 123"), [6]);
assert.deepEqual(ids("81"), []);
// Only the start of a word: found, but not sure (asked about); a whole word wins over it.
assert.deepEqual(ids("deploy prod"), [5]);
assert.equal(sure("deploy prod"), false);
assert.equal(sure("deploy de produção"), true);
assert.equal(sure("o boleto"), true);
assert.deepEqual(ids("deploy"), [2, 5]);
// Exact beats a longer one that has the same words.
assert.deepEqual(named([{ t: "Deploy" }, { t: "Deploy da api" }], "deploy", (one) => one.t).found, [{ t: "Deploy" }]);

console.log("tasks: ok");
