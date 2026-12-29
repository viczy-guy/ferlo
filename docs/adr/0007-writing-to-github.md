# ADR 0007 — Writing to GitHub: only on a click, to a place fixed in code

**Status:** accepted · 2026-12-05 (the maintainer decided the suggestions on
2026-12-02, #250; reviews, replies and Atlantis from the island, #91, #261
and #163, on 2026-12-04; no approval without seeing the changes, a
comment on a pull request open in the island, a failed job run again, and
comments on lines within a review, on 2026-12-28; the merge, and one Atlantis
project planned alone, #330, on 2026-12-29)

## Context

Up to 0.11, Ferlo only reads GitHub (ADR 0005). Its first write is a
suggestion from Settings → About (#250): an idea or a problem, as an issue in
Ferlo's own repository, sent as the account already signed in to `gh`. More
writes come later (approving a pull request, #91; replying, #261; Atlantis,
#163), so the rules are set once, here.

## Decision

1. **Only on a click.** Nothing is written on a timer, on an event or on an
   agent's word: each write is one command, which the page calls only from
   its button. Rust cannot tell a click from a call, so the window that
   may call it is trusted as it is for the hooks it installs: only Settings
   (its window, and since #311 its pages in the island) is granted the
   suggestion's command, only the island a review's (#91),
   a reply's (#261) and Atlantis's (#163), and each runs only Ferlo's own
   code and draws data
   with `textContent` (the island already answers the agents' permission
   cards). A reply is held 5 seconds after its click, to be undone, in place
   of a question (the maintainer's choice, #261): the click's own command
   holds it in Rust and tells the island when Undo opens and when it is too
   late (the island's countdown only shows it); a second command only undoes
   it, while held. An apply asks first, in the box: the comment, the pull
   request, the account, where, the numbers and what is destroyed, by name;
   its button says the weight. A plan, which changes nothing, does not ask.
   A merge asks first too: the pull request, the branch, the account, how, and
   its commit's title.
2. **The place is fixed in Rust.** A suggestion goes only to
   `viczy-guy/ferlo` (`cortex_core::suggestion::REPO`). The page sends what
   it is (one of three kinds), the text and the account; never a repository
   or an address. A review goes only to a pull request Rust read, in its
   last answer for that account, as asking it for its review: the page's
   address, and GitHub's id for the one it showed, only pick one of them
   (another pull request at that address since is refused). The review goes
   to that id, from that read (`addPullRequestReview`,
   `cortex_core::review::MUTATION`): a repository renamed, and its name
   taken by another, never moves it. A comment on the pull request whose page
   is open goes the same way (`addComment`), to one that account has
   as its own, was asked to review or merged lately; one Ferlo read whole and
   that left those lists since (you approved it) is still read and commented on
   while that account is read (#324), never reviewed. One that only a
   repository's own list showed (#333) is read, and no write takes it: no
   comment, review or merge. An approval goes only once
   every file was seen (28/12): Rust keeps, of the last 20 pull requests it
   read whole for the page, the commit and a mark per file (its path,
   GitHub's id for what it says and a hash of what changes in it), and the page sends back the commit and the
   marks the user opened; a commit it did not read, or one mark missing, is
   refused. The page says what was seen, as it says what was clicked: Rust
   cannot know it, only that nothing it read was left out. A file Ferlo could
   not show whole is marked by the click that opens it on GitHub. A file made
   executable, its words the same, is not told: GitHub's list of files does
   not say it. Changes can
   be asked for, or a comment left, without seeing all. What a review says on lines (#324) goes in that same
   write, never alone: each only on a line Rust read and showed, of the last
   20 pull requests, at the commit it was read at, which the review names. A reply goes only beside a comment Rust
   read, in its last answer for that account, behind one of its notices:
   the page's notice and the comment's address only pick it. Where is fixed
   at the click, from that read (`cortex_core::reply::Place`): on a line of
   code, that line's conversation, through GitHub's id for the comment that
   opened it (the REST API's replies); on a pull request or an issue, what
   GitHub's id for the comment says it is on (`addComment`). A comment to
   Atlantis goes only to a pull request Rust read, in its last answer for
   that account, as its own or asking its review, with the plan the island
   showed: the page's address and that plan's time only pick it (another
   plan since is refused); it goes to GitHub's id for it, from that read
   (`addComment`). A failed job of GitHub's Actions is run again (#324) only
   when Ferlo itself showed it failed, to that account, in a repository its
   pull requests and notices tell of (one it only listed, #333, is not enough), or of one of the last 20 pull requests opened here (Rust keeps the last 50; the page's number
   only picks one), after the page asked; the job, and what waits for it, run
   as that account, with no words of anyone's. A merge (#330) goes only to a
   pull request in that same sight, by GitHub's id for it
   (`mergePullRequest`, `ferlo_core::review::merge::MUTATION`), of the commit
   the page showed, which GitHub checks too (`expectedHeadOid`), into the branch
   it named, and one of the
   three ways the repository and its rules take; it carries no words, so its
   commit has GitHub's own.
3. **Checked and capped in `cortex-core`.** The text: not empty, at most
   2,000 characters, line ends made `\n`, no other control character (nor
   the ones that turn text around, which could disguise a title). The title
   is made from it there. GitHub's answer counts only when the issue's
   page is in the same repository, when the review it made is the one
   sent, on that pull request's id, or when the reply is a comment made in
   that line's conversation or on what the comment is on. A review's and a reply's words
   get the same check, and both carry only the words written: neither says
   Ferlo sent it (a review did until 28/12; the maintainer's decision). An
   approval without words goes with none, as does a comment that has some on
   lines. Those get the same check, 20 at most and about 20,000 characters in all. A comment to Atlantis
   carries no words of the page's: Rust writes `atlantis plan`, `atlantis
   apply`, or one project's `atlantis plan -p name` or `atlantis apply -p name` (`-d folder`, and
   `-w workspace` unless the default one, for a project without a name),
   each name one word of letters, digits and `._/-`, never a flag nor `..`
   (`cortex_core::atlantis::ask`); and only while that plan can take it: an
   apply once planned, or once Atlantis refused one (its plan stands, as its
   comment, read whole, says of every project), never twice for a project
   applied alone, and only of a plan whose status Atlantis's own account
   wrote (named for Atlantis, as for the live log): anyone who may push can
   write a status whose numbers lie, so a project's status from another
   account is not read, and its plan is then not applied from the island;
   one project is applied alone, whatever the others did (#330), only when its
   own plan in the comments gives its own status's numbers, was made since its
   last apply, and Atlantis kept it (it says "This plan was not saved" when it
   did not); the ones known only by the pull request's Atlantis tab are the ones Rust
   itself read there, of that same plan. It
   counts once GitHub says the comment
   is made on that pull request; Atlantis decides the rest, by its own
   rules.
4. **As the account the page names, through `gh`.** It must be an account
   Ferlo reads now (for a review, one the pull request asks; for a reply, the
   one the comment came to), checked again once its token is read. A review
   then goes nowhere if the account was turned off, hidden or answered
   meanwhile, or another pull request is at that address. An approval, and a review with comments on lines, also
   asks GitHub, just before, which commit is the last one: another than the
   one seen, and nothing goes; the review names the commit seen
   (`commitOID`), so one pushed in the second between is not said to be
   approved. Whether the repository keeps an approval after a later commit is
   its own rule. A comment to
   Atlantis goes as an account whose pull request it is, or asked to review
   it, and nowhere once, its token read, another plan or another pull request
   is there, or the words would change; then GitHub is read again, as that
   account, just before: the pull request's latest plan must still be the
   one shown (Ferlo's read may be seconds old, and Atlantis acts on its
   latest plan), and the account is checked once more. Atlantis's `apply`
   names no plan: one begun in the second or two between that read and
   Atlantis taking the comment is not seen, but Atlantis holds a pull
   request's projects while a plan runs and refuses the apply then. A
   reply checks only
   its account, once its token is read and, in a conversation, again just
   before it is written: turned off or hidden by then, nothing goes; its place
   stays the one fixed at the click. Its token goes only into the environment
   of that one `gh api` call, as for reads (ADR 0005); Ferlo stores none.
   The values go as `-f` fields: `gh` reads no file and fills in no
   placeholder from them; a review's are GraphQL variables, never part of
   the query, where only a comment's line number and side are written.
5. **One at a time.** A second click while one is on its way is refused:
   one suggestion, and one write from the island (replies wait their 5
   seconds side by side, 16 at most until written; then they write one at a
   time, and wait for a review's write rather than fail, as they were told
   sent).
6. **No rule is passed over (#330).** GitHub's API merges past a rule for who
   may bypass it, an admin say, without a word. So Rust reads how the pull
   request stands just before (`mergeStateStatus`, its branch's rules and the
   checks of its last commit) and sends the merge only when GitHub itself says
   nothing holds it: blocked, behind, in conflict, a draft, a merge queue, not
   worked out yet or a word Ferlo does not know, and nothing goes. A rule that
   appears in the second between that read and the write is GitHub's to hold.
   One more is Ferlo's own: what Atlantis planned on the last commit is
   applied, all of it, by its statuses; a commit it did not plan after one it did waits too.
   This keeps an honest order, it is no guard against who may write a status.
7. **Without an account,** the browser opens GitHub's own form, filled in,
   and the user sends it there; or the text is copied, to send another way.
8. **What Ferlo cannot set, a workflow sets.** People outside the project
   cannot label an issue through the API. A workflow labels the issues that
   carry Ferlo's marker (an HTML comment in the body) or the form's label,
   and puts them on the board once the maintainer saves a token for it. In a
   shell it reads only the issue's number and id, never its text.

## Consequences

- A suggestion is public, with the person's name: the box says so, and asks
  not to paste servers, accounts or secrets.
- Anyone can put the marker in an issue by hand: it is then labeled and,
  once the token is saved, put in the Sugestões column like any suggestion.
  Anyone can open an issue anyway; the column is an inbox the maintainer
  sorts.
- A write that fails says so on the page, without GitHub's own words (a call
  with a token never shows what `gh` printed), and the text stays there.
- A write may have reached GitHub when its answer is lost (a timeout): the
  page says it failed, and sending again makes a second issue (or review,
  or reply: its box keeps **Open on GitHub** beside **Send**, to look first).
- A review approves the commit that was seen, named in it, and no other. It
  goes as the first shown account the request asks; another
  account asked reviews on GitHub.
- An admin who means to pass over a rule does it on GitHub; Ferlo never offers it.
- A merge is not undone from Ferlo: GitHub's page has Revert.
- A reply goes 5 seconds after its click unless undone, even if the island
  folded meanwhile or a newer comment came: where was fixed at the click. A
  newer comment while it is still being written takes the field and its
  words with the old one. Once sent, its box stays as it was, where it
  stood, when GitHub's next answer moves the notice on: Undo, the words of a
  send that failed, and "Replied ✓" are never lost with it, and it still
  opens its comment (Rust remembers the 32 replied to last). A reply is
  written only while its account is shown: hidden by then, it fails, and its
  box comes back with the account.
