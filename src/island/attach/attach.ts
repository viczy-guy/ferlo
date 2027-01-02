/**
 * What you attach to a message, in any chat (23/12): pasted (⌘V), dropped on
 * the chat, or picked with "+". Rust keeps the files and says what each one
 * is; here only which message they are in, and their thumbnails.
 */

import { button, el } from "../../shared/dom";
import { t } from "../../shared/i18n";
import { api, type Attached } from "../../shared/ipc";
import { keepFocus } from "../history/history";
import { putIn } from "../box/typed";

/** As in Rust (`ferlo_core::attach`). */
const MAX_FILES = 5;
const MAX_BYTES = 10 * 1024 * 1024;
/** A picture past these goes smaller: the models take no more. */
const BIG_BYTES = 3_500_000;
const BIG_SIDE = 7_900;
const SMALLER_SIDE = 2_000;
/** Twice what it is drawn at. */
const THUMB = 88;
/** Told once that Ferlo cannot see a password in a picture. */
const TOLD = "ferlo.attach.told";

interface Draft {
  /** Claude Code's or Codex's own chat: it opens files itself. */
  agent: boolean;
  files: Attached[];
  /** On their way to Ferlo's folder. */
  busy: number;
  error: string | null;
  /** What the first picture waits for: your click under the warning. */
  waits: (() => void) | null;
  /** A file "+" picked that goes as its path. */
  path: ((path: string) => void) | null;
}

const drafts = new Map<string, Draft>();
/** Each picture's thumbnail; `""` while it is read, or when it is gone. */
const thumbs = new Map<string, string>();
/** Brought by `attachPut`: the conversation they came from has them too, so × leaves their copy. */
const shared = new Set<string>();
let redraw = (): void => undefined;
let picking = false;

/** The system's picker is open: what takes the keys is not a click elsewhere. */
export const attachPicking = (): boolean => picking;

const draftOf = (key: string): Draft => {
  let draft = drafts.get(key);
  if (!draft) drafts.set(key, draft = { agent: false, files: [], busy: 0, error: null, waits: null, path: null });
  return draft;
};

export const attached = (key: string): Attached[] => [...(drafts.get(key)?.files ?? [])];

/** What goes: your words, or, with files alone, "look at this". */
export const withFiles = (key: string, text: string): string => text.trim() || (attached(key).length > 0 ? t("att.look") : "");

/** Sent: `files` leave the message (one added meanwhile stays). */
export function attachSent(key: string, files: readonly Attached[]): void {
  const draft = drafts.get(key);
  if (!draft) return;
  draft.files = draft.files.filter((file) => !files.some((one) => one.id === file.id));
  draft.error = null;
}

/** Whether `files` fit in the message under `key` with what it has; one already there counts once. */
export const attachFits = (key: string, files: readonly Attached[]): boolean => new Set([...attached(key), ...files].map((file) => file.id)).size <= MAX_FILES;

/** `files` in the message under `key`, as they are: it could not go from where it was. */
export function attachPut(key: string, files: readonly Attached[]): void {
  const draft = draftOf(key);
  for (const file of files) {
    if (draft.files.length >= MAX_FILES || draft.files.some((one) => one.id === file.id)) continue;
    shared.add(file.id);
    draft.files.push(file);
  }
}

/** Whether the message may go now; the first with a picture or a PDF asks once, then calls `go`. */
export function attachReady(key: string, go: () => void): boolean {
  const draft = drafts.get(key);
  if (!draft) return true;
  if (draft.busy > 0) return false;
  if (draft.files.every((file) => file.kind === "text") || localStorage.getItem(TOLD) !== null) return true;
  draft.waits = go;
  redraw();
  return false;
}

/** Why a message with files did not go; none for another reason. */
export function attachError(code: string): string | null {
  switch (code) {
    case "kind": return t("att.err.kind");
    case "too-big": return t("att.err.tooBig");
    case "too-much": return t("att.err.tooMuch");
    case "many": return t("att.err.many");
    case "gone": return t("att.err.gone");
    case "codex-pdf": return t("att.err.codexPdf");
    default: return null;
  }
}

const load = (src: string): Promise<HTMLImageElement> => new Promise((done, failed) => {
  const image = new Image();
  image.onload = () => done(image);
  image.onerror = () => failed(new Error("kind"));
  image.src = src;
});

function drawn(image: HTMLImageElement, width: number, height: number, scale: number): HTMLCanvasElement {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const pen = canvas.getContext("2d");
  if (pen) {
    // A JPEG has no see-through: white under it, not black.
    pen.fillStyle = "white";
    pen.fillRect(0, 0, width, height);
    const [w, h] = [image.naturalWidth * scale, image.naturalHeight * scale];
    pen.drawImage(image, (width - w) / 2, (height - h) / 2, w, h);
  }
  return canvas;
}

/** Its thumbnail made; `file` itself, or a smaller copy in its place when it is too big for a model. */
async function seen(file: Attached, agent: boolean, resize: boolean): Promise<Attached> {
  if (file.kind !== "image") return file;
  thumbs.set(file.id, "");
  const src = await api.attachImage(file.id);
  const image = await load(src);
  const [w, h] = [image.naturalWidth, image.naturalHeight];
  let kept = file;
  if (resize && (src.length * 0.75 > BIG_BYTES || Math.max(w, h) > BIG_SIDE)) {
    const scale = Math.min(1, SMALLER_SIDE / Math.max(w, h));
    const canvas = drawn(image, Math.max(1, Math.round(w * scale)), Math.max(1, Math.round(h * scale)), scale);
    const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, "image/jpeg", 0.88));
    if (blob) {
      kept = await api.attachAdd(new Uint8Array(await blob.arrayBuffer()), `${file.name.replace(/\.[^.]*$/, "")}.jpg`, agent);
      void api.attachRemove(file.id).catch(() => undefined);
    }
  }
  thumbs.set(kept.id, drawn(image, THUMB, THUMB, Math.max(THUMB / w, THUMB / h)).toDataURL("image/jpeg", 0.8));
  return kept;
}

/** One brought into the message under `key`; a place in it is taken at once. */
async function take(key: string, bring: () => Promise<Attached>): Promise<void> {
  const draft = draftOf(key);
  if (draft.files.length + draft.busy >= MAX_FILES) {
    draft.error = "many";
    redraw();
    return;
  }
  draft.busy++;
  redraw();
  try {
    const file = await bring();
    const kept = await seen(file, draft.agent, true).catch((why: unknown) => {
      void api.attachRemove(file.id).catch(() => undefined);
      throw why;
    });
    draft.files.push(kept);
  } catch (why) {
    draft.error = why instanceof Error ? why.message : String(why);
  }
  draft.busy--;
  redraw();
}

function addFiles(key: string, files: readonly File[]): void {
  draftOf(key).error = null;
  for (const file of files) {
    void take(key, async () => {
      // Said before it is read: a video could be gigabytes.
      if (file.size > MAX_BYTES) throw new Error("too-big");
      return api.attachAdd(new Uint8Array(await file.arrayBuffer()), file.name, draftOf(key).agent);
    });
  }
}

async function pick(key: string): Promise<void> {
  const draft = draftOf(key);
  if (picking) return;
  draft.error = null;
  picking = true;
  const room = MAX_FILES - draft.files.length - draft.busy;
  // Rust copies them once picked: the message waits for them too.
  draft.busy++;
  try {
    const picked = await api.attachPick(draft.agent, room).finally(() => {
      draft.busy--;
    });
    draft.error = picked.error;
    for (const path of picked.paths) draft.path?.(path);
    await Promise.all(picked.added.map((file) => take(key, () => Promise.resolve(file))));
  } catch (why) {
    draft.error = String(why);
  } finally {
    // The keys come back a moment after the picker goes.
    window.setTimeout(() => {
      picking = false;
    }, 300);
  }
  redraw();
}

/** What `file` is, small: its picture, or its kind. */
function face(file: Attached): HTMLElement {
  const thumb = thumbs.get(file.id);
  if (file.kind === "image" && thumb === undefined) {
    void seen(file, false, false).catch(() => undefined).then(() => redraw());
  }
  if (!thumb) return el("span", "att-kind", t(`att.kind.${file.kind}`));
  const image = document.createElement("img");
  image.src = thumb;
  image.alt = "";
  return image;
}

/** The files of a message sent, above its words; none, nothing. */
export function attachedNode(files: readonly Attached[] | undefined): HTMLElement[] {
  if (!files || files.length === 0) return [];
  const node = el("div", "att-list att-list--sent");
  for (const file of files) {
    const one = el("span", "att");
    one.title = file.name;
    one.append(face(file), el("small", undefined, file.name));
    node.append(one);
  }
  return [node];
}

/** The message's files, each with its ×; what failed; and the first picture's warning. */
function strip(key: string, draft: Draft): HTMLElement[] {
  const out: HTMLElement[] = [];
  if (draft.files.length + draft.busy > 0) {
    const list = el("div", "att-list");
    for (const file of draft.files) {
      const one = el("span", "att");
      one.title = file.name;
      const off = keepFocus(button("att-off", "×", () => {
        draft.files = draft.files.filter((had) => had !== file);
        draft.waits = null;
        draft.error = null;
        if (!shared.has(file.id)) void api.attachRemove(file.id).catch(() => undefined);
        redraw();
      }), `att off ${file.id}`);
      off.setAttribute("aria-label", t("att.remove", file.name));
      one.append(face(file), el("small", undefined, file.name), off);
      list.append(one);
    }
    if (draft.busy > 0) list.append(el("span", "att att--busy", t("att.busy")));
    out.push(list);
  }
  if (draft.error !== null) out.push(el("div", "ask-error", attachError(draft.error) ?? t("att.err.other")));
  if (draft.waits) {
    const go = draft.waits;
    const box = el("div", "ask-trust att-warn");
    const acts = el("div", "actions");
    acts.append(keepFocus(button("btn-allow", t("att.warn.yes"), () => {
      localStorage.setItem(TOLD, "1");
      draft.waits = null;
      go();
      redraw();
    }), `att yes ${key}`), button("btn-neutral", t("common.cancel"), () => {
      draft.waits = null;
      redraw();
    }));
    box.append(el("b", undefined, t("att.warn.title")), el("p", undefined, t("att.warn.text")), acts);
    out.push(box);
  }
  return out;
}

/**
 * `field`, where a message under `key` is written, takes files: what is
 * pasted in it or dropped on its chat. Answers its "+" and what goes above
 * it. `path`: an agent's chat, and where a file it opens itself goes.
 */
export function attaches(field: HTMLElement, key: string, path?: (path: string) => void): { plus: HTMLButtonElement; strip: HTMLElement[] } {
  const draft = draftOf(key);
  draft.agent = path !== undefined;
  draft.path = path ?? null;
  field.dataset.attach = key;
  const plus = keepFocus(button("att-plus", "+", () => void pick(key)), `att plus ${key}`);
  plus.title = t("att.add");
  plus.setAttribute("aria-label", plus.title);
  return { plus, strip: strip(key, draft) };
}

const filesIn = (data: DataTransfer | null): boolean => data?.types.includes("Files") ?? false;

/** The chat a file over the island goes to: the one under it, else the one in sight. */
function fieldFor(target: EventTarget | null): HTMLElement | null {
  const under = target instanceof Element ? target.closest<HTMLElement>("[data-attach]") : null;
  return under ?? document.querySelector<HTMLElement>("[data-attach]");
}

/** Once, as the island begins; `open`: a file held over it while folded opens the chat it folded on. */
export function startAttaching(rerender: () => void, open: () => void): void {
  redraw = rerender;
  window.addEventListener("paste", (event) => {
    const target = event.target instanceof Element ? event.target.closest<HTMLElement>("[data-attach]") : null;
    const data = event.clipboardData;
    // Several lines are somebody's text, not an order of yours; what you go on to write is.
    const words = data?.getData("text/plain") ?? "";
    if (target?.dataset.attach && words.trim().includes("\n")) putIn(target.dataset.attach, words);
    // Cells copied bring their picture too: the words are what you meant.
    if (!target?.dataset.attach || !data || data.files.length === 0 || data.types.includes("text/plain")) return;
    event.preventDefault();
    addFiles(target.dataset.attach, [...data.files]);
  });
  const over = (on: boolean): void => {
    document.body.classList.toggle("att-over", on);
  };
  window.addEventListener("dragenter", (event) => {
    if (filesIn(event.dataTransfer) && !fieldFor(null)) open();
  });
  window.addEventListener("dragover", (event) => {
    if (!filesIn(event.dataTransfer)) return;
    // Never the page's own: it would show the file in the island's place.
    event.preventDefault();
    const field = fieldFor(event.target);
    if (event.dataTransfer) event.dataTransfer.dropEffect = field ? "copy" : "none";
    over(field !== null);
  });
  window.addEventListener("dragleave", (event) => {
    if (event.relatedTarget === null) over(false);
  });
  window.addEventListener("drop", (event) => {
    if (!filesIn(event.dataTransfer)) return;
    event.preventDefault();
    over(false);
    const key = fieldFor(event.target)?.dataset.attach;
    if (key && event.dataTransfer) addFiles(key, [...event.dataTransfer.files]);
  });
}
