# ADR 0010 — The Microsoft Store's copy, an MSIX package

- **Status:** accepted (2026-12-31)
- **Issue:** #340

## Context

The Windows installers carry no Authenticode signature, so Windows warns about
them and antiviruses distrust them. A certificate costs money every year. The
Microsoft Store signs an MSIX package for free.

What an MSIX package changes was measured (2026-12-31, Windows Server 2022 and
2025): the files the packaged app itself makes in `AppData` are hidden from every
other program, and go when it is uninstalled. The programs it starts (`claude`,
`gh`, PowerShell) run outside the package, and theirs are where they always were.

## Decision

1. **One more package of the same program**, by a workflow of its own
   (`store.yml`), never a second app. The copies from GitHub do not change.
2. **Its data and relay are in `%USERPROFILE%\.ferlo`**: Claude Code calls the relay
   from outside the package. The relay knows the folder by where it runs from.
   On the first launch, the settings of the copy from GitHub are copied, never moved.
3. **Open at login is the package's startup task**, off until the user turns it on.
4. **Only the Store updates it.**
5. **`runFullTrust` is its only capability**: nothing here needs
   `unvirtualizedResources`, one more to justify to Microsoft.
6. **Its version has 1 added to the first part** (`0.15.0` is `1.15.0.0`): the Store
   refuses a 0 there, and keeps the fourth part. Test versions never go.

## Consequences

- Both copies use the same pipe: with one open, the other quits.
- Windows' own settings show `1.15.0.0`; Ferlo's show `0.15.0`.
- Connecting Claude Code is reviewed again in the Store's copy: the relay's path is
  another. Until then, the hooks call the other copy's relay, which reaches the same
  pipe but reads that copy's security notes.
- Uninstalling runs nothing: `.ferlo` stays, and so do the hooks in Claude Code's
  settings unless they were removed in Settings → Agents first.
- WebView2 comes with Windows 11; a Windows 10 without it cannot open this copy.
