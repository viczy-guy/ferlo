// The tour of what is new (22/12): when it shows, its steps when some are
// not there, and its card always whole in the island. Run by `npm run check`;
// Node strips the types of the file it imports.
import assert from "node:assert/strict";

import { FIRST_LOOK, NEWS_ID, nextStep, placeCard, STEPS, stepCount, tourDue } from "../src/island/tour/plan.ts";

// Once per news id, on your open of the island, never over a card waiting for you.
assert.ok(tourDue(null, false));
assert.ok(tourDue("0.12", false));
assert.ok(!tourDue(NEWS_ID, false));
assert.ok(!tourDue(null, true));
// A new install too, once its first steps are over.
assert.ok(tourDue(FIRST_LOOK, false));

// Every step there: one after the other, the last one ends it.
const all = () => true;
assert.equal(nextStep(0, all), 0);
assert.equal(nextStep(3, all), 3);
assert.equal(nextStep(STEPS.length, all), null);
assert.deepEqual(stepCount(1, all), { at: 2, of: 11 });
assert.equal(stepCount(STEPS.length - 1, all), null);

// Music off: its step is passed over, and counted out.
const noMusic = (step) => step.page !== "music";
const music = STEPS.findIndex((step) => step.id === "music");
assert.equal(STEPS[nextStep(music, noMusic)].id, "settings");
assert.equal(nextStep(music - 1, noMusic), music - 1);
assert.deepEqual(stepCount(music + 1, noMusic), { at: 10, of: 10 });
assert.equal(stepCount(music, noMusic), null);
// Nothing left after it: the tour ends.
assert.equal(nextStep(music, (step) => step.id !== "music" && step.id !== "settings" && step.id !== "done"), null);
assert.equal(STEPS.at(-1).id, "done");

// The card: in the middle with nothing lit, beside what is lit when it fits, always inside the island.
const card = { w: 290, h: 120 };
const inside = ({ x, y }, w, h) => x >= 8 && y >= 8 && x + card.w <= w - 8 && y + card.h <= h - 8;
assert.deepEqual(placeCard(null, 660, 600, card), { x: 185, y: 240 });
// The header, top left: at its right.
assert.deepEqual(placeCard({ x: 10, y: 10, w: 180, h: 50 }, 660, 600, card), { x: 202, y: 10 });
// A whole page lit: over its foot, inside it.
const page = placeCard({ x: 220, y: 10, w: 430, h: 580 }, 660, 600, card);
assert.ok(inside(page, 660, 600));
assert.ok(page.x >= 220 && page.y + card.h <= 590);
// Lit at the far right: at its left.
assert.deepEqual(placeCard({ x: 500, y: 300, w: 150, h: 40 }, 660, 600, card), { x: 198, y: 300 });
// Low in the island: never under its edge.
for (const lit of [{ x: 10, y: 560, w: 100, h: 30 }, { x: 0, y: 0, w: 660, h: 600 }, { x: 600, y: 590, w: 60, h: 10 }]) {
  assert.ok(inside(placeCard(lit, 660, 600, card), 660, 600), JSON.stringify(lit));
}

console.log("tour: ok");
