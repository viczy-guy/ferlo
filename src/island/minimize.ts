/** "Minimize" in the corner of every screen (27/12; only the chats had a "–"): the island folds, what runs goes on, and the next open comes back to it. */

import { button } from "../shared/dom";
import { t } from "../shared/i18n";
import { keepFocus } from "./history/history";
import { glyph } from "./side/side";

export function minButton(fold: () => void): HTMLButtonElement {
  const node = keepFocus(button("min-btn", "", fold), "minimize");
  node.append(glyph("M3.5 10 8 5.5l4.5 4.5"), t("island.minimize"));
  node.title = t("island.minimizeTip");
  return node;
}
