/**
 * The cube (22/12), Ferlo's own mascot: a deep box seen from the front and a
 * little from above, as the prototype's tab "4 · Mascote novo". CSS 3D faces,
 * no image and no library. Its screen holds the eyes the lively mascot moves
 * (`m-look`, `m-lid`); its states, moods and moves are classes on the root
 * (`q-work`, `q-wait`, `q-fail`, `asleep`, `arrive`, `come`…), drawn by
 * src/theme/mascot.css.
 */

import { el } from "./dom";
import { type Hat, HAT_BLOCKS } from "./mascot-hats";

/** The cube's edge, of the mascot's width: its front face as the flat drawing's (mascot-designs.ts). */
const EDGE = 0.35;
/** What the cube takes of its width beside others: its middle, the rest is room for its leaning (mascot.css's margins). */
export const CUBE_SEAT = 0.56;
/** Below this width the smoke, the sparks, the rings and the "!" are noise: only the screen tells. */
const EXTRAS_MIN_W = 56;

const SVG = "http://www.w3.org/2000/svg";
const px = (n: number): string => `${+n.toFixed(2)}px`;

function svgNode<K extends keyof SVGElementTagNameMap>(tag: K, attrs: Record<string, string | number>): SVGElementTagNameMap[K] {
  const node = document.createElementNS(SVG, tag);
  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, String(v));
  return node;
}

/** A face: `w` × `h` around the block's middle, turned by `transform`. */
function face(className: string, w: number, h: number, transform: string, round: number): HTMLElement {
  const f = el("i", className);
  f.style.cssText = `width:${px(w)};height:${px(h)};margin:${px(-h / 2)} 0 0 ${px(-w / 2)};transform:${transform};border-radius:${px(round)}`;
  return f;
}

/**
 * A block centered at (x, y, z), `w` × `h` × `d` px (y down, z toward you), in
 * `color` (a token) shaded per side. No bottom: it is never seen from below.
 */
function block(x: number, y: number, z: number, w: number, h: number, d: number, color: string, extra = "", front?: Node, round = 0, tilt = ""): HTMLElement {
  const box = el("div", `cq-box ${extra}`.trim());
  box.style.transform = `translate3d(${px(x)}, ${px(y)}, ${px(z)})${tilt}`;
  box.style.setProperty("--c", color);
  const fr = face("cq-fr", w, h, `translateZ(${px(d / 2)})`, round);
  if (front) fr.append(front);
  box.append(
    fr,
    face("cq-bk", w, h, `rotateY(180deg) translateZ(${px(d / 2)})`, round),
    face("cq-r", d, h, `rotateY(90deg) translateZ(${px(w / 2)})`, round),
    face("cq-l", d, h, `rotateY(-90deg) translateZ(${px(w / 2)})`, round),
    face("cq-t", w, d, `rotateX(90deg) translateZ(${px(h / 2)})`, round),
  );
  return box;
}

/** A flat square facing you, for the antenna's light and its burnt tip. */
function chip(x: number, y: number, size: number, className: string): HTMLElement {
  const holder = el("div", "cq-box");
  holder.style.transform = `translate3d(${px(x)}, ${px(y)}, 0)`;
  const tip = el("i", className);
  tip.style.cssText = `width:${px(size)};height:${px(size)};margin:${px(-size / 2)} 0 0 ${px(-size / 2)}`;
  holder.append(tip);
  return holder;
}

/** The front: the window's bar with its light, the screen with the eyes, the code it writes, and what breaks when it fails. */
function front(): DocumentFragment {
  const dent = svgNode("svg", { class: "cq-dent", viewBox: "0 0 100 100", preserveAspectRatio: "none", "aria-hidden": "true" });
  dent.append(
    svgNode("path", { class: "cq-chip", d: "M0 78L10 74L14 86L8 100L0 100Z" }),
    svgNode("path", { class: "cq-scratch", d: "M92 0L86 9L94 15L88 24", "vector-effect": "non-scaling-stroke" }),
  );
  const bar = el("div", "cq-bar");
  bar.append(el("i", "cq-dot"), el("i", "cq-dot"), el("i", "cq-led"));
  const screen = el("div", "cq-screen");
  const crack = svgNode("svg", { class: "cq-crack", viewBox: "0 0 100 100", preserveAspectRatio: "none", "aria-hidden": "true" });
  crack.append(svgNode("path", { d: "M72 14L60 33L68 41L52 58L58 69L45 94M60 33L42 28L31 42M68 41L86 50L92 70M52 58L33 63L22 80", "vector-effect": "non-scaling-stroke" }));
  const look = el("div", "m-look");
  const eyes = look.appendChild(el("div", "cq-eyes"));
  eyes.append(el("i", "cq-eye cq-l m-lid"), el("i", "cq-eye cq-r m-lid m-lid-r"));
  const code = el("div", "cq-code");
  code.append(el("i"), el("i"), el("i"));
  screen.append(el("div", "cq-static"), el("div", "cq-glitch"), el("i", "cq-x"), crack, look, code);
  const inside = el("div", "cq-face");
  inside.append(bar, screen);
  const all = document.createDocumentFragment();
  all.append(dent, inside);
  return all;
}

/** Over it, flat: the rings and the "!" of waiting, the smoke and the sparks of failing, the "z" of a nap. */
function effects(): HTMLElement {
  const fx = el("div", "cq-fx");
  const rings = fx.appendChild(el("div", "cq-rings"));
  rings.append(el("i"), el("i"));
  const smoke = fx.appendChild(el("div", "cq-smoke"));
  smoke.append(el("i"), el("i"), el("i"), el("i"));
  const sparks = fx.appendChild(el("div", "cq-sparks"));
  // Out of the bent antenna's tip, each its way and its moment.
  for (const [dx, dy, delay] of [[1, -1.4, 0], [1.6, -0.4, 0.25], [-0.6, -1.6, 0.5], [1.2, 0.6, 0.8], [-1.2, -0.8, 1.1], [0.4, -1.8, 1.35]] as const) {
    const spark = sparks.appendChild(el("b"));
    spark.style.cssText = `--dx:${dx};--dy:${dy};animation-delay:${delay}s`;
  }
  fx.append(el("span", "cq-bang", "!"), el("span", "cq-z", "z"));
  return fx;
}

/** What is on the cube's top: its hat, or its antenna, bent when it fails. */
function crownOf(S: number, hat: Hat | null): (HTMLElement | SVGElement)[] {
  const top = -S / 2;
  if (hat) {
    const small = S < EXTRAS_MIN_W * EDGE;
    return HAT_BLOCKS[hat].filter(([, , , , , , , detail]) => !small || !detail).map(([x, y, z, w, h, d, color]) => block(x * S, top + y * S, z * S, w * S, h * S, d * S, color));
  }
  return [
    block(0, top - 0.07 * S, 0, 0.06 * S, 0.14 * S, 0.06 * S, "var(--cube-stick)", "cq-ant"),
    chip(0, top - 0.18 * S, 0.14 * S, "cq-tip"),
    // Bent when it fails, its light burnt out.
    block(0.06 * S, top - 0.06 * S, 0, 0.06 * S, 0.14 * S, 0.06 * S, "var(--cube-stick)", "cq-bent", undefined, 0, " rotateZ(38deg)"),
    chip(0.13 * S, top - 0.12 * S, 0.11 * S, "cq-burnt"),
  ];
}

/** The user's hat, and the tops that wear it, dressed again in place when another is picked. */
let worn: Hat | null = null;
const tops = new Set<{ top: WeakRef<HTMLElement>; size: number; of: typeof crownOf }>();

export function wearHat(hat: Hat | null): void {
  if (hat === worn) return;
  worn = hat;
  for (const one of tops) {
    const top = one.top.deref();
    if (top) top.replaceChildren(...one.of(one.size, hat));
    else tops.delete(one);
  }
}

/** The hat on `topper`, drawn by `of`: `hat`, or the user's, that changes with their pick. */
function crown(topper: HTMLElement, size: number, hat: Hat | null | undefined, of: typeof crownOf): void {
  topper.append(...of(size, hat === undefined ? worn : hat));
  if (hat !== undefined) return;
  for (const one of tops) if (!one.top.deref()) tops.delete(one);
  tops.add({ top: new WeakRef(topper), size, of });
}

// ---- Its picture, for a preview (23/12) -----------------------------------------
// Each 3D face is a layer of its own for the graphics card: a page of hats had
// 1700, and froze. A preview that stands still is the same cube worked out once,
// flat, from the same place (mascot.css's `.cq` and `.cq-rot`), in one drawing.

const TILT = (22 * Math.PI) / 180;
/** How far it is seen from, in edges. */
const FAR = 7;
/** Its middle under the eye's, in edges: 53% of the height, against 50%. */
const UNDER = (0.03 * 0.6) / EDGE;

/** Where a point of the cube, in edges, falls on the picture. */
function flat(x: number, y: number, z: number): [number, number] {
  const near = FAR / (FAR - z * Math.cos(TILT) + y * Math.sin(TILT));
  return [x * near, (y * Math.cos(TILT) + z * Math.sin(TILT) + UNDER) * near - UNDER];
}

/** A block's faces that are seen: its top, its front and, off to a side, the one toward the middle. Shaded as mascot.css does. */
function blockPicture(S: number, x: number, y: number, z: number, w: number, h: number, d: number, color: string, round = 0): SVGElement[] {
  // Its edges, and each in by the rounding, which the outline gives back.
  const [L, R, T, N] = [x - w / 2, x + w / 2, y - h / 2, z + d / 2];
  const [l, r, t, b, n, f] = [L + round, R - round, T + round, y + h / 2 - round, N - round, z - d / 2 + round];
  const side = (points: [number, number, number][], fill: string): SVGElement => {
    const shape = svgNode("path", { d: `M${points.map((p) => flat(...p).map((v) => (v * S).toFixed(2)).join(" ")).join("L")}Z`, "stroke-linejoin": "round", "stroke-width": Math.max(0.3, 2 * round * S).toFixed(2) });
    shape.style.fill = shape.style.stroke = fill;
    return shape;
  };
  const mix = (shade: string): string => `color-mix(in oklab, ${color}, ${shade})`;
  return [
    ...(L > 0 ? [side([[L, t, f], [L, t, n], [L, b, n], [L, b, f]], mix("var(--black) 16%"))] : []),
    ...(R < 0 ? [side([[R, t, f], [R, t, n], [R, b, n], [R, b, f]], mix("var(--black) 26%"))] : []),
    side([[l, T, f], [r, T, f], [r, T, n], [l, T, n]], mix("var(--white) 22%")),
    side([[l, t, N], [r, t, N], [r, b, N], [l, b, N]], color),
  ];
}

function picture(...shapes: SVGElement[]): SVGElement {
  const svg = svgNode("svg", { class: "cq-pic", width: 1, height: 1, "aria-hidden": "true" });
  svg.append(...shapes);
  return svg;
}

/** `crownOf`, flat. */
function crownPicture(S: number, hat: Hat | null): (HTMLElement | SVGElement)[] {
  if (hat) {
    const small = S < EXTRAS_MIN_W * EDGE;
    return [picture(...HAT_BLOCKS[hat].filter((one) => !small || !one[7]).flatMap(([x, y, z, w, h, d, color]) => blockPicture(S, x, y - 0.5, z, w, h, d, color)))];
  }
  const stick = svgNode("g", { class: "cq-ant" });
  stick.append(...blockPicture(S, 0, -0.57, 0, 0.06, 0.14, 0.06, "var(--cube-stick)"));
  const [bx, by] = flat(0.06, -0.56, 0);
  const bent = svgNode("g", { class: "cq-bent", transform: `rotate(38 ${(bx * S).toFixed(2)} ${(by * S).toFixed(2)})` });
  bent.append(...blockPicture(S, 0.06, -0.56, 0, 0.06, 0.14, 0.06, "var(--cube-stick)"));
  const light = (x: number, y: number, size: number, className: string): HTMLElement => {
    const [fx, fy] = flat(x, y, 0);
    const holder = chip(0, 0, size * S, className);
    holder.style.transform = `translate(${px(fx * S)}, ${px(fy * S)})`;
    return holder;
  };
  return [picture(stick, bent), light(0, -0.68, 0.14, "cq-tip"), light(0.13, -0.62, 0.11, "cq-burnt")];
}

/** The cube's front, flat: as wide as its middle is seen. */
function facePicture(S: number): HTMLElement {
  const [[x1, y1], [x2, y2]] = [flat(0.54, -0.5, 0.5), flat(0.54, 0.5, 0.5)];
  const face = el("div", "cq-front");
  face.style.cssText = `left:${px((-(x1 + x2) / 2) * S)};top:${px(y1 * S)};width:${px((x1 + x2) * S)};height:${px((y2 - y1) * S)}`;
  face.append(front());
  return face;
}

/** `cubeParts`, for a preview that stands still: its states and moods, none of its moves. */
export function cubePicture(w: number, hat?: Hat | null): ReturnType<typeof cubeParts> {
  const S = w * EDGE;
  const topper = el("div", "cq-top");
  crown(topper, S, hat, crownPicture);
  const rot = el("div", "cq-rot");
  rot.append(picture(...blockPicture(S, 0, 0, 0, 1.08, 1, 1, "var(--cube-body)", 0.07)), facePicture(S), topper);
  const scene = el("div", "cq");
  scene.append(rot);
  return { scene, fx: effects(), size: S, tiny: w < EXTRAS_MIN_W };
}

/**
 * The cube's scene, `w` px wide as any mascot (its root is `w` × 0.6 `w`),
 * and its effects; in the user's hat, or in `hat` (a preview's; `null`, none).
 */
export function cubeParts(w: number, hat?: Hat | null): { scene: HTMLElement; fx: HTMLElement; size: number; tiny: boolean } {
  const S = w * EDGE;
  // Three holders, each its own transform: the lean toward the mouse, a move's twirl (and its tilt when it failed), what it does now and then at rest (`fidget`).
  const turn = el("div", "cq-turn");
  // What sits on top (the antenna, or a hat) springs a beat after the body, from the top's middle (mascot.css).
  const topper = el("div", "cq-top");
  turn.append(block(0, 0, 0, S * 1.08, S, S, "var(--cube-body)", "", front(), S * 0.07), topper);
  crown(topper, S, hat, crownOf);
  const spin = el("div", "cq-spin");
  spin.append(turn);
  const rot = el("div", "cq-rot");
  rot.append(spin);
  const scene = el("div", "cq");
  scene.append(rot);
  return { scene, fx: effects(), size: S, tiny: w < EXTRAS_MIN_W };
}
