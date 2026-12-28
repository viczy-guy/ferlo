/** Your edit of a card or page: its title and its blocks' texts. */
export interface Draft {
  title: string;
  texts: string[];
}

/** The same edit: a question asked of one still holds for the other. */
export const same = (a: Draft, b: Draft): boolean => a.title.trim() === b.title.trim() && a.texts.length === b.texts.length && a.texts.every((text, i) => text === b.texts[i]);
