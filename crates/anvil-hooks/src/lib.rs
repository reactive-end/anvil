//! Pure evaluation behind Anvil's agent hooks: the shell command parser and expander, the
//! security guard and its safe-mode notice, the brief-replies rules, the orchestrator/executor role
//! rules, and helpers that read hook payloads. Nothing here talks to the daemon or prints;
//! `anvil-cli` wires these into the hook lifecycle.

pub mod brief_mode;
pub mod canary;
pub mod commit_intent;
pub mod db_reads;
pub mod error_log;
pub mod executors;
pub mod isolation;
pub mod payload;
pub mod roles;
pub mod roles_shell;
pub mod safe_mode;
pub mod security_guard;
pub mod session_scope;
pub mod shell;
pub mod token_guard_media;
