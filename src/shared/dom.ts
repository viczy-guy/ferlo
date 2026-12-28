/**
 * The only way the island creates DOM. Dynamic data always goes through
 * `textContent` — never innerHTML — so nothing an agent sends can become markup.
 */
export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className?: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

/** An SVG element, with its attributes and children: the splash's drawings (the opening's, the road's). */
export function shape(tag: keyof SVGElementTagNameMap, attrs: Record<string, string | number>, ...children: SVGElement[]): SVGElement {
  const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [name, value] of Object.entries(attrs)) node.setAttribute(name, String(value));
  node.append(...children);
  return node;
}

/**
 * A drawing in sheets, one over the other (23/12): its still parts in one SVG
 * and each part that moves in a box of its own, by its class. WebKit has the
 * graphics card move a box; an SVG, or a part of one, it redraws itself at
 * every frame (a sixth of a core, with the island open).
 */
export function sheets(name: string, viewBox: string, size: number, still: SVGElement[], ...moving: [string, ...SVGElement[]][]): HTMLElement {
  const node = el("span", `sheets ${name}`);
  node.setAttribute("aria-hidden", "true");
  node.style.setProperty("--side", `${size}px`);
  node.append(shape("svg", { viewBox }, ...still), ...moving.map(([part, ...parts]) => {
    const sheet = el("span", part);
    sheet.append(shape("svg", { viewBox }, ...parts));
    return sheet;
  }));
  return node;
}

/** Copies a text; whether it went. */
export async function copy(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    // The web view may refuse the clipboard: the text is selected for a ⌘C instead.
    const area = document.createElement("textarea");
    area.value = text;
    document.body.append(area);
    area.select();
    const copied = document.execCommand("copy");
    area.remove();
    return copied;
  }
}

export function button(
  className: string,
  label: string,
  onClick: () => void,
): HTMLButtonElement {
  const node = el("button", `btn ${className}`, label);
  node.addEventListener("click", (event) => {
    event.stopPropagation();
    onClick();
  });
  return node;
}
