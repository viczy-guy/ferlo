/** What the page's toolbar writes (21/12). No imports at run time: `scripts/check-jira.mjs` runs it. */

export type Tool = "b" | "i" | "h" | "ul" | "table" | "panel";

/** The words a tool writes where nothing is selected, in your language. */
export interface NewWords {
  bold: string;
  italic: string;
  column: string;
  panel: string;
}

/** `value` with `tool` at the selection `start`…`end`: its Markdown, and where the caret goes. */
export function shaped(tool: Tool, value: string, start: number, end: number, words: NewWords): { text: string; caret: number } {
  const lineStart = value.lastIndexOf("\n", start - 1) + 1;
  const after = value.indexOf("\n", end);
  const lineEnd = after === -1 ? value.length : after;
  const around = (next: string): { text: string; caret: number } => ({ text: `${value.slice(0, lineStart)}${next}${value.slice(lineEnd)}`, caret: lineStart + next.length });
  switch (tool) {
    case "b":
    case "i": {
      const mark = tool === "b" ? "**" : "*";
      const picked = value.slice(start, end) || (tool === "b" ? words.bold : words.italic);
      return { text: `${value.slice(0, start)}${mark}${picked}${mark}${value.slice(end)}`, caret: start + mark.length + picked.length };
    }
    case "h": {
      const line = value.slice(lineStart, lineEnd);
      const bare = line.replace(/^#{1,6}\s+/, "");
      return around(bare === line ? `## ${line}` : bare);
    }
    case "ul":
      return around(value.slice(lineStart, lineEnd).split("\n").map((line) => (/^\s*([-*]|\d+\.) /.test(line) ? line : `- ${line}`)).join("\n"));
    case "table":
    case "panel": {
      // As Rust reads them back: a table over its rule row, a panel by its kind.
      const add = tool === "table" ? `| ${words.column} | ${words.column} |\n| --- | --- |\n| … | … |` : `[info] ${words.panel}`;
      const head = value.trimEnd();
      const text = head ? `${head}\n\n${add}` : add;
      return { text, caret: text.length };
    }
  }
}
