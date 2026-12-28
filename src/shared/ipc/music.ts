export const MUSIC_EVENT = "ferlo://music";
export interface MusicTrack {
  id: string;
  name: string;
  artist: string;
  album: string;
  /** 0 when Spotify did not say. */
  ms: number;
  /** Where its small cover is: `musicCovers` brings it. */
  cover: string | null;
}
/** As `ferlo_core::music::Repeat`. */
export const REPEATS = ["off", "list", "one"] as const;
export type MusicRepeat = (typeof REPEATS)[number];
/** As `MusicView` in src-tauri's music.rs (#314). */
export interface MusicView {
  installed: boolean;
  running: boolean;
  /** Whether the Mac lets Ferlo ask things of Spotify. */
  access: "allowed" | "ask" | "asking" | "denied";
  /** The last thing asked of it had no answer. */
  silent: boolean;
  opening: boolean;
  /** As of `at`. */
  now: { playing: boolean; track: MusicTrack | null; position: number; at: number };
  /** `null` until it was asked. */
  volume: number | null;
  shuffle: boolean | null;
  repeat: MusicRepeat;
  cover: string | null;
  /** The song it is of, once it came or there is none. */
  cover_of: string | null;
  played: MusicTrack[];
  /** Of those, the ones a skip went over (#316). */
  skipped: string[];
  bytes: number | null;
}
export type MusicAsk =
  | { do: "play" | "pause" | "next" | "previous" }
  | { do: "seek"; ms: number }
  | { do: "volume"; level: number }
  | { do: "repeat"; mode: MusicRepeat }
  | { do: "shuffle"; on: boolean }
  /** One that played; or one of `list`, which goes on from it. */
  | { do: "track"; id: string; list?: string }
  /** On to a song `by` places ahead, `past` times the same one on the way. */
  | { do: "skip"; to: string; by: number; past: number };
export type MusicChoice = "shown" | "bars" | "window" | "closes";

export const MUSIC_SITE_EVENT = "ferlo://music-site";
/** Where Spotify's site sends you back to: what you register with your app there. `back` in ferlo-core's music/site.rs. */
export const MUSIC_BACK = "http://127.0.0.1:8888/callback";
/** As `List` in ferlo-core's music/site.rs. */
export interface MusicList {
  uri: string;
  kind: "playlist" | "album" | "liked";
  name: string | null;
  total: number;
  read: number;
}
/**
 * As `Song` in ferlo-core's music/roll.rs: asked for in its list, gone on to,
 * or asked for alone. With no `id`, a file of yours: nobody else can ask for it.
 */
export interface RollSong extends MusicTrack {
  by: "list" | "skip" | "alone";
}
/** What played, the song on (`at`) and what comes next. */
export interface MusicRoll {
  songs: RollSong[];
  at: number | null;
}
/** As `SiteView` in src-tauri's music/site.rs (#315). */
export interface MusicSite {
  /** Your app there; not a secret. */
  client: string | null;
  link: "off" | "entering" | "on";
  list: MusicList | null;
  roll: MusicRoll;
  /** You signed in before Ferlo asked to read what comes next. */
  again: boolean;
  loading: boolean;
  problem: "single" | "own" | "refused" | "busy" | "offline" | "locked" | "over" | null;
  /** What Spotify's site said of a refusal, in its words. */
  said: string | null;
}
