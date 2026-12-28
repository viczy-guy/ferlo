/** The JiraBot's face, drawn here (not Jira's logo): a ticket with an antenna (P:2823). It never stands still (critter.css). */

import { shape, sheets } from "../../shared/dom";
import { TICKET, TICKET_TOP } from "../critter/faces";

/** `thinks`: it reads, its light blinking; `glad` and `sad`: how it ended (#313). */
export type BotMood = "thinks" | "glad" | "sad";

export function face(size: number, mood?: BotMood): HTMLElement {
  const eye = (x: number): SVGElement =>
    mood === "glad" ? shape("path", { class: "jira-arc", d: `M${x} 20.4q1.45-3 2.9 0` })
    : mood === "sad" ? shape("path", { class: "jira-arc", d: `M${x} 18.2l2.9 2.6m0-2.6l-2.9 2.6` })
    : shape("rect", { x, y: 16.7, width: 2.9, height: 5.2, rx: 1.45 });
  return sheets(`bot-face jira-face${mood ? ` jira-face--${mood}` : ""}${mood === "thinks" ? " bot-thinks" : ""}`, "0 0 32 32", size,
    [
      shape("path", { class: "jira-mast", d: "M16 8.5V4.4" }),
      shape("path", { class: "jira-ticket", d: TICKET }),
      shape("path", { class: "jira-top", d: TICKET_TOP }),
      shape("rect", { class: "jira-screen", x: 8.2, y: 14.6, width: 15.6, height: 9.4, rx: 4.7 }),
    ],
    ["bot-lights", shape("circle", { class: "jira-light", cx: 16, cy: 3.4, r: 2.2 })],
    ["jira-eyes bot-eyes", eye(11.5), eye(17.6)],
  );
}
