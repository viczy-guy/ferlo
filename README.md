<div align="center">

# Ferlo

**A small island at the top of your screen that keeps an eye on your AI coding
agents and your pull requests — on macOS, Windows and Linux.**

Watch Claude Code and the Codex at work, approve what they ask, answer their
questions, and ask Ferlo for the rest: tasks, notes, Jira, pull requests. All
without leaving what you are doing.

<img src="docs/releases/v0.13.0-home.png" width="640" alt="Ferlo's island open on Home: the side list with Tasks, Notes, the agents and the bots; the day's next task; what is running now, with one conversation waiting for an answer; pull requests; the music playing">

</div>

---

> **Status: early development, used every day on macOS.**
> **[Download the latest release](https://github.com/viczy-guy/ferlo/releases/latest)**:
> tested by hand on macOS; the Windows and Linux installers are checked by CI
> but not yet tried on real machines. Follow the [roadmap](docs/ROADMAP.md).

## What it does

- **One island, your day in it.** Closed, it shows one thing at a time. A click
  opens the conversation with Ferlo; another opens everything: Home, Tasks,
  Notes, agents, pull requests, Atlantis, Jira, Cleanup and, on the Mac, Music.
- **Ask in your words.** Ferlo makes and moves tasks, writes notes, finds a Jira
  card or changes a setting from one sentence. What changes Jira, Confluence or
  your notes waits for your **Allow**, on a card that shows it all.
- **Approvals in words.** "Claude Code wants to run a command", in which
  folder, and what runs: Allow, Deny or Always, from the island.
- **Every conversation.** The Claude Code and Codex conversations on this
  computer, step by step, beside the project's folders and code; edit a file,
  open the terminal in the project, or create the pull request right there.
- **GitHub and Atlantis.** Review requests, failed checks and comments within
  seconds; a pull request's page with its files, what runs on it and its logs;
  approve, reply or merge as your account, through `gh`, by the repository's
  rules; Atlantis's plan by project, applied after reading the exact comment.
  The repositories of each account, with their code, as on GitHub.
- **Your security notes.** What Claude Code never reads, never runs, or has to
  ask first. They hold in its own hook, even with Ferlo closed.
- **Yours.** Mascots that follow the mouse and react to a click, sounds you
  pick, English and Portuguese.

## Why

AI coding agents work for minutes at a time and then wait for you: a permission
to run a command, a question with options, a finished task. Ferlo keeps that
conversation at the top of your screen in a small, quiet island — so you never
babysit a terminal again, and never miss the moment you are needed.

Inspired by the excellent [coucou](https://github.com/Louis-CFM/coucou) (MIT),
rebuilt from scratch as a single cross-platform codebase with its own identity.

## Principles

- **Never block the agent.** If Ferlo is not running, the hook exits instantly.
- **Private by design.** No telemetry, no account, no server. Secrets live in the
  OS vault (Keychain / Credential Manager / Secret Service). The app only talks
  to services you configure.
- **Light or it doesn't ship.** 0% CPU while hidden, low memory, tiny binary.
  Tauri 2 (Rust core + system WebView), not Electron.
- **Minimal dependencies, audited in CI.** A known vulnerability fails the build.

## Architecture

```
Claude Code ──hooks──▶ cortex-hook (tiny Rust relay)
                           │ newline-delimited JSON
                           ▼
            Unix socket / named pipe (your user only)
                           │
                 ┌─────────▼─────────┐
                 │  Ferlo (Tauri 2)  │
                 │  ferlo-core:      │
                 │  sessions, diffs, │
                 │  approval queue   │
                 └─────────┬─────────┘
                           ▼
                 Island UI (transparent,
                 always-on-top, never steals focus)
```

| Crate | Role |
|---|---|
| `crates/ferlo-core` | Domain logic: events, session state machine, approvals, diff stats. Pure Rust, no Tauri, fully unit-tested. |
| `crates/cortex-hook` | The relay agents call on every hook event. Single static binary, exits instantly when the app is absent. |
| `src-tauri` (`cortex-app`) | The Tauri shell: socket server, state, windows, OS integration. |
| `src/` | The island UI: strict TypeScript, no business logic, minimal npm deps. |

Any agent can talk to Ferlo: send newline-terminated JSON with a `cortex_agent`
field to the socket. See [docs/PROTOCOL.md](docs/PROTOCOL.md).

Ferlo was called Cortex until 0.10. What an installed copy is known by keeps
that name, so an update never loses anything: `cortex-app`, the relay
(`cortex-hook`), the data folder and the `CORTEX_*` variables ([why](docs/SPEC.md)).

## Build from source

Requirements: [Rust](https://rustup.rs) stable, Node 22.18+.

```bash
git clone https://github.com/viczy-guy/ferlo.git
cd ferlo
npm ci
npm run tauri dev
```

Linux also needs the WebKitGTK development packages — see
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

**Try it without touching your agent.** With the app running:

```bash
scripts/demo.sh            # simulates a session, then a permission request
scripts/demo.sh question   # … then a question
```

**Connect Claude Code.** On a new install, the island's **First steps** show
**Review the change ›** (later, Settings → Agents): the exact change to
`~/.claude/settings.json`, a dated backup saved first, and nothing written until
you confirm. Removing the hooks works the same way, from Settings (the gear in
the island).

## Install

Installers are attached to each [release](https://github.com/viczy-guy/ferlo/releases),
next to `SHA256SUMS.txt` — check the download against it:

```bash
shasum -a 256 -c SHA256SUMS.txt --ignore-missing
```

| Platform | File |
|---|---|
| macOS (Apple Silicon) | `Ferlo_<version>_aarch64.pkg` |
| Windows | `Ferlo_<version>_x64-setup.exe` or `.msi` |
| Linux | `.AppImage`, `.deb` or `.rpm` |

**macOS: the installer needs your approval.** Ferlo is not yet signed with an
Apple Developer ID (see [ADR 0004](docs/adr/0004-updates.md)), so macOS blocks
the installer once. Either open it, then go to System Settings → Privacy &
Security → **Open Anyway**, or run this, with the version you
downloaded, and open it:

```bash
xattr -d com.apple.quarantine ~/Downloads/Ferlo_VERSION_aarch64.pkg
```

Installing asks for an administrator's password.

Windows shows a similar SmartScreen notice (**More info → Run anyway**).

**Build the installers yourself:** `npm run bundle` (output in
`target/release/bundle/`). The relay is built and embedded automatically.
On macOS this makes the app and a `.dmg`; a release makes its `.pkg` from the
app, with `productbuild` (`.github/workflows/release.yml`).
For a test build, `VITE_CORTEX_COMMIT=$(git rev-parse --short HEAD) npm run bundle`
shows the commit in Settings → About.

## License

- **Code:** [MIT](LICENSE).
- **Name, icon, mascots, animations and sounds:** all rights reserved — see
  [LICENSE-ASSETS.md](LICENSE-ASSETS.md). Forks are welcome under their own name.
