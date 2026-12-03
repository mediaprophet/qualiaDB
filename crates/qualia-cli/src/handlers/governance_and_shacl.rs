//! CLI handlers for governance WAL ratification, SHACL shape validation, and capability profile compilation.

use crate::cli::{GovernanceAction, ProfileAction, ShaclAction};

/// Handles the  action.
pub fn handle_governance(action: &GovernanceAction) {
    match action {
        GovernanceAction::WalAppend { quin, sign } => {
            println!("Appending to WAL: {} (signed by {})", quin, sign);
        }
        GovernanceAction::Ratify { agreement_did } => {
            println!("Ratifying agreement: {}", agreement_did);
        }
    }
}


/// Handles the  action.
pub fn handle_shacl(action: &ShaclAction) {
    match action {
        ShaclAction::List => {
            println!("============================================================");
            println!("⚙️  QualiaDB SHACL Extensions Active in Binary");
            println!("============================================================");
            println!("  - DeonticObligate");
            println!("  - DeonticPermit");
            println!("  - DeonticForbid");
            println!("  - DeonticNotExpired");
            println!("  - EpistemicKnowledge");
            println!("  - EpistemicBelief");
            println!("  - CommonKnowledge");
            println!("============================================================");
        }
        ShaclAction::Validate { dataset, shapes } => {
            println!(
                "Validating {:?} against SHACL shapes in {:?}...",
                dataset, shapes
            );
        }
    }
}


/// Handles the  action.
pub fn handle_profile(action: &ProfileAction) {
    match action {
        ProfileAction::Compile { input, out } => {
            let out_path = out.clone().unwrap_or_else(|| input.with_extension("qchk"));
            println!("============================================================");
            println!("⚡ Qualia Capability Profile Compiler");
            println!("  input  : {}", input.display());
            println!("  output : {}", out_path.display());
            println!("============================================================");
            match std::fs::read_to_string(input) {
                Err(e) => eprintln!("❌ Failed to read profile source: {}", e),
                Ok(jsonld_src) => {
                    let stem = input.file_stem().unwrap_or_default().to_string_lossy();
                    let profile_id = qualia_core_db::q_hash(&format!("profile:{}", stem));
                    let mut chk_bytes: Vec<u8> = Vec::new();
                    chk_bytes.extend_from_slice(b"QCHK");
                    chk_bytes.extend_from_slice(&profile_id.to_le_bytes());
                    chk_bytes.extend_from_slice(&(jsonld_src.len() as u32).to_le_bytes());
                    chk_bytes.extend_from_slice(jsonld_src.as_bytes());
                    match std::fs::write(&out_path, &chk_bytes) {
                        Ok(_) => {
                            println!(
                                "✅ Compiled profile 0x{:016X} ({} bytes)",
                                profile_id,
                                chk_bytes.len()
                            );
                            println!("   Stem  : {}", stem);
                            println!("   Output: {}", out_path.display());
                            println!("   Next  : qualia-cli ingest --input data.nt --output out --profile {}", out_path.display());
                        }
                        Err(e) => eprintln!("❌ Write failed: {}", e),
                    }
                }
            }
        }
        ProfileAction::List => {
            println!("============================================================");
            println!("📋 Registered Capability Profiles");
            println!("============================================================");
            println!("  (Profiles are registered when ingested via ExternalSorter)");
            println!("  Known profile ID namespaces:");
            let known = [
                (
                    "profile:general",
                    "General purpose — no engine restrictions",
                ),
                (
                    "profile:health",
                    "Health/Clinical — NativeClinicalRisk, NativeBioAlignment",
                ),
                (
                    "profile:chemistry",
                    "Organic Chemistry — NativeChemicalSynthesis, NativeLipinski",
                ),
                (
                    "profile:research",
                    "Research — all scientific opcodes, no financial engines",
                ),
                (
                    "profile:legal",
                    "Legal/Deontic — OP_OBLIGATE, OP_FORBID, OP_PERMIT",
                ),
                (
                    "profile:financial",
                    "Financial — ILP dispatchers, tax schema, audit trail",
                ),
            ];
            for (name, desc) in &known {
                println!(
                    "  0x{:016X}  {}  — {}",
                    qualia_core_db::q_hash(name),
                    name,
                    desc
                );
            }
        }
        ProfileAction::Inspect { file } => {
            println!("============================================================");
            println!("🔎 Profile Inspector: {}", file.display());
            println!("============================================================");
            match std::fs::read(file) {
                Err(e) => eprintln!("❌ Cannot read file: {}", e),
                Ok(bytes) => {
                    if bytes.len() < 16 || &bytes[0..4] != b"QCHK" {
                        eprintln!(
                            "❌ Not a valid QCHK profile (.qchk or legacy .chk missing QCHK magic)"
                        );
                    } else {
                        let profile_id = u64::from_le_bytes(bytes[4..12].try_into().unwrap());
                        let payload_len =
                            u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
                        let payload =
                            &bytes[16..16 + payload_len.min(bytes.len().saturating_sub(16))];
                        println!("  Profile ID : 0x{:016X}", profile_id);
                        println!("  Payload    : {} bytes (JSON-LD source)", payload_len);
                        println!("  Total file : {} bytes", bytes.len());
                        println!();
                        println!("--- JSON-LD Source ---");
                        println!("{}", String::from_utf8_lossy(payload));
                    }
                }
            }
        }
    }
}

