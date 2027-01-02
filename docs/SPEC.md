# Ferlo — behavior spec

Short, normative description of how the app behaves. When code and spec diverge,
one of them is wrong — fix that one.

**The name (#85).** The app was called Cortex until 0.10. Everything it draws,
its installers and its repository say Ferlo. What an installed copy is known
by keeps the first name, so nobody loses what they saved and nothing that
points at the app breaks: its identifier (`io.github.viczyguy.cortex`), the
data folder, the programs (`cortex-app`, and `cortex-hook`, which the agents'
settings call), the socket, the entry that opens it at login, the `CORTEX_*`
variables and the `cortex_*` fields of the protocol. Moving one of them needs
its own migration.

An update from an install made under the old name leaves one install, with what
it saved: on Windows the installers know an install by the product's name, so
the `.msi` keeps its upgrade code and removes the old shortcuts, and the setup
removes the old install first, by its own uninstaller, then puts back its
shortcuts and its "open at login" entry (`src-tauri/windows/`); the `.deb` and
the `.rpm` replace the `cortex` package. On macOS the updater swaps the app's
contents in place, so an updated app still sits in `Cortex.app`: at its next
start the app renames its own folder to `Ferlo.app` and starts again from it,
where it can (it has the right to write there, and no `Ferlo.app` is beside
it); where it cannot, it goes on from `Cortex.app`.

In one line: Ferlo is the local gatekeeper of your coding agents. It shows what
each session is doing and lets you approve and answer without leaving what you
are doing.

## The island

- A transparent, always-on-top, undecorated window. It never steals focus:
  clicking a button must not deactivate the app the user is typing in (macOS:
  non-activating panel).
- The island defaults to the top center of the main screen, flush with the top
  edge. Settings remembers the selected screen and one of five positions: top
  center, left side, right side, bottom-left corner or bottom-right corner.
  Away from the top it is a tab on the edge of the work area and grows inward.
  At the left and right sides the tab stands: closed, the mascot on top and
  the number and the signs under it, a phrase, the peek or a card in a
  balloon beside it (#183); open, it is the same island, narrower, its
  sidebar down to the icons.
  If the chosen screen disconnects, the island moves to the main screen and
  returns when the chosen screen reconnects.
- At top center on a MacBook display with a camera cutout, the top row matches
  the cutout height and leaves its center, the camera's width, empty: the
  mascot on the left; the number, who works and Atlantis's sign on the right.
  What it says goes in a row under it. Open, everything is under the camera.
- **Closed, peek, card, open** (#305). *Closed*, a pill that says what waits
  for you, one thing at a time (at most five, a new one every 2.6 s, with
  dots), and how many there are; "all good" with none. It stays closed while
  sessions run. Three green bars while Spotify plays (#314). The pointer over it only makes
  it breathe: 7% bigger round the camera and back (not with reduced motion),
  and on the small island's cover the mini player comes out. *Peek*, a click
  on it: the first two things, how many more, how much is new, the line to
  talk to Ferlo, with the keys in it, and **See all**; it stays until Esc, ×
  or a click outside, and a card on the small island at the top comes out
  under it. *Card*, an agent stopped on a permission or a question: the pill
  grows into that card, and goes back once the last one is answered; or, with
  no card, a reminder (#307, see [Tasks](#tasks-307)) or, for a moment, what
  a bot just answered (#313, see [JiraBot](#jirabot-309)).
  *Open*, the next click on it: the island is 660 × 600 points, with a sidebar,
  until a click outside, Esc or **Minimize**. It opens on Home, or where it
  folded in the last half hour (see [Chats](#chats-kept-and-minimized)). **0% CPU**
  while nothing changes: the turns stop with one thing, a phrase, the island
  open or nobody looking.
- **What waits for you** (`src/island/needs/needs.ts`): the agents stopped on
  a card; the reminders not answered (#307); then the notices you have to do
  something about: an agent waiting
  or failed, what the island's reviewer found, and, from GitHub, a review
  asked, checks or an action failed, a plan or an apply failed, a plan that
  destroys, changes asked, a mention, an assignment, a comment, your pull
  request approved, one merged without its apply. A pull request counts
  once, with its strongest reason. What is only to know (an agent done, a
  plan ready, an apply done, a merge) does not count: it is told once and
  goes to what happened.
- **The grip** (#221): open, the island has two strokes in the corner away
  from its edge (bottom right; bottom left at the right side; the top corner
  at the bottom corners). Pressed and dragged, the open island grows with the
  pointer. Never smaller than as it comes nor larger than the screen; the
  size is kept, and a double click on the grip puts it back as it came.
- **The sidebar** (#305): Home; Work: Tasks and Agents always, GitHub while it is on
  with an account shown, and Atlantis from the first time the island has a
  plan's card to show since Ferlo started; Tools: the Terminal and Cleanup; at its
  foot, always in view while the rest scrolls, what Spotify plays (#314, see
  [Music](#music-314)) and Settings. Always in that order. On the
  [test build](#the-test-build), what is new comes over all of it. Beside
  Ferlo's name, a light bulb opens [Suggestions](#suggestions). Each counts what it holds; Home's number
  is what waits for you, in the color of the most urgent. The line beside it
  drags it from 46 to 280 points (178 as it comes; a double click or Home and
  End, ← and → by the keyboard): under 110 it shrinks to its icons, and
  leaves them past 118. The width is kept (`island_side`). The order of the
  tabs of older versions is no longer used; the file keeps it for them.
- **Home** (#305): a greeting and the day in one sentence, counted here, with
  no AI; the other sections at a glance; **Waiting for you**, a line per
  thing, each leading to its exact place (the card in Agents, the pull
  request's page in GitHub, its card in Atlantis), which lights up for a moment,
  with "‹ Home" to go back; × marks it done, with an **Undo** for 4.5 s. A
  card has no ×: only its answer ends it. Then **What happened**, the newest
  first: the time, a dot on what came since you last looked, and where it
  leads (in Ferlo while it still shows it, else its page on GitHub), of
  everything or of Agents, GitHub or Infra. With the island's keyboard, J and K
  walk the lines, ↵ opens one, E marks it done.
- **The day on disk** (`day.json` in the data folder, `ferlo_core::day`):
  what happened in the last 48 hours, at most 200 lines, each a title, a
  time, a folder or a repository and where it leads, never a conversation's
  words, a comment's, nor code; when you last looked; and the notices marked
  done, so a restart does not bring them back. A notice done comes back only
  when it goes and happens again. Only on this computer.
- **Ferlo stopped by itself** (`crash.json` in the data folder,
  `ferlo_core::crash`): on a failure of its own it keeps when, its version
  and where in its code, never the error's words (they may hold a path or a
  name). At the next launch Home says so; × forgets it, a click writes it in
  Settings → Suggestions, for the user to read and send. What
  stops Ferlo from outside (the system, a kill, WebKit) leaves nothing.
- The agents' glyphs are Ferlo's own (#195), drawn to recall each maker's mark
  without copying it: a burst of rays for Claude Code, a six-petalled flower
  for Codex, a four-pointed spark for Gemini, a cell for any other agent
  (whose name is then written in the rows of the cards waiting). The makers'
  logos are their trademarks and are never shown as they are; the agent's
  name is the tag's label, for a pointer and a screen reader.
- One color per meaning, on the mascot and the island's border at once: gray
  while agents work, **amber** while one waits for the user, **green** when
  one finished, **red** when one failed. With GitHub on (#131), **blue** when
  someone asks for the user's review, and also when an own pull request is
  approved (#135, blue since #141; not a draft; it stands while approved,
  whatever its checks do), red also when an own pull request or an action the user started
  failed, or an Atlantis plan destroys something (see [GitHub](#github)), and
  **turquoise** (Atlantis's, #173) when an own Atlantis plan is ready and
  only adds or changes, or is applied. The most urgent shows: red, amber,
  blue, turquoise, green. Amber and red stay on the closed island until the
  user acts; green, blue and turquoise color it only while their phrase
  speaks (#258). Amber from a card lasts until
  the card is answered or expires. Every other notice lasts until its cause
  goes (the agent moves on, the checks pass, the review is given) or the user
  marks it done; red stays even after the session is gone. Opening the island
  clears nothing (#126, #305): × on Home does, or a click on a session's row. When the color rises, the mascot jumps twice, then stays
  still (not at all with reduced motion).
- The lively mascot (#145, on by default; Settings → Island turns it off):
  its eyes follow the mouse anywhere, on any screen (the pixel penguin's a
  pixel at a time), and eyebrows go with them (the mustache's never down,
  onto the glasses; only across while a mood lifts them); it blinks every
  2.5 to 6 s, looks around now and then while the mouse rests, and naps
  after 10 minutes with no agent working, nothing new and no mouse
  movement, even under a notice left standing (eyes closed, a still "z").
  The mouse coming near the island, an agent, a new notice or card (one
  that came while nobody looked, once somebody is back), or a click wakes
  it.
  It has volume (#254): flat layers (a darker copy behind for the
  thickness, the body, the face) slide by different amounts toward the
  mouse, the face the most, and with the mouse near it floats a point.
  A click on the island (not on a button), or on the mascot of the open
  one (#313), makes it happy (a squash, a heart); three within 1.5 s dizzy (blue, spiral eyes, stars); six within
  4 s angry (red, the anger mark, steam), then it sulks for 3 s (a "…",
  clicks ignored); asleep, a click startles it (a "!"). Blue and red show
  only there, always with their symbol. When the color rises it turns its
  face to the phrase and back, hops once only for what went well, green,
  turquoise and an own pull request approved (smiling), smiles for pink, and opens its eyes wide for the rest: never a
  jump for an error. Only while the mascot is lively,
  Ferlo reads the cursor ten times a second while it moves and a few times a
  second once it rests (on macOS straight from Core Graphics, never waking
  the main thread); it tells the island only when the direction changes, one
  of 5 × 3 (`ferlo_core::gaze`), measured from the mascot, whose place the
  island reports when it draws or resizes. The layers ease, slid by the
  compositor; lids switch without easing. With reduced motion nothing
  slides, floats or moves: the eyes jump to the direction as before, and a
  reaction's color and symbol still come and go. On macOS a locked screen stops it all, since a repaint of a locked
  island keeps WebKit busy until unlock (#51), and ends a reaction at once.
  Reduce motion removes the jumps, shakes and wobbles; the eyes still
  follow. Where
  the cursor cannot be read (Wayland), the eyes look ahead.
- **Agents at work on the closed island** (#226): the mascot works while one
  does, and the small island shows the icon of each chat or bot that runs,
  tiny beside the mascot (three at most, then "+N"); with every sign on, three
  dots in the colors of who works. Always so: the choice in Settings went.
  Every agent counts, from a terminal or the box. No
  phrase when one starts. Reduce motion stills them; nobody looking, they
  stop.
- Each notice has a line (#131, #258): who (the agent's icon, a pull
  request's, Atlantis's), what happened, where, and what a click does.
  A conversation says it itself, its own name first (several may work in one
  folder), then how it went in the color of its meaning and what to know: "Pix
  at the checkout · Done in 4 min · shop · 3 files · See ›", "I need
  you · may I delete the old table? · Answer ›", "I couldn't finish · Stopped
  at: npm test · See the error ›"; several that finished, the first three each by its name. Of a command it stopped at, only its program, and its verb for the known ones ("npm run build"), never its arguments. Its critter says who it is,
  the border what happened. A question stays out until it is answered, set
  aside with × or the island is opened; with others in line, it takes turns
  with them (a second question waits for the first), and a credential found, a
  bot's answer or a memory or disk warning goes over it. Its button, or a click anywhere on the balloon but a permission's, opens
  that conversation (another agent's, its row). A pull request
  comes by its title, then who did what: "Fixes the login · ana approved your
  PR #128 · site"; an approval makes the mascot glad. In the lists of the open
  island: "Claude Code finished · api-exemplo · See ›" (an agent and its folder); "ana asks for your review · api #1258 ·
  Review ›", "Your PR #128 (Short title) was approved! · cortex · Open ›"
  (#135's words), "Your PR #270 failed", "An action failed!" (the repository
  and number, or the workflow and branch); "The plan destroys 3 resources"
  (or "replaces"), "The plan failed", "The apply failed", "Plan ready: 10 to
  add, 2 to change", "Applied: 10 added, 2 changed, 0 destroyed" (See the
  plan ›). When a new one comes (an agent's state change that has a phrase,
  or a GitHub notice not there before), it takes its place in a line and
  never replaces the phrase showing (`src/island/notices/arrivals.ts`): a
  phrase shows 5 seconds alone and 2.5 when another waits (one read longer
  ends as another comes), counted from when it is drawn; red and amber go
  before calmer ones, and a calmer phrase they cut before its 2.5 seconds
  speaks again after them; with three or more calm ones waiting, one phrase
  says them all, "4 new notices", with a count per color. A notice less
  urgent than the island's color speaks too, in its turn; one that went
  before its turn is left out. While it speaks, the folded island widens (up
  to 540 points) and the phrase is the whole line, the icons of who works
  coming back once it goes; beside the camera it takes a row under it. It
  comes in once: the island grows, the words slide in, the island glows
  once. A card opening the island over a phrase holds the line; the phrase
  is said again, whole, once it folds. Opening the island, or a click on
  it, ends the line: nothing waits. A click on a line leads to its exact place
  in the island, lit for a moment: the pull request's page in GitHub, the plan's card
  in Atlantis, the agent's row, or a group's section.
- Notices alike join until the user looks (#258; Settings → Notices &
  sounds → "Join similar notices until you look", on by default): review
  requests, own pull requests approved, agents that finished, plans ready or
  applied, each kind on its own. One that comes while a group of its kind is
  open goes into it with a quiet "tic" instead of its sound (#259), and the group's phrase grows: "3 pull
  requests wait for your review · #1258, #1257 and #1248", "2 conversations
  finished" and their names; on screen, it stays 2.5 seconds more for the
  new count, else it speaks again in its turn. A group closes when the
  island opens or is clicked, and by itself 10 minutes after its first
  notice: the next one rings again, as does one already in it that comes once
  more (the same agent finished again, #305). Red and amber never join, nor do
  different kinds; a notice that comes again as something else (an agent
  that finished, then failed) leaves its group. A conversation asked from
  the island never joins: its answer names it.
- By itself, now and then, the mascot says a line: first the conversation that
  waits for you, by its name, then one that finished and you have not seen;
  only with neither, small talk, each at its time (water from 9 to 19 h, "no
  deploy on Friday" on Fridays).
- An Atlantis notice (#161) carries its plan and leads to its pull request's
  card in Atlantis (#173), with the plan's summary inside. The summary: one sentence of what the plan does (the most dangerous
  first, the commonest AWS types by name, "and N more", where or across how
  many projects), the alerts (data at risk: an RDS database, an S3 bucket, a
  DynamoDB table, a KMS key, a secret, a user pool, a DNS zone… destroyed or
  replaced; production; drift, "the apply undoes it"; a long plan whose list
  is partial), the changes by project, the most dangerous project first,
  and by action, "Create (2): …", "Destroy (1): …" in red, three named at
  most (#163), "N projects without changes". A create-only
  plan on a review request rides on its review notice. Each account's first GitHub answer (after
  launch, after turning GitHub on, or once the account is shown again) speaks
  nothing: what was there is not news; a notice that went and comes back
  is. In the session cards the "working" dot is gray, as on the island: blue
  is the review's.
- Atlantis, live (#173). While plans or applies run on the user's pull
  requests or on those asking for their review, the island shows Atlantis's
  sign beside who works: a round icon of our own (waves on a
  disc; Atlantis's logo is the Linux Foundation's trademark), a ring turning
  around it, and how many run now (a plan waiting on another pull request's
  lock does not count). A click on it, or on an Atlantis notice, opens the
  Atlantis tab, and the island stays open until a click outside it (on
  macOS Rust reports that click, as over a waiting card). The Atlantis tab
  has one card per pull request (runs going first, then locked plans
  however long they wait, then the rest that
  moved in the last hour, at most 8 for all accounts; a merged one only for its apply, for an hour; the one a notice
  opened even when older): its number and title, whose it is, one tag per
  account its projects are in (production in red), and five steps, Prepare
  → Plan → Approval → Apply → Merge, the one now turning, with its clock
  ("2 ready", "+3 ~1", "your review", "your turn", "1 of 3", "by #331").
  One card at a time is open (the first, or the one picked): what runs now
  and for how long ("Preparing Atlantis" while its pre-workflow hooks run,
  "Planning `data/rds` 0:43") with its live log, or what it waits for
  ("Approved. Now comment `atlantis apply`", "Locked by #331"); the plan's
  summary once planned; the projects (running, failed, queued, done with
  their counts, without changes), each with its log; Open PR and Full plan.
  The clocks tick once a second, only while the tab shows them. Nothing
  turns while nobody is looking (#51), and with reduced motion the rings
  stay still.
- While you were away (#157): nobody is looking while the screen is locked
  (macOS), after ten minutes without mouse or keyboard input (macOS and
  Windows), or while the computer sleeps, seen as a jump of the wall clock
  between two looks two seconds apart; coming back from a sleep then waits
  up to a minute for a good GitHub answer asked for after the wake (asked for
  at once). Each look asks the system for the lock and the idle time
  (`ferlo_core::away`); the island hears only of a change, and asks at
  launch. Meanwhile nothing rings or speaks, the folded island
  is not redrawn (a locked repaint costs CPU, #51) and the notices that come
  are kept; a card still opens the island, silently. Coming back with
  something kept, the mascot jumps and the soft pink sound plays once (with
  "Play a sound for: what needs me", none; #259); what came is on Home, with
  its dot. A waiting card comes first (its sound rings once on coming back).
  Ferlo closed: the GitHub notice keys of the last check are kept in
  `github-notices.json` in the app data directory (not while a shown account
  has no answer yet), and the first good answer of each account after launch
  (not after turning GitHub on or showing an account) names the new ones,
  which join what happened; against a file saved before #260, which holds
  none of its kinds, those are not new. On Linux only a sleep and a closed
  Ferlo count.
- Cards come one at a time; the ones after it wait in view below.
- A click anywhere outside the island folds it (but not a chat in use, see
  [Chats](#chats-kept-and-minimized)), even over a waiting card: the
  notch stays amber until every folded card is answered or expires, and
  a click on it brings the cards back. A new card opens the island again. (macOS: a
  global mouse-down monitor, which needs no permission and only wakes the UI
  while a card waits; Windows / Linux: the window's blur, so only after the
  island had focus.)
- The window is always exactly as large as what it draws (a tenth more while
  the closed island breathes), so no invisible area eats clicks. Only while the island opens or folds (about a third of a
  second, eased, from the edge it hangs on) is the window as large as both
  sizes; with reduced motion the change is instant. Held by its grip in a
  bottom corner, the window takes at once all the grip can reach and fits
  again when let go (#301). On Windows the page is drawn at a new window size
  a few frames late: there, when the window's top-left corner moves (the
  bottom corners), the island is hidden until it is drawn at its new size,
  so it never shows out of its place. The UI cannot move or
  resize windows itself: it asks Rust for a size. Rust fits the window to
  the content within the screen bounds and positions it at the selected edge.
- Theming: all colors/spacing come from CSS tokens under a `data-theme`
  attribute. Personas (e.g. a future mascot) are additive themes, never forks of
  the UI.

Each notice has its own sound, synthesized note for note (each note
plucked: up in a few milliseconds, then an exponential fade), played once
per change and lasting under a second: a session's state turning done
(green), waiting for the user or a new card (amber), or failed (red); and a
new GitHub notice, in its color. The family is picked in Settings → Notices
& sounds (#259): **A · Glass** (a sine with a light shine, the calmest),
**B · Wood** (short strokes, like a marimba, the shortest) or **C · Today,
once**, the factory one: the notes from before, each once ("Alerta" for
green, "Toque" for blue, "Batida" for amber, "Sirene" twice for red,
"Suave" for pink), and a new one, "Onda", four notes up, for turquoise. In
Glass and Wood one timbre carries every color and the melody says what
happened: green goes up, turquoise up with an echo, blue knocks, amber asks
(down a little, then up), red goes down, low, pink is two soft touches. In
all three, one more joining a group (#258) is a quiet "tic". If several
come together, the most urgent plays; a lower one arriving while a higher
one plays is not played. Coming back to what came meanwhile plays the pink
sound once, under any other sound.

What plays is the user's (#259): the sounds on or off (on by default; off,
the opening is silent too); a volume for every Ferlo sound (all of it by
default); "Play a sound for": everything (the default), what needs me
(amber and red only) or nothing; and quiet hours (off by default), when
notices show without a sound from 19:00 to 9:00, local time. With nobody
looking, nothing plays (#157). **Play** in Settings samples each color in
the family picked, whatever the switches. The mascot's reactions to a
click (#254) have sounds of their own, short and low: happy, a "pip" going
up; dizzy, "uóóim", down and trembling; angry, "hmpf", two low notes;
startled, a "pop". They play only with "Play a sound for: everything",
follow the volume and the quiet hours, and, on the island, never over a
notice's sound.

## Opening screen

On manual launch, a small centered window (460 × 300 points), in the
windows' look and dark or light as the system, plays the opening, an
assembly in 3D (#264): in the dark the two eyes come up small, blink and
grow, with a glow in the main color; the tools Ferlo follows come in
turning, one by one, on a tilted ring around them (a pull request for
GitHub, a loop for CI/CD, a cloud with an arrow for the deploy, + and −
for Atlantis, the checks, and the three agents' glyphs of the island:
drawn by us, no maker's logo); the ring speeds up into a whirl that pulls
everything into the middle as the deploy's rocket hits it from below; a
flash, a wave and sparks in the tools' colors, and the mascot is there.
Its name, "Ferlo", comes under it and, after about 7 seconds, a bubble
asks "What are we doing today?" over two buttons: **What's new?** (the
list below, in the same window) and **Time to work!**; on a new install
only **Time to work!**, since everything is new to it.

- **The mascot** is the island's with its volume, any of them ("None"
  shows the Sticker): it smiles as it comes, floats, turns its face toward
  the mouse and reacts to a click as in Settings, with its sounds.
- **The sound** is "Aurora": a low bed that swells as the tools turn and
  one long open chord when the mascot comes, played with a low-pass and a
  limiter (`src/shared/sounds.ts`), at the volume picked (#259). Silent
  with the sounds off, or with the opening's own sound off in
  Personalization.
- **A click during the animation** skips to its last frame. The window never
  takes the keyboard.
- **It waits for a click, a minute at most.** Then, or on **Time to work!**,
  the mascot hops, the scene shrinks toward the island, the window closes
  and the island lands with a small squash, its mascot smiling with a
  heart when it is lively.
- **Reduced motion**, or the opening turned off in Personalization (the
  screen after an update only: a manual launch then shows nothing): the last
  frame at once, no hop and no shrinking.
- Launches at login (`--autostart`) skip it. Rust closes the window after 10
  seconds if its page never answers, and 90 seconds after its answer
  otherwise (the page's own way out takes under 70).

The island waits for this screen and appears when it closes, or when it
grows into What's new (below); a card never waits for it, and it never
stays hidden more than 110 seconds (#152). It lands with the squash only
when the opening's own way out ran. On macOS the check that the island is
really drawn (#115) runs again 30 seconds after it appears, and each time
you are back (the computer awake, the screen unlocked, the mouse moved after 10
minutes, #305); then it never starts over while a conversation of the island's
or its Terminal runs.

On a new install (no saved version and no "open at login" answer), the
island then opens by itself (at once, with no opening screen), once, on
Home with **First steps**
(#264): one box, over what waits, with a row per step and how many are
done ("1 of 4"):

- **Mascot**, always done (one is picked from the start); **Change** opens
  Settings → Personalization.
- **Claude Code**: **Review the change ›** shows, in the row, the file and
  the lines the installer would add (see "Hook installer"), and keeps the
  island open; nothing is written before **Install hooks**. A failure says
  why under the row; a file that already has the hooks makes the step done.
- **Updates**, where the app updates itself: "Check by itself?" **No** or
  **Yes** (see "Updates").
- **GitHub**, optional: **Sign in ›** opens Settings → GitHub, in the
  island, which turns it on and signs in.

A step done gets its check. **Later** closes the box; what is left stays
in the status over Settings' cards. All done, the box says "All set
✓", the island's mascot is glad (when it is lively), and the box goes two
seconds later, unless a step came undone meanwhile. Opened by itself, the
island is held open as one opened by a click: on macOS a click elsewhere
folds it; on Windows and Linux, where it does not take the keyboard by
itself (ADR 0006), it stays until a click in it. Closing the box lets it
fold. Folded, the box waits in Notices like a notice. Nobody looking (the
screen locked, #157), it waits for them to be back. It opens once the
island has landed (a window measured mid-squash would cut it). Rust tells
the island when it asks at its start, so a screen that failed to open loses
nothing, and an island page that reloads in that run opens it again; later
launches do not show it, and Settings does not open by itself.

The same window shows the updates (#127):

- **Updating Ferlo** (#265): a click on the island's **↑ 0.3.2** or
  Settings' **Update and restart** (see "Updates") opens it: a small car
  drives at night with the new version's parcel on its roof, the user's
  mascot at the wheel ("No mascot" drives as the Sticker), while the town,
  the hills, the lamps and the lane go by. Over the sky: "Updating Ferlo",
  "0.3.1 → 0.3.2" and "It takes a few seconds; it opens again by itself."
  (the package is already downloaded and checked: there is no percentage
  to show). The install starts after about a second, so the screen is
  seen. Installed, the car speeds off to the right, with a short "vrum"
  when the opening's sound is on, and Ferlo restarts once it is gone (1.25
  seconds, in which nothing of the island's starts, not even a conversation
  waiting its turn or a review; on Windows the installer closes the app at
  once). Always night, in both themes; with Reduce motion nothing moves.
- **After an update** the new copy shows its arrival at its first launch,
  even at login or after a recovery restart (an update restart keeps the old
  arguments): the same road at dawn, the sun behind the town and nothing
  going by. The car comes in and stops, the user's mascot at the wheel; the
  parcel on its roof opens with a light and a few sparks, to the opening's
  chord alone, and a **NEW** stamp pops out of it. Then a bubble, in the
  windows' look (dark or light as the system), says the version: "0.3.2 is
  here! Want to see what's new?" over **Not now** and **See what's new**;
  with nothing to show for the versions since the one used last, "0.3.2 is
  here! Let's get to work?" over **Time to work!** alone. A click skips to
  the last frame, and Reduce motion or the opening turned off shows it at
  once, as the opening does. It waits as the opening does; then, or on
  **Not now**, the bubble and the stamp go, the car drives off to the right
  (the "vrum", when the opening's sound is on) and the island lands. Each launch saves its
  version in the preferences (`last_version`); another one there means an
  update, however it was installed. 0.3.0 and 0.3.1 saved none: a saved
  "open at login" answer then tells an update from a new install.
- **What's new in vX** (#180): the opening's **What's new?** and the
  update's **See what's new** grow the same window (560 points wide, as
  tall as its content up to 560, centered); it no longer opens by itself.
  It is in the windows' look, dark or light as the system, the user's
  mascot smiling by the title (none with "No mascot"). One card per
  novelty (picture, title, one sentence), the fixes
  folded, and each version skipped before it in a folded section of its own,
  the last 5 at most. A card can end in **See where it is ›**: it opens the
  Settings page or the island's section where the novelty lives (Home or
  Agents, always there), and the list goes. The island opens on
  that section as a click on it would, but without taking the keyboard: on
  Windows and Linux it stays until a click in it, as with the first steps.
  A Settings page takes it, to be used at once.
  The list stays until **Let's get to work** or the X: no
  timer, no click elsewhere, and it never takes the keyboard. The island
  appears as it grows, so cards keep coming. Settings → About → **What's
  new** opens the same list (unless an
  update screen is up); **See it on GitHub** in it opens the running
  version's release notes, shown when the list starts with that version. The
  texts and pictures ship inside the app, in English and Portuguese
  (`src/splash/news.ts`); nothing downloaded is shown.
- **Oops, something got in the way.**: the install failed. The car stops
  where it was, hazard lights on, a warning triangle on the lane, the
  mascot's eyes wide, and a panel in the windows' look (dark or light as
  the system) offers **Continue without updating** and **Try again**: a
  failed update never keeps the user from working. The package is kept, so
  the island still offers the update; one unusable on disk is dropped (the
  parcel fell off the roof: no **Try again**; it downloads again and the
  island offers it once ready). **Report the problem ›** opens Settings'
  suggestion as "Something doesn't work" with the versions and Rust's
  message written in (only into an empty field; nothing is sent without
  the user's click), and the screen goes, as with **Continue without
  updating**; **Details** shows the same, with **Copy**. A refusal is no
  failure: something of the island's started while the screen showed, a
  card waits for an answer, or the package went; the panel says so, with
  no report. Only this screen can install; the 10-second fallback does not
  close it once its page answered.

## Sessions

One pill per (`cortex_agent`, `session_id`). State machine:

| Event | State |
|---|---|
| `SessionStart` | `idle` |
| `UserPromptSubmit` | `thinking` (prompt in ticker) |
| `PreToolUse` | `working` (tool label in ticker); `waiting_approval` while an `AskUserQuestion` card waits |
| `PermissionRequest` | `waiting_approval` while its card waits; `working` when an Always rule allows it |
| `PostToolUse`, `PostToolUseFailure` | `working`; file edits record name and +N/−M |
| `Notification` | `waiting_input` (message in ticker), when it waits for you (below) |
| `Stop` | `finished`; the pill is removed 5 s later unless another event comes. With helpers still at work, `working`, waiting on them (below) |
| `StopFailure` | `error` |
| `SubagentStart`, `SubagentStop` | a helper starts and stops (below); without an `agent_id`, a step in the ticker; state unchanged |
| `SessionEnd` | pill removed |
| any other event | keeps the session alive; state unchanged |

The first event from an unknown session creates its pill. A request left to
the terminal (no card shown) does not change the pill.

Claude Code says what a `Notification` is about (`notification_type`).
`idle_prompt`, a minute after its end, is that end told again: nothing, unless
it was interrupted, which sends no end. A sign-in done, a usage limit lifted, a
form answered or a background session done wait for nobody: nothing. Any other,
one not known here too, waits for you.

Sessions stale for 30 min with no events are garbage-collected; one that waits
for you, after 24 h. "Finished" and "failed" stay on Home until you see them.

### Helpers (#257)

Claude Code marks every event of a helper (a subagent: one of its own, like
`Explore`, or one of the user's agents) with its `agent_id` and `agent_type`.
Ferlo reads them on Claude Code's events only (no `cortex_agent`, or
`claude-code`):

- A helper's events are its own line, never the conversation's steps or its
  current tool: it starts, runs a tool (its "doing"), stops. What it changes
  counts in the request's receipt; a card, a question or a notification it
  raises is the conversation's, as before, and its own work past one
  answered in the terminal is the conversation's work again; another
  helper's work does not end that wait, nor the conversation's own. Its work wakes an idle
  conversation; woken by its helpers alone, the conversation is idle again
  once they are done, one first seen asking included (whether it is done
  itself is not known). The
  conversation's folder is its own events' (a helper may work in a worktree
  of its own).
- What it was asked is the `description` of the `Agent` call (`Task` before
  2.1) that started it: each goes to the next helper of its kind
  (`subagent_type`, else `general-purpose`) to start. A helper first seen
  after it started (Ferlo opened since) has none. A call that fails, and a
  new prompt, drop the calls that never started.
- A `Stop` while helpers work does not finish the conversation: it waits on
  them ("waiting on 2 helpers"), and is done, with one notice, as the last
  one stops. The `Stop` names what still works (`background_tasks`, by id): a
  helper it does not name stopped without a word, as at an interrupt, and
  goes, and a late event of it, a notification too, is ignored (no helper
  joins a conversation that stopped: the list is Claude Code's); a helper it names
  that Ferlo has not seen (opened since) is added, with its kind and what it
  was asked. Other work at it (a shell, a monitor) is not waited on. A Claude Code that does not send `background_tasks` is
  done at its `Stop`, as before.
- A helper that stopped shows ✓ for 1 min, then goes. 24 helpers per
  conversation at most: the oldest done makes room; with all at work, a new
  one is not kept.
- The island: on the closed island (the ring look), the stickers of the
  helpers at work stick to their agent's icon, three at most, then "+N". In
  Agents, under the conversation's row, "helpers", three stickers and
  "2 working · 1 done"; a click opens the list: name, what it was asked, what
  it runs now ("thinking…" between tools), and for how long. A sticker is the
  mascot picked in Settings (its initial with none), small, in a color fixed
  by the helper's name, never amber or red. No notice or sound per helper.

### Every conversation (#262)

- The Agents tab has two views, **Now · All**. Now: the agents at work, as
  above (asleep with none). All: every conversation Claude Code and the
  Codex keep on this computer, the newest first, by day (Today, Yesterday,
  This week, Older).
- Read from their own files: Claude Code's `projects/<folder>/<id>.jsonl`
  in `CLAUDE_CONFIG_DIR` or `~/.claude` (its helpers' own, in
  `<id>/subagents/`, are counted, not listed); the Codex's
  `sessions/<year>/<month>/<day>/rollout-….jsonl` in `CODEX_HOME` or
  `~/.codex`, with the names it gave them from `session_index.jsonl`. A
  link is not followed, and the index is read only when it is a file. Read
  only while All is shown, at most every 15 s, on a thread of its own, and
  then only what was added to each file since: a file written anew (the 64
  bytes before where it was read no longer there) is read from its start;
  one gone (or its folder gone, or now a file) is let go; one that cannot be
  read for now, or that is in a folder that cannot be, stays as it was. A
  last line never ended counts once it reads as whole JSON. Ferlo never
  writes to them (one you delete is moved to the Trash, below), and nothing
  read leaves the computer.
- A row: the agent, the title (your name for it, else the agent's, else
  its first message; "Untitled" with none), the folder, where it began
  (VS Code, App, Terminal, Island: one the island asked, while its request
  is in Ferlo's log; Other), when it last moved, how many messages (yours,
  a picture alone included, and its answers; not its thinking, its tools,
  their output, or the blocks Claude Code puts in your turn: a command run,
  the file open in VS Code, a reminder), its helpers, the pull request it
  opened. One also in Now has its ring and Now's word for what it does.
  The first message is the first words you wrote, past those blocks (the
  tags Claude Code uses: `command-name`, `task-notification`,
  `system-reminder`, `ide_…`, `local-command-…` and a few more; HTML or a
  component pasted, `<div>` or `<my-widget>`, is yours).
- **Search** in the title, the folder and the first message, lowercase and
  without accents, never the rest; filters by agent and by where it began
  (only the places some conversation began). Esc empties the search, then
  lets the keys go. Before this year, a date says its year.
- Not listed: one with no message in it (only commands, like `/model`),
  and a Codex helper's own. Limits: the 2,000 newest files per agent, the
  1,000 newest conversations, a line over 8 MB skipped, a title of 120
  characters and a first message of 300; 50 rows drawn, 50 more per click.
- **A conversation's history:** a click on its row (or Enter on its title)
  opens it in place of the list; "‹ All" or Esc goes back, the keys on its
  title again. Read only then, on a thread of its own, from the file found
  by the conversation's id among those read for the list (never a path the
  island gives), line after line, keeping only its last 30 messages (yours
  and its answers) and what came between them (50 entries a message at
  most: a long run of tools with no word between them keeps its last
  ones): "Show the 100 earlier ones" brings more, up to 10,000, then says
  how many are not shown. It opens at its end.
- What it shows (25/12, "Focus"): what you wrote (a picture as "(a
  picture)", 4,000 characters at most) and its last answer (16,000). What came
  between them is one line, "Worked 31 s · 3 steps ▸"; a click opens the
  steps, one under the other: what it did (ran, read, edited, created,
  deleted, searched, fetched, or used, named), on what (a file from the
  conversation's folder), whether it went well (nothing yet for a command
  gone on in the background), the lines added and removed, and under it the
  change itself in colors or what the command said; what you allowed or
  refused on Ferlo's card, a failure in red. A helper is one line: its name,
  what it was asked, its steps. The pull request it opened, once; the agent's
  own errors (an API error) in red. The Codex's: its commands, the files it
  changed, its tools, searches and pictures (an older Codex file holds its
  messages only). Not shown: its thinking, and what you allowed in the
  agent's own window. A credential in a change or in an output is covered.
- After a turn that changed files, a card: "Changed 3 files", each with its
  lines added and removed, and **See the changes**.
- One at work now is one small window at the end of the conversation: what it
  does now, in one line, with the code as it is written or what the command
  says, its plan as short bars, and how many steps are done. Its file is read
  again once a second while it is shown and writing, and only what is new is
  drawn; the list stays at its end unless you scrolled up.
- **The code beside it** (25/12): a file's name in the card, "See the
  changes", or "Open beside ›" under a change opens the file at the right of
  the conversation; never by itself, and only a file of the conversation's
  folder. On top, its name, **Edit**, ↗ (your editor), ⤢ (only the code) and
  ×; then the branch, whether it is in the next commit ("git add pending", "in
  part", "✓"; a click types the command in the Terminal, without running it)
  and how much changed since the last commit; then "File 2 of 4", which opens
  the list: this conversation's files, then the folder's other changes (300
  at most). It shows the change since the last commit, green and red, 3,000
  lines at most, or the file as it is when nothing changed. While the agent
  writes a file, it goes where the agent goes, until you scroll or pick
  another: then "● it is in cart.ts · Go". Git is asked when it opens and
  when a step ends. With no Git, no repository, or a repository that names a
  program of its own for its files, it says so and shows the files as they
  are.
- **The project's folders** (25/12), to the left of the code: every file of
  the conversation's folder but those Git ignores (20,000 at most, 1,200
  lines drawn), read once as it opens and again on another branch; nothing
  watches the folder. The open file's folders are open; a folder that holds
  only another is one line ("infra / aws / net"). A changed file is amber, a
  new one green, each with its `git add` dot; a folder shut shows the dot
  only while something in it is not in the next commit. Any file opens, with
  the same Edit. On top, a search by name. ‹ hides the folders (remembered)
  or, on the conversation's head, the conversation; "Folders" and
  "Conversation" over the code bring them back; ⤢ leaves only the code. A
  card waiting for your answer brings the conversation back by itself.
- **Edit** (25/12): the whole file as it is now, with a green mark by the
  lines new since the last commit and nothing in red. Tab puts an indent,
  ⌘S or **Save** writes it, **Cancel** or Esc leaves; with something not
  saved it asks: save, discard, or keep editing. If the file changed
  meanwhile (the agent, another editor), nothing is written and it asks: see
  the difference, save yours over it, or keep the file as it is. Off while
  the agent is changing that file, and for a file that is not text or is over
  256 KB. An edit left with its conversation is there when you open it again,
  until Ferlo quits.
- **Create PR** (25/12), on the card of the files it changed last and over the
  code once the agent stopped: a screen where the code is. What goes comes
  ticked (the conversation's files, and those you changed with Edit), the
  folder's other changes unticked; the commit message, the title, the
  description and the branch's name come written by Claude Code, for you to
  change (without it, you write them); **Who approves**, optional, shows who
  approved yours before and a search, with nobody marked; and a draft. The
  button says what it does. On a branch everyone shares (the main one,
  develop, staging, a release) a new one is created, and the pull request goes
  back to it; in a branch with an open pull request it is **Send to PR #128**:
  commit and push.
- **Asked in the conversation** ("sobe um PR e pede para a Ana aprovar"): no
  click. The agent does the rest of the message; then Ferlo does the same
  steps, with the conversation's files, and a card there shows them. Only
  words you typed ask for it, never an answer, a file, several lines pasted or
  a reviewer's points; not a question, nor one that waits ("after I approve").
  Claude Code, writing the texts, reads the message too: when it does not ask
  for it now, with all that changed, or there is no Claude Code, nothing is
  made and the card opens the screen. A notice says how it ended when the island is closed.
  An approver is somebody your message names; one not found is said, and the
  card asks once it is there.
- **Its steps:** look for passwords, the branch, `git add`, the commit (your
  hooks run), the push, the pull request, the approval. One that fails says
  why in the program's words and **Try again** goes on from it; **■ Stop** ends
  it, what was done staying. A line that looks like a password stops it before
  the commit, and before the push for commits of before: which file and line,
  never what it says; leave the file out, or say it is none (the system
  asks). A commit's message, the title and the description are looked at too.
  Never to a shared branch, never forced, and never a commit that came after
  the one looked at. While it goes, a message for that conversation waits, and
  so does another pull request of the same folder.
- **Terminal · folder web**, at its foot: your shell, in the conversation's
  folder, started by that click. The same one as under Tools: with one in use
  elsewhere it asks before ending it.
- **One the island started** (#263), while the island's log keeps it (its
  last 10 conversations), goes on right under its history: a field
  ("Continue the conversation…"; Enter sends, Shift+Enter breaks the line,
  Esc leaves it, what you wrote kept). Its folder is the conversation's
  (another folder is a new conversation); the model, the mode and the
  reviewer are the box's, picked there or here and remembered for both.
  One message at a time: while it still answers, Enter says so. Above the
  field, why its last message failed and what the reviewer found (**Ask to
  fix** puts its points in the field, above what you wrote); beside **Open
  the folder**, **Stop** while it runs, and **Run the plan** after a Claude
  Code plan (the field gets "Go ahead and carry out the plan.", in Manual). After
  Enter the history reads it again. An older one goes on in the terminal,
  as the others do.
- **Under it:** the command that continues it from a terminal (`cd
  '<folder>' && claude --resume <id>`, `… && codex resume <id>`; on Windows
  PowerShell's `Set-Location -LiteralPath '<folder>' -ErrorAction Stop; …`:
  never the agent elsewhere when the folder is gone; none when its file
  names no folder), **Open the folder** (Finder, Explorer, the file
  manager: a folder only, as the system resolves it; on macOS one with an
  extension, or an app's own layout, which may be a package such as an app
  or an installer, is shown selected in the folder it is in, never opened),
  **Copy the command**, **+ New in this folder** (under every history: back
  to the list with the box open, with this conversation's agent and folder,
  #263), and **Continue**: the island's terminal starts the agent
  itself, `claude --resume <id>` or `codex resume <id>`, in the
  conversation's folder. The id goes only when it cannot pass for an option
  (a letter or a digit first), the folder only when it is absolute and
  still there; both are read in Rust from the list's own reading. With the
  terminal in use it asks first ("End it and continue there?"). Said
  instead: the file is no longer here (deleted since the list was read
  too), its folder is no longer there, its agent was not found on this
  computer.
- **Hide or delete:** "…" on a row (in sight on hover or with the keys on
  the row) opens its actions under it: **Hide from Ferlo** (its files stay
  as they are) or **Show again**, and **Delete…**, off for one at work now
  (in Now). Delete asks in the row first: "Delete “…”? Its file goes to the
  Trash (you can get it back from there). After that, Claude Code can no
  longer continue this conversation.", and says so when its helpers' files
  go with it. **Move to the Trash** takes it out of the list with
  "Deleted ✓ · Undo · goes to the Trash in 5 s": Undo puts it back and
  nothing moves; past the 5 s Rust moves it, then says how many stayed
  because they were running and how many the system did not move.
  **Select** picks several (one at work cannot be picked): Hide them, or
  "Delete N…" with one question, 100 at a time at most. The hidden ones
  leave All and its count; "Show hidden (N)" shows them, tagged "hidden".
  Esc closes the question, then the actions, then Select.
- The hidden ones are written down in Ferlo's own `hidden-conversations.json`
  in its data folder (`claude <id>`, `codex <id>`; the newest 1,000), never
  in the agents' files.
- **The Trash** is the one way Ferlo changes an agent's files (decision 48):
  a conversation found by its id among those read for the list, a file
  still (not a link), and stopped: not at work in Ferlo, nor written to in
  the last minute (an agent at work with no hook). It goes to the system's
  Trash, never deleted: Finder's on macOS (with Put Back); the Recycle Bin
  on Windows, where one it would not take (on a drive without one, too big
  for it, or with the bin set to delete at once) is refused before Windows
  deletes anything and stays where it is, and should Windows still ask to
  delete one for good, its own question decides; the desktop's on Linux,
  through `gio trash`. With a Claude Code conversation goes its `<id>`
  folder beside the file (its helpers' conversations, the outputs it kept
  aside), first: should the file then be refused, the folder is in the
  Trash and the conversation stays, said so.

## Approvals

- A `PermissionRequest` shows a card: who asks and for what, in words
  ("Claude Code wants to run a command", the tool's name beside it), the
  folder ("in the folder api" · "Answer in terminal"), the detail (command /
  file path / notebook path / URL), and **⋯ Always…** on the left, **Deny** and
  **Allow once** on the right, Allow once the only filled button. "⋯ Always…"
  (#305) allows nothing yet: it opens a row that says exactly what Always
  would allow ("Always allow npm: every "npm" command, without asking"),
  and a click on that row does. A helper's (#257)
  says which, with its sticker ("Explore (helper) wants to run a command",
  "for the conversation in api").
- A risk shows only as a fact, never a guess from the command's text: "outside
  the project folder" when the path of a file tool (Read, Edit, MultiEdit,
  Write, NotebookEdit; Grep and Glob's folder), as written (a relative one
  from the working directory, `.` and `..` followed, letter case aside on
  macOS and Windows; a Windows verbatim `\\?\` path is not judged), surely
  leads out of the project Claude Code gives its hooks
  (`CLAUDE_PROJECT_DIR`, not the working directory, which a `cd` moves);
  "outside the sandbox" when a Claude Code shell command asks to run there.
- The buttons light up once a click on them counts (400 ms; a card seen
  again after the island folded waits anew). After a click on the card that
  counts, pressed and let go past its buttons with the primary button, ↵
  allows it and esc denies it, until a click goes elsewhere (one on its
  buttons, or of another button, too); a key held down, a focused
  button's, or one while the box is open is not the card's, and
  Always has no key. "Rule saved" shows a moment after an Always, once the
  rule is kept and written down, and a screen reader says it.
- An `Edit` card shows the exact change and a `Write` card the whole new
  content, as a line diff (at most 300 lines; the rest is counted, and the
  terminal shows it all). Redraws keep the scroll position.
- The decision is bound to the exact request id; anything else (timeout, stale
  id, duplicate) resolves to "no decision" and the terminal takes over.
- The card disappears the moment its connection closes (hook timeout, or the
  user answered in the terminal). The relay waits 110 s (hook timeout 120 s;
  the app's own limits, 115 s and 118 s, only back it up), long enough to read a
  multi-question card; "Answer in terminal" hands it back sooner.
- "Always" stores a rule applied by Ferlo, never written into the agent's own
  settings. The card states what the rule covers before the click.
  - A rule holds for the agent and the folder it was given for (#88): the
    project's, else where the agent stands; a request that tells no folder
    offers no Always. One from before 1.0 names neither and goes on holding
    for any, as it was given; Settings says so beside it.
  - What deletes, rewrites Git's history or changes production is asked every
    time (#89), whatever rule would cover it: `rm`, `rmdir`, `find -delete`,
    `git push --force`, `git reset --hard`, `terraform` / `terragrunt` / `tofu`
    `apply` and `destroy`, `kubectl delete`, `docker … prune`, `gh … delete`
    and the others the security notes read as such (`protection::destroys`),
    in any part of the line. What Git can still bring back on this computer
    (`rebase`, `commit --amend`, `branch -d`) is not among them. Its card is red, says so, rings as a failure
    does, and offers no Always. A command over 8 KB gets no rule either: it
    may not have been read whole.
  - Shell commands generalize to their program: Always on `cargo test` allows
    every `cargo …`. Only a single plain command can create or match a rule —
    a line with chaining, pipes, redirection, substitution (`; & | < > $ ( )`
    `{ }`, backticks, backslash, newline), a `VAR=value` prefix, a program
    word with a glob, quotes or `~`, or a command runner (`sudo`, `sh`, `env`,
    `xargs`, `noglob`, `caffeinate`, `pwsh`, …, under any path, case or `.exe`
    suffix: `/bin/bash`, `BASH`), an interpreter or package runner (`python`,
    `node`, `bun`, `deno`, `ruby`, `perl`, `php`, `osascript`, `npx`, `bunx`,
    versioned names like `python3.12` included) always shows a card and offers no Always.
    Neither does a command that asks to run outside Claude Code's sandbox
    (`dangerouslyDisableSandbox: true`), and no rule allows one; a command
    the sandbox settings exclude is not told apart. A program word with a
    blank other than a space or a tab gets no rule either.
  - Every other tool must match its detail exactly; a card that shows no
    detail (an MCP tool, say) offers no Always.
  - Rules persist in `rules.json` in the app data directory, are re-validated
    on load, and can be reviewed and removed in Settings.
  - What a security note says to ask about (#14) is asked every time: its
    card offers no Always, and no rule allows it.

## Questions

The `PreToolUse` of `AskUserQuestion` renders its options as buttons (single
or multi-select, up to 4 questions, 8 options each). A lone single-choice
question is answered by one click; otherwise "Send answer" enables once every
question has a choice. Answers are validated in Rust against the card's own
options before anything is sent. "Answer in terminal" returns no decision.
A helper's question (#257) names it beside the title ("Explore (helper)").

The question texts and option labels are the keys of the answer, so a card
appears only when it can show every question whole: at most 1000 characters
per question and 300 per label, no two questions with the same text, and no
invalid question among them. Anything else is left to the terminal.

## Asking from the island (#86, ADR 0006)

- **The box** (#263) is at the top of the Agents tab, in Now and in All,
  with the list under it. Closed, it is one line: **+ New conversation**,
  what you wrote ("Draft: …") or "What do you need?", and who answers and
  where. A click on it, or on the mascot (a nudge anywhere else on the
  island stays a nudge), opens it on the Agents tab, over the list (not over
  a conversation's history); the island grows by 160 points while it is open,
  so the list stays in sight. Open: "New conversation" and **Close**; **With**
  who answers, by name (Claude Code, the Codex, the terminal), in their
  colors, the one answering now with a ring of it; a CLI Ferlo did not find
  is greyed with "install". After the terminal, each bot of Ferlo (JiraBot)
  by its face alone, its name with the pointer on it; a click leads to its
  section, the keys where you ask. What you write goes in one field in that color,
  its icon at the start; under it **Folder ▾**, **Model ▾** and **Mode ▾**,
  each with what is picked, and the experimental reviewer's switch. Enter
  sends; **Close** or Esc closes it and keeps what you wrote (Esc elsewhere
  in the island closes it too, before the island). The box takes the
  keyboard only after a click inside it; a click outside gives it back, and
  closes it, keeping what you wrote.
- **Mode** (#219, ADR 0006), a menu with what each one does, as in the
  agents' own menus. Claude Code: **Manual** (the default: every action a
  card), **Edit automatically** (it edits the folder's files without asking;
  commands still become cards), **Plan** (it only reads and writes a plan)
  and **Auto** (Claude Code's own check approves what it judges safe; the rest
  becomes a card). The Codex: **Edit automatically** (the default: its
  sandbox, as before), **Plan** (its sandbox, read-only) and **Auto** (its
  sandbox; what goes beyond it, the Codex's own reviewer judges). A Claude
  Code plan done gets **Run the plan** under its history (#263): the same
  conversation goes on in Manual, with "Go ahead and carry out the plan." in
  its reply for your Enter (the Codex's Plan writes no plan: only its sandbox
  is read-only). The reviewer never runs after a plan. Never a mode that skips the cards
  (`bypassPermissions`, `dontAsk`, the Codex's full access).
- **Model:** the agent's own menu, read from its CLI (Claude Code's on its
  control channel, without a session or a model call; the Codex's catalog):
  each model with its name, version and what it is for, the default first
  ("Default (recommended)"). Until it comes, or with a CLI that cannot say,
  Claude Code's aliases (Fable, Opus, Sonnet, Haiku). Under the models, the
  **effort** as dots, only the levels that model takes (none picked: the
  agent's own), and for Claude Code **Ultracode** (many agents on one task;
  it uses much more of your plan), when its CLI says it can be turned on.
  The box remembers each agent's last model, mode and effort; Ultracode is
  kept nowhere (Claude Code keeps it nowhere either).
- **Folder:** the last one used, the folders of recent sessions, and
  "Choose…", the system's folder picker. A folder never used from the island
  asks "Trust this folder?" before the request goes.
- **After Enter** the box closes and the island stays on the list, the new
  conversation outlined in Now and in All (All reads it again until its
  agent has written it) until the box opens again or the island folds.
  Until it has a conversation (waiting its turn, or starting) it is a row
  at the top of Now and All: its folder, "waiting its turn" or "working",
  your message, and **Stop**. The request is a session like any other: the
  island shows the agent's icon and what it does. A permission is a card
  marked "asked from the island", which waits up to 9 minutes; unanswered,
  it is a "no", with an amber notice. When the agent finishes, a green
  notice says so, with the conversation's name; a click opens its history,
  with its reply (#263). One that failed before starting a conversation:
  the click puts your message back in the box, above what you wrote, with
  why.
- **Conversations** (#225): each message from the box starts a new
  conversation (#263); one the island started goes on under its history in
  All (*Every conversation* above), in its own folder. Ferlo keeps the 10
  newest conversations, each with its last 50 messages, 100 in all. Up to 3
  requests run at a time; a fourth waits its turn. Quitting with requests
  running asks first.
- **Codex** runs in its own sandbox: it writes in the folder and in the
  system's temporary folders (in Plan, nowhere), has no network and never
  asks (no cards). In Auto, what goes beyond the sandbox (the network
  included) its own reviewer may allow.
- **The reviewer** (experimental, off by default): after a Claude Code request
  that changed files, a second read-only run lists what it found, as a card
  with **Ask to fix**, **Ignore** and **Copy**. Its settings (name, color, what
  it looks at, how strict, which model, one instruction of up to 300
  characters) are in Settings → Reviewer. Switched on in the box, it says over
  the field that it only reads and what it looks at (or that it is as it
  came), and what it misses to run (Claude Code not found); **Adjust…** opens
  Settings at its block.
- **Skills and plugins** (#227), a page of Settings: what each agent has
  installed, Claude Code or the Codex, with a search by name or what it does.
  Claude Code: its plugins (each with its skills), your skills, its subagents
  and, closed, its own commands, all from the answer its models came in (no
  file of yours read, no model call). The Codex: your skills (the name and
  description at the top of each `SKILL.md` in `~/.codex/skills`) and the
  plugins its `config.toml` turns on (only those tables are read), each with
  what its manifest says it is for and its skills. Only shown: Ferlo installs,
  removes and changes nothing, and an item's settings are never shown. Files
  are read within a size, and links are not followed.
- **Explain** (#162): under an Atlantis plan that changes something, a button
  among the card's links asks Claude Code, with no tools, what the plan
  changes, what is risky and whether it can be undone, from the plan as Ferlo
  read it (its counts, alerts and changes by resource). The three answers
  replace the button, marked "written by Claude Code · may be wrong"; asked
  again for the same plan run, the same answer. A new plan run asks anew.
- **The terminal** has a section of its own in the sidebar, under **Tools**
  (#305). **Open terminal** there, or a click on its icon beside who answers,
  starts your login shell in your home folder (PowerShell on
  Windows); opening the section alone starts nothing. It is as tall as the
  section, so the grip makes it bigger. It keeps running while the island is
  closed or on another section, a green dot beside its name; **End** closes
  it, and so do its `exit` and quitting Ferlo. With the keys in it, every key
  is the shell's, Esc too (vim, a pager), and ↵ never answers a card; a click
  outside closes the island. A card that comes meanwhile is a line on top,
  **Answer ›**. A conversation's **Continue** (#262) starts its agent there
  instead of the shell, in the conversation's folder ("Claude Code · going on
  with the conversation"), with a link back to its history. Opened beside a
  conversation's code, it is your shell in that conversation's folder.
- **Kept:** the last 50 requests, in a private file in the data folder.
- **No `claude`:** the box says how to install it; Settings → Agents shows
  which one Ferlo found.

## Tasks (#307)

- **The file.** `Tarefas.md` in Ferlo's data folder, only on this computer:
  one line per task (`- [ ] Title ⏰ 18:00 🔺 🔁 every week 📅 2026-12-21`), its
  description and its steps under it, and what only Ferlo reads in a hidden
  comment (`%% ferlo … %%`). It can be changed by hand: each change reads it,
  changes it and writes it back; nothing in it is cut, and lines that are no
  task stay, on top. The signs at the end of a name are read as such, however
  they came there; an hour or a repeat with no day stays in the name. A file
  that cannot be read, or over 2 MB, is an error, never written over. "See
  the file" shows where it is.
- **Writing one** (`ferlo_core::tasks::words`, no AI): the day ("tomorrow",
  "Friday", "20/12"), the hour ("at 2pm", "14h30", "in 20 min"), the urgency,
  the repeat (every day, weekdays, every week) and how long before to tell,
  in Portuguese and English; the rest is its name. An hour with no day is
  today, or tomorrow once it has passed, and the island says so. "3/4" with
  nothing around it that says a day stays in the name. A meeting or
  a call is told 10 minutes before (Settings: on time, 10 or 30), any other
  thing on time.
- **The list:** late, today, tomorrow, next days, no date, done (the last 50
  are kept). A click opens a task in place, and the same click, its arrow or Esc closes it (#313): its name, its description, its
  steps, what it is tied to (pull requests in sight, Atlantis plans,
  conversations at work, kept with their title), its urgency, when to tell, the day, the repeat.
  Done on one that repeats turns it to its next day. Done, deleted or put off
  to tomorrow have an **Undo** for 4.5 s, from the reminder too. What you
  write in it is kept as you write; if the file cannot take it, it stays
  open, with what you wrote and why.
- **Changed by talking to Ferlo** (`ferlo_core::talk`): with his AI on, the
  open tasks and the last done ones (title, day, hour, repeat, priority; 80 at
  most, credentials masked, never their descriptions) go to the model you
  chose with what you type. It answers with steps that name a task and what
  changes in it, read by the same words as above; each waits on its card for
  your click, or all of them with one, and one **Undo** puts them back. A
  delete is never one of several.
- **The agenda:** seven days from today, then the hours of one, 7 to 21; a
  click on an empty hour puts there what you write next. The ones with no
  hour are under it.
- **The reminder.** At its time (within 10 s) the closed island grows into
  it: **Open**, **Put off** (10 min, 1 h, tomorrow) and **Done**. An agent's
  card always comes first. *Normal* sounds as "Done" does and, after 20
  seconds in sight without the pointer on it, goes to Home. *Important*
  sounds amber and stays until you answer. *Urgent* sounds red, again every 5
  minutes (Settings: 5, 10 or 15), in the quiet hours too unless turned off;
  with the sounds off, nothing sounds. Its **–**, or a click in it and then
  one outside, folds it to its line on the pill; an urgent one grows again at
  its next sound. A click in another app alone does not: it would go unseen.
  With another section open it is a line on top; in Tasks, its card.
- **Nobody looking** (#157): only an urgent one sounds, once; the others, and
  the ones whose hour passed with Ferlo closed or the computer asleep, come
  when somebody is back. A normal one of an earlier day does not: it is on
  Home, as late.
- **Home** shows what is late and what is for today, five at most.
- It needs Ferlo open: there is no notification of the system's, and nothing
  goes to a phone or another computer.

## JiraBot (#309)

A section of the island where you ask about your Jira cards and your
Confluence pages (`src/island/jira/`, `src-tauri/src/jira.rs`, rules in
`ferlo-core/src/jira.rs`). Why it works this way: ADR 0008.

- **Whose account:** yours, by the Atlassian connector turned on in your
  Claude account. Ferlo keeps no Jira password or token. Without the
  connector, the answer says where to turn it on; with Claude Code signed
  out on the computer, or its sign-in over, it says how to sign in.
- **Asking:** ↵ sends, ⇧↵ breaks the line, ■ stops it while it reads. One
  question at a time; a new one takes the last 6 along, and any that changed
  Jira. The model is Sonnet until you pick another, for as long as Ferlo is
  open. "+" starts another conversation: the one before stays in
  *Conversations* ([Chats](#chats-kept-and-minimized)).
- **Copying and rewriting:** any text of the conversation can be selected,
  and stays so when the island is drawn again. Under a message, with the
  pointer on it: copy it whole (an answer takes its links' addresses along)
  and, on yours, the pencil, which opens it in its place: ↵ sends, Esc leaves
  it as it was. The rewritten question takes the place of the old one and of
  what came after it; once one of those changed Jira, or may have, nothing
  leaves and it goes last. No pencil while it answers.
- **What you see:** each thing it read as a line ("Read PROJ-12"), then the
  answer. A link opens only on a site your account opened; any other is
  plain text.
- **Away from its section** (#313) it is never a notice like the others.
  *At work*, its face is on the closed island, its eyes going over what it
  reads, with what it does now when nothing waits for you; the pointer over
  it, a line with **Stop**; in the sidebar, the green dot. *Once it ends*, its
  face comes out of the island with a balloon: the start of the answer, or
  why it could not, with **See the answer**, copy and, when nothing was
  changed, **Try again**. The balloon goes after 12 seconds (not under the
  pointer), or with **–**; what is left is a line on the pill and on Home
  until you see the answer. Its sound is its own, two beeps and a note going
  up (down, when it failed), under the same volume, quiet hours and "which
  notices ring" as the rest; Settings has it to listen to. With nobody
  looking there is no sound, only the line; the balloon comes once somebody is
  back.
- **A change** (anything: comment, move, edit, create a card or a page,
  assign, link, log work…) is never made when it asks. At the end of its
  answer one card shows them all, at most 5: which card, the comment whole,
  each field as it was and as it would be; for any other operation, its
  name, its site and each input it sends, whole. One that may lose
  something for good (delete, remove, archive, revoke, close…) is red, says
  it cannot be undone, and Allow reads "Allow for good". No,
  Edit (the comments) and Allow; a click in the first 400 ms, or the second
  half of a double click, does not count (as on an agent's permission). On
  the closed island the pill grows into it, after the agents' cards; one too
  long to be read there offers "See it all" in place of Allow.
- **On Allow**, each change goes once, with exactly what the card showed;
  anything else it asks then is refused. Each is then told as made, not
  made, or unknown when Jira did not answer.
- **Nobody answers in 9 minutes:** it counts as No. Reading for over 5
  minutes, or making the changes for over 2, ends it with why.
- **An update** is not offered, nor installed, while a card of it waits or
  its changes are being made.
- **Two Jira sites** in the account: each change says which one it goes to.
- **Never:** delete what you did not ask for in your own message, use the
  search that spends the company's Rovo credits, or rewrite a description or
  a page outside the proposal beside it. What its card could not show is
  refused before it gets there.

## Chats, kept and minimized

Ferlo's, the JiraBot's and the ObsidianBot's conversations (23/12).

- **Kept on this computer** (`ferlo_core::kept`, `src-tauri/src/chats.rs`):
  a file for each, readable by your user alone, every text masked for
  credentials before it is written. Under *Conversations* (in Jira, in Notes,
  on Ferlo's page) each has a ☆ and a 🗑 with Undo.
- **They go by themselves** 30 days after their last message, or 7, 90 or
  never (Settings → Intelligence → Kept conversations, with "Delete them
  all"); past 30 conversations or 4 MB the oldest goes first. A starred one
  does not go by age.
- **Not kept:** what waits for your Allow. After a restart that question
  says it was closed before you answered; ask it again. A vault or a folder
  hidden in Settings deletes the ObsidianBot's at once: they may quote it.
- **Attached** (`ferlo_core::attach`, `src-tauri/src/attach.rs`): pictures,
  PDFs and text, pasted, dropped on the chat or picked with **+**, in these
  chats and in Claude Code's and Codex's. 5 in a message, 10 MB each, 20 MB
  together; what each is comes from its bytes. Ferlo keeps a copy in its own
  folder, a text with its credentials masked. It cannot see one in a picture
  or a PDF, and says so before the first goes. To Ferlo and the bots the
  content goes inside the message (no tool opens it), with the conversation's
  last ones again on the next questions; Codex takes no PDF there. An agent
  gets the copies' paths; a file it opens itself, picked with **+**, goes as
  its own path. A copy no conversation has goes a day later; an agent's,
  after the days chosen above.
- **A chat in use stays open:** with a bot, Ferlo or an agent answering in
  it, or a message of yours not sent, a click outside does not fold the
  island; **Minimize** does. At rest, a click outside folds it
  as anywhere else.
- **Minimize** (27/12; `src/island/minimize.ts`): one button, in the same
  corner of every screen of the open island, over what scrolls; beside a
  task, a note, a Jira card or the code, in that panel's own head. The
  island folds to its pill, with the cards in sight; nothing stops, and what
  runs keeps its face on the closed island.
- **Back where you were:** within half an hour the island opens on the
  screen you minimized, or on the chat a click outside folded, at the same
  place, with what you had written: a page of Settings and what happened
  today, on Home, too. After that, or with something waiting for you, on
  Home.

## The test build

Settings → General → **Build in use**: **Main** (the default) or **Test**
(`updates.testing`, kept as `test_builds`). It is the same installed app, with
the same talks, tasks and settings: picking one installs and restarts nothing.
On Test:

- a line on top of the open island, on every page: "Test build", and **Back to
  main**, which undoes the choice at once;
- **New to test**, first on the sidebar and under the choice in General, each
  with a yellow flask: the [Catalog](#catalog), **Your agents**, **Flows** and
  **Where it runs**. The last three are not built: each says what it will do,
  with a sketch, and nothing in it can be turned on;
- the test versions arrive too (see [Updates](#updates)).

On Main none of it shows. Asked by talk for the Catalog on Main, Ferlo opens
General, where the build is picked.

## Catalog

Only on the test build: everything Ferlo can use, in groups (agents, code,
work and notes, platform, where it runs, others), a card each: its name, what
it does, what it is good for and one of six words. **Connected**; **needs a
look**, connected with something for you to fix; **not connected**; **to
check**, while Ferlo was not told yet, or when only using it tells (the
Atlassian connector of your Claude account, until the JiraBot's first answer); **experimental**, to try, may fail; **coming**, for what is not built
yet. The search finds by name, use or group, accents or not; **All**,
**Connected**, **Experimental** and **Coming** filter.

A click opens one beside the list: why it is not simply connected, who uses it,
where its key lives, and one button: **Open** (where it is used), **Connect** or
**Fix it** (its page in Settings), with "‹ Catalog" to go back; for what is
new, **Give a suggestion**, which opens Suggestions with its name written. Esc closes it.
The catalog changes nothing itself and asks nobody anything: it tells what the
rest of Ferlo already knows (`src/island/catalog/list.ts`).

## Cleanup (#310)

In the sidebar, under the Terminal: what takes the disk and the memory. The
folders are only measured when you open it (again after 10 minutes, or with
**Measure again**), and nothing goes by itself. Beside its name, the size of
what is marked.

**Disk** and **Memory** are on top (macOS, #312), each with how much is used
and what it leads to; the one you click shows only its own below. Memory has
what the agents left and the apps; Disk, the rest. What the disk has free is
the Finder's number: what the Mac clears by itself counts too. Amber: the
memory at its limit, or the disk under what you call almost full.

- **Left by the agents** (macOS): what a command of Claude Code or Codex
  started and left running, known by the mark both put on their commands. Of
  a conversation that is over, after a minute; of one still open, after ten.
  Never the agents themselves, the MCP servers of an open conversation, an
  app or Ferlo. Of its arguments, only plain words of known tools are shown
  ("npm run dev"). **Stop** asks it, and what it started, to end; it is never
  forced, and the row says when it stayed.
- **Development leftovers:** Xcode's DerivedData; `target/` beside a
  `Cargo.toml`, with Cargo's own tag in it; `node_modules` beside a
  `package.json`, of a repository where nothing was touched or installed for 60 days; the caches of
  Homebrew, npm and bun. They go to the Trash. Already marked, except a
  `target/` built in the last 7 days.
- **System:** each app's folder in `~/Library/Caches`, over 50 MB, never
  marked for you, and never Apple's, Google's or JetBrains' (they keep more
  than a cache there). Downloads older than 90 days are only counted, on your
  click, and shown in the Finder: the Mac asks your permission then.
- **Gone for good**, in red, never marked for you, and asked twice: Docker's
  unused images (`docker image prune --all`, only of a Docker on this
  computer, the one that was measured) and emptying the Trash (macOS, through the Finder).
- **Apps using memory** (macOS): every open one, the biggest first, by the
  name the Mac shows (with no icon in the Dock, only from an Applications folder), counted as the Activity Monitor does. **Quit** is the
  app's own: it may ask you to save. Ferlo and the Finder are listed without it.
  Safari's pages are programs of the Mac's, not in its sum.
  There is no "free memory" button: it does not help.
- **In use now** (something in it was written in the last 10 minutes, or not
  all of it could be read): shown,
  and it cannot be marked. One a program runs from (macOS) stays when you clean.

**Clean** shows the list as it is at that moment, and asks. Each folder is
looked at again before it moves: still the same kind, in your home, reached
without a link, not in use. What is not, stays, and is named. The Trash is
emptied first: what goes now can be put back, and if it was not emptied,
nothing else is done. Moving to the Trash frees no space until it is emptied,
and Ferlo says so.

Not looked into: Documents, Desktop and Downloads (on a Mac), Library (but
for the folders above), hidden folders, an Obsidian vault, and deeper than 8 folders.
In Settings (#311) you pick, in the system's own window, the folders where it looks for
projects (then only there, Documents included) and the ones it never enters: nothing in
them is listed, measured or moved, the known caches included, nor a folder that holds
one; it is asked again for each folder right before it goes, by the name it has then. Only folders in your home, by their real name, in a
private file of Ferlo's (`cleanup.json`); a file that cannot be read lists no folder, and Cleanup says why. On
Windows and Linux there are no programs, memory or emptying the Trash.

**Warnings** (#312), each with its switch, in Cleanup and in Settings. No
sound: an amber line on the island and on Home, which goes by itself once it
is over; a click opens Cleanup on that part, × puts it away.

- **Memory at its limit** (macOS, on): the Mac itself says it is critical (the
  Activity Monitor's red; yellow is how a busy Mac spends its day) for 2
  minutes without a break. At most once an hour, while Ferlo stays open.
- **Disk almost full** (on; not on Windows): under 20 GB free, or 10 or 50. At
  most once a day, Ferlo opened again or not.
- **An agent left something running** (macOS, off): an hour after its
  conversation ended, as Ferlo saw it. Put away, that one is not told again
  until Ferlo is opened again.

While one is on, Ferlo looks once a minute (at the programs, every five), and
never while nobody is at the computer.

## Music (#314)

The Spotify app already on the Mac, shown and controlled (macOS;
`src/island/music/`, `src-tauri/src/music.rs`, rules in
`ferlo-core/src/music.rs`). Spotify is what plays: Ferlo has no sound of its
own in it, and needs no account but for the whole playlist.

- **Where:** at the sidebar's foot, the cover, the song, pause and next, and
  a click opens Music; on the closed island, its cover (the small one) or
  three bars, still while paused or with nobody looking; in the peek, a line
  with the same controls. Paused, it stays there to play again, until Spotify
  closes (22/12). Settings hides all of it, or only the bars.
- **Music:** the cover, the song, the artist and the album; where the song is
  and the volume, both dragged; previous, play and pause, next; what comes
  next; repeat and shuffle; how much memory Spotify takes (measured when
  Music opens, after the rest is read, at most every 30 s) and **Close now**.
  Before you signed in (see *Coming next*), the last ten songs since Ferlo
  opened instead (a click plays one again, out of the list playing now).
- **Repeat:** off, the list (the playlist or album, Spotify's own), or this
  song. Spotify lets no other app ask for the last one, so Ferlo takes the
  song back to its start 0.9 s before its end; when Spotify blends one song
  into the next, it goes back to the one before. A song you skip is skipped;
  in its last 13 seconds and in Spotify itself, where that looks like a blend,
  it comes back once.
  It holds while Ferlo is open.
- **How it knows:** Spotify tells the Mac's other apps when a song starts,
  pauses or changes; nothing is polled. The cover, the volume, shuffle and
  repeat are asked of it, by AppleScript worded in Rust, as is each control.
- **Permission:** the Mac asks, once, whether Ferlo may control Spotify, and
  only after a click of yours; before it, only what Spotify tells by itself
  shows, and Music says it needs your yes, never that nothing plays. Ferlo keeps the version it was allowed in (`music_allowed`), for
  another one may be asked about again (so may this one, if the Mac's
  permissions are reset). With Spotify open and no version kept, Ferlo asks
  the Mac alone whether it still lets, which never shows a question nor opens
  Spotify: if it does, Ferlo reads at once (22/12). Spotify just opening, with
  the Mac say, answers nothing yet: it is asked once more a second later.
  Refused, Music says where to change it.
- **Closed:** play opens it, with no window unless you choose so, and it goes
  on with what it had. After ten minutes paused it can be closed by itself
  (off), as its own menu does, never by force, once it says it is still paused.
- **Coming next** (#315, ADR 0009; `ferlo-core/src/music/roll.rs`): under the
  controls, one list that rolls, each song with its small cover: up, what
  played; the song on now, larger and in its cover's color; down, what comes
  next.
  - *From a playlist, an album or the songs you liked:* the songs before it
    there, the next twenty as Spotify's site tells them (those you put in the
    queue too), then the rest of the list. Five hundred at a time, the rest
    with **Show more**. A click plays one, and the list goes on from it.
  - *Shuffled, or a song on its own, a radio, an artist's page, somebody
    else's playlist or one of Spotify's:* what played since Ferlo opened, and
    the next twenty. A click on one of them goes on to it as so many presses
    of next, so what comes after it stays; on one that played, it plays alone.
  - The site tells twenty songs at most, and starts over to fill them: what
    comes twice is dropped. A file of yours shows, and cannot be picked.
  - Another song: the list slides to it and its cover flies to the player,
    which takes its light. Gone far from it, the list stays where it is, with
    **Back to this song**. Nothing moves with the island closed, nor with less
    motion asked for in the Mac.
  - Only Spotify's site tells all this: you sign in once (Settings → Music),
    in three steps, with an app of your own there. Before that, Music has one
    line that leads to it. Signed in before Ferlo asked for what comes next,
    you have the list alone and a line to sign in once more; giving up on it
    keeps what you had.
- **A click stays on the island:** Spotify comes to the front with every song
  it is asked for by name (its own bug). When it comes, up to three seconds
  after such a click, Ferlo sends it back, hidden or behind, with the app you
  were in in front; with Spotify itself in front, nothing changes. Only **Open
  Spotify ↗** and **See in Spotify ↗** show it.
- **When it asks the site:** when Music opens, and when the song, shuffle or
  repeat changes with Music in sight; the same list is looked at again after
  two minutes, and read again only if it changed. Asked to wait, it waits as long as told.
- **Refused by the site** (the account you signed in with is not your app's,
  or not Premium): Music says so, with the site's own words under it and the
  way to another account. Its sign-in page always shows which account it is.
- **Signed out:** by you, or when the site no longer takes the key (six
  months, the access taken back there, or your app deleted): the key leaves
  the Keychain, and Music says so. A locked Keychain signs nobody out; one
  that does not let go of the key keeps you signed in, and Settings says it.
- **What leaves the computer:** the covers' download, from Spotify's
  pictures server (`i.scdn.co`), up to 200 KB the player's and 40 KB each of
  the songs in sight, kept in memory; and, signed
  in, those questions to `api.spotify.com` and `accounts.spotify.com`. The
  list is kept in memory only.

## Hook installer

On a new install, the island's First steps offer it (**Review the change ›**),
and Settings → Agents at any time. It reads `~/.claude/settings.json`,
shows the exact line diff of the merge (Ferlo entries only — existing entries
and key order are untouched) and writes only after the user clicks Install:
dated backup first (`settings.json.cortex-backup-YYYYMMDD-HHMMSS`), then an
atomic write. If the file changed between review and install, the install is
refused. Invalid JSON is reported, never "repaired". Hooks point at a stable
copy of the relay in the app's data directory, refreshed on every launch.

## Protection (#14)

Security notes, in Agents › Security: each says, per kind of action, Livre
(free), Perguntar (ask) or Bloquear (block), which files the agent never
reads, which commands of yours it holds back, instructions kept with it, and
who it applies to. The Base note is always on, for everyone; when two notes
apply to the same agent, the strictest wins (Block > Ask > Free).

- **Where.** `ferlo-protection.json` in the app's data directory, written by
  the app only (temp file + rename, private). Never in the agent's settings.
- **Comes all free.** An update changes nothing; Agents › Security offers,
  once, "Use the recommended": passwords and keys and history rewrites
  blocked; production, deleting for good, installing programs and writing
  outside the project asked; GitHub free.
- **The relay decides, alone.** On Claude Code's `PreToolUse`, `cortex-hook`
  reads the notes and the call (Bash or PowerShell command, Read/Edit/Write path, Grep and
  Glob path and pattern, with the session's folder) and prints, before it
  sends anything, `permissionDecision: "deny"` with a short reason in the
  notes' language, or `"ask"` (the agent's own permission prompt). Free
  prints nothing. With Ferlo closed it decides the same, without waiting on
  the socket. Any failure (no file, unreadable, over 256 KB, invalid, not
  this version) is no decision.
- **Recognizing a kind** is conservative: a shell line is split on `;`,
  `&&`, `||`, `|`, newlines and substitutions, each `$(…)` and backticks
  read on its own; `sudo`, `env` (`-S` split as env splits it), `VAR=value`,
  `xargs`, `bash -c "…"` (its options before or after `-c`, grouped too),
  `find`'s options before its paths and the shell's own words (`if`, `then`,
  `do`, `!`…) are looked through; `$'…'` is decoded as bash does (bytes, a
  NUL ends it); `~` and `$HOME` are expanded; here-documents are data. A
  variable that cannot be resolved counts as "outside the project". Writes to
  the system's temporary folders are not "outside". One call's reading has a
  work budget (nested `find -exec`, long folders), paid before anything is
  built: past it the rest is not read, and what was found stands. Looking
  for where a `$(…)` ends takes a few passes over its line at most.
- **PowerShell** (#319), from its own tool or as `powershell -Command "…"`,
  is read into the same kinds: `\` separates folders, the backtick escapes,
  `(…)`, `$(…)` and `{…}` are read on their own, and the cmdlets that delete,
  write, read, download or install count by their full and short names
  (`Remove-Item`, `ri`, `del`), their arguments by name. `Env:` and the
  temporary folder are free; the registry is outside the project. What nobody
  can read there (`-EncodedCommand`, `iex $x`, `& $x`, blocks nested past 32)
  is asked about, never blocked, while a note holds something back. `cmd /c`
  is read as such a line.
- **Ferlo guards itself.** Once any note holds something back, the notes file,
  the log, the one-time exceptions, the relay's copy and the socket are
  always blocked for agents, and so is deleting or moving a folder that holds
  them (`rm`, `mv`, `find -delete`); reading or listing that folder is not.
  It is not an option. Notes that would not read back (over 256 KB) are
  never written.
- **What it blocked** is appended by the relay to
  `ferlo-protection-blocked.log` (private, never through a link, put aside at
  256 KB) and shown under each note and in Home's day ("Ferlo blocked a
  command"). The event sent to the app carries `cortex_protection`, the
  relay's own mark (one in the payload is dropped).
- **Allow once** a blocked call: the system asks first, showing the tool,
  the folder and the whole command or path (a search's pattern and path);
  then only that exact call (its whole input but a shell's description, in the
  same folder: a digest the relay wrote in the log), in
  that conversation, for 10 minutes, once (a file the relay removes as it
  lets the call through; one that would last longer is ignored). Never for
  Ferlo's own files, checked by the relay too, nor a call cut for its size,
  longer than the question shows (1,000 characters) or logged without its
  digest. The app clears only the spent exceptions in their folder, never
  through a link.
- **Less protection is asked by the system:** turning a level down, removing
  a file or command, deleting a note or taking it away from an agent, or
  anything that turns Ferlo's guard of itself off, opens the system's
  question; a no changes nothing. Stricter needs no question.
- **Only Claude Code, today.** Codex conversations, the JiraBot and the
  Reviewer run without Ferlo's hook (`codex exec` has none; the bots run with
  hooks off), and the page says so. Instructions are kept, not sent yet.

## Settings

Settings are inside the island (#311), its sidebar's last section, and only
there (25/12): the menu bar, What's new and opening Ferlo again open the
island on them. Each subject is a card:
Personalization (Notices & sounds, Island, Appearance), General (the app,
Skills and plugins, About), Tasks and agenda, Agents, Reviewer, GitHub,
Cleanup, Music and Suggestions. A card of several parts has a way to each on top.
Every change is saved at once and says **Saved**; a change that fails says
why under its row.

- **The list** starts with how things are (Claude Code,
  GitHub, the version), what is missing in amber, each leading to its page.
  The search finds the very setting (accents ignored, "som" finds "sons";
  up to 12) and opens its page on it, lit for a moment. A list of yours
  (rules, accounts, plugins) is not searched. Esc leaves a field, then goes
  back to the cards, then closes the island. Left alone for ten minutes, it
  opens on the cards again. What is typed or picked there is never cut short
  by an agent's event: the pages are kept, not drawn again.
- **What leaves you less protected is asked by the system**, in a window no
  page can draw or answer (`src-tauri/src/question.rs`): removing Claude
  Code's hooks, quitting Ferlo from Settings (the menu bar's Quit, native,
  quits at once), taking a folder out of Cleanup's "never enters" and letting
  a blocked call run once. Loosening a security note is not asked: it is
  written on the page's click, with Desfazer after it (22/12). Closed,
  or not shown, is a no. Meanwhile the island folds, not to cover it, and
  opens on the same page after. The same for a folder being picked.

The mascot shows up at a few moments (About, an empty list, GitHub signed
in); a click makes it react as on the
island, and it stands still with Reduce motion.

- **Agents**: **Claude Code** shows hook status and offers reviewed
  installation or removal, with the exact diff and a dated backup before
  writing. **Always rules** lists local rules and allows removing one or all;
  removing all requires a second click within four seconds.
- **Island** turns the lively mascot on or off, sets the mascot's size on
  the island (small, 18 points tall as before, medium 24 or large 30; the
  folded island grows with it: 30, 36 or 44 px) and the island's screen and
  position.
- **Appearance** (#194) is what changes the app's face:
  - **Mascot**: a screen of its own (23/12). The mascot big in the middle,
    live, its eyes on the mouse, and over it the same one as on the closed
    island; arrows change it. Under it, one tab at a time: **Hats** (the
    antenna, or one of nine in 3D blocks; it wears none until one is
    picked), **Colors** (its body, screen, eyes and hat, ready-made or any
    other; the winter hats keep theirs), **Moods** (a look at each, nothing
    is saved) and **Mascot**, a gallery of twenty-two, or none, Ferlo's
    cube, the Sticker and the Bolt in front. Hats and these colors are the
    cube's alone. Small, a hat leaves its details out. Eyes the screen would
    hide are drawn black or white, and the page says so
    (`ferlo_core::look::Dress`). **Surprise** picks a hat and colors;
    **Back to default** undoes them. A mascot with a body of its own keeps its colors,
    and the island's color goes to its eyes or its light (#193). The cube
    (22/12) is Ferlo's own: a deep box of CSS 3D faces seen from the front,
    its light in its state's color, writing code while an agent works,
    hopping under a "!" when something waits for you, beaten up when
    something failed (a cracked screen, an X eye, a bent antenna with
    sparks, smoke), asleep with a "z". A
    new install starts with it, saved at its first launch; preferences that
    never had another pick (none, or the Sticker a new install saved by
    itself) move to it once, and any other pick stays.
  - **Colors**: the main color, the Sticker's body and, for who wears it,
    the bandana; each a row of ready-made colors, the app's own first, and
    the system's color picker for any other. The main color paints the
    brand's color everywhere (the highlights, the opening and its shades)
    and the mascot at rest: every mascot once picked; without a pick, the
    nine drawn in it, while the older ones rest in white as before. The
    island stays black and each notice keeps its color. Eyes that would
    vanish into the body (a contrast under 2.2) get a black or a white body
    instead, and the page says so (`ferlo_core::look`); a main color the
    black island would hide is refused. While a notice shows, the Sticker's
    body on the island is the dark one, whatever was picked, so the notice's
    color reads on it. A color from the picker is saved once the picker
    rests, and the rows are never redrawn under it.
  - **Opening**: its animation and its sound, each on or off. With the
    animation off a manual launch shows no opening, and the one after an
    update stands still. The mascot is changed here, no longer in the
    opening (#264).
- **Notices & sounds** turns the sounds on or off; picks how they sound,
  the family (picking one plays "Done" in it) and the volume; explains the
  colors, each with its sound to play; picks when they play ("Play a sound
  for" and the quiet hours); turns joining notices alike on or off
  (#258, #259).
- **Tasks and agenda** sets the reminders (#307) and shows the file they are
  kept in.
- **Reviewer** (experimental) is the mini reviewer (see
  [Asking from the island](#asking-from-the-island-86-adr-0006)) and the
  analysis of the pull requests that ask for your review.
- **Cleanup** has its warnings' switches (#312), and picks where it looks for
  projects (none: your whole home) and the folders it never enters (#311, see
  [Cleanup](#cleanup-310)).
- **GitHub** turns the pull request pill on or off, picks what else it tells
  ("Also notify", #260) and manages its accounts (see [GitHub](#github)).
- **The app** turns launch at login on or off (see below), and the update
  check, with **Update and restart** once a verified update is ready. It
  also picks the language (see [Language](#language)).
- **About** shows the app version, **What's new** (the list of the update
  screen, see [Opening screen](#opening-screen)), its local-only policy
  and Quit Ferlo.
- **Suggestions**: **Send a suggestion** (see [Suggestions](#suggestions)).

On macOS, Ferlo also has a menu-bar item with **Settings…**, **Send a
suggestion…** and **Quit Ferlo** (**Ajustes…**, **Enviar sugestão…** and
**Encerrar o Ferlo** in Portuguese). Send a suggestion… opens Suggestions with
the cursor in the box. It is a native menu, so it still quits when the island's web view
does not respond; a background app is not listed in Force Quit.
Opening Ferlo while it runs (the Finder, Launchpad, Spotlight) opens the
island on its Settings, the opening screen up or not.

WebKit can give up on the process that draws the island and leave the window
empty while the page runs on. So on macOS, 30 seconds after launch and each
time Ferlo is opened while it runs, or Settings from the menu bar, the app asks WebKit for a picture of the
visible island (up to three tries, 15 seconds apart). Two refusals restart
Ferlo; the new copy gets `--recovered-at=<time>`, and for ten minutes it shows
no opening screen and does not restart again. A slow picture never counts.
Cards still waiting go back to their agents, which then ask in the terminal.

## Language

Every text Ferlo shows is in English and in Portuguese (#154). **System**,
the default, follows the first of the system's preferred languages:
Portuguese when it is Portuguese, English otherwise (on Linux, `LC_ALL`,
`LC_MESSAGES` or `LANG`). Settings → General → Language picks **English** or
**Português** for good, or goes back to **System**. Everything changes at
once: the island draws again in place, its Settings on the page they were
on, and the menu-bar item follows. The opening
screen reads the language before it draws. The Windows setup (`.exe`) is in
English or Portuguese, following the system; the `.msi` is in English. What
GitHub, Atlantis and the agents write (titles, plans, commands, folders)
stays as they wrote it.

## Launch at login

On from the first launch, and from then on the user's choice in Settings
stands. The entry runs the app with `--autostart`: a LaunchAgent in
`~/Library/LaunchAgents` on macOS, the current user's `Run` key on Windows, an
XDG autostart entry in `~/.config/autostart` on Linux. No dependency writes
it. A dev build, or an app still on its disk image, never adds one. While on,
each launch rewrites the entry if the app moved.

The Microsoft Store's copy ([ADR 0010](adr/0010-microsoft-store.md)) is off until
the user turns it on: a startup task of its package, which Windows' Settings →
Apps → Startup shows too. Turned off there, only there it is turned on again,
and Ferlo's switch says so.

## GitHub

Opt-in in Settings, off by default. Ferlo reads up to 10 github.com accounts
from the GitHub CLI (`gh`). Accounts are shown by default and can be hidden in
Settings. Ferlo checks shown accounts about every 5 seconds while on (#260;
5 seconds after the last check ended, or when Refresh now is clicked). Once a
minute while GitHub keeps failing and while nobody is looking (#157: the
screen locked, ten minutes without input, or asleep); coming back is seen
within 5 seconds. Off means no polling or timers.

The island pill totals requested reviews, failing own PRs, and open PRs across
shown accounts. Its expanded GitHub card groups requested reviews and own pull
requests by account and shows checks, draft and review status. Each account
keeps its last good data after a fetch error. GitHub does not change when the
island folds.

Settings can run gh's browser sign-in, show its one-time code, and restore the
previous active gh account after adding an account. If gh is missing, Settings
offers to install it with Homebrew on macOS or winget on Windows when available,
or links to the GitHub CLI site. Ferlo validates each account token and passes
it only in the environment of that account's `gh api` children, without
storing or logging it. The accounts gh lists on github.com, the only host
read (when every one of them answered), and each account's token stay in
memory for 5 minutes (#260), so a
request starts gh once; Refresh now, turning GitHub off or on, and the end of
a sign-in or an install forget them. An account whose check fails loses its
token, has gh's accounts asked again and rests a minute, keeping its last
answer; the others go on. A check that began before they were forgotten
fails without a rest.

Each check of an account runs these requests, all reads (#131): the summary
query above, kept under 150 nodes so that it costs one point of GitHub's
5,000 an hour (#260); and GitHub's unread notices of the last day, in two
lists: all of them, of which "… workflow run failed for …" (an action the
user started) is kept, one per workflow and branch; and (#260) those the
user takes part in, which the rest cannot push off a busy first page, of
which are kept a mention of the user or a team of theirs on a pull request
or an issue, a comment on an own pull request and an assignment to a pull
request, one per thread, at most 20. Both are read no sooner than GitHub's
`X-Poll-Interval` (60 s usually, at most an hour honored; a "not modified"
that does not say keeps the last) after the last read, Refresh now
included, each asked with its last answer's `ETag` (`If-None-Match`): an
unchanged list answers 304, which GitHub does not count, and what was read
stands. Then, up to 3 a check, the words behind them: the comment a mention
or a comment points at, and each change request standing on an own pull
request; each is read once (a failed read is tried again after 5 minutes)
for who wrote it, its text without the lines it quotes, as one line, up to
280 characters, a review comment's file and line, and the review it came
in. An account's first answer, which is no news, waits for all of the marks'
words (up to 23 reads): a comment held back for them would ring after it. So
does the first answer after a kind is turned back on.
And, for up to 2 pull requests with an Atlantis run past its plan whose
`updatedAt` changed since their comments were last read (the least recently
tried first, per account), their last 8 comments (#161). Ferlo never marks
a notice read.

Atlantis (#161, `ferlo_core::atlantis`): the summary query also reads the
statuses of each pull request's last commit, with their links, and the
user's last 5 merged pull requests, and the last 10 merged ones the user
reviewed that GitHub counts approved, kept when the user's latest opinion
approved (#260). Opinions are each reviewer's latest approval or change
request: a comment after one does not hide it. `atlantis/plan` and `atlantis/apply`
tell the stage (planning, planned, plan failed, applying, applied, apply
failed; an apply counts when it came after the latest plan), each
`atlantis/plan: <project>` its counts ("Plan: 2 to add, 1 to change, 0 to
destroy.", or "No changes."). While a run goes (#173), a pending
`atlantis/pre_workflow_hook: …` means Atlantis prepares, else a pending
project status is the project running, since its time; a running plan lists
only the projects of this run, an apply each planned project (queued,
running, done, failed, not applied, or skipped without changes). A status's
link is kept only when the account that wrote the `atlantis/plan` status,
one whose name has "atlantis" in it, wrote it too, and only as an https link
to a host's `/jobs/` page, at most 512 characters. The
comments add the detail: the latest "Ran Plan for…" and its "Continued…"
parts (a quote does not count), project by project ("### 1. project: `a`
dir: `b`…"), each resource line (`# aws_x.y will be created`, `updated
in-place`, `must be replaced`, `will be destroyed`; reads, moves and imports
are left out), behind Terragrunt's log prefix or not, drift ("Objects have
changed outside of Terraform"), the first "Error: …" of a "**Plan Error**" or
"**Apply Error**", a "**Plan Failed**:" or "**Apply Failed**:" reason, and a
lock ("locked by … #331"). Once applied (#248), every apply comment ("Ran
Apply for…" and its continued parts) posted after the plan ran adds up its
Terraform ends ("Apply complete! Resources: 2 added, 1 changed, 0
destroyed.", behind any prefix, the three counts required; imports and
forgets left out): the apply's parts (`-p`), a run-all's units and a retry
together; with fewer projects ended in the comments read than projects
applied, the plan's counts stand in (a replacement once added and once
destroyed, as Terraform counts it). The applied card shows the three numbers, zeros too:
"Result", or "By the plan" for the plan's. The comments' counts replace the statuses' only
when they add up to them (replacements told apart); otherwise the statuses'
stand and the list is partial (a plan longer than the comments read, up to 60
groups). A detail is only shown with the plan run it was read for; while
planning, none. A plan failed only on locks waits, without a notice. The
environment of a project is the folder right before the region
(`…/production/sa-east-1/…`; a generated project name joins folders with
`_`), else, without a region, a production folder anywhere; production is
`production`, `prod`, `prd`, `infraestructure` or `network`, as the
maintainer set them. A failed notices request keeps the last failed actions;
a failed comments request is tried again after the others; when the comments
in sight hold no plan, what was known for the same run stands.

From all this the account's summary carries its notices: a review requested
(with its plan when that destroys nothing), an own pull request approved (not
a draft; with failing checks, the failing notice stands beside it), one with
failing checks (not when Atlantis failed: its notice says why), a plan that
destroys or replaces something (own or review), an own plan ready that only
adds or changes, a failed plan, an own apply done (for an hour, merged or
not) or failed, a failed action (opening the repository's Actions page, since
GitHub's notice names no run; one on the branch of an own pull request is left
to that pull request's notice, unless Atlantis's failure speaks for that pull
request: a workflow that never started fails no check run, #260). An Atlantis notice is new with each run.
And (#260; each can be turned off in Settings → GitHub → "Also notify", all
on by default): a mention, once per thread, with its words while they name
the user (or a team, for a team's mention) and are not the user's own or a
bot's; a comment on an own pull request, once its words are read, each
comment once, unless the user, a bot or an account that writes Atlantis's
statuses wrote it, or it came in a change request told already (not while
change requests are turned off); an
assignment, without words; each change request standing on an own pull
request, one per review, amber, with its words, never a bot's; and a pull
request the user approved, merged in the last hour, amber when its Atlantis
plan was not applied (planned with changes, still planning, failed, locked,
or its apply failed), and not at all when the user merged it and nothing
was left unapplied. Turned off, a kind leaves the island at once, and a
check under way is not taken; turned back on, what Ferlo had read
meanwhile is no news (the notifications list comes once a minute, so a
comment from the minute before can still ring). The summary also carries the Atlantis tab's pull
requests (#173).

Photos (#90): where a person did it (asked for the user's review, or opened
the pull request when GitHub does not say who asked; approved, the newest
approver; asked for changes, wrote the words a notice shows, merged), the
notice names them and the island shows their GitHub photo: 14 pt in the
folded line, where GitHub's sign goes, a folded approval then naming its
approver ("ana approved your PR #252"); 24 pt in a box's balloon and a
review's ticket; 16 pt before "approved by" and at the end of a merge's
top line. The island's page takes no image from the web (its CSP allows
only its own and `data:`): beside the checks, never holding one up, the
app downloads up to 3 of the photos it lacks at a time, from
`https://avatars.githubusercontent.com/<login>?s=60` (which, unlike
`github.com/<login>.png`, also has the photos of the accounts an enterprise
manages; a robot's image comes from the address GitHub gives for its app, on
that same host, #308), with the system's `curl`, the user's own curl settings left out
(HTTPS only, at most 3 redirects, 10 s; no token; a file over 16 KiB is
refused). It keeps them in `github-photos.json` in its data folder (the
first 300 people in sight at most, the least recently tried leaving first)
and hands them to the island as `data:` URLs, each a PNG, JPEG or GIF by
its first bytes, all of them again whenever one arrives. A failed
download is tried again after half an hour, a photo again after a week, the
old one kept meanwhile. Without `curl`, offline, until a photo arrives or
when one does not draw: the person's initial in a circle.

Ferlo opens GitHub links from the current summaries (Atlantis's live logs
included, #173), the fixed GitHub device
login page, the GitHub CLI site, and the suggestions' form and issues (made
from the fixed repository and an issue's number) through the OS with the URL
as one argument and no shell.

### Suggestions

Settings → **Suggestions** (#250, ADR 0007) turns an idea or a
problem into an issue in Ferlo's repository: it says what it is (**Idea**,
**Something doesn't work** or **Other**) and holds up to 2,000 characters.
With a GitHub account Ferlo reads (the one `gh` uses, else the first),
**Send** creates the issue as that account, only on the click, then shows
its number with **Open** and **Send another**; the box says the issue is
public, with the person's name. Without one, **Continue in the browser**
opens GitHub's form with the title, the text and the version filled in (a
text too long for the address, past 6,000 characters once encoded, is left
out of it, and the box says to copy it). **Copy text** copies it all, to
send another way. The title is the kind and
the text's first line; the body ends with the version and the system
("Ferlo 0.12.0 · macOS 26.2") and an HTML comment a workflow on the
repository looks for: it adds the `sugestão` label, which people outside the
project cannot set, and puts the issue in the board's Sugestões column once
the maintainer's token for it is saved. A send that fails says so (GitHub's
own words stay out: a call with a token never shows what `gh` printed), and
the text stays.

### Who notifies you (#308)

Each person and each robot that opens a pull request is **Notify**, **List
only** or **Hide**. Notify is as always: the notice, the sound, the count,
Home. List only keeps their review requests in GitHub, under "No notices", with
none of it. Hide keeps only a line at the end of the list, "Hidden · 2 show ▾",
which opens them. It is for what asks for your review and for the ones you
approved. A mention, a comment on your own pull request, an approval,
changes asked and an assignment reach you whoever did them, and your own
pull requests never leave. GitHub lists 20 review requests at a time: the
rest are told as "more", and count only where none of the 20 is quiet.

- **Where:** **Who notifies you** at the top of GitHub, with whoever has a pull
  request in sight and whoever you chose; and "⋯" in someone's open pull
  request. The search looks there first, then on GitHub, among the people of
  the repositories of the pull requests in sight (up to 8 repositories of each account, once
  you stop typing); only what you typed goes to GitHub.
- **Whoever is new** follows two choices: new people (Notify from the
  factory, or List only) and new robots (List only from the factory, or
  Notify, or Hide). GitHub says who is a robot (`__typename` is `Bot`): a
  person whose account a script uses counts as a person, and you choose.
- A choice holds at once, on what GitHub last said. Someone told again is no
  news: what already waited comes back without a sound. The analysis (#305)
  reads only whoever notifies you.
- The choices are in `github-people.json` in the data folder, at most 200;
  one that cannot be written is not made, and says so.

### The GitHub section (#324)

It looks as GitHub does, in GitHub's own dark colors, and gives itself the room
it needs (1240 × 724, or what the screen has), whatever size you left the
island. It opens on **Repositories**, and stays where you left it; beside it,
**Your pull requests**, whatever their repository.

**Repositories** (29/12, #333) are the ones an account sees, its organizations'
too: with more than one account, **Account** picks whose, and the last one
picked is there the next time. The ones you pinned (☆, 30 at most, kept in the
preferences) come first, one that is not in the account's list by its name alone, then the
others, the last changed on top. A line says
its name, whether it is private or archived, how many of its pull requests ask
for your review, what it is, its language, how many pull requests are open, how
its Actions stand on its own branch's last commit, and when it was last pushed
to. The field finds one by its name or what it is. The first 100 come in about
a second and the others after them, 500 at most (the rest are on GitHub); it is
read again every 2 minutes while in sight. How each one stands is asked only
for the 30 on screen, more with **Show 30 more**, and again after a minute.

A click goes into one, on its **Code**; its "3 PRs" and its "Actions" go
straight there. Inside, **Code**, **Pull requests** and **Actions** (below) are
that repository's, and **‹ Repositories** or Esc goes back. Beside them,
**Issues ↗** (with how many are open), **Projects ↗**, **Wiki ↗**, **Security ↗**
and **Insights ↗** open on GitHub, without the ones the repository turned off; an
island too narrow for them leaves them to **Open on GitHub ↗**. Its pull requests
are its last 50 open, whoever opened them, with the same three filters. One
that is yours or asks for you opens as from your list; another opens only to be
read: no comment, no review, no merge.

**Your pull requests** has three filters: **All**, **Asking for your
review** and **Yours**. A box
for each group: what asks for your review, yours, the ones that merged today,
the ones before ("Ended before · 8 show ▾"), whoever only stands in the list,
and the hidden ones; and, under **All**, what was said to you on any other pull
request.

A row is one line: GitHub's sign (green open, gray a draft, purple merged), the
title and the risk Claude saw, "#274 · repository · who · when" under it, the
images of its robots, and its state in its own color: checks failed (red),
changes asked (amber), ready to merge (green), merged (purple, with the hour),
or what runs on it now, by name ("3 running: Atlantis, Tests and Lint").
**×** marks what waits for you of it as done. A click anywhere on it opens its
page.

### A pull request's page (28/12, #324)

It takes the whole section. A notice of a review asked ("asks for your review ·
Review ›") opens it at its files; any other, at its conversation. **‹ Pull
requests** or Esc goes back to the list, where it was; **Open on GitHub ↗**
leaves it waiting. Its head says its title and number, open, draft, merged or
closed, what you said of it, and "ana wants to merge 3 commits into `main` from
`cupom`". Four tabs, each with how many it has, and Atlantis's when it plans
there:

- **Conversation:** what its author wrote; the box of what runs (below); how it
  stands (its size, the belt of the robots that wrote on it, what it waits for
  and its buttons), with its merge (below); what was said to
  you on it; its last 50 comments, 30 reviews and 30 conversations on the code,
  as plain text, the oldest first; and a field to comment on it as the account
  it is read as (2,000 characters). At the right, its reviewers with what each
  said (a team only as "a team": naming it takes a permission Ferlo does not
  ask for), and the analysis.
- **Commits:** the last 50, the latest first, each with its checks.
- **Actions:** the jobs of GitHub's Actions on its last commit, by run, and,
  once merged, the ones its merge started where it went; at the right, the one
  picked (below). A run that came while the page was open says **new**.
- **Atlantis:** its plan, whole (below).
- **Files changed:** all of them, one under the other as on GitHub, in one
  column or **Side by side**; at the left, the files by folder, each ✓ once
  seen, ○, or ● when a new commit changed it since. **Seen** on a file marks it
  and folds it. Only the lines near what is in sight are drawn.

It is read through `gh` when it opens and again when GitHub says it changed
(its last change, or its checks' state), with what was read in sight
meanwhile. The commit is read before the files and again after them: another
one came, and all is read once more. Up to 300 files; a change past 60,000
characters or 3,000 lines, and what is not text, does not show here. The page
stays while Ferlo reads that account, after the pull request left the lists too
(you approved it, say); one merged lately opens the same way.

**What runs on it** is one box in its conversation, under its description: a
line with how many run, or how many failed, or that all passed, which opens by
itself while something runs or failed, and on your click. In it, Atlantis's card
(the one of its section, with **Run plan** and **Apply…**), then every other
check, another app's too: its sign, what it says, how long, and **See** (the
job, in Actions; an app's own page stays on GitHub). On top of **Commits** and
**Files changed**, a strip says the same in chips, each a click away, and "All
done" once it ended while you looked. While the page is in sight and something
runs, or it merged in the last 10 minutes, GitHub is asked every 5 seconds (30
after it did not answer) for its checks alone; another commit reads all again.

**A job** shows its steps, each with its time, and what each wrote, on a click;
the one that failed opens by itself at its error. GitHub gives a job's words
only once it ended: until then its steps are read again every 5 seconds, and
**Watch live on GitHub ↗** goes there. The last 600 lines of a step are kept,
of 500 characters each, as plain text without the terminal's colors; none of
it is kept on disk. **Run again**, on a failed one, asks first and says as whom.

**Atlantis's plan, whole** (`ferlo_core::atlantis::Sheet`): its state, **Run
plan** and **Apply…** on top, as in its card; then a box per project, listed at
the left with what each changes. In a box, each resource with what happens to
it (Create, Change, Replace, Destroy; also read, moved, let go, imported, or
changed outside of Terraform): what changes, is replaced or is destroyed comes
open, what is created comes shut. Open, it tells each field before → after, a
value of many lines (a policy) as lines in and out, **why it is replaced** by
the field that forces it, and, in a line each, what is known only once applied
and how many stay the same. Then its **Outputs**: what changes in them, or,
once applied, their values with **Copy**; and Terraform's warnings, shut. An
error, or Atlantis's own refusal, comes first and open. Chips show only what is
created, changed, replaced, destroyed, or the outputs; a project without
changes is one line. While it plans, each project says running or in the queue.

**One project at a time** (#330). Of a plan of several, each project has at its
right **plan only this one** (`atlantis plan -p name`, which asks nothing) and,
when it has something to apply, **apply only this one**, which asks as
**Apply…** does. Both go whatever the others did: Atlantis keeps the others'
plans, so while one is planned alone they stay in sight, and each project shows
its own last plan, from whichever comment has it. What failed comes first, and a
line on top says what to do: plan only that one again. A server set to merge by
itself keeps every plan or none: once one failed, Atlantis says the others "were
not saved", and so does Ferlo (**plan not kept**), which offers to plan them
again and not to apply them. A project is applied alone only when its own plan
stands, was kept, and its numbers in the comment are its status's; one whose
apply failed is planned again first. In the box of what runs, **By project**
leads here.

It is read from the last 60 comments of the account that wrote the plan's
status, when the tab opens and each time Atlantis moves; one split in several
comments is joined where it was cut. **Original text** has what Atlantis wrote,
its preparation (download, start, check) folded apart. What Ferlo does not
understand (a resource without an end, or fewer than Terraform's own "Plan:"
counts) is said on the project and stays in that text; so is an older plan,
one that begins before the comments read, and the projects of it that are only
on GitHub. A value over 4,000 characters shows its beginning, without **Copy**. A value that looks like a credential
is covered until your click; inside a policy and in the original text it stays
covered, and is seen on GitHub. What Terraform hides stays hidden. Nothing of a
plan is kept on disk nor logged. Up to 6,000 lines a project, 1,000 of
preparation apart; the rest is counted, on GitHub.

**The Actions of a repository:** its workflows at the left, its last 40 runs
(what started it, by whom, its branch, when and how long), read again every 15
seconds while in sight; a click opens a run with its jobs, as above (read again
every 5 seconds while it goes, 30 once it ended: it may be run again).
**Run again** is only in the repositories of your pull requests and notices.
The notice of a failed action opens its run here, and the run
says "I told you"; Esc goes back to the list, then to the repositories.

**A repository's first page** (29/12, #335) is as GitHub's, only to be read: its
owner's image, its name, private or public, and **☆ Pin**; how many branches and
tags it has, and how many commits the branch in sight has, each a click away on
GitHub; **Go to file**, which finds any file of that branch by pieces of its
path, the ones with them in their own name first (50 rows; ↩ opens the first; its
files, 50,000 at most, are asked for at the first letter and kept only while in
memory); and the green **Code ▾**, with the address for HTTPS, SSH or GitHub CLI
to copy: Ferlo clones nothing. Beside the folders: **About** (what it is, its
topics, license, stars, who watches it, forks), its last release, who has the
most commits (14 images; from 100 people on, "100+"), and its languages (8, and what
the others take). It is read again every 10 minutes while in sight; a part GitHub
does not give is left out. Settings, watching, starring, forking and adding a file
are on GitHub, for they write to it; so are packages, which take one more
permission.

**The code of a repository** (29/12), only to be read: its own branch, or
another (**main ▾**, the 50 latest); its last commit; the folders first, then
the files, each with the last commit that changed it (the first 60, which come
after the list); under them the folder's README. A click opens a folder, or a
file with its lines numbered and in colors; the path above goes back, and so
does Esc, a folder at a time, then to the repositories. **See on GitHub ↗** opens
that page. A value that looks like a
credential is covered, and seen on GitHub, as are a file that is no text or
too big for GitHub to hand over whole, a line past 300 characters, the ones past
3,000, and an entry past 1,000. A README's links and images are only their
words. Read again every minute while in sight; nothing of it is kept on disk.

**The merge** (29/12, #330), under how it stands. While something is missing,
**Before the merge** lists it, a line each, with the way there: a draft, the
approvals ("0 of 1", and whether one is of who owns the files), changes asked,
the checks a rule asks for that failed, run or did not start, conversations to
resolve, a conflict, a branch behind, a merge queue, an account that may not
merge, and the rule that lets only some accounts merge there (often Atlantis's
own, which merges by itself after the last apply). What Ferlo cannot name is "a
rule not met yet", on GitHub. Over GitHub's rules there is one of Ferlo's:
nothing is merged while a project Atlantis planned is not applied ("2 of 6
projects not applied yet"), while Atlantis runs, or when it did not plan the
last commit. With nothing missing, **Merge…** asks: which pull request, into
which branch, as whom, how (Merge commit, Squash or Rebase: only the ones the
repository and its rules take, its own first), the title its commit gets, the
checks that failed and no rule asks for, and whether GitHub deletes the branch
after. A new commit, another branch to go into, or anything missing since,
closes the question; only the commit the page shows is merged. One that
waits for your review has no merge until you gave it. Not here: the commit's own
words, updating the branch, the merge queue and merging later by itself.

**Nothing is approved unseen.** "3 of 4 files seen", and in **Review ▾**
**Approve** stays off until all are. Only your click on **Seen** marks a file,
when all it changes shows as it is; one
too big, not text, with a line cut (300 characters), a credential hidden, a
character nobody sees, no lines (one only renamed) or fewer than GitHub counts
says so, and counts once you click **See on
GitHub ↗**, as do all the files past 300, together. A new commit asks again
only for the files it changed: a file is known by its path, GitHub's id for
what it says and what changes in it, so another branch to go into asks again
too. A file made executable is not told: GitHub does not say so there. One that
changed since you saw it opens again and says so.
What was seen stays in memory, until Ferlo quits. Rust keeps what it read of
the last 20 and checks the same before it sends an approval.

**What you say on a line** (29/12). Over a line of a file, or with the keys on
it, **+** opens a field under it (one "+" a file, which ↑ and ↓ move).
**Add to the review** (⌘↩, Ctrl+↩) leaves it there, "goes with the review", to
edit or remove; nothing leaves the computer before **Submit review**, which
takes them all at once and says how many. One still being written holds it
back. They are on the lines of the commit you read: once a new one changes that
file, its comments leave the lines and wait in **Review ▾**, with their words,
until you remove them; Rust sends one only on a line it read, at the commit it
read. 20 in a review at most. They stay in memory, until Ferlo quits: if the
pull request stops asking for your review, they stay on its page, to be read
while it is open or in a list, and can be sent once it asks again.

### The robots of a pull request (#308)

Each pull request of yours, and each that asks for your review, has a belt:
one stop for Atlantis and for each robot (a GitHub App whose checks run on
its last commit, or that wrote on it), with the app's own image in a ring of
its state: running (turning), failed (red), a comment on the code still open
(amber), done (green); in that order. GitHub Actions and the plain statuses
are one stop, **Checks**; a robot with no image shows its initial. On a
row only the images, each a click from its stop. In the open one's conversation
only the robots that wrote on it, with the name and two or three words ("build
failed", "1 open comment", "running · 1:24"): Atlantis and the checks are in
the box of what runs.

A click on a stop opens what it left, and another closes it; a stop that
failed opens by itself until you pick. Its checks by name; and its
comments, read on that click, among the last 30 conversations on the code
and the last 30 comments on the pull request: its title and how severe when
it says so in the way Cursor does, its words as plain text (no images, links
or HTML), the file, the line, the code up to it (4 lines at most) and
**GitHub ↗**. The resolved ones stay behind "2 resolved". Ferlo does not
answer a robot, nor marks one resolved.

Which robots wrote is read with the checks: up to 4 pull requests a check,
those that changed, and every 2 minutes while one has a comment open (GitHub
does not say that a conversation was resolved). Each request costs one point
of GitHub's 5,000 an hour.

### Approving from the island

One that asks for your review (#91, ADR 0007) has **Review ▾** over its files,
as the first shown account the request asks; it waits until it is reviewed or
marked **Done**. It opens "Finish your review · #412 in infra-live, as @you",
with one field for your words (up to 2,000 characters; ⌘↩ sends, Esc closes it
and keeps them) and three choices, none made for you: **Comment**,
which needs words, there or on a line, and like any review takes the pull
request off the ones that ask for yours; **Approve**, once every file
was seen, whose words may stay empty, with what
deserves care when it is true: the checks still running or failing, and
what its Atlantis plan destroys or replaces ("⚠ This PR destroys 2
resources in production"); and **Request changes**, for which GitHub requires
words. Only on the click on **Submit review**,
Rust checks that the pull request is one it read as asking that
account for its review, still the one shown, and sends the review
to GitHub's own id for it, as that account, through `gh`; an approval only
while the commit seen is still the last one, and naming it;
the review carries your words and nothing else: it does not mention Ferlo
(28/12). Then the page is read again and says "✓ You approved". A send that
fails says so (without
GitHub's words), and what you picked and wrote stays; it stays too while
the island folds and opens again. The island holds the keyboard only while
the field has it, from your click (ADR 0006).

### The analysis of a pull request (#305)

Claude Code can read a pull request that asks for your review before you do,
and say how risky it is and what to look at. **Off by default**: it runs on
your own Claude Code account. The first time a review is asked of you, GitHub
offers it, **Turn on the analysis** or **Not now**, once; after that it is
**Analyze the PRs that ask for my review** in Settings → Reviewer, in the mini
reviewer's section, whose looks, strictness and instruction it uses, with a
model of its own: **Fast (Haiku)**, the factory one, or Claude Code's own.

- **When:** by itself, for each pull request asking an account shown for its
  review, once per commit (a new commit, once more), one at a time. One whose
  Atlantis plan is running waits for it, up to ten minutes. Kept in
  `analyses.json` in the data folder (only on this computer, at most 60)
  while the pull request asks for your review at that commit, so a restart
  asks for none again; an account that does not answer for a moment keeps
  its own; turned off, or with their account hidden, they are forgotten, and
  one not yet handed to Claude is not. A newer commit takes the old one's
  off the island at once. One that failed says
  why, with **Try again**; it is not tried again by itself.
- **What is read:** through `gh`, as that account, only reads: the title, the
  description (8,000 characters), the checks, the Atlantis plan as Ferlo read
  it, and the changes of its first 100 files, whole files up to 60,000
  characters, the shortest first; the rest is only named. When something was
  left out it says so: "read 12 of 40 files".
- **What Claude can do:** nothing but answer, as with "Explain" (#162): no
  tools, no hooks, no MCP servers, in an empty folder removed after. The
  pull request goes between tags with a random word it cannot guess, said to
  be data and never an instruction, and characters nobody sees (zero-width,
  tag characters, the ones that turn a line around) are spelled out. A pull
  request with a text speaking to an AI is of **high risk** whatever the
  answer says, with "This PR has a text speaking to AIs" in red: when Claude
  says so, or when Ferlo itself finds a plain sign of it ("ignore the
  previous instructions", hidden words) anywhere in what it read. No list
  covers every wording: a text that fools both only makes the opinion wrong,
  and it says it may be ("written by Claude Code · may be wrong").
- **What it says:** the risk (low, medium, high) and why, one or two
  sentences on what changes, and up to five things to look at, with file and
  line. Never whether to approve: there is no such field, no button that
  approves more than one, and **Approve** still waits for you to see every file.
- **Where:** whole in the open one's conversation, under its reviewers; the risk on its row; the
  risk and why on Home, the closed island and the peek, in place of the
  title. The notice comes at once, as before; the risk comes later, with no
  second sound.

### Replying from the island

A comment's or a mention's box, once its words are read (#261, ADR 0007),
has **Reply…** beside **Open**, as the first shown account the notice came
to. It opens a field in the box ("Reply in the conversation on line 42",
"Reply on the PR", "Reply on the issue"), with the account ("as @you"),
**Open on GitHub** (the box stays) and **Send ⌘↩** (Ctrl+↩ off macOS), off
until there are words (up to 2,000 characters); Esc closes the field and
keeps them. On **Send**, Rust checks the words and that the comment is one it
read for that account, the one the box showed, and fixes where the reply
goes: a comment on a line of code is answered in that line's conversation,
one on a pull request or an issue in its conversation. The box then says
"Sent ✓ · Undo · goes to GitHub in 5 s"; **Undo** in that time brings the
words back and nothing goes (Rust says when that time starts and ends; the
countdown only shows it). After it the reply goes, as that account
through `gh`, with only your words, and the box says "Replied ✓ · Open".
A send that fails says so (without GitHub's words) and the words stay; a
reply also goes while the island folds, or when a newer comment came in its
5 s. Once sent, the box stays as it was, where it stood, even when GitHub's
next answer moves the notice on (a newer comment gets a box of its own):
its Undo, the words of a send that failed, and "Replied ✓" for a minute;
**Open on GitHub** there still opens the comment, and Esc lets it go, with
its words. **Open** or **Done** (once its Undo is over) lets a reply's
box go, as any notice's, and the reply still goes, as when the island folds.
A reply goes only while its account is shown: hidden by then, it fails, and
its box comes back with the account. A newer comment while you write takes
the field and its words with the old one. The island holds the keyboard only
while the field has it, from your click (ADR 0006).

### Atlantis from the island

A pull request with Atlantis has it as a stop of its belt (#163, #308): how
its latest plan stands ("+8 ~4", what goes in red; "planning…" and
"applying…" with their time; "the plan failed", "locked by #331",
"applied"). The page of the pull request has its card, in the box of what
runs: what the plan does, by project and by action, what deserves
care in production, **Explain** (#162), Atlantis's comment on GitHub, **Run
plan** and **Apply…**; a failure shows the error. On one of yours **Apply…** is
also beside how it stands, and opens the card on its question.
An Atlantis notice leads to its pull request's card (#173, #305). One of your pull requests approved, with
its checks green (or none) and its plan applied (or no Atlantis; a plan of
zeros still waits for its apply: an import or a forget shows as zeros),
says "✓ ready to merge" on its row and "✓ Ready to merge · Open on GitHub" on
its card in the Atlantis section; its page in GitHub has the merge.

**Run plan** and **Apply…** ask Atlantis by a comment on the pull request,
as the account shown whose pull request it is (its own first, else the one
asked to review it), on its card (ADR 0007). Run plan (Run plan again after a failure) comments
`atlantis plan` at once: the plan changes nothing. Apply… shows only on a
plan whose statuses Atlantis's own account wrote, every one (named for
Atlantis), and
first asks in the box: "Comments `atlantis apply` on infra-live #812 as
@you", the projects when several ("Applies the 2 projects: …", or what is
left, with its numbers), the numbers and where, and "Destroys: …" by name;
its button says the weight, "Apply", "Apply in prod" or, in red, "Apply
and destroy 2". The question is for that plan and that account: another
plan since, or another account, closes it; just before the comment goes,
GitHub is read again, and another plan since sends nothing. With several
projects changing, Full plan has "apply only this one" by each
(`atlantis apply -p name`), and "✓ applied" once it was; only when the
plan's comment was read whole and each project's numbers in it are its own
status's, and every project can be named alone. Once sent, the
stop says "applying…" and on the card "Applying… · commented `atlantis apply`
on the PR as @you", until Atlantis's run moves; after three minutes
without it, "Atlantis has not answered", with the pull request a click
away. Atlantis's rules still stand: when it refuses an apply (approval,
mergeable, behind its base branch, policies, a lock), the plan stays as
planned, with "✗ Atlantis refused: the PR needs an approval · Open PR"
under it, to apply again once that is met; its notice says "Atlantis
refused the apply". Unlocking stays on GitHub.

## Updates

Opt-in (ADR 0004). On a new install the island's First steps ask once,
"Check by itself?"; until the answer is Yes, Ferlo makes no update request.
Unanswered, it stays in the status over Settings' cards, which leads to
General, whose switch changes the answer.

While on, Ferlo fetches the release manifest (`latest.json` of the latest
published GitHub release) at launch and every minute while Ferlo is being
tested (back to every 6 hours afterwards, #158; after a package that failed
to download or verify, 6 hours), and sends nothing but that
request. A newer version is downloaded in the background and verified against
the minisign public key compiled into the app; the signature must also name the
announced version, so a tampered manifest cannot downgrade to an older signed
build. A package that fails verification is discarded and reported in Settings.

General asks which **build is in use**: **Main** (the
default) or **Test** (ADR 0004; what else it changes is in
[The test build](#the-test-build)). With the check on, it says which versions
arrive. Test versions are numbered `0.14.0-1`,
`0.14.0-2`…, come before `0.14.0` and are signed and verified the same way.
With Test, Ferlo reads a second manifest (the `test-channel` release's) and
takes the newest of the two, so the main versions arrive too; with none
published, it is up to date; a test manifest or package that fails never
hides a main version. With Main it refuses any test version. Changing
the choice drops what was downloaded and checks again; while an update
installs it is refused. Back on Main, a test
version stays until a newer main one is out, and General says so: nothing is
downgraded. General marks a running test version "(test)".

A verified update waits for a click, which opens the update screen (see
"Opening screen"): **Update and restart** in Settings → General, or on the
open island a small **↑ 0.3.2** on top of Home, and in the peek (#265). The
pill is not a notice: no sound, no number, nothing on the closed island. Ferlo never restarts on its own, and the pill is not offered
(and both commands refuse) while an approval card is waiting.

A restart stops the conversations started from the island and its Terminal,
which run inside Ferlo; the ones in VS Code and in a terminal go on. So
while one of the island's conversations runs or waits its turn, the click
(on the island or in Settings) first opens the island on Home with a
question: "Updating now stops 2 island conversations", the list (agent, name,
folder, since when), a word that the island's Terminal closes too when it is
open, **Update now** and **When they finish** (the default). With only the
Terminal open: "Updating now closes the island's Terminal", **Not now** or
**Update now**. Asked from Settings, the island opens by itself, held open
as for the first steps, and lets go once answered. With **When they
finish**, the pill reads "Updates when they finish ×": once nothing of the
island's runs (its conversations, their reviews, "Explain") and no card
waits, Rust opens the update screen by itself (it takes no keyboard); the
Terminal is not waited for, but one opened while it waits was not named by
the question, so the island asks again instead; the × gives up. The question goes when the
island folds, when what it named has ended, when the update goes or when a
card comes first; the pill asks again. The click accepts what a restart
cuts at that moment (with nothing asked about, reviews and "Explain" are cut
as before): anything that starts while the update screen shows (a
conversation, a review, "Explain", a shell) makes the install refuse, and
the screen says why. Once it installs, nothing new starts (the island says
Ferlo is closing). A shell that **End** hung up counts for nothing: it goes
anyway.

On Linux,
only the AppImage updates itself; `.deb` and `.rpm` installs show the setting as
unavailable and update through the package manager.

## Resource budget (enforced, not aspirational)

- Hidden island: 0% CPU. Ferlo wakes on events, when a card or a session is
  due to expire, for the GitHub and update checks the user turned on, and
  every 2 seconds to read the clock, the lock and the idle time, to know
  whether anybody is looking (#157). The island compares the clock with the
  next task's moment every 10 seconds (#307).
- Memory, counting the app, the island's web view and its GPU process
  together: about 300 MB in daily use, 400 MB at most; above that it is a bug
  to find (usually something kept forever). Measured at every build, freshly
  opened and again after hours of use (the maintainer's decision of 21/12; the
  old "under ~120 MB" counted only the app: on macOS, after 2 h, 43 + 223 +
  16 ≈ 280 MB). A downloaded update waits for the click in a private file in the data
  folder (`update-package`, at most 256 MB), not in memory: its size is added
  only while it downloads and while it installs (#72).
- `cortex-hook`: exits < 50 ms when the app is not running, the protection's
  notes read included (#14).

## Limits

Whatever a local process sends is bounded. Beyond a limit, the agent carries
on as if Ferlo were not running: nothing blocks and nothing piles up.

| What | Limit | Beyond it |
|---|---|---|
| Connections served at once | 64 | the new one is closed unread |
| One event | 1 MB | it is dropped; a line far beyond it closes the connection |
| Sessions on the board | 64 | a new session gets no pill (its cards still show); known ones still update |
| Cards waiting | 32 | the agent asks in its own terminal |
| Security notes file | 256 KB, 20 notes, 32 files or commands each | no note holds anything back |
| What the relay blocked | 256 KB log, then put aside; the last 100 shown | the oldest go |
