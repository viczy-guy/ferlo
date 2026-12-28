// The mascot with volume (#254): no shape of the 22 is lost in its layers,
// the clicks climb happy › dizzy › angry, and the cube (22/12) shows the
// island's state. Run by `npm run check`; Node
// strips the types of the files it imports.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";

import { CUBE_ACTS, cubeState, DESIGNS, MASCOTS, pickAct, placeShapes } from "../src/shared/mascot-designs.ts";
import { FIXED_HATS, HAT_BLOCKS, HATS } from "../src/shared/mascot-hats.ts";
import { ANGRY_CLICKS, onClick } from "../src/shared/mascot-ladder.ts";

const drawn = MASCOTS.filter((m) => m !== "none");
assert.equal(drawn.length, 22);
assert.equal(MASCOTS[0], "cube", "Ferlo's own first: it rests in the brand's color (look.ts)");
assert.deepEqual(Object.keys(DESIGNS).sort(), [...drawn].sort());
for (const name of drawn) {
  const d = DESIGNS[name];
  const placed = placeShapes(d);
  assert.equal(placed.length, d.shapes.length, `${name}: every shape placed`);
  for (const i of [...(d.look ?? []), ...(d.lids ?? []), ...(d.face ?? [])]) assert.ok(i >= 0 && i < d.shapes.length, `${name}: shape ${i} exists`);
  for (const i of d.look ?? []) assert.ok(placed[i].face, `${name}: the eyes are on the face`);
  for (const [i, part] of Object.entries(d.parts ?? {})) if (part === "brow" || part === "stache") assert.ok(placed[+i].face, `${name}: the ${part} is on the face`);
  assert.ok(placed.every((p) => !(p.face && p.depth)), `${name}: the face casts no thickness`);
}

// The cube's state: a failure first, then what waits for you, then an agent at work.
assert.equal(cubeState("red", true), "fail");
assert.equal(cubeState("amber", true), "wait");
assert.equal(cubeState("gray", true), "work");
assert.equal(cubeState("blue", true), "work");
assert.equal(cubeState("green", false), "ok");
assert.equal(cubeState("gray", false), "ok");

// The hats (23/12): the ones Rust saves, each drawn small too, in colors the theme has.
const rustHats = /pub const HATS[^=]*= \[([^\]]*)\]/.exec(readFileSync("crates/cortex-core/src/look.rs", "utf8"))[1];
assert.deepEqual([...rustHats.matchAll(/"(\w+)"/g)].map(([, hat]) => hat), [...HATS]);
const tokens = readFileSync("src/theme/tokens.css", "utf8");
for (const hat of HATS) {
  assert.ok(HAT_BLOCKS[hat].some((b) => !b[7]), `${hat}: nothing left when small`);
  if (!FIXED_HATS.includes(hat)) assert.ok(tokens.includes(`--hat-${hat}:`), `${hat}: its own color`);
  for (const [, token] of HAT_BLOCKS[hat].flatMap((b) => [...b[6].matchAll(/var\((--hat-[\w-]+)/g)])) assert.ok(tokens.includes(`${token}:`), `${hat}: ${token}`);
}

// Its pictures (23/12): seen from where the 3D cube is, and every preview of a page full of them is one.
// In 3D each face is a layer: the hats' page had 1700, and froze.
const seen = readFileSync("src/theme/mascot.css", "utf8");
const pictured = readFileSync("src/shared/mascot-cube.ts", "utf8");
for (const [rule, made] of [[".cq-rot { position: absolute; left: 50%; top: 53%; transform: rotateX(-22deg); }", "const TILT = (22 * Math.PI) / 180;"], ["perspective: calc(var(--s) * 7);", "const FAR = 7;"]]) {
  assert.ok(seen.includes(rule) && pictured.includes(made), `the picture and the cube part ways: ${rule}`);
}
const moments = readFileSync("src/shared/mascot-moments.ts", "utf8");
for (const many of ["gallery", "pill", "hat", "mood"]) assert.match(moments, new RegExp(`\\n  ${many}: \\{[^}]*still: true`), `${many}: many on a page, each a picture`);

const awake = { asleep: false, dizzy: false, sulking: false };
let clicks = [];
const click = (at, state = awake) => {
  const r = onClick(clicks, at, state);
  clicks = r.clicks;
  return r.reaction;
};
assert.equal(click(0), "happy");
assert.equal(click(400), "happy");
assert.equal(click(800), "dizzy", "three quick ones");
assert.equal(click(1200, { ...awake, dizzy: true }), null, "dizzy, a click does nothing more");
assert.equal(click(1600, { ...awake, dizzy: true }), null);
assert.equal(click(2000, { ...awake, dizzy: true }), "angry", `${ANGRY_CLICKS} in four seconds`);
assert.equal(click(2100, { ...awake, sulking: true }), null, "sulking");
assert.equal(click(9000), "happy", "after the sulk, from the start");
clicks = [];
assert.equal(click(0), "happy");
assert.equal(click(2000), "happy", "slow clicks stay happy");
assert.equal(click(4000), "happy");
assert.equal(click(0, { ...awake, asleep: true }), "startle", "asleep");

// The mascot wears its mood as a class: a style on that name alone would dress the mascot too (the open
// island's height went to it with its eyes wide, and pushed the sidebar down).
const alone = /(?<![^\s,{}>+~])\.(happy|wide|dizzy|angry|asleep|near|blink|gray|paused|bare|inked)(?![\w-])/;
assert.match(".a, .wide { height: 1px }", alone);
assert.doesNotMatch(".m3d.wide .m-lid { opacity: 0 }", alone);
for (const file of readdirSync("src", { recursive: true }).filter((f) => f.endsWith(".css"))) {
  const css = readFileSync(`src/${file}`, "utf8").replace(/\/\*[^]*?\*\//g, "").replace(/:(not|is)\([^()]*\)/g, "");
  assert.equal(alone.exec(css)?.[0], undefined, `${file}: a mood's name styled alone`);
}

// ---- The mascots' motion (22/12): light, and still with Reduce motion -------------
const css = (file) => readFileSync(file, "utf8").replace(/\/\*[^]*?\*\//g, "");
/** Each `@<at>` block's whole text, braces matched. */
const blocks = (text, at) => {
  const found = [];
  for (let i = text.indexOf(at); i >= 0; i = text.indexOf(at, i + 1)) {
    let depth = 0;
    let j = text.indexOf("{", i);
    for (; j < text.length; j++) {
      if (text[j] === "{") depth++;
      else if (text[j] === "}" && --depth === 0) break;
    }
    found.push(text.slice(i, j + 1));
  }
  return found;
};
const MASCOT_CSS = ["src/theme/mascot.css", "src/island/mascot/mascot.css"];
// Only what the compositor moves without drawing again; the reactions' color (m-emo) and the glow of eyes alone (m-glow) are short and small.
const LIGHT = new Set(["transform", "translate", "scale", "rotate", "opacity", "fill-opacity", "stroke-opacity", "animation-timing-function"]);
for (const file of MASCOT_CSS) {
  for (const frames of blocks(css(file), "@keyframes")) {
    const name = /@keyframes\s+([\w-]+)/.exec(frames)[1];
    if (name === "m-emo" || name === "m-glow") continue;
    for (const [, prop] of frames.matchAll(/([\w-]+)\s*:/g)) assert.ok(LIGHT.has(prop), `${file}: @keyframes ${name} animates ${prop}`);
  }
}
const mascotCss = css("src/theme/mascot.css");
const cube = mascotCss.slice(mascotCss.indexOf(".m3d.m-cube {"));
assert.ok(!cube.includes("will-change"), "the cube keeps no layer for nothing");
// With Reduce motion it stands still: every animation of the cube sits under no-preference.
let still = cube;
for (const block of blocks(cube, "@media (prefers-reduced-motion: no-preference)")) still = still.replace(block, "");
for (const block of blocks(still, "@keyframes")) still = still.replace(block, "");
for (const [, selector, body] of still.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
  assert.ok(!/(^|;)\s*animation(-name)?\s*:/.test(body) || /animation-play-state/.test(body), `the cube moves with Reduce motion: ${selector.trim()}`);
}
// Its acts at rest: each one drawn, and its class taken off when its animations end (mascot-layers.ts `fidget`).
const seconds = (text) => [...text.matchAll(/(?<![\w.-])(\d*\.?\d+)(m?s)\b/g)].map(([, n, unit]) => Number(n) / (unit === "ms" ? 1000 : 1));
for (const [act, ms] of Object.entries(CUBE_ACTS)) {
  if (act === "pip") continue;
  const rules = [...cube.matchAll(new RegExp(`\\.cq-act-${act}[^{}]*\\{([^{}]*)\\}`, "g"))].map(([, body]) => body);
  assert.ok(rules.length > 0, `the act ${act} is drawn`);
  const ends = rules.map((body) => {
    const [duration = 0, delay = 0] = seconds(/animation:([^;]*)/.exec(body)?.[1] ?? "");
    return duration + delay;
  });
  assert.equal(Math.max(...ends), ms / 1000, `the act ${act} ends when its class goes`);
}
assert.deepEqual(new Set(Array.from({ length: 100 }, (_, i) => pickAct(i / 100))), new Set(Object.keys(CUBE_ACTS)), "every act comes now and then");
