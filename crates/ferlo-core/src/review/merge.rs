//! Merging a pull request from its page (#330): what GitHub's rules, and
//! Atlantis, still ask of it, said one by one. GitHub's own word decides
//! (`mergeStateStatus`), and an admin's way around the rules is never taken:
//! its API would, so what stands is read again just before (ADR 0007). Over
//! GitHub's rules there is one of Ferlo's: what Atlantis planned is applied first.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::atlantis;
use crate::code::encoded;
use crate::github::{check_state, Checks, PullRequest};
use crate::notices::is_repo_name;
use crate::review::whole::oid;
use crate::robots::one_line;

/// How it stands, by GitHub's own id for it. Atlantis's statuses come from the
/// commit's own list, which GitHub gives whole, its checks' only by the
/// hundred; and `before` tells of a commit it planned before the last one.
pub const QUERY: &str = "query($id: ID!) { node(id: $id) { ... on PullRequest { state isDraft headRefOid headRefName baseRefName mergeable mergeStateStatus reviewDecision isMergeQueueEnabled squash: viewerMergeHeadlineText(mergeType: SQUASH) merge: viewerMergeHeadlineText(mergeType: MERGE) reviewThreads(first: 100) { nodes { isResolved } } latestOpinionatedReviews(first: 50, writersOnly: true) { nodes { state } } baseRef { refUpdateRule { requiredApprovingReviewCount requiredStatusCheckContexts requiresCodeOwnerReviews requiresConversationResolution requiresLinearHistory } } baseRepository { viewerPermission viewerDefaultMergeMethod mergeCommitAllowed squashMergeAllowed rebaseMergeAllowed deleteBranchOnMerge } before: commits(last: 100) { nodes { commit { status { context(name: \"atlantis/plan\") { createdAt } } } } } commits(last: 1) { nodes { commit { status { contexts { context state createdAt description creator { login } } } statusCheckRollup { contexts(first: 100) { nodes { __typename ... on CheckRun { name status conclusion isRequired(pullRequestId: $id) } ... on StatusContext { context state isRequired(pullRequestId: $id) } } } } } } } } } }";

/// The one write a merge is: to the pull request's own id, and only of the
/// commit that was seen (`head`): one pushed meanwhile makes GitHub refuse.
pub const MUTATION: &str = "mutation($id: ID!, $head: GitObjectID!, $method: PullRequestMergeMethod!) { mergePullRequest(input: {pullRequestId: $id, expectedHeadOid: $head, mergeMethod: $method}) { pullRequest { id state } } }";

/// Names shown of the checks in one line.
const MAX_NAMES: usize = 6;
const MAX_NAME_CHARS: usize = 120;
const MAX_TITLE_CHARS: usize = 300;
const MAX_RULES: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    Merge,
    Squash,
    Rebase,
}

impl Method {
    const ALL: [Self; 3] = [Self::Merge, Self::Squash, Self::Rebase];

    /// GitHub's name for it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Merge => "MERGE",
            Self::Squash => "SQUASH",
            Self::Rebase => "REBASE",
        }
    }
}

/// One thing missing, or worth knowing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Need {
    /// GitHub is still working out whether it can be merged.
    Unsure,
    Draft,
    /// The account may not write to the repository.
    Permission,
    /// Projects Atlantis did not apply, of how many; none told, all of it.
    Atlantis {
        left: usize,
        total: usize,
    },
    /// Atlantis plans or applies now.
    AtlantisRuns,
    /// Atlantis planned a commit before the last one, and not the last one.
    AtlantisUnseen,
    /// Approvals: how many it has, and how many it takes when a rule says.
    Approval {
        have: u64,
        want: u64,
        owner: bool,
    },
    /// Someone asked for changes.
    Changes,
    Failing {
        names: Vec<String>,
        more: usize,
    },
    Pending {
        names: Vec<String>,
        more: usize,
    },
    /// Checks a rule asks for that did not start.
    Missing {
        names: Vec<String>,
        more: usize,
    },
    /// Conversations open.
    Threads {
        open: usize,
    },
    Conflict,
    /// Its branch is behind the one it goes into.
    Behind,
    /// Only who may pass over the branch's rule merges into it: often Atlantis
    /// itself, once all is applied.
    Reserved,
    /// The branch has a merge queue: it goes in on GitHub.
    Queue,
    /// Another rule, which GitHub does not name.
    Rule,
}

/// A way to merge it, and the title its commit would have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Way {
    pub method: Method,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Standing {
    /// The commit all of it is of.
    pub head: String,
    pub into: String,
    /// What it waits for; none, and it can be merged.
    pub needs: Vec<Need>,
    /// What does not hold it, and is worth knowing first.
    pub notes: Vec<Need>,
    /// The ways its repository takes, its own first.
    pub ways: Vec<Way>,
    /// Its branch, when GitHub deletes it once merged.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deletes: Option<String>,
}

/// What the rules of the branch it goes into ask, as far as they are read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rules {
    approvals: u64,
    owner: bool,
    threads: bool,
    checks: Vec<String>,
    linear: bool,
    queue: bool,
    reserved: bool,
    methods: Option<Vec<Method>>,
}

/// The branch the answer to [`QUERY`] says it goes into, and where its rules are read.
pub fn rules_path(answer: &str, pull: &PullRequest) -> Option<String> {
    let answer: Value = serde_json::from_str(answer).ok()?;
    let branch = answer.pointer("/data/node/baseRefName")?.as_str()?;
    let plain = !branch.is_empty() && branch.len() <= 255 && !branch.split('/').any(|p| p == "..");
    (plain && is_repo_name(&pull.repo)).then(|| {
        let (repo, branch) = (&pull.repo, encoded(branch));
        format!("repos/{repo}/rules/branches/{branch}?per_page=100")
    })
}

impl Rules {
    /// Its rulesets' rules; one not known asks nothing here: GitHub's word
    /// still holds the merge, and [`Need::Rule`] says so.
    pub fn read(answer: &str) -> Self {
        let mut rules = Self::default();
        let answer: Value = serde_json::from_str(answer).unwrap_or_default();
        for rule in answer.as_array().into_iter().flatten().take(MAX_RULES) {
            let asks = &rule["parameters"];
            match rule["type"].as_str().unwrap_or_default() {
                "pull_request" => {
                    let count = asks["required_approving_review_count"].as_u64();
                    rules.approvals = rules.approvals.max(count.unwrap_or(0));
                    rules.owner |= asks["require_code_owner_review"] == true;
                    rules.threads |= asks["required_review_thread_resolution"] == true;
                    if let Some(some) = asks["allowed_merge_methods"].as_array() {
                        let named = |m: &Method| {
                            some.iter().any(|s| {
                                s.as_str().is_some_and(|s| s.eq_ignore_ascii_case(m.name()))
                            })
                        };
                        let before = rules.methods.take().unwrap_or(Method::ALL.to_vec());
                        rules.methods = Some(before.into_iter().filter(named).collect());
                    }
                }
                "required_status_checks" => {
                    let some = asks["required_status_checks"].as_array();
                    let names = some.into_iter().flatten().take(MAX_RULES);
                    rules
                        .checks
                        .extend(names.filter_map(|c| c["context"].as_str().map(str::to_owned)));
                }
                "required_linear_history" => rules.linear = true,
                "merge_queue" => rules.queue = true,
                "update" => rules.reserved = true,
                _ => {}
            }
        }
        rules
    }

    /// With what the branch's own protection says to who may not change it.
    fn and(mut self, protection: &Value) -> Self {
        let count = protection["requiredApprovingReviewCount"].as_u64();
        self.approvals = self.approvals.max(count.unwrap_or(0));
        self.owner |= protection["requiresCodeOwnerReviews"] == true;
        self.threads |= protection["requiresConversationResolution"] == true;
        self.linear |= protection["requiresLinearHistory"] == true;
        let some = protection["requiredStatusCheckContexts"].as_array();
        let names = some.into_iter().flatten().take(MAX_RULES);
        self.checks
            .extend(names.filter_map(|c| c.as_str().map(str::to_owned)));
        self
    }

    fn takes(&self, method: Method) -> bool {
        let named = self.methods.as_ref().is_none_or(|m| m.contains(&method));
        named && !(self.linear && method == Method::Merge)
    }
}

/// One check of its last commit.
struct Ran {
    name: String,
    state: Checks,
    required: bool,
}

/// How it stands, from GitHub's answer to [`QUERY`] and its branch's
/// `rules`; `None` when it is not open, or the answer is not one.
pub fn read(answer: &str, rules: Rules) -> Option<Standing> {
    let answer: Value = serde_json::from_str(answer).ok()?;
    let node = answer.pointer("/data/node")?;
    if node["state"] != "OPEN" {
        return None;
    }
    let repo = &node["baseRepository"];
    let rules = rules.and(&node["baseRef"]["refUpdateRule"]);
    let last = &node["commits"]["nodes"].as_array()?.last()?["commit"];

    let mut needs = Vec::new();
    if node["isDraft"] == true {
        needs.push(Need::Draft);
    }
    if !matches!(
        repo["viewerPermission"].as_str(),
        Some("WRITE" | "MAINTAIN" | "ADMIN")
    ) {
        needs.push(Need::Permission);
    }
    if node["isMergeQueueEnabled"] == true || rules.queue {
        needs.push(Need::Queue);
    }
    let applied = by_atlantis(&last["status"]["contexts"], &node["before"]["nodes"]);
    let checks: Vec<Ran> = last["statusCheckRollup"]["contexts"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let (name, state) = check_state(c)?;
            let required = c["isRequired"] == true;
            Some(Ran {
                name,
                state,
                required,
            })
        })
        .collect();

    let mut notes = Vec::new();
    let said = node["reviewDecision"].as_str();
    match node["mergeStateStatus"].as_str().unwrap_or_default() {
        _ if node["mergeable"] == "CONFLICTING" => needs.push(Need::Conflict),
        "DIRTY" => needs.push(Need::Conflict),
        "CLEAN" | "HAS_HOOKS" | "UNSTABLE" if node["mergeable"] == "MERGEABLE" => {
            // Its rules are met; what else failed, or runs, holds nothing.
            for (state, note) in [
                (Checks::Failing, failing as Say),
                (Checks::Pending, pending),
            ] {
                notes.extend(named(&checks, state, |_| true).map(note));
            }
            if said == Some("CHANGES_REQUESTED") {
                notes.push(Need::Changes);
            }
        }
        "BEHIND" => needs.push(Need::Behind),
        "BLOCKED" | "DRAFT" => {
            // Atlantis's own checks are said once, by it.
            let own = |name: &str| applied.is_some() && name.starts_with("atlantis/");
            let mut missing = rules.checks.clone();
            missing.retain(|name| checks.iter().all(|c| c.name != *name));
            let waits = |c: &Ran| own(&c.name) && c.required && c.state != Checks::Passing;
            let own_holds = checks.iter().any(waits) || missing.iter().any(|name| own(name));
            missing.retain(|name| !own(name));
            let before = needs.len();
            match said {
                Some("CHANGES_REQUESTED") => needs.push(Need::Changes),
                Some("REVIEW_REQUIRED") => {
                    let voted = node["latestOpinionatedReviews"]["nodes"].as_array();
                    let yes = |r: &&Value| r["state"] == "APPROVED";
                    needs.push(Need::Approval {
                        have: voted.into_iter().flatten().filter(yes).count() as u64,
                        want: rules.approvals,
                        owner: rules.owner,
                    });
                }
                _ => {}
            }
            for (state, need) in [
                (Checks::Failing, failing as Say),
                (Checks::Pending, pending),
            ] {
                needs.extend(named(&checks, state, |c| c.required && !own(&c.name)).map(need));
            }
            needs.extend(cut(missing).map(|(names, more)| Need::Missing { names, more }));
            let threads = node["reviewThreads"]["nodes"].as_array();
            let open = |t: &&Value| t["isResolved"] == false;
            let open = threads.into_iter().flatten().filter(open).count();
            if rules.threads && open > 0 {
                needs.push(Need::Threads { open });
            }
            if rules.reserved {
                needs.push(Need::Reserved);
            }
            if needs.len() == before && !own_holds && node["isDraft"] != true {
                needs.push(Need::Rule);
            }
        }
        "" => return None,
        _ => needs.push(Need::Unsure),
    }
    needs.extend(applied);

    let ways: Vec<Way> = ways(node, &rules);
    if ways.is_empty() && !needs.contains(&Need::Rule) {
        needs.push(Need::Rule);
    }
    Some(Standing {
        head: oid(&node["headRefOid"])?.to_owned(),
        into: one_line(node["baseRefName"].as_str()?, MAX_NAME_CHARS),
        needs,
        notes,
        ways,
        deletes: (repo["deleteBranchOnMerge"] == true)
            .then(|| node["headRefName"].as_str())
            .flatten()
            .map(|name| one_line(name, MAX_NAME_CHARS)),
    })
}

type Say = fn((Vec<String>, usize)) -> Need;
fn failing((names, more): (Vec<String>, usize)) -> Need {
    Need::Failing { names, more }
}
fn pending((names, more): (Vec<String>, usize)) -> Need {
    Need::Pending { names, more }
}

/// The names of the `checks` in that `state`, as [`cut`].
fn named(
    checks: &[Ran],
    state: Checks,
    which: impl Fn(&Ran) -> bool,
) -> Option<(Vec<String>, usize)> {
    let some = checks.iter().filter(|c| c.state == state && which(c));
    cut(some.map(|c| c.name.clone()).collect())
}

/// The first of `names` as they may be shown, and how many more; none without any.
fn cut(mut names: Vec<String>) -> Option<(Vec<String>, usize)> {
    names.sort();
    names.dedup();
    let more = names.len().saturating_sub(MAX_NAMES);
    names.truncate(MAX_NAMES);
    for name in &mut names {
        *name = one_line(name, MAX_NAME_CHARS);
    }
    (!names.is_empty()).then_some((names, more))
}

/// What Atlantis still has to do on the `last` commit; `None` when it did it
/// all, or has nothing to do with the pull request.
fn by_atlantis(last: &Value, before: &Value) -> Option<Need> {
    use atlantis::Stage;
    let Some(plan) = atlantis::from_statuses(last) else {
        let planned = |c: &Value| !c["commit"]["status"]["context"].is_null();
        let mut before = before.as_array().into_iter().flatten();
        return before.any(planned).then_some(Need::AtlantisUnseen);
    };
    if matches!(plan.stage, Stage::Planning | Stage::Applying) {
        return Some(Need::AtlantisRuns);
    }
    if plan.settled {
        return None;
    }
    let left = plan.stands.iter().filter(|s| !s.settled()).count();
    Some(Need::Atlantis {
        left,
        total: if left > 0 { plan.stands.len() } else { 0 },
    })
}

/// The ways the repository and its rules take, the one GitHub offers first first.
fn ways(node: &Value, rules: &Rules) -> Vec<Way> {
    let repo = &node["baseRepository"];
    let first = repo["viewerDefaultMergeMethod"].as_str();
    let mut ways: Vec<Way> = Method::ALL
        .into_iter()
        .filter(|&method| {
            let on = match method {
                Method::Merge => "mergeCommitAllowed",
                Method::Squash => "squashMergeAllowed",
                Method::Rebase => "rebaseMergeAllowed",
            };
            repo[on] == true && rules.takes(method)
        })
        .map(|method| Way {
            method,
            title: match method {
                Method::Merge => node["merge"].as_str(),
                Method::Squash => node["squash"].as_str(),
                Method::Rebase => None,
            }
            .map(|title| one_line(title, MAX_TITLE_CHARS))
            .filter(|title| !title.is_empty()),
        })
        .collect();
    ways.sort_by_key(|way| Some(way.method.name()) != first);
    ways
}

/// Why it is not merged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// It got another commit than the one shown.
    Moved,
    /// It goes into another branch than the one asked about.
    Elsewhere,
    /// Something is missing, or it is not merged that way.
    Held,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Moved => "It got a new commit: see what changed first.",
            Self::Elsewhere => "It goes into another branch now.",
            Self::Held => "Something is missing now before it can be merged.",
        })
    }
}

impl Standing {
    /// Whether it may be merged now, at the commit and into the branch shown,
    /// and that way.
    pub fn may(&self, head: &str, into: &str, method: Method) -> Result<(), Refused> {
        if self.head != head {
            return Err(Refused::Moved);
        }
        if self.into != into {
            return Err(Refused::Elsewhere);
        }
        let known = self.ways.iter().any(|way| way.method == method);
        if self.needs.is_empty() && known {
            Ok(())
        } else {
            Err(Refused::Held)
        }
    }

    /// GitHub had not worked it out yet: asked again in a moment.
    pub fn unsure(&self) -> bool {
        self.needs.contains(&Need::Unsure)
    }
}

/// Whether GitHub's answer is that pull request, merged.
pub fn merged(response: &str, id: &str) -> bool {
    let answer: Value = serde_json::from_str(response).unwrap_or_default();
    let pull = &answer["data"]["mergePullRequest"]["pullRequest"];
    pull["id"] == id && pull["state"] == "MERGED"
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";
    const AT: &str = "2026-12-28T10:00:00Z";
    const LATER: &str = "2026-12-28T10:05:00Z";

    fn check(name: &str, conclusion: Option<&str>, required: bool) -> Value {
        json!({"__typename": "CheckRun", "name": name, "status": if conclusion.is_some() { "COMPLETED" } else { "IN_PROGRESS" }, "conclusion": conclusion, "isRequired": required})
    }

    fn status(context: &str, state: &str, description: &str, at: &str) -> Value {
        json!({"__typename": "StatusContext", "context": context, "state": state, "description": description, "createdAt": at, "creator": {"login": "atlantis-acme[bot]"}, "isRequired": context == "atlantis/apply"})
    }

    /// A pull request GitHub says is `state`, with the checks of its commits.
    fn pull(state: &str, commits: &[Vec<Value>]) -> Value {
        let planned = |c: &Vec<Value>| c.iter().find(|s| s["context"] == "atlantis/plan").cloned();
        let before: Vec<Value> = commits
            .iter()
            .map(|c| json!({"commit": {"status": {"context": planned(c)}}}))
            .collect();
        let last = commits.last().unwrap();
        let statuses: Vec<&Value> = last.iter().filter(|c| !c["context"].is_null()).collect();
        // GitHub gives the checks only by the hundred: the first ones here.
        let checks: Vec<&Value> = last.iter().take(100).collect();
        let last = json!({"commit": {"status": {"contexts": statuses}, "statusCheckRollup": {"contexts": {"nodes": checks}}}});
        json!({
            "state": "OPEN", "isDraft": false, "headRefOid": HEAD, "headRefName": "fila", "baseRefName": "main",
            "mergeable": "MERGEABLE", "mergeStateStatus": state, "reviewDecision": null, "isMergeQueueEnabled": false,
            "squash": "Fila de jobs (#412)", "merge": "Merge pull request #412 from acme/fila",
            "reviewThreads": {"nodes": []}, "latestOpinionatedReviews": {"nodes": []}, "baseRef": {"refUpdateRule": null},
            "baseRepository": {"viewerPermission": "WRITE", "viewerDefaultMergeMethod": "SQUASH", "mergeCommitAllowed": true, "squashMergeAllowed": true, "rebaseMergeAllowed": false, "deleteBranchOnMerge": true},
            "before": {"nodes": before}, "commits": {"nodes": [last]},
        })
    }

    fn standing(node: &Value, rules: &Value) -> Standing {
        let answer = json!({"data": {"node": node}}).to_string();
        read(&answer, Rules::read(&rules.to_string())).unwrap()
    }

    fn names(all: &[&str]) -> Vec<String> {
        all.iter().map(|n| (*n).to_owned()).collect()
    }

    #[test]
    fn one_that_meets_every_rule_is_merged_the_repositorys_way_at_the_commit_shown() {
        let green = check("Testes", Some("SUCCESS"), true);
        let clean = standing(&pull("CLEAN", &[vec![green.clone()]]), &json!([]));
        assert_eq!((clean.needs.len(), clean.notes.len()), (0, 0));
        assert_eq!(
            (clean.into.as_str(), clean.deletes.as_deref()),
            ("main", Some("fila"))
        );
        // Its own way first, and only the ones it takes.
        let ways: Vec<_> = clean
            .ways
            .iter()
            .map(|w| (w.method, w.title.as_deref()))
            .collect();
        assert_eq!(
            ways,
            [
                (Method::Squash, Some("Fila de jobs (#412)")),
                (
                    Method::Merge,
                    Some("Merge pull request #412 from acme/fila")
                )
            ]
        );
        assert_eq!(clean.may(HEAD, "main", Method::Squash), Ok(()));
        assert_eq!(
            clean.may(HEAD, "develop", Method::Squash),
            Err(Refused::Elsewhere)
        );
        assert_eq!(clean.may(HEAD, "main", Method::Rebase), Err(Refused::Held));
        assert_eq!(
            clean.may(&HEAD.replace('0', "f"), "main", Method::Squash),
            Err(Refused::Moved)
        );
        // A rule may take less than the repository.
        let only = json!([{"type": "pull_request", "parameters": {"allowed_merge_methods": ["merge", "squash"]}}, {"type": "required_linear_history"}]);
        let ways = standing(&pull("CLEAN", &[vec![green.clone()]]), &only).ways;
        assert_eq!(
            ways.iter().map(|w| w.method).collect::<Vec<_>>(),
            [Method::Squash]
        );
        // What no rule asks for holds nothing, and is said.
        let node = pull(
            "UNSTABLE",
            &[vec![
                green,
                check("Prévia", Some("FAILURE"), false),
                check("Cobertura", None, false),
            ]],
        );
        let unstable = standing(&node, &json!([]));
        assert!(unstable.needs.is_empty());
        assert_eq!(
            unstable.notes,
            [
                Need::Failing {
                    names: names(&["Prévia"]),
                    more: 0
                },
                Need::Pending {
                    names: names(&["Cobertura"]),
                    more: 0
                }
            ]
        );
    }

    #[test]
    fn a_blocked_one_says_each_thing_its_rules_ask_for() {
        let mut node = pull(
            "BLOCKED",
            &[vec![
                check("Testes", Some("FAILURE"), true),
                check("Lint", None, true),
                check("Prévia", Some("FAILURE"), false),
            ]],
        );
        node["reviewDecision"] = json!("REVIEW_REQUIRED");
        node["latestOpinionatedReviews"]["nodes"] =
            json!([{"state": "APPROVED"}, {"state": "DISMISSED"}]);
        node["reviewThreads"]["nodes"] = json!([{"isResolved": false}, {"isResolved": true}]);
        let rules = json!([
            {"type": "pull_request", "parameters": {"required_approving_review_count": 2, "require_code_owner_review": true, "required_review_thread_resolution": true}},
            {"type": "required_status_checks", "parameters": {"required_status_checks": [{"context": "Testes"}, {"context": "Segurança"}]}},
            {"type": "update"},
        ]);
        let blocked = standing(&node, &rules);
        let names = |n: &str| names(&[n]);
        assert_eq!(
            blocked.needs,
            [
                Need::Approval {
                    have: 1,
                    want: 2,
                    owner: true
                },
                Need::Failing {
                    names: names("Testes"),
                    more: 0
                },
                Need::Pending {
                    names: names("Lint"),
                    more: 0
                },
                Need::Missing {
                    names: names("Segurança"),
                    more: 0
                },
                Need::Threads { open: 1 },
                Need::Reserved,
            ]
        );
        assert_eq!(
            blocked.may(HEAD, "main", Method::Squash),
            Err(Refused::Held)
        );
        // Blocked by what GitHub does not say: never read as ready.
        let odd = standing(
            &pull("BLOCKED", &[vec![]]),
            &json!({"message": "Not Found"}),
        );
        assert_eq!(odd.needs, [Need::Rule]);
    }

    #[test]
    fn what_github_says_of_it_holds_the_merge_whatever_else_is_read() {
        let of = |state: &str, change: fn(&mut Value)| {
            let mut node = pull(state, &[vec![]]);
            change(&mut node);
            standing(&node, &json!([])).needs
        };
        assert_eq!(of("DIRTY", |_| {}), [Need::Conflict]);
        assert_eq!(of("BEHIND", |_| {}), [Need::Behind]);
        assert_eq!(of("BLOCKED", |n| n["isDraft"] = json!(true)), [Need::Draft]);
        assert_eq!(of("CLEAN", |n| n["isDraft"] = json!(true)), [Need::Draft]);
        assert_eq!(
            of("CLEAN", |n| n["isMergeQueueEnabled"] = json!(true)),
            [Need::Queue]
        );
        assert_eq!(
            of("CLEAN", |n| n["baseRepository"]["viewerPermission"] =
                json!("READ")),
            [Need::Permission]
        );
        assert_eq!(
            of("CLEAN", |n| n["mergeable"] = json!("CONFLICTING")),
            [Need::Conflict]
        );
        // Not worked out yet, or a word not known: not ready.
        for (state, mergeable) in [
            ("UNKNOWN", "UNKNOWN"),
            ("CLEAN", "UNKNOWN"),
            ("SOMETHING_NEW", "MERGEABLE"),
        ] {
            let mut node = pull(state, &[vec![]]);
            node["mergeable"] = json!(mergeable);
            assert!(standing(&node, &json!([])).unsure(), "{state}");
        }
        // Merged or closed meanwhile, or no answer at all.
        for state in ["MERGED", "CLOSED"] {
            let mut node = pull("CLEAN", &[vec![]]);
            node["state"] = json!(state);
            let answer = json!({"data": {"node": node}}).to_string();
            assert_eq!(read(&answer, Rules::default()), None);
        }
        assert_eq!(read("{}", Rules::default()), None);
    }

    #[test]
    fn nothing_is_merged_before_atlantis_applied_all_of_it() {
        let plan = |state| status("atlantis/plan", state, "", AT);
        let a = status(
            "atlantis/plan: a",
            "SUCCESS",
            "Plan: 1 to add, 0 to change, 0 to destroy.",
            AT,
        );
        let b = status(
            "atlantis/plan: b",
            "SUCCESS",
            "Plan: 0 to add, 2 to change, 0 to destroy.",
            AT,
        );
        let c = status(
            "atlantis/plan: c",
            "SUCCESS",
            "No changes. Your infrastructure matches the configuration.",
            AT,
        );
        let done = |name: &str| status(&format!("atlantis/apply: {name}"), "SUCCESS", "", LATER);
        let needs = |commits: &[Vec<Value>]| standing(&pull("CLEAN", commits), &json!([])).needs;
        let all = [plan("SUCCESS"), a.clone(), b.clone(), c.clone()];
        let with = |more: &[Value]| [all.to_vec(), more.to_vec()].concat();
        // GitHub's rules would take it: this one is Ferlo's.
        assert_eq!(needs(&[with(&[])]), [Need::Atlantis { left: 2, total: 3 }]);
        assert_eq!(
            needs(&[with(&[done("a")])]),
            [Need::Atlantis { left: 1, total: 3 }]
        );
        let whole = status("atlantis/apply", "SUCCESS", "", LATER);
        assert_eq!(needs(&[with(&[done("a"), done("b"), whole])]), []);
        assert_eq!(needs(&[vec![plan("SUCCESS"), c.clone()]]), []);
        assert_eq!(
            needs(&[vec![plan("PENDING"), a.clone()]]),
            [Need::AtlantisRuns]
        );
        // Planned again since it was applied: to apply again.
        let again = status("atlantis/plan", "SUCCESS", "", "2026-12-28T10:20:00Z");
        let a_again = status(
            "atlantis/plan: a",
            "SUCCESS",
            "Plan: 1 to add, 0 to change, 0 to destroy.",
            "2026-12-28T10:19:00Z",
        );
        let whole = status("atlantis/apply", "SUCCESS", "", LATER);
        assert_eq!(
            needs(&[vec![again, a_again, b, done("a"), done("b"), whole]]),
            [Need::Atlantis { left: 1, total: 2 }]
        );
        // A commit it did not look at, after one it did; or none at all.
        let green = vec![check("Testes", Some("SUCCESS"), true)];
        assert_eq!(needs(&[with(&[]), green.clone()]), [Need::AtlantisUnseen]);
        // However many came at once since.
        let mut many = vec![with(&[])];
        many.extend(vec![green.clone(); 7]);
        assert_eq!(needs(&many), [Need::AtlantisUnseen]);
        // Nor is it lost behind a hundred checks of others.
        let mut crowded = vec![green[0].clone(); 120];
        crowded.extend(with(&[]));
        assert_eq!(needs(&[crowded]), [Need::Atlantis { left: 2, total: 3 }]);
        // One planned again since all was applied, before Atlantis says so of the whole.
        let since = status(
            "atlantis/plan: a",
            "SUCCESS",
            "Plan: 1 to add, 0 to change, 0 to destroy.",
            "2026-12-28T10:20:00Z",
        );
        let whole = status("atlantis/apply", "SUCCESS", "", LATER);
        assert_eq!(
            needs(&[vec![plan("SUCCESS"), since, c.clone(), done("a"), whole]]),
            [Need::Atlantis { left: 1, total: 2 }]
        );
        assert_eq!(needs(&[green.clone(), green]), []);
        // Its own check, asked for by a rule, is said once.
        let mut held = with(&[status(
            "atlantis/apply",
            "PENDING",
            "0/2 projects applied",
            AT,
        )]);
        assert_eq!(
            standing(&pull("BLOCKED", &[held.clone()]), &json!([])).needs,
            [Need::Atlantis { left: 2, total: 3 }]
        );
        // Asked for by a ruleset and not there yet: the same.
        let asks = json!([{"type": "required_status_checks", "parameters": {"required_status_checks": [{"context": "atlantis/apply"}]}}]);
        assert_eq!(
            standing(&pull("BLOCKED", &[with(&[])]), &asks).needs,
            [Need::Atlantis { left: 2, total: 3 }]
        );
        held.push(check("Testes", Some("FAILURE"), true));
        assert_eq!(
            standing(&pull("BLOCKED", &[held]), &json!([])).needs.len(),
            2
        );
    }

    #[test]
    fn only_that_pull_request_merged_counts_as_merged() {
        let answer = |id: &str, state: &str| {
            json!({"data": {"mergePullRequest": {"pullRequest": {"id": id, "state": state}}}})
                .to_string()
        };
        assert!(merged(&answer("PR_a1", "MERGED"), "PR_a1"));
        assert!(!merged(&answer("PR_a1", "OPEN"), "PR_a1"));
        assert!(!merged(&answer("PR_b2", "MERGED"), "PR_a1"));
        assert!(!merged("", "PR_a1"));
    }

    #[test]
    fn the_rules_read_are_of_the_branch_it_goes_into() {
        let pull = PullRequest {
            repo: "acme/infra-live".into(),
            ..PullRequest::default()
        };
        let path = |branch: &str| {
            let answer = json!({"data": {"node": {"baseRefName": branch}}}).to_string();
            rules_path(&answer, &pull)
        };
        assert_eq!(
            path("lançamento/1.0?x").as_deref(),
            Some("repos/acme/infra-live/rules/branches/lan%C3%A7amento/1.0%3Fx?per_page=100")
        );
        assert_eq!(path("../../user"), None);
        assert_eq!(path(""), None);
    }
}
