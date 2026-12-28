/**
 * What the words of a step name among yours (23/12): a task, a note, a card,
 * a pull request. Several that fit are all given back, to be asked about:
 * Ferlo never guesses which.
 */

/** Without accents, words only. */
const split = (text: string): string[] => text.normalize("NFD").replace(/[\u0300-\u036f]/g, "").split(/[^\p{L}\p{N}]+/u).filter(Boolean);

/** Lower case, without accents, words only. */
export const fold = (text: string): string[] => split(text.toLowerCase());

/** A word that tells: "o", "de", "pra" do not; a number does, and so does "QA" as written. */
const tells = (word: string): boolean => word.length > 2 || /\d/.test(word) || (word.length === 2 && /^\p{Lu}+$/u.test(word));

/** How a word of yours is in a name: as written, or (3 letters on, no number) a word it starts. */
const fits = (word: string, part: string): "same" | "start" | null =>
  part === word ? "same" : word.length > 2 && !/\d/.test(word) && part.startsWith(word) ? "start" : null;

/**
 * The ones whose name is `said`; else those whose name has each word of it
 * that tells. `sure`: each such word was in their name as written; when only
 * a beginning was, they are only asked about.
 */
export function named<T>(all: readonly T[], said: string, name: (one: T) => string): { found: T[]; sure: boolean } {
  const whole = fold(said).join(" ");
  if (!whole) return { found: [], sure: false };
  const exact = all.filter((one) => fold(name(one)).join(" ") === whole);
  if (exact.length > 0) return { found: exact, sure: true };
  const key = split(said).filter(tells).map((word) => word.toLowerCase());
  if (key.length === 0) return { found: [], sure: false };
  const how = (one: T): "same" | "start" | null => {
    const has = fold(name(one));
    let worst: "same" | "start" = "same";
    for (const word of key) {
      const best = has.map((part) => fits(word, part)).reduce<"same" | "start" | null>((a, b) => (a === "same" || b === "same" ? "same" : a ?? b), null);
      if (!best) return null;
      if (best === "start") worst = "start";
    }
    return worst;
  };
  const rated = all.map((one) => ({ one, how: how(one) }));
  const same = rated.filter((r) => r.how === "same").map((r) => r.one);
  if (same.length > 0) return { found: same, sure: true };
  return { found: rated.filter((r) => r.how === "start").map((r) => r.one), sure: false };
}
