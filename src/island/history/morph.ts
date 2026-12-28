/**
 * What moves in a conversation at work (25/12): drawn anew a few times a
 * second, and only what is different changes on the page. The spinner goes
 * on turning, a line you selected stays selected, nothing blinks.
 */

/** The same place in both: by its `data-key`, else by where it is. A button without a `data-focus` of its own is always the new one: its click is another. */
function stays(old: Node, fresh: Node): boolean {
  if (old.nodeType !== fresh.nodeType || old.nodeName !== fresh.nodeName) return false;
  if (!(old instanceof HTMLElement) || !(fresh instanceof HTMLElement)) return true;
  if (old.dataset.key !== fresh.dataset.key) return false;
  return !(old instanceof HTMLButtonElement) || (old.dataset.focus !== undefined && old.dataset.focus === fresh.dataset.focus);
}

/** Makes `old` what `fresh` is; what comes in with a `data-in` comes softly. `fresh` is spent. */
export function morph(old: Element, fresh: Element, soft: boolean): void {
  for (const { name } of [...old.attributes]) if (!fresh.hasAttribute(name)) old.removeAttribute(name);
  for (const { name, value } of [...fresh.attributes]) if (old.getAttribute(name) !== value) old.setAttribute(name, value);
  let at = old.firstChild;
  for (const kid of [...fresh.childNodes]) {
    const key = kid instanceof HTMLElement ? kid.dataset.key : undefined;
    const kept = key === undefined ? at : [...old.children].find((child) => child instanceof HTMLElement && child.dataset.key === key) ?? null;
    if (!kept || !stays(kept, kid)) {
      old.insertBefore(kid, at);
      if (soft && kid instanceof HTMLElement && kid.dataset.in !== undefined) comeIn(kid);
      // In the place of the one it is not: that one goes, unless it is a part with a name of its own.
      if (at && !(at instanceof HTMLElement && at.dataset.key !== undefined)) {
        const gone = at;
        at = at.nextSibling;
        gone.remove();
      }
      continue;
    }
    if (kept === at) at = at.nextSibling;
    else old.insertBefore(kept, at);
    if (kept instanceof Element && kid instanceof Element) morph(kept, kid, soft);
    else if (kept.nodeValue !== kid.nodeValue) kept.nodeValue = kid.nodeValue;
  }
  while (at) {
    const gone = at;
    at = at.nextSibling;
    gone.remove();
  }
}

/** Once, as it comes: never again when the island is drawn anew. */
export function comeIn(node: HTMLElement): void {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  node.animate([{ opacity: 0, transform: "translateY(6px)" }, { opacity: 1, transform: "none" }], { duration: 260, easing: "ease-out" });
}
