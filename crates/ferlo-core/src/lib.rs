//! Ferlo domain logic.
//!
//! Pure Rust: no I/O, no Tauri, no platform code. Everything here is driven by
//! [`event::HookEvent`] values and plain timestamps, which keeps it fully
//! unit-testable.

// The preferences are one object of more than sixty keys, to `json!`.
#![recursion_limit = "256"]

pub mod analysis;
pub mod approval;
pub mod atlantis;
pub mod attach;
pub mod autostart;
pub mod away;
pub mod cleanup;
pub mod code;
pub mod crash;
pub mod day;
pub mod diff;
pub mod event;
pub mod explain;
pub mod extensions;
pub mod gaze;
pub mod github;
pub mod guides;
pub mod hooks;
pub mod jira;
pub mod kept;
pub mod link;
pub mod look;
pub mod music;
pub mod notes;
pub mod notices;
pub mod people;
pub mod photos;
pub mod placement;
pub mod prefs;
pub mod project;
pub mod protection;
pub mod protocol;
pub mod pull;
pub mod recovery;
pub mod reply;
pub mod repos;
pub mod requests;
pub mod review;
pub mod robots;
pub mod runs;
pub mod session;
pub mod store;
pub mod suggestion;
pub mod talk;
pub mod tasks;
pub mod transcripts;
pub mod you;

pub use approval::{
    rules_from_json, rules_to_json, AlwaysRule, ApprovalQueue, PendingApproval, Registered,
    MAX_RULES,
};
pub use event::{AgentId, AtWork, EventKind, HelperRef, HookEvent};
pub use github::{GithubSummary, PullRequest};
pub use protocol::{Answers, Decision, DecisionResponse};
pub use session::{Session, SessionBoard, SessionKey, SessionState};
