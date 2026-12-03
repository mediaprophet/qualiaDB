//! CLI subcommands for runtime extensions, Q42 schema migration, and benchmarks.

use clap::Subcommand;
use std::path::PathBuf;

#[derive(Subcommand, Debug)]
pub enum ExtensionAction {
    Register { manifest_path: PathBuf },
    List,
    Dispatch { id: String, input: String },
}


#[derive(Subcommand, Debug)]
pub enum MigrateAction {
    Meta {
        path: PathBuf,
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum BenchmarkAction {
    SparqlStar { path: PathBuf },
    RssScan { path: PathBuf, percent: u8 },
    LazyInference { path: PathBuf },
    Incremental { path: PathBuf },
    P2pSwarm { path: PathBuf },
}

