//! Core domain contracts, configuration, classification, resilience, and log compression for `anvil`.

pub mod allow_marker;
pub mod brief_mode;
pub mod check_cache;
pub mod circuit_breaker;
pub mod compressor;
pub mod config;
pub mod diff_classifier;
pub mod diff_grep;
pub mod duplication;
pub mod fs_util;
pub mod git;
pub mod issue_report;
pub mod locale;
pub mod orchestrator_mode;
pub mod proc_util;
pub mod ratchet;
pub mod review_gate;
pub mod safe_mode;
pub mod self_update;
pub mod sonar;
pub mod stack_detector;
pub mod stats;
pub mod test_tampering;
pub mod tier0_cache;
pub mod traits;
pub mod user_config;
