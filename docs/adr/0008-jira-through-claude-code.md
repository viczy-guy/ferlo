# ADR 0008 — Jira and Confluence through Claude Code, changed only on your Allow

- **Status:** accepted (2026-12-16); points 3 and 5 amended 2026-12-23
  (decision A1: it does anything there, deleting only on a red card)
- **Issue:** #309

## Context

The maintainer asked for a bot in the island that answers about Jira and
Confluence with his own account, and that shows every change before it makes
it. Ferlo has no server (ADR 0002) and no account of its own anywhere, and
keeps no token.

## Decision

1. **The account is the one you connected in Claude.** Ferlo starts
   `claude -p`, which brings the Atlassian connector of your Claude account.
   Ferlo asks for no Jira password or token, and stores none.
2. **It can only reach Atlassian.** No tool of Claude Code's own but the
   search for the connector's tools, none of your settings, hooks, rules or
   local MCP servers, an empty folder to work in, no session kept. Any other
   tool it asks for is refused.
3. **Reading is free; a list says what reads.** The tools that only read are
   named one by one (`READS`, in `cortex-core`), with the newer connector's
   `discover` and `executeRead` (an operation Atlassian holds as only
   reading). The ones that spend the company's Rovo credits are not in it,
   and are refused.
4. **A change is noted, shown, then made.** Claude Code asks the program that
   started it before it uses any tool out of that list
   (`--permission-prompt-tool stdio`), also where a company's own settings
   would allow it (an `ask` rule wins). Ferlo answers no to each change and
   keeps it; when the answer ends, one card shows them all. Only after Allow
   Ferlo lets each one through, once, **with its own copy of what the card
   showed**: what the model writes the second time is not what goes.
5. **What the card cannot show is refused.** A comment, a move, an edit or a
   new card get a card of their own; any other change (another tool,
   `executeWrite`, `executeDestructive`, or one of those with a field of more)
   a card with its operation's name, its site and every input it sends,
   each whole, and it goes only when asked again exactly as allowed. A move
   to a state whose name was not read, a description or a page's text
   outside the proposal, an `execute*` call standing for a tool Ferlo knows
   or with its site inside its inputs, an operation with a credential in
   it (masked, it could not be checked): not noted at all. An operation
   whose name says it may lose something for good (delete, remove,
   archive, purge, revoke, disable, close…) or that goes through
   `executeDestructive` is red, says it cannot be undone, and its button
   says "Allow for good". That the bot deletes only what the person asked
   for in their own message is a rule of its prompt only: Ferlo cannot tell
   who asked; the red card and Allow are what holds.
6. **The conversations are kept on this computer** (amended 2026-12-23, the
   maintainer's decision; before, in memory only): a file of Ferlo's own,
   readable by your user alone, every text masked for credentials before it is
   written, at most 30 conversations and 4 MB, each gone 30 days after its
   last message unless starred (Settings: 7, 30, 90 or never). What waits for
   Allow is not kept: a change never goes from a card drawn before a restart.

## Consequences

- It needs Claude Code and the connector turned on; without it, the bot says
  how to turn it on.
- Each question uses your Claude account.
- A card or a page may hold a text written to steer an AI. It can reach no
  other tool and no other site, its links open only on your own sites, and a
  change it talked the model into would still be a card with nothing made.
- The names of the connector's tools are Atlassian's: one renamed stops
  being read, and is refused until Ferlo knows it.

This is apart from the agents' approvals (`SPEC.md`, *Approvals*): it does
not go through the hook, the socket or the rules.
