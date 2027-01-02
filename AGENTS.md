# Ferlo — guide for AI coding agents

Ferlo is a Tauri 2 desktop app (macOS, Windows, Linux): a small island at the
top of the screen that shows AI coding agent sessions and lets the user approve
permissions and answer questions. Read `docs/SPEC.md` before changing behavior.

## Where things are

- `crates/ferlo-core/` — domain logic (events, sessions, approvals, diffs, hook
  merge). Pure Rust: no I/O, no Tauri. Everything here is unit-tested.
- `crates/cortex-hook/` — the relay agents call on every hook event.
- `src-tauri/` — the Tauri shell (`cortex-app`): socket server, state, file I/O,
  OS integration, commands.
- `src/` — the island UI (strict TypeScript, no framework). `src/shared/ipc.ts`
  is the only place the UI calls Rust. Settings' pages (`src/settings/parts.ts`)
  are drawn inside the island: their CSS holds under `.kit` only.
- `docs/` — `SPEC.md` (how it behaves), `PROTOCOL.md` (for other agents to
  talk to Ferlo), `adr/` (decisions); `docs/visao/` is the product vision and
  phases, in Portuguese; `ROADMAP.md`, what is planned.

## Rules

- **Business logic lives in `ferlo-core`**, never in the UI or in `src-tauri`
  glue. If it can be a pure function, it is one, with tests.
- **No new dependencies** (Rust or npm) without being asked. Prefer 50 lines of
  code over a crate. Never add git dependencies.
- **The hook blocks only what the user chose** (#14): `cortex-hook` denies a
  tool call, or has the agent ask, only when a security note the user set to
  Bloquear or Perguntar holds it. The notes hold with Ferlo closed too. Any
  failure (no notes file, one unreadable, too big or invalid, an unknown
  agent), or Ferlo absent or slow when no note holds it, means exit 0 with no
  output. Loosening a security note is written on the page's click,
  with Desfazer after it (the maintainer's decision of 22/12); letting a
  blocked call run once is still asked by the system
  (`src-tauri/src/question.rs`).
- **Every text the user sees is in English and Portuguese** (#154): add its
  key to the same part of both tables (`src/shared/i18n/en/`, `pt/`) and draw
  it with `t()`;
  `npm run check` fails when a table misses a key. Atlantis resource names
  are in `KINDS` (`src/island/atlantis/plans.ts`), both languages too. Rust draws only
  the menu-bar item, a suggestion's kind in its issue
  title and the questions the system asks
  (`src-tauri/src/language.rs`), and the reason the relay gives an agent it
  blocks (`ferlo_core::protection::reason`); a
  fixed message it sends to the UI gets its Portuguese in `FROM_RUST` or
  `FROM_RUST_PATTERNS` (`src/shared/i18n/index.ts`), shown through `fromRust()`.
- **Hook payloads are untrusted**: validate in Rust; the UI sets dynamic data
  with `textContent` only (use `el()` from `src/shared/dom.ts`), never innerHTML
  (ESLint rejects it).
- **Never write to the user's files** (e.g. `~/.claude/settings.json`) outside
  the reviewed installer flow in `src-tauri/src/hooks.rs`. The three other
  changes move to the system's Trash, once the user confirmed: a stopped
  conversation (`src-tauri/src/transcripts/tidy.rs`, #262), what can be
  made again, in Cleanup (`src-tauri/src/cleanup.rs`, #310), and an empty
  note marked in Notas › Saúde (`src-tauri/src/notes/health.rs`, 21/12),
  only one still empty on disk then, inside the vault picked in Settings,
  never a hidden one nor through a link out of it. One reviewed
  exception writes (the user's decision of 20/12): `src-tauri/src/notes.rs`
  writes `.md` notes inside the Obsidian vault the user picked in Settings,
  never a hidden one nor through a link out of it, by temp file + rename,
  and only over what the island read; the ObsidianBot's Permitir (21/12)
  writes the tags it showed the same way and moves the notes it showed
  inside that vault (`src-tauri/src/notes/organize.rs`), never over a file;
  and, the user's decision of 23/12, does the changes it showed
  (`src-tauri/src/notes/ops.rs`): creates, rewrites, adds to, renames,
  moves, merges, splits and links notes and makes folders the same way,
  never over a file nor a note's text that changed since it was read,
  never the text of a note with a credential, and moves a note to delete
  to the system's Trash; its Desfazer (the user's decision of 02/01) takes
  back what it did the same way, never over a file nor a text changed since.
  In a conversation's folder (the user's decisions of 25/12; ADR 0006, 15
  and 16), two more, only on the user's order and never an agent's: **Edit**
  (`src-tauri/src/project.rs`) saves the text file on screen by temp file +
  rename, inside that folder, never through a link nor in `.git`, only while
  it still says what was opened; and **Create PR** (`src-tauri/src/pull.rs`)
  runs Git and `gh` to make the branch, the commit, the push and the pull
  request, never forced, never to a branch everyone shares, and only what was
  looked at for credentials.
- **What leaves the user less protected is asked by the system**
  (`src-tauri/src/question.rs`, #311), never only by a page; the one
  exception is loosening a security note, written on the page's click with
  Desfazer (the maintainer's decision of 22/12).
- Platform code is `cfg`-gated and must compile on macOS, Linux and Windows.
- Don't restyle or restructure what you were not asked to touch. Keep diffs small.
- Comments state constraints the code can't show — not what the next line does.

## How to work

- Read the code you are about to change, and its tests, before editing. Match
  the style already in the file.
- Smallest diff that does the job. Findings outside the task go in your final
  summary, not in the diff.
- Verify, don't assume. If a check cannot run in your sandbox (the
  `cortex-hook` socket test needs to bind a socket), say so explicitly — never
  report it as passed.
- If the task is ambiguous or looks wrong on anything touching security or
  user files, stop and say so in the summary instead of guessing.

## Names that still say Cortex

The app was called Cortex until 0.10. The code says Ferlo; what installed
copies and other programs point at keeps the old name, because changing it
breaks installs without a migration (#85): the bundle identifier, the data
folder, the relay `cortex-hook` and the program `cortex-app`, the socket and
pipe, the `CORTEX_*` variables, the `cortex_*` protocol fields, the
open-at-login entries and the `.cortex-backup-` files. Never rename one in
passing.

## Patterns in this codebase

- **Time is an argument.** Core functions take `now_ms: u64`; nothing in
  `ferlo-core` reads a clock. That is what makes the tests deterministic.
- **Untrusted input.** Parse leniently on unknown fields, strictly on the ones
  we use; cap every size (see the `MAX_*` constants); invalid input is dropped
  or `None`, never a panic.
- **Errors.** Small enums with a manual `Display` in core; `Result<T, String>`
  at the Tauri command boundary. No `unwrap`/`expect` outside tests, except on
  invariants (a poisoned mutex).
- **File writes.** A private helper takes the path explicitly and writes via
  temp file + rename; the public function only resolves the real path. Tests
  run against a temp directory, never the real home.
- **UI.** State comes from Rust snapshots; TypeScript holds view state only.
  DOM is built with `el()` / `button()`; colors and sizes come from
  `src/theme/tokens.css`, never hardcoded.
- **Tests** ship with the change and are named as sentences
  (`a_moved_binary_updates_entries_in_place`).
- **Two places know which events block:** `HookEvent::is_blocking` in
  `ferlo-core` and `blocking_kind` in `cortex-hook`. Change both together.

## Layout

Common practice for Rust workspaces and Tauri 2 apps: the target, reached
module by module through #232. A module not converted yet stays as it is:
never reorganize files as part of an unrelated change; a conversion is a
pull request of its own, code moved only.

- **Cargo:** one flat workspace, crates side by side in `crates/`; the app
  stays in `src-tauri/`, where Tauri expects it. Versions and shared
  dependencies live in the root `Cargo.toml`.
- **A Rust module that outgrows one subject becomes a folder:** `requests.rs`
  stays its root (what the rest of the crate uses, re-exported) and
  `requests/cli.rs`, `requests/log.rs`… hold the parts. The 2018-edition
  layout: no `mod.rs`. Split by subject, never by kind; past about 800 lines
  of code, a file is due for it.
- **The Tauri app:** `src-tauri/src/lib.rs` builds and runs the app (plugins,
  commands, windows), `main.rs` only calls it, as in Tauri 2's template. Each
  subject's commands live in its module, thin over `ferlo-core`.
- **UI:** a folder per window (`src/island`, `src/splash`), and `src/settings`
  for the pages of the island's Settings; inside, a folder per feature with
  its code and its CSS side by side; what windows share in `src/shared`.
  Three levels deep at most.
- **Tests** sit with the code: in Rust, a `#[cfg(test)] mod tests` at the
  end of the file, or a `tests.rs` beside it once the file is a folder.

## Before you finish

All of these must pass; warnings are errors:

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run check
```

Do not commit, push, or change git configuration — leave the changes in the
working tree and end with a short summary of what you changed and why.
