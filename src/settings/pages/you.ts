/**
 * Settings → About you (23/12): what Ferlo calls you, and what helps it
 * answer you, in your words. Rust refuses a password or a key pasted here
 * (`cortex_core::you`).
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api } from "../../shared/ipc";
import { errorLine, group, pageTitle, sectionFoot, setText, stackRow, textArea, wholePaste } from "../../shared/ui/kit";
import { apply, S } from "../state";

/** As `cortex_core::you`. */
const MAX_NAME = 40;
const MAX_ABOUT = 1_000;

let draw: () => void = () => undefined;

export function youPart(page: HTMLElement): void {
  const loadError = errorLine();
  const error = errorLine();
  const name = el("input", "text-input");
  name.type = "text";
  name.maxLength = MAX_NAME;
  name.placeholder = t("you.nameField");
  name.setAttribute("aria-label", t("you.name"));
  const about = textArea(t("you.about"), MAX_ABOUT, t("you.aboutField"));
  // As it is in the preferences: what you wrote over it stays through a redraw.
  let kept = { name: "", about: "" };
  const changed = (): boolean => name.value.trim() !== kept.name || about.input.value.trim() !== kept.about;
  const keep = button("btn-primary", t("you.save"), () => {
    keep.disabled = true;
    const sent = { name: name.value.trim(), about: about.input.value.trim() };
    // Only what you wrote here: the other may have changed elsewhere meanwhile.
    void apply(() => api.youSet(sent.name === kept.name ? null : sent.name, sent.about === kept.about ? null : sent.about), error).then((done) => {
      if (done) kept = sent;
      mark();
      if (done) draw();
    });
  });
  const mark = (): void => { keep.disabled = !changed(); };
  const fill = (): void => {
    kept = { name: S.island?.you_name ?? "", about: S.island?.you_about ?? "" };
    name.value = kept.name;
    about.input.value = kept.about;
    setText(about.count, `${kept.about.length}/${MAX_ABOUT}`);
    mark();
  };
  wholePaste(name, () => setText(error, t("you.tooLong", MAX_NAME)));
  wholePaste(about.input, () => setText(error, t("you.tooLong", MAX_ABOUT)));
  name.addEventListener("input", mark);
  about.input.addEventListener("input", mark);
  name.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && !event.isComposing) keep.click();
  });
  const foot = el("div", "you-foot");
  foot.append(error, keep);
  const mine = el("section", "section");
  mine.append(
    group(stackRow(el("div", "row-title", t("you.name")), name), stackRow(el("div", "row-title", t("you.about")), about.root), stackRow(foot)),
    sectionFoot(t("you.foot")),
  );
  page.append(pageTitle(t("nav.you"), t("page.you")), loadError, mine);

  draw = () => {
    setText(loadError, S.island ? "" : S.islandError ?? "");
    mine.hidden = !S.island;
    // Being written: it waits.
    if (S.island && !changed()) fill();
  };
  draw();
}

export const drawYou = (): void => draw();
