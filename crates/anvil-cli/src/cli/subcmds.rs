//! Nested `clap` subcommand definitions for `anvil-cli`.

use std::path::PathBuf;

use clap::Subcommand;

mod knowledge;
mod project;
mod quality;

pub use knowledge::*;
pub use project::*;
pub use quality::*;
