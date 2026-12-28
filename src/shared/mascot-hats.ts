/**
 * The cube's hats (23/12), in blocks as the cube itself: each block's middle
 * and size in cube edges, from the middle of the cube's top (y down, z toward
 * you). The colors are tokens; the user's pick (`--cube-hat`) takes the
 * place of a hat's own.
 */

export const HATS = ["cap", "top", "crown", "helmet", "party", "phones", "santa", "tree", "snow"] as const;
export type Hat = (typeof HATS)[number];
/** Theirs are the season's colors: no pick changes them. */
export const FIXED_HATS: readonly Hat[] = ["santa", "tree", "snow"];

/** x, y, z, width, height, depth, color; `detail` is left out where the cube is too small to show it. */
export type HatBlock = readonly [x: number, y: number, z: number, w: number, h: number, d: number, color: string, detail?: "detail"];

/** A hat's own color, or the pick, lighter (up to 100) or darker (down to -100). */
const own = (hat: Hat, shade = 0): string => {
  const color = `var(--cube-hat, var(--hat-${hat}))`;
  return shade === 0 ? color : `color-mix(in oklab, ${color}, var(--${shade > 0 ? "white" : "black"}) ${Math.abs(shade)}%)`;
};
const c = (name: string): string => `var(--hat-${name})`;

export const HAT_BLOCKS: Record<Hat, readonly HatBlock[]> = {
  cap: [
    [0, -0.1, -0.04, 0.92, 0.2, 0.84, own("cap")],
    [0, -0.24, -0.06, 0.66, 0.1, 0.6, own("cap", 10)],
    [0, -0.03, 0.6, 0.74, 0.06, 0.34, own("cap", -16)],
    [0, -0.31, -0.06, 0.1, 0.05, 0.1, own("cap", -26), "detail"],
  ],
  top: [
    [0, -0.03, 0, 1.16, 0.06, 1.06, own("top")],
    [0, -0.12, 0, 0.72, 0.12, 0.66, c("red")],
    [0, -0.36, 0, 0.7, 0.38, 0.64, own("top", 8)],
  ],
  crown: [
    [0, -0.08, 0, 0.84, 0.16, 0.8, own("crown")],
    ...([[-0.34, 0.344], [0, 0.344], [0.34, 0.344], [-0.34, -0.344], [0, -0.344], [0.34, -0.344]] as const).map(([x, z]): HatBlock => [x, -0.23, z, 0.14, 0.16, 0.1, own("crown", 12)]),
    [-0.24, -0.08, 0.41, 0.08, 0.08, 0.03, c("ruby"), "detail"],
    [0, -0.08, 0.41, 0.1, 0.1, 0.03, c("sapphire"), "detail"],
    [0.24, -0.08, 0.41, 0.08, 0.08, 0.03, c("jade"), "detail"],
  ],
  helmet: [
    [0, -0.03, 0.05, 1.14, 0.06, 1.12, own("helmet", -12)],
    [0, -0.14, 0, 0.9, 0.18, 0.84, own("helmet")],
    [0, -0.28, 0, 0.64, 0.1, 0.6, own("helmet", 12)],
    [0, -0.22, 0, 0.14, 0.26, 0.87, own("helmet", -8), "detail"],
  ],
  party: [
    [0, -0.06, 0, 0.62, 0.13, 0.56, own("party")],
    [0, -0.19, 0, 0.48, 0.13, 0.43, c("gold")],
    [0, -0.32, 0, 0.34, 0.13, 0.31, own("party")],
    [0, -0.45, 0, 0.2, 0.13, 0.18, c("gold")],
    [0, -0.6, 0, 0.16, 0.14, 0.16, c("sapphire")],
  ],
  phones: [
    [0, -0.09, 0, 1.2, 0.08, 0.16, c("band")],
    [-0.6, 0.14, 0, 0.07, 0.46, 0.14, c("band")],
    [0.6, 0.14, 0, 0.07, 0.46, 0.14, c("band")],
    [-0.62, 0.52, 0, 0.15, 0.42, 0.4, own("phones")],
    [0.62, 0.52, 0, 0.15, 0.42, 0.4, own("phones")],
  ],
  santa: [
    [0.02, -0.07, 0, 0.98, 0.14, 0.9, c("fur")],
    [0.04, -0.21, -0.02, 0.8, 0.15, 0.72, c("red")],
    [0.09, -0.35, -0.04, 0.6, 0.14, 0.55, c("red")],
    [0.17, -0.47, -0.05, 0.4, 0.12, 0.4, c("red")],
    [0.3, -0.55, -0.05, 0.24, 0.1, 0.26, c("red")],
    [0.44, -0.55, -0.05, 0.14, 0.1, 0.18, c("red"), "detail"],
    [0.56, -0.52, -0.05, 0.17, 0.17, 0.17, c("fur")],
  ],
  tree: [
    [0, -0.05, 0, 0.22, 0.1, 0.22, c("trunk")],
    [0, -0.17, 0, 0.9, 0.14, 0.8, c("pine")],
    [0, -0.31, 0, 0.66, 0.14, 0.6, c("pine-light")],
    [0, -0.44, 0, 0.44, 0.13, 0.4, c("pine")],
    [0, -0.55, 0, 0.24, 0.11, 0.22, c("pine-light")],
    [0, -0.65, 0, 0.12, 0.12, 0.12, c("gold")],
    [-0.3, -0.21, 0.41, 0.07, 0.07, 0.02, c("ruby"), "detail"],
    [0.22, -0.35, 0.31, 0.07, 0.07, 0.02, c("gold"), "detail"],
    [0.06, -0.48, 0.21, 0.06, 0.06, 0.02, c("sapphire"), "detail"],
  ],
  snow: [
    [0, -0.05, 0, 1.13, 0.1, 1.05, c("fur")],
    [-0.36, 0.08, 0.51, 0.16, 0.16, 0.04, c("fur"), "detail"],
    [0.12, 0.06, 0.51, 0.12, 0.12, 0.04, c("fur"), "detail"],
    [0.42, 0.1, 0.51, 0.09, 0.2, 0.04, c("fur"), "detail"],
  ],
};
