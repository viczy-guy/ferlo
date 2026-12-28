/**
 * The step a failed conversation stopped at, as it may be said over the
 * desktop: of a command, its program, and what it was to do only for the
 * ones known to take a verb there ("npm run build"); never its arguments,
 * where a password or a token may be. No imports: `scripts/check-out.mjs`
 * runs it in Node.
 */
const VERBS: ReadonlySet<string> = new Set(["npm", "pnpm", "yarn", "bun", "deno", "cargo", "go", "git", "gh", "docker", "make", "mvn", "gradle", "dotnet", "swift", "terraform", "terragrunt", "kubectl", "helm"]);
/** Of these, "run" takes the name of a script of the project; of any other, whatever you write. */
const SCRIPTS: ReadonlySet<string> = new Set(["npm", "pnpm", "yarn", "bun"]);
const PLAIN = /^[a-z][a-z:-]*$/;

export function stepSaid(label: string): string {
  if (!label.startsWith("$ ")) return label;
  const words = label.slice(2).trim().split(/\s+/);
  const program = words[0] ?? "";
  const most = !VERBS.has(program) ? 1 : SCRIPTS.has(program) && words[1] === "run" ? 3 : 2;
  const odd = words.findIndex((word) => !PLAIN.test(word));
  return words.slice(0, odd < 0 ? most : Math.min(odd, most)).join(" ");
}
