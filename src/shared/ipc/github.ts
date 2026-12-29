import type { ConversationListed, HistoryHunk } from "./sessions";
import type { NoticeSwitch } from "./island";
import type { NoteDoc } from "./notes";

export type Checks = "passing" | "failing" | "pending" | "none";
export type Review = "approved" | "changes_requested" | "required" | "none";
/** What a plan does to a resource, the most dangerous first (#161). */
export type PlanOp = "destroy" | "replace" | "change" | "add";
export interface PlanGroup {
  /** The project, when the plan has several with changes: "production · data/rds". */
  project: string | null;
  op: PlanOp;
  /** The resource type: "aws_instance". */
  kind: string;
  count: number;
  /** The first resource's address, shown when it is alone. */
  address: string;
}
/** A project of the run shown (#173): the plan's, or the apply's once it applies. */
export interface AtlantisRun {
  name: string;
  /** The folders after the region: "data/rds", else the name. */
  label: string;
  env: string | null;
  state: "running" | "failed" | "queued" | "done" | "skipped";
  /** Its plan's counts, once planned. */
  add: number;
  change: number;
  destroy: number;
  /** Its log on the Atlantis server, live while it runs. */
  url: string | null;
}
/** What runs now in a plan or an apply (#173). */
export interface AtlantisLive {
  /** Atlantis prepares (its pre-workflow hooks), before the first project. */
  preparing: boolean;
  project: string | null;
  /** Since when, as GitHub writes it (ISO 8601). */
  since: string;
  url: string | null;
}
/** A changed file of a conversation's folder (`ferlo_core::project`). */
export interface FolderFile {
  path: string;
  state: "new" | "edited" | "gone";
  /** `git add`: not yet, before its last change, or done. */
  staged: "no" | "part" | "yes";
  added: number | null;
  removed: number | null;
  /** What adds it, to be typed in your terminal. */
  add: string | null;
}
export interface FolderLook {
  branch: string | null;
  files: FolderFile[];
  more: number;
}
export interface FolderShown {
  hunks: HistoryHunk[];
  more: number;
  /** The lines are its change since the last commit, not the file as it is. */
  changed: boolean;
  binary: boolean;
  editable: boolean;
}
/** A pull request on its way went on (25/12): a `PullView`. */
export const PULL_EVENT = "ferlo://pull";
export interface PullMade {
  number: number;
  url: string;
  title: string;
  draft: boolean;
}
export interface PullView {
  agent: "claude" | "codex";
  id: string;
  /** Asked by a message in the conversation. */
  chat: boolean;
  at_ms: number;
  repo: string;
  base: string;
  to: string;
  title: string;
  draft: boolean;
  /** It was there before: more was sent to it. */
  update: boolean;
  files: string[];
  added: number;
  removed: number;
  /** Changed in the folder, and not in it. */
  left: string[];
  steps: { what: "words" | "check" | "branch" | "add" | "commit" | "push" | "pull" | "ask"; mark: "wait" | "now" | "done" | "failed" }[];
  failed: { code: string; said: string } | null;
  /** The line that looks like a password: where, never what it says. */
  leak: { file: string; line: number; /** Not in the conversation's folder. */ outside: boolean } | null;
  pull: PullMade | null;
  login: string;
  reviewers: string[];
  /** Named in your message and not found. */
  lost: string[];
  going: boolean;
  done: boolean;
}
export interface PullDraft {
  repo: string;
  login: string;
  base: string;
  branch: string;
  /** On the main one: a new one is needed. */
  main: boolean;
  open: PullMade | null;
  /** Commits GitHub does not have yet. */
  ahead: number;
  files: { path: string; state: FolderFile["state"]; added: number | null; removed: number | null; own: boolean; yours: boolean }[];
  more: number;
}
export interface PullWords {
  commit: string;
  title: string;
  body: string;
  branch: string;
}
export interface PullPeople {
  /** Who approved yours last, the most often first. */
  before: { login: string; name?: string }[];
  people: { login: string; name?: string }[];
}
export interface PullOrder {
  files: string[];
  branch: string | null;
  commit: string;
  title: string;
  body: string;
  draft: boolean;
  reviewers: string[];
}
export type FolderSaved = { kind: "done" } | { kind: "changed"; now: string; hunks: HistoryHunk[]; more: number };
/** A conversation the terminal goes on with (#262), or whose folder it opens in: Rust finds its folder. */
export interface TerminalResume {
  agent: ConversationListed["agent"];
  id: string;
}

/** What the terminal sends: what the shell printed (bytes; a large piece may come as a list of numbers), or that it ended. */
export type TerminalOutput = ArrayBuffer | number[] | { exit: number };
/** Claude Code's three answers about a plan (#162), from `ferlo_core::explain`. */
export interface Explanation {
  changes: string;
  risks: string;
  undo: string;
}
/** A pull request's latest Atlantis run (#161), from `ferlo_core::atlantis`. */
export interface Plan {
  stage: "planning" | "planned" | "plan_failed" | "locked" | "applying" | "applied" | "apply_failed";
  add: number;
  change: number;
  replace: number;
  destroy: number;
  /** Projects planned so far, and those of them without changes. */
  projects: number;
  unchanged: number;
  env: string | null;
  production: boolean;
  /** Resource types whose data a destroy or a replace loses. */
  data: string[];
  /** What deserves care, the most serious first. */
  alerts: ("data" | "production" | "drift" | "partial" | "no_detail")[];
  groups: PlanGroup[];
  /** The list shows part of the plan, or none of it. */
  partial: boolean;
  error: string | null;
  locked_by: number | null;
  comment_url: string | null;
  /** When its plan ran, as GitHub writes it: an explanation is kept by it. */
  planned_at: string;
  /** Every account its projects are in (the folder before the region), production first (#173). */
  envs: { name: string; production: boolean }[];
  /** While a plan or an apply runs: what runs now. */
  live: AtlantisLive | null;
  /** The projects of the run shown: running, failed, queued, done, skipped. */
  runs: AtlantisRun[];
  /** Projects left out of `runs` for size. */
  runs_hidden: number;
  /** Of the run shown, the projects done and those it runs, counted before `runs` is cut. */
  runs_done: number;
  runs_total: number;
  /** Once applied: what its applies did, by Terraform's own lines; null until every project's was read (#248). */
  applied: { add: number; change: number; destroy: number } | null;
  /** With several projects changing, each one, to apply alone (#163). */
  targets: PlanTarget[];
  /** An apply Atlantis refused to run: its plan stands, to apply once that is met (#163). */
  refused: "approval" | "mergeable" | "diverged" | "policies" | "locked" | "other" | null;
  /** What Atlantis may be asked now, as Rust allows it (#163): Apply… only on a plan its own account wrote. */
  can_plan: boolean;
  can_apply: boolean;
  /** Projects applied since their plan, by Atlantis's id. */
  applied_ids: string[];
  /** What an apply of all of it has left to do. */
  left: { add: number; change: number; destroy: number };
  /** When this run's stage began, as GitHub writes it: a new run, another time. */
  at: string;
}
/** One project of a plan that changes several (#163): the Resumo's heading for it, Atlantis's id, the comment that applies it alone. */
export interface PlanTarget {
  label: string;
  id: string;
  command: string;
  add: number;
  change: number;
  destroy: number;
  env: string | null;
  production: boolean;
  /** Applied since the plan, alone. */
  applied: boolean;
}
/** One project as the Atlantis tab reads it (`ferlo_core::atlantis::Alone`): what may be asked for it alone, whatever the others did. */
export interface PlanAlone extends PlanTarget {
  /** The comment that plans it alone. */
  plan: string;
  /** Atlantis threw its plan away, as another project failed. */
  unsaved: boolean;
  can_plan: boolean;
  can_apply: boolean;
}
export interface PullRequest {
  repo: string;
  number: number;
  title: string;
  url: string;
  draft: boolean;
  author: string | null;
  checks: Checks;
  review: Review;
  plan: Plan | null;
  /** On a review request: when the user's review was asked for (ISO 8601), when GitHub tells (#179). */
  requested_at?: string;
  /** And who asked for it. */
  requested_by?: string;
  /** On a review request or one of yours: GitHub's own id for it, which a review from the island names (#91). */
  node_id?: string;
  /** Its size (#255): lines added and removed, and files changed. */
  additions: number;
  deletions: number;
  files: number;
  /** Its checks by name, each once, the failing first; left out without any. */
  check_runs?: { name: string; state: Checks }[];
  /** Who approved it, and when the last of them did (ISO 8601). */
  approved_by?: string[];
  approved_at?: string;
  /** One merged: when (ISO 8601). */
  merged_at?: string;
  /** One you approved, merged (#260): the branch it went into. */
  base?: string;
  /** Who opened it (#308): their name, and whether GitHub says it is a robot. */
  author_name?: string;
  author_bot?: boolean;
  /** When it last changed on GitHub (ISO 8601). */
  updated_at: string;
  /** Whether it tells you, by what you chose of its author (#308). */
  tell: Tell;
  /** The robots at work on it, and the ones that wrote (#308). */
  robots?: Robot[];
}
/** Whether someone's pull requests tell you, only stand in PRs, or hide (#308). */
export type Tell = "notify" | "list" | "hide";
export interface Person {
  login: string;
  name?: string;
  bot: boolean;
  tell: Tell;
}
/** Who may tell you (#308): whoever is not chosen yet follows the choice for new ones. */
export interface People {
  new_people: Tell;
  new_bots: Tell;
  chosen: Person[];
}
/** A robot on a pull request (#308): an app whose checks run on it, or that only wrote. */
export interface Robot {
  /** Its login. */
  id: string;
  name: string;
  state: "running" | "failed" | "open" | "done" | "said";
  /** Its checks that ended, of how many. */
  done: number;
  total: number;
  /** When the first one still running started (ISO 8601). */
  since?: string;
  /** By name, the failing first, the first ones only. */
  runs?: { name: string; state: Checks }[];
  /** Its comments on the code: open, and resolved; when it last wrote (ISO 8601). */
  open: number;
  resolved: number;
  said_at?: string;
}
/** A robot's comment, as plain text (#308). */
export interface RobotComment {
  title?: string;
  severity?: "high" | "medium" | "low";
  text: string;
  file?: string;
  line?: number;
  /** The code up to the line it is about, which is the last. */
  code?: string[];
  url: string;
  at?: string;
  resolved: boolean;
}
/** What a pull request waits for before its merge, or what is worth knowing first (`ferlo_core::review::merge::Need`). */
export type MergeNeed =
  | { kind: "unsure" | "draft" | "permission" | "atlantis_runs" | "atlantis_unseen" | "changes" | "conflict" | "behind" | "reserved" | "queue" | "rule" }
  | { kind: "atlantis"; left: number; total: number }
  | { kind: "approval"; have: number; want: number; owner: boolean }
  | { kind: "failing" | "pending" | "missing"; names: string[]; more: number }
  | { kind: "threads"; open: number };
/** A way to merge it, and its commit's title, when it makes one. */
export interface MergeWay {
  method: "merge" | "squash" | "rebase";
  title?: string;
}
/** How a pull request stands before its merge, by GitHub's rules and Atlantis. */
export interface MergeStanding {
  /** The commit all of it is of: only that one is merged. */
  head: string;
  into: string;
  /** None, and it can be merged. */
  needs: MergeNeed[];
  notes: MergeNeed[];
  /** The repository's own first. */
  ways: MergeWay[];
  /** Its branch, when GitHub deletes it after. */
  deletes?: string;
}
export type ReviewVerdict = "comment" | "approve" | "request_changes";
/** What a review says on a line of a changed file, as it was or as it is (`ferlo_core::review::notes`). */
export interface ReviewNote {
  /** The file's `key`. */
  path: string;
  side: "was" | "is";
  line: number;
  text: string;
}
/** A pull request read whole, for its page (`ferlo_core::review::whole`). */
export interface PullWhole extends PullLive {
  /** Its branch, and the one it goes into. */
  from: string;
  into: string;
  body: string;
  files: PullFile[];
  /** Files past the ones read, seen on GitHub only. */
  rest?: { count: number; mark: string };
  /** The oldest first. */
  talk: PullSaid[];
  talk_more: number;
  /** The latest last. */
  commits: PullCommit[];
  commits_more: number;
  /** Who is asked for a review, then who gave one. */
  reviewers: PullReviewer[];
}
/** A repository's branch, and what is at a path in it (`ferlo_core::code`). */
export interface RepoCode {
  branch: string;
  /** Its own first, then the latest; at most 50 of `branch_count`. */
  branches: string[];
  branch_count: number;
  tags: number;
  /** The branch's last; none in an empty repository. `oid`, its whole id. */
  commit?: PullCommit;
  oid: string;
  /** How many the branch has. */
  commits: number;
  at:
    | { kind: "folder"; entries: CodeEntry[]; more: number; readme?: NoteDoc }
    | { kind: "file"; size: number; hunks: HistoryHunk[]; more: number; there?: "binary" | "too_big" }
    | { kind: "gone" };
  url: string;
}
export interface CodeEntry {
  /** What it is asked by, and as it may be shown. */
  name: string;
  shown: string;
  kind: "folder" | "module" | "file";
}
/** The last commit that changed an entry. */
export interface CodeLast {
  name: string;
  title: string;
  at: string;
}
export interface PullCommit {
  sha: string;
  title: string;
  by: string;
  at: string;
  state: Checks;
}
export interface PullReviewer {
  /** None for a team. */
  who?: string;
  /** None while it is asked and did not answer. */
  voted?: "approved" | "changes";
}
export interface PullFile {
  /** Its whole path, which tells it from the others; `path` is the one to show. */
  key: string;
  path: string;
  /** Its name before, renamed. */
  was?: string;
  status: "added" | "removed" | "renamed" | "changed";
  added: number;
  removed: number;
  hunks: HistoryHunk[];
  /** Lines past the ones shown. */
  more: number;
  /** All it changes is in `hunks`, as it is; otherwise it is seen on GitHub. */
  whole: boolean;
  /** What it says at this commit: another once a commit changes it. */
  mark: string;
}
export interface PullCheck {
  name: string;
  state: Checks;
  /** It did not start yet. */
  waiting?: boolean;
  odd?: "skipped" | "cancelled";
  started?: string;
  ended?: string;
  /** Its run's page. */
  url?: string;
  /** What an app says of it, in a line. */
  said?: string;
  /** A job of GitHub's Actions, and the run it is of. */
  job?: number;
  run?: { id: number; number: number; workflow: string };
}
/** What runs on a pull request (`ferlo_core::runs::Live`). */
export interface PullLive {
  /** The commit all of it is of. */
  head: string;
  state: "open" | "merged" | "closed";
  /** The failing first. */
  checks: PullCheck[];
  checks_more: number;
  /** Once merged: what its merge started. */
  after: PullCheck[];
  after_more: number;
}
export type PlanAct = "add" | "change" | "replace" | "destroy" | "read" | "move" | "forget" | "import" | "drift";
/** A value of a plan: `covered`, one that looks like a credential; `later`, known once applied; `hidden`, by Terraform. */
export type PlanShown = "later" | "hidden" | { text: string } | { covered: string };
export interface PlanField {
  name: string;
  before?: PlanShown;
  after?: PlanShown;
  /** It is why the resource is replaced. */
  forces?: boolean;
  /** Only the beginning of its value is here. */
  cut?: boolean;
  /** Lines in and out, "+", "-" or " " first; with `after`, what they become. */
  diff?: string[];
}
export interface PlanResource {
  op: PlanAct;
  address: string;
  kind: string;
  why: string | null;
  fields: PlanField[];
  later: string[];
  /** Fields that stay as they are. */
  same: number;
  /** More of it in the text only. */
  cut: boolean;
}
/** What a plan or an apply says beside its changes. */
export interface PlanTold {
  failed: boolean;
  /** Atlantis's own words for not running it. */
  refused: string | null;
  notices: { error: boolean; title: string; text: string }[];
  /** Something of it was not understood: it is in `text`. */
  odd: boolean;
  text: string;
  /** Its preparation, apart. */
  noise: string;
  /** Lines left out of both. */
  more: number;
}
/** One project of a plan, whole (`ferlo_core::atlantis::Sheet`). */
export interface PlanSheet extends PlanTold {
  id: string;
  /** When its plan was posted: one planned alone has its own. */
  at: string;
  label: string;
  env: string | null;
  production: boolean;
  resources: PlanResource[];
  outputs: PlanField[];
  no_changes: boolean;
  applied: (PlanTold & { at: string; outputs: PlanField[] }) | null;
}
export interface PlanSheets {
  /** The plan's comment on GitHub. */
  url: string;
  at: string;
  /** Its beginning was out of the comments read. */
  cut: boolean;
  /** Projects it has and are not here. */
  missing: number;
  /** It is the plan its statuses tell of; else an older one's. */
  current: boolean;
  projects: PlanSheet[];
  /** The ones a comment can name, of a plan of several. */
  alone: PlanAlone[];
}
/** A repository an account sees (#333). */
export interface RepoListed {
  /** "loja/site". */
  name: string;
  about?: string;
  private: boolean;
  archived?: boolean;
  /** `color`: as GitHub paints it, "#3178c6". */
  language?: { name: string; color?: string };
  /** When it was last pushed to (ISO 8601); none in an empty one. */
  pushed_at?: string;
}
export interface RepoList {
  repos: RepoListed[];
  /** How many GitHub says there are. */
  total: number;
}
/** What a repository is, beside its folders (#335). */
export interface RepoAbout {
  about?: string;
  private: boolean;
  topics: string[];
  license?: string;
  stars: number;
  watching: number;
  forks: number;
  /** The open ones; none when it keeps no issues. */
  issues?: number;
  projects: boolean;
  wiki: boolean;
  releases: number;
  latest?: { name: string; at?: string };
  /** `share`, in thousandths of its code; `others`, what the ones left out take. */
  languages: { name: string; color?: string; share: number }[];
  others: number;
  /** Who has the most commits first; `more`, there are others past `total`. */
  people?: { logins: string[]; total: number; more: boolean };
}
/** Every file of a branch; `cut`, it has more than these. */
export interface RepoFiles {
  paths: string[];
  cut: boolean;
}
/** How one stands: its open pull requests, and its Actions on its own branch's last commit. */
export interface RepoNow {
  name: string;
  pulls: number;
  actions: Checks;
}
export interface RepoPull {
  pull: PullRequest;
  opened_at?: string;
  comments: number;
}
/** The last ones opened, of `open`. */
export interface RepoPulls {
  pulls: RepoPull[];
  open: number;
  closed: number;
}
/** One you pinned, on the account you pinned it in. */
export interface RepoPin {
  login: string;
  repo: string;
}
/** A run of a repository's Actions. */
export interface ActionRun extends Omit<PullCheck, "name" | "said" | "job" | "run"> {
  id: number;
  number: number;
  workflow: string;
  title: string;
  /** What started it, as GitHub writes it. */
  event: string;
  branch: string;
  by?: string;
  pull?: number;
  url: string;
}
export interface JobStep extends Omit<PullCheck, "url" | "said" | "job" | "run"> {
  /** What it wrote, once its job ended: the last lines. */
  lines: { text: string; kind?: "error" | "warning" | "group" }[];
  /** Lines before those. */
  more: number;
}
export interface JobWhole extends PullCheck {
  steps: JobStep[];
  page: string;
  /** Why what it wrote is not there. */
  no_log?: string;
}
export interface PullSaid {
  by: string;
  bot: boolean;
  at: string;
  text: string;
  voted?: "approved" | "changes";
  /** On a line of its code. */
  file?: string;
  line?: number;
  resolved?: boolean;
  url?: string;
  replies?: PullSaid[];
}
/** Something on GitHub worth a notice (#131), most urgent first. */
export interface GithubNotice {
  /** The same while the notice stands; a new failure or plan gets a new one. */
  key: string;
  kind:
    | "review"
    | "approved"
    | "failed"
    | "plan_ready"
    | "plan_destroys"
    | "plan_failed"
    | "applied"
    | "apply_failed"
    | "action"
    | "mention"
    | "comment"
    | "assigned"
    | "changes_requested"
    | "merged"
    | "merged_unapplied"
    | "opened";
  /** Where it happened: "ferlo #128 · checks". */
  detail: string;
  url: string;
  /** The pull request's number and short title (0 and "" for a failed action); "approved" names them in its phrase. */
  number: number;
  title: string;
  /** The Atlantis run it tells about; on a review request, its plan when that destroys nothing. */
  plan?: Plan;
  /** Who did it, when GitHub tells (#260): who mentioned or commented, asks for changes, merged. */
  by?: string;
  /** Their words, on one line, cut. */
  quote?: string;
  /** When it happened (ISO 8601). */
  at?: string;
  /** A comment on a line of code: the file and the line. */
  file?: string;
  line?: number;
  /** A comment's or a mention's words: where a reply from its box goes (#261); where exactly, only Rust knows. */
  reply?: { on: "line" | "pull" | "issue" };
}
/** A pull request in the island's Atlantis tab (#173). */
export interface Watched {
  pull: PullRequest;
  /** The user's own; else it asks for their review. */
  own: boolean;
  merged: boolean;
  /** 0 while its run goes, 1 locked, 2 moved in the last hour; `at`, when it moved (ISO 8601). */
  order: number;
  at: string;
}
export interface GithubSummary {
  login: string;
  mine: PullRequest[];
  mine_total: number;
  review_requests: PullRequest[];
  review_requests_total: number;
  fetched_at_ms: number;
  /** Others' pull requests the user approved, lately merged (#260). */
  approved_merged: PullRequest[];
  /** The ones that ask for your review, of whoever you hid (#308). */
  hidden?: PullRequest[];
  notices: GithubNotice[];
  /** The notices your choices keep quiet (#308): told again, they are no news. */
  hushed?: string[];
  /** Runs going first, then locked plans, then what moved in the last hour (#173). */
  atlantis: Watched[];
  /** The notices turned off when it was read (#260). */
  off?: NoticeSwitch[];
}
export interface AccountStatus {
  login: string;
  active: boolean;
  shown: boolean;
  state: "ok" | "error" | "signed_out" | "hidden";
  message: string | null;
  summary: GithubSummary | null;
  /** On the first answer after launch only: the notices that came while Ferlo was closed (#157). */
  new_since_last_run?: string[];
}
export type GithubTask =
  | { kind: "idle" }
  | { kind: "installing" }
  | { kind: "signing_in"; code: string | null }
  | { kind: "failed"; message: string };
export interface GithubStatus {
  enabled: boolean;
  state: "off" | "checking" | "ok" | "no_gh" | "signed_out" | "error";
  message: string | null;
  accounts: AccountStatus[];
  installer: "brew" | "winget" | null;
  task: GithubTask;
  /** The notices turned off in Settings (#260). */
  notices_off: NoticeSwitch[];
  /** Who may tell you (#308). */
  people: People;
}
export const GITHUB_DEVICE_URL = "https://github.com/login/device";
export const GITHUB_CLI_URL = "https://cli.github.com/";
/** Must match `release_notes_url` in ferlo-core: `open_url` accepts only that page. */
export const releaseNotesUrl = (version: string): string => `https://github.com/viczy-guy/ferlo/releases/tag/v${version}`;
export const GITHUB_EVENT = "ferlo://github";
/** Every photo, whenever one arrives (#90). */
export const GITHUB_PHOTOS_EVENT = "ferlo://github-photos";
/** A status as drawn: `fetched_at_ms` changes on every check (5 s) but is never shown. */
export const githubShown = (status: GithubStatus | null): string =>
  JSON.stringify(status, (key, value: unknown) => (key === "fetched_at_ms" ? undefined : value));
