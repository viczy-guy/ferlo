/** A row of ready-made colors and the system's picker for any other: Appearance's, and the mascot's. */

import { el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { row } from "../../shared/ui/kit";

/**
 * Built once and updated in place: a redraw that replaced the
 * `<input type="color">` would take its open picker away.
 */
export interface ColorControl {
  row: HTMLElement;
  /** `own` is the app's own color, drawn on the first dot. */
  show(shown: string, own: string): void;
  /** A color still resting in the picker is not saved: something newer was chosen. */
  forget(): void;
}

/** `pick` is given `null` for the app's own color, which is no pick. */
export function colorControl(label: string, note: string, ready: readonly string[], pick: (color: string | null) => void): ColorControl {
  const palette = el("span", "swatches");
  palette.setAttribute("role", "group");
  palette.setAttribute("aria-label", label);
  // `null` first. Last: a pick from outside the row.
  let pickTimer: number | undefined;
  const forget = (): void => window.clearTimeout(pickTimer);
  const swatches = [null, ...ready, ""].map((color): [string | null, HTMLButtonElement] => {
    const dot = el("button", "swatch");
    dot.type = "button";
    // Read at the click: a redraw may paint this dot another color later.
    dot.addEventListener("click", () => {
      forget();
      pick(color === null ? null : dot.dataset.color ?? null);
    });
    palette.append(dot);
    return [color, dot];
  });
  const other = el("label", "swatch swatch-other", "+");
  other.title = t("look.other");
  const picker = el("input");
  picker.type = "color";
  picker.setAttribute("aria-label", t("look.other"));
  // A picker tells of every move (`input`), or only of the pick (`change`):
  // saved once it rests, and never through a redraw of this row.
  const rest = (): void => {
    // Read now: once the picker closes, a redraw may put the saved color back in it.
    const color = picker.value;
    forget();
    pickTimer = window.setTimeout(() => pick(color), 250);
  };
  picker.addEventListener("input", rest);
  picker.addEventListener("change", rest);
  other.append(picker);
  palette.append(other);
  return {
    row: row(label, note, palette).root,
    forget,
    show: (shown, own) => {
      const listed = shown === own || ready.includes(shown);
      for (const [preset, dot] of swatches) {
        const color = preset === null ? own : preset === "" ? shown : preset;
        // A ready-made one may be the own color of a hat: once, then.
        dot.hidden = preset === "" ? listed : preset === own;
        dot.dataset.color = color;
        dot.style.background = color;
        dot.title = color;
        dot.setAttribute("aria-label", t("look.color", color));
        dot.setAttribute("aria-pressed", String(color === shown));
      }
      // While its picker is open, the input is the one that knows the color.
      if (document.activeElement !== picker) picker.value = shown;
    },
  };
}
