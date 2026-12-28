/**
 * The orders you dragged (20/12): the sidebar's sections, and inside Agents
 * its guides and bots. No imports: `scripts/check-side.mjs` runs it in Node.
 */

/**
 * `here` in the order you saved; one you never placed (new since, or back
 * after a while away) goes right after the one before it in `here`'s.
 */
export function inOrder(here: readonly string[], saved: readonly string[]): string[] {
  const out = saved.filter((name, i) => here.includes(name) && saved.indexOf(name) === i);
  here.forEach((name, i) => {
    if (out.includes(name)) return;
    const before = here.slice(0, i).reverse().find((n) => out.includes(n));
    out.splice(before === undefined ? 0 : out.indexOf(before) + 1, 0, name);
  });
  return out;
}

/** `list` with `name` let go at `to`, a place among the others. */
export function moved(list: readonly string[], name: string, to: number): string[] {
  const rest = list.filter((n) => n !== name);
  rest.splice(Math.max(0, Math.min(to, rest.length)), 0, name);
  return rest;
}
