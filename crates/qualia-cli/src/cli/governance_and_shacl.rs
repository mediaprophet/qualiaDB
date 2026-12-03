//! CLI subcommands for SHACL validation, deontic governance, and capability profiles.

use clap::Subcommand;
use std::path::PathBuf;

#[derive(Subcommand, Debug)]
pub enum ShaclAction {
    List,
    Validate { dataset: PathBuf, shapes: PathBuf },
}

#[derive(Subcommand, Debug)]
pub enum GovernanceAction {
    WalAppend {
        #[arg(long)]
        quin: String,
        #[arg(long)]
        sign: String,
    },
    Ratify {
        agreement_did: String,
    },
}


#[derive(Subcommand, Debug)]
pub enum ProfileAction {
    Compile {
        input: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    List,
    Inspect {
        file: PathBuf,
    },
}

