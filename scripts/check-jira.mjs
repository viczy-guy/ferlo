// When the Jira bot's card is too long for the closed island (then it has no
// Allow there), its answer copied as text, text you can select, and when the
// panel's Permitir still holds. Run by `npm run check`; Node strips the types of the file it imports.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";

import { same } from "../src/island/jira/draft.ts";
import { tooLong } from "../src/island/jira/long.ts";
import { plain } from "../src/island/jira/plain.ts";
import { shaped } from "../src/island/jira/shape.ts";

// The panel's Permitir holds only for the draft it was asked of: any edit since is another one.
const asked = { title: "Fila", texts: ["a", "b"] };
assert.equal(same(asked, { title: " Fila ", texts: ["a", "b"] }), true);
assert.equal(same(asked, { title: "Fila", texts: ["a", "b!"] }), false);
assert.equal(same(asked, { title: "Fila", texts: ["a"] }), false);
assert.equal(same(asked, { title: "Fila 2", texts: ["a", "b"] }), false);

const change = (text, rows = []) => ({ title: "A card", text, rows });
const row = { name: "a", before: "a", after: "b" };

assert.equal(tooLong([change("Plan ok"), change(null, [row])]), false);
assert.equal(tooLong([change("a".repeat(700))]), true);
assert.equal(tooLong([change("a\n".repeat(13))]), true);
assert.equal(tooLong([change(null, [{ name: "a", before: "a".repeat(700), after: "b" }])]), true);
assert.equal(tooLong([change(null, Array(13).fill(row))]), true);
assert.equal(tooLong(Array(5).fill(change("a"))), true);
assert.equal(tooLong(Array(3).fill(change(null, Array(4).fill(row)))), true);

const piece = (text, url = null) => ({ text, strong: false, code: false, url });
assert.equal(
  plain([
    { item: false, pieces: [piece("Two cards:")] },
    { item: true, pieces: [piece("PROJ-9", "https://acme.atlassian.net/browse/PROJ-9"), piece(": stuck")] },
    { item: true, pieces: [piece("https://acme.atlassian.net/x", "https://acme.atlassian.net/x")] },
  ]),
  "Two cards:\n- PROJ-9 (https://acme.atlassian.net/browse/PROJ-9): stuck\n- https://acme.atlassian.net/x",
);

// The page's toolbar writes the Markdown Rust reads back: marks around the selection, a heading or a list on its lines, a table or a panel as a block of its own.
const words = { bold: "bold", italic: "italic", column: "Col", panel: "write." };
assert.deepEqual(shaped("b", "a word here", 2, 6, words), { text: "a **word** here", caret: 8 });
assert.deepEqual(shaped("i", "ab", 1, 1, words), { text: "a*italic*b", caret: 8 });
assert.deepEqual(shaped("h", "one\ntwo", 5, 5, words), { text: "one\n## two", caret: 10 });
assert.deepEqual(shaped("h", "## two", 3, 3, words), { text: "two", caret: 3 });
assert.deepEqual(shaped("ul", "a\nb\n- c", 0, 7, words), { text: "- a\n- b\n- c", caret: 11 });
assert.equal(shaped("table", "Intro  ", 0, 0, words).text, "Intro\n\n| Col | Col |\n| --- | --- |\n| … | … |");
assert.equal(shaped("panel", "", 0, 0, words).text, "[info] write.");

// WebKit, the Mac's, only knows the prefixed one: without it the text stays locked.
for (const file of readdirSync("src", { recursive: true }).filter((name) => name.endsWith(".css"))) {
  const css = readFileSync(`src/${file}`, "utf8");
  assert.equal(css.match(/[^-]user-select: text/g)?.length, css.match(/-webkit-user-select: text/g)?.length, file);
}
console.log("jira: ok");
