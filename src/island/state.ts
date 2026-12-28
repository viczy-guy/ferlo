import type { GithubStatus, BotItem, IslandPosition, Snapshot, TalkModel, UpdateStatus } from "../shared/ipc";
import type { Mascot } from "../shared/mascots";
import type { Tone } from "./notch";
import type { NewSection } from "./catalog/catalog";
import type { Teller } from "./out/who";
import { type Arrivals, EMPTY } from "./notices/arrivals";
import type { Section } from "./side/side";
import { SIDE_NORMAL } from "./side/width";
import { NEWS_ID } from "./tour/plan";

/** The open island as it comes: `OPEN_SIZE` in ferlo-core's placement. */
export const OPEN_SIZE: [number, number] = [660, 600];

/** The view state written by more than one part of the island, or by main.ts, which nothing imports: an imported `let` cannot be set from another file. */
export const isle = {
  /** The open island's size, as its grip left it (#221) or as it comes. */
  openSize: OPEN_SIZE as [number, number],
  snapshot: { sessions: [], approvals: [] } as Snapshot,
  github: null as GithubStatus | null,
  updates: null as UpdateStatus | null,
  mascot: "eyes" as Mascot,
  position: "top" as IslandPosition,
  /** It can be dragged along its edge (#184); Rust says where. */
  draggable: true,
  /** The small island picked in Settings: it shows only beside the camera, folded. */
  smallIsland: true,
  /** The pointer came to the small island's cover: the mini player is under it, instead of the talk. */
  mini: false,
  /** The mini player was opened over the talk: the island stays as wide (21/12). */
  miniWide: false,
  soundReady: false,
  /** `null` until Rust answers. */
  hooksInstalled: null as boolean | null,
  /** Installed by an older Ferlo (Home tells, 19/12). */
  hooksOld: false,
  /** The link with the agents is down (decision 51): Home says so until it is back. */
  linkDown: false,
  /** A new install's first steps (#264): on Home until "Later", or all done. */
  steps: false,
  /** A new install, told by Rust: the first steps open once the opening goes and somebody looks. */
  stepsOwed: false,
  /** The island opened itself (the first steps, #264; the update's question asked from Settings, #265): once they close, it lets go. */
  pinnedByItself: false,
  /** The question before updating over the island's conversations (#265), on top of Home until answered or the island folds. */
  updateAsk: false,
  /** The pointer is over the island (or left it less than `HIDE_DELAY_MS` ago). */
  hovered: false,
  /** The closed island was clicked: the talk with Ferlo is open under it (23/12), until Esc, ×, a click elsewhere or the next click, which opens the island. */
  talkOpen: false,
  /** The talk just opened, or came back after the mini player: its line takes the keys. */
  talkFocus: false,
  hideTimer: undefined as number | undefined,
  /** Who was out of the island at the last draw of the closed island (19/12): it comes out once, and the mascot goes back once. */
  toldBy: null as Teller | null,
  /** The card whose critter came out: it comes out once per card. */
  cardOut: null as string | null,
  /** Counts the clicks elsewhere: one during a send means the island stays folded once it went. */
  talkTurn: 0,
  /** What the folded island shows, or `null` while unfolded. */
  folded: null as string | null,
  /**
   * What the folded island says (#131): the phrase on screen, those waiting
   * their turn, and the groups of notices alike still open (#258).
   */
  arrivals: EMPTY as Arrivals,
  /** Ends the phrase on screen: set while one is drawn. */
  sayTimer: undefined as number | undefined,
  idleTimer: undefined as number | undefined,
  /** Ferlo's model (Settings → Intelligence, or his page, 23/12); "none": only what it understands by itself. */
  talkModel: "haiku" as TalkModel,
  /** "Ele fala sozinho" (21/12): the mascot's own lines, on unless turned off. */
  talksOn: true,
  /** The news last walked through (22/12): until the preferences are read, seen. */
  newsSeen: NEWS_ID as string | null,
  /** Whether the first conversation is over (23/12). */
  youMet: true,
  /** What the mascot says once a balloon's work is done ("✓ Permitido uma vez."), on the next draw. */
  sayNext: null as string | null,
  /** The ObsidianBot just answered: its kid says so (F38) until seen or put away. */
  obsSaid: null as { item: BotItem; until: number } | null,
  /** Notices alike join until you look (#258): Settings → Notices & sounds. */
  joinNotices: true,
  tone: "gray" as Tone,
  /** The color rose, or a phrase came: the next mascot drawn reacts to it, once; `good`, it hops. */
  bounce: null as { tone: Exclude<Tone, "gray"> | "pink"; good?: boolean } | null,
  /**
   * Nobody is looking (#157): the screen is locked, the mouse and the keyboard
   * rested ten minutes, or the computer slept. Nothing rings or speaks then.
   */
  away: false,
  /** Back, and something came: one soft sound and the mascot's jump are owed. */
  welcomeOwed: false,
  /** A card came while nobody was looking: its sound rings once somebody is back. */
  cardWhileAway: false,
  /** The notch was drawn once since nobody is looking; it then waits as it is. */
  awayDrawn: false,
  /** The request the box just sent (#263): its conversation is outlined in the list until the box opens again or the island folds. */
  justSent: null as string | null,
  /** The section the open island shows; `null` while it is closed (the pill, the peek, a card). */
  view: null as Section | null,
  /** The section just changed: it comes in once, softly. */
  entering: false,
  /** What a click led to, by its key or its address: lit for a moment where it is, and scrolled to once. */
  lit: new Set<string>(),
  scrollToLit: false,
  /** The pull request open in PRs, by its address. */
  prOpen: null as string | null,
  /** It just opened there: it comes into view whole. */
  scrollToPull: false,
  /** A line of Home, or a task, led here: "‹ Home" goes back. */
  cameFrom: null as "notices" | "tasks" | "catalog" | NewSection | null,
  /** Answer clicked on Home (21/12), for a conversation the island runs: its reply box takes the keys if drawn this soon. */
  replyAt: 0,
  /** When Home was last drawn since the island opened: what it showed is not new the next time. */
  homeAt: null as number | null,
  /** The sidebar's width, as its line left it. */
  sideNow: SIDE_NORMAL,
  /** The Atlantis card open: its pull request's URL; "" once the user closed it. */
  focus: null as string | null,
  /** The card just picked comes into view once drawn. */
  scrollToFocus: false,
  /** The click that ends a drag is not a click on the island; the next press is. */
  swallowClick: false,
  /** The look at the pointer under way: a newer one, or a fold, ends it. */
  watchTurn: 0,
  /** The pointer's comings and goings: a look at where it came in, answered after it left or the island folded, opens nothing. */
  hoverTurn: 0,
};
