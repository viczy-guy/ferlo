// The code beside a conversation: which paths open, which lines are new, and
// which are drawn again as you type. Run by `npm run check`.
import assert from "node:assert/strict";

import { columns, freshLines, isHere, sameEnds } from "../src/island/code/lines.ts";
import { folderOf, foldersTo, found, MOST_ROWS, rowsOf } from "../src/island/code/tree.ts";

// Only a file of the conversation's own folder opens.
for (const path of ["src/a.ts", ".github/ci.yml", "a b.ts"]) assert.equal(isHere(path), true, path);
for (const path of ["", "/etc/hosts", "~/x", "C:\\x", "c:/x", "\\\\host\\x"]) assert.equal(isHere(path), false, path);

// A line put in counts, one taken out moves no number.
assert.deepEqual([...freshLines([{ new: 9, lines: [" a", "-b", "+c", " d", "+e"] }, { new: 40, lines: ["+f"] }])], [10, 12, 40]);

// Never narrower than it is drawn, or its end could not be scrolled to.
assert.deepEqual(["", "abc", "\ta", "日本", "🙂"].map(columns), [0, 3, 3, 4, 4]);

// Drawn by what `sameEnds` says, the lines are always the text's.
const texts = ["", "a", "a\na", "a\na\na", "a\nb\nc", "a\nx\ny\nc", "\n\n", "\n", "b\nb\na"].map((t) => t.split("\n"));
for (const was of texts) for (const now of texts) {
  const { head, tail } = sameEnds(was, now);
  const drawn = [...was.slice(0, head), ...now.slice(head, now.length - tail), ...was.slice(was.length - tail)];
  assert.deepEqual(drawn, now, `${was} → ${now}`);
}

// Folders first; one that holds only another is one line, open or not.
const files = ["b.md", "infra/aws/net/routes.tf", "infra/aws/net/a.tf", "src/a10.ts", "src/a9.ts", "src/ui/x.ts"];
const drawn = (...open) => rowsOf(folderOf(files), new Set(open)).map((r) => `${" ".repeat(r.deep)}${r.kind === "dir" ? r.label.join(" / ") : r.name}`);
assert.deepEqual(drawn(), ["infra / aws / net", "src", "b.md"]);
assert.deepEqual(drawn("src/", "infra/"), ["infra / aws / net", "src", " ui", " a9.ts", " a10.ts", "b.md"]);
// A file's folders open are enough to see it, whichever share a line.
for (const file of files) assert.ok(rowsOf(folderOf(files), new Set(foldersTo(file))).some((r) => r.path === file), file);
assert.equal(rowsOf(folderOf(Array.from({ length: MOST_ROWS * 2 }, (_, i) => `${i}`)), new Set()).length, MOST_ROWS);
// By name first, then by the folder it is in.
assert.deepEqual(found(["net/x.ts", "a/NET.ts", "b"], "net"), ["a/NET.ts", "net/x.ts"]);
