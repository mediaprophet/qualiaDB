//! CLI handlers for extension registration/dispatch, key vault initialization, Q42 v2->v3 migration,
//! memory inspection, and capability registry listing.

use crate::cli::{ExtensionAction, MigrateAction};

/// Handles the  action.
pub fn handle_extension(action: &ExtensionAction) {
    match action {
        ExtensionAction::Register { manifest_path } => {
            println!("Registering extension from {:?}", manifest_path);
        }
        ExtensionAction::List => {
            println!("Listing registered extensions...");
        }
        ExtensionAction::Dispatch { id, input } => {
            println!("Dispatching to extension '{}': {}", id, input);
        }
    }
}


/// Handles the  action.
pub fn handle_vault(init: bool) {
    if init {
        println!("Initializing Memory-Mapped Vault...");
        let storage_dir = std::env::var("QUALIA_DATA_DIR").unwrap_or_else(|_| ".".to_string());
        let _vault = qualia_core_db::key_vault::KeyVault::load_or_generate(&storage_dir)
            .expect("Failed to load KeyVault");
        println!("Vault Initialization Complete!");
    }
}

/// Handles the  action.
pub fn handle_migrate(action: &MigrateAction) -> Result<(), Box<dyn std::error::Error>> {
    match action {
        MigrateAction::Meta { path, dry_run } => {
            if *dry_run {
                use std::fs::File;
                use std::io::Read as _;
                let mut f = File::open(path)?;
                let mut magic = [0u8; 6];
                f.read_exact(&mut magic)?;
                let version = u16::from_le_bytes([magic[4], magic[5]]);
                if version >= 3 {
                    println!(
                        "[dry-run] {} is already v3 — no migration needed.",
                        path.display()
                    );
                } else {
                    println!("[dry-run] {} is v{version} — would migrate to v3 (Lamport bits [60:32]→[31:0], header bump).", path.display());
                }
            } else {
                println!("Migrating {} to Q42 v3…", path.display());
                qualia_core_db::q42_volume::migrate_v2_to_v3(path)?;
                println!("Migration complete: {} is now v3.", path.display());
            }
        }
    }
    Ok(())
}

/// Handles the  action.
pub fn handle_mem(inspect: bool) {
    if inspect {
        println!("Please use `qualia-cli inspect <superblock_path>` directly to inspect specific layouts.");
    }
}


/// Handles the  action.
pub fn handle_capabilities(list: bool) {
    if list {
        println!("============================================================");
        println!("🧠 QualiaDB Runtime Capability Registry");
        println!("============================================================");
        for capability in qualia_core_db::CAPABILITY_DESCRIPTORS {
            println!(
                "  - {} [{}] -> {}",
                capability.name,
                capability.domain,
                capability.mcp_tools.join(", ")
            );
        }
        println!("============================================================");
    } else {
        println!("Use `qualia-cli capabilities --list` to view capabilities.");
    }
}
