// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! CLI handlers for `verify-assurance` (`ASSA 5000` / `ISSA 5000` offline `ML-DSA-65` + `.hmc`
//! chunk verification) and `compile-instrument` (4 KiB-aligned `SemanticInstrumentCartridge`
//! with `--fiscal-seal`, env/file secret loading, and `1..=4` detached `ML-DSA-65` witnesses).

use std::path::{Path, PathBuf};
use std::{env, fs};

use ml_dsa::{ExpandedSigningKey, MlDsa65};
use qualia_esg::assurance::verify_assurance_bundle_offline_pinned;
use qualia_tax::instrument_compiler::{
    attach_mldsa_witness, compile_instrument_turtle_with_interval, sign_cartridge_mldsa_witness,
    verify_instrument_cartridge_mldsa, FiduciaryMlDsaWitness, FiduciaryWitnessSlot,
    SemanticInstrumentCartridge, CARTRIDGE_CBOR_CAPACITY, INSTRUMENT_MAGIC, MAX_WITNESS_SLOTS,
};

const CARTRIDGE_BYTES: usize = 4_096;
const MLDSA65_PK_BYTES: usize = 1_952;
const MLDSA65_SIG_BYTES: usize = 3_309;
const WITNESS_WIRE_BYTES: usize = MLDSA65_PK_BYTES + MLDSA65_SIG_BYTES;
const MAGIC_10D_V2: [u8; 4] = *b"10d\0";
const MAGIC_HMC1: [u8; 4] = *b"HMC1";
const MAGIC_HMCC: [u8; 4] = *b"HMCC";

fn read_arr<const N: usize>(slice: &[u8]) -> [u8; N] { let mut out = [0u8; N]; out.copy_from_slice(slice); out }

fn decode_seed_hex(raw: &str, label: &str) -> Result<[u8; 32], Box<dyn std::error::Error>> {
    let trimmed = raw.trim().strip_prefix("0x").unwrap_or(raw.trim());
    let decoded = hex::decode(trimmed).map_err(|e| format!("invalid seed hex from {label}: {e}"))?;
    if decoded.len() != 32 { return Err(format!("seed from {label} must decode to 32 bytes (got {})", decoded.len()).into()); }
    Ok(read_arr(&decoded))
}

fn load_seeds(seed_hex_envs: &[String], seed_files: &[PathBuf]) -> Result<Vec<[u8; 32]>, Box<dyn std::error::Error>> {
    let total = seed_hex_envs.len() + seed_files.len();
    if total == 0 || total > MAX_WITNESS_SLOTS {
        return Err(format!("specify 1..={MAX_WITNESS_SLOTS} fiduciary seeds via --seed-hex-env/--seed-file (got {total})").into());
    }
    let mut seeds = Vec::with_capacity(total);
    for var in seed_hex_envs {
        let val = env::var(var).map_err(|_| format!("env var '{var}' for --seed-hex-env is unset or unreadable"))?;
        seeds.push(decode_seed_hex(&val, &format!("env:{var}"))?);
    }
    for path in seed_files {
        let raw = fs::read(path).map_err(|e| format!("failed to read --seed-file '{}': {e}", path.display()))?;
        if raw.len() == 32 {
            seeds.push(read_arr(&raw));
        } else if let Ok(text) = std::str::from_utf8(&raw) {
            seeds.push(decode_seed_hex(text, &format!("file:{}", path.display()))?);
        } else {
            return Err(format!("--seed-file '{}' must be 32 raw bytes or 64 hex chars", path.display()).into());
        }
    }
    Ok(seeds)
}

fn verify_hmc_container_merkle_root(bytes: &[u8]) -> Result<[u8; 32], Box<dyn std::error::Error>> {
    if bytes.len() < 128 || bytes[0..4] != MAGIC_HMC1 { return Err("invalid .hmc v1.1 magic or truncated header".into()); }
    let chunk_count = usize::from(u16::from_le_bytes([bytes[10], bytes[11]]));
    let table_offset = usize::try_from(u64::from_le_bytes(read_arr(&bytes[16..24])))?;
    let total_len = usize::try_from(u64::from_le_bytes(read_arr(&bytes[24..32])))?;
    let header_root: [u8; 32] = read_arr(&bytes[32..64]);
    if chunk_count == 0 || chunk_count > 16 || total_len != bytes.len() { return Err("invalid .hmc chunk_count or total_len".into()); }
    let table_end = table_offset.checked_add(chunk_count.checked_mul(64).ok_or("table overflow")?).ok_or("table overflow")?;
    if table_end > bytes.len() { return Err("truncated .hmc chunk table".into()); }
    let mut merkle = blake3::Hasher::new();
    merkle.update(b"qualia-hmc-kit/merkle-root/v1\0");
    merkle.update(&(chunk_count as u16).to_le_bytes());
    for i in 0..chunk_count {
        let hdr = &bytes[table_offset + i * 64..table_offset + (i + 1) * 64];
        if hdr[0..4] != MAGIC_HMCC { return Err(format!("invalid HMCC magic at chunk {i}").into()); }
        let off = usize::try_from(u64::from_le_bytes(read_arr(&hdr[8..16])))?;
        let len = usize::try_from(u64::from_le_bytes(read_arr(&hdr[16..24])))?;
        let expected_hash: [u8; 32] = read_arr(&hdr[32..64]);
        let end = off.checked_add(len).ok_or("chunk overflow")?;
        let payload = bytes.get(off..end).ok_or("chunk payload out of bounds")?;
        if blake3::hash(payload).as_bytes() != &expected_hash { return Err(format!("BLAKE3 mismatch on .hmc chunk {i}").into()); }
        merkle.update(hdr);
    }
    let computed_root = *merkle.finalize().as_bytes();
    if computed_root != header_root { return Err("recomputed .hmc Merkle root mismatch".into()); }
    Ok(computed_root)
}

fn load_and_verify_fiscal_seal_digest(seal_path: &Path) -> Result<[u8; 32], Box<dyn std::error::Error>> {
    let bytes = fs::read(seal_path).map_err(|e| format!("failed to read --fiscal-seal '{}': {e}", seal_path.display()))?;
    if bytes.starts_with(&MAGIC_10D_V2) {
        if bytes.len() < 64 { return Err("truncated .10d v2 fiscal seal header".into()); }
        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        let payload_len = usize::try_from(u32::from_le_bytes(read_arr(&bytes[16..20])))?;
        let expected_b3: [u8; 32] = read_arr(&bytes[32..64]);
        if version != 2 || payload_len != bytes.len() { return Err("invalid .10d v2 version or payload_len".into()); }
        if blake3::hash(&bytes[64..]).as_bytes() != &expected_b3 { return Err(".10d v2 payload BLAKE3 mismatch".into()); }
        Ok(*blake3::hash(&bytes).as_bytes())
    } else if bytes.starts_with(&MAGIC_HMC1) {
        let _ = verify_hmc_container_merkle_root(&bytes)?;
        Ok(*blake3::hash(&bytes).as_bytes())
    } else {
        Err(format!("--fiscal-seal '{}' must be a valid .10d v2 or .hmc v1.1 container", seal_path.display()).into())
    }
}

/// Encodes a 4 KiB `SemanticInstrumentCartridge` plus `1..=4` detached `FiduciaryMlDsaWitness` entries.
pub fn encode_signed_instrument_bytes(
    cartridge: &SemanticInstrumentCartridge, witnesses: &[FiduciaryMlDsaWitness],
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    if witnesses.is_empty() || witnesses.len() > MAX_WITNESS_SLOTS || usize::from(cartridge.witness_count) != witnesses.len() {
        return Err("witness count must be 1..=4 and match cartridge.witness_count".into());
    }
    let mut out = Vec::with_capacity(CARTRIDGE_BYTES + witnesses.len() * WITNESS_WIRE_BYTES);
    out.extend_from_slice(&cartridge.magic);
    out.extend_from_slice(&cartridge.version.to_le_bytes());
    out.extend_from_slice(&cartridge.source_iso3166.to_le_bytes());
    out.extend_from_slice(&cartridge.residence_iso3166.to_le_bytes());
    out.extend_from_slice(&cartridge.royalty_cap_bps_u16.to_le_bytes());
    out.extend_from_slice(&cartridge.gst_b2c_bps_u16.to_le_bytes());
    out.push(cartridge.carf_posture);
    out.push(cartridge.witness_count);
    out.extend_from_slice(&cartridge.flags.to_le_bytes());
    out.extend_from_slice(&cartridge.effective_from_epoch.to_le_bytes());
    out.extend_from_slice(&cartridge.effective_until_epoch.to_le_bytes());
    out.extend_from_slice(&cartridge.legislative_uri_digest);
    out.extend_from_slice(&cartridge.fiscal_crest_digest);
    out.extend_from_slice(&cartridge.payload_merkle_root);
    out.extend_from_slice(&cartridge.cbor_ld_len.to_le_bytes());
    out.extend_from_slice(&cartridge._reserved_hdr.to_le_bytes());
    for slot in &cartridge.witnesses {
        out.extend_from_slice(&slot.fiduciary_pk_digest);
        out.extend_from_slice(&slot.signature_digest);
        out.extend_from_slice(&slot.attestation_digest);
        out.extend_from_slice(&slot.attested_epoch.to_le_bytes());
        out.extend_from_slice(&slot.witness_flags.to_le_bytes());
        out.extend_from_slice(&slot._reserved_pad.to_le_bytes());
    }
    out.extend_from_slice(&cartridge.cbor_ld_payload);
    debug_assert_eq!(out.len(), CARTRIDGE_BYTES);
    for w in witnesses {
        out.extend_from_slice(&w.fiduciary_public_key);
        out.extend_from_slice(&w.signature);
    }
    Ok(out)
}

/// Decodes a signed `.q42` instrument cartridge and `1..=4` detached `ML-DSA-65` witnesses.
pub fn decode_signed_instrument_bytes(
    bytes: &[u8],
) -> Result<(SemanticInstrumentCartridge, Vec<FiduciaryMlDsaWitness>), Box<dyn std::error::Error>> {
    let rem = bytes.len().checked_sub(CARTRIDGE_BYTES).ok_or("signed instrument shorter than 4 KiB")?;
    if rem == 0 || rem % WITNESS_WIRE_BYTES != 0 { return Err("invalid detached witness trailing length".into()); }
    let count = rem / WITNESS_WIRE_BYTES;
    if count > MAX_WITNESS_SLOTS { return Err(format!("too many detached witnesses: {count}").into()); }
    let mut witness_slots = [FiduciaryWitnessSlot::EMPTY; MAX_WITNESS_SLOTS];
    for (i, slot) in witness_slots.iter_mut().enumerate() {
        let base = 144 + i * 112;
        *slot = FiduciaryWitnessSlot {
            fiduciary_pk_digest: read_arr(&bytes[base..base + 32]), signature_digest: read_arr(&bytes[base + 32..base + 64]),
            attestation_digest: read_arr(&bytes[base + 64..base + 96]), attested_epoch: u64::from_le_bytes(read_arr(&bytes[base + 96..base + 104])),
            witness_flags: u32::from_le_bytes(read_arr(&bytes[base + 104..base + 108])), _reserved_pad: u32::from_le_bytes(read_arr(&bytes[base + 108..base + 112])),
        };
    }
    let cartridge = SemanticInstrumentCartridge {
        magic: read_arr(&bytes[0..8]), version: u16::from_le_bytes(read_arr(&bytes[8..10])),
        source_iso3166: u16::from_le_bytes(read_arr(&bytes[10..12])), residence_iso3166: u16::from_le_bytes(read_arr(&bytes[12..14])),
        royalty_cap_bps_u16: u16::from_le_bytes(read_arr(&bytes[14..16])), gst_b2c_bps_u16: u16::from_le_bytes(read_arr(&bytes[16..18])),
        carf_posture: bytes[18], witness_count: bytes[19], flags: u32::from_le_bytes(read_arr(&bytes[20..24])),
        effective_from_epoch: u64::from_le_bytes(read_arr(&bytes[24..32])), effective_until_epoch: u64::from_le_bytes(read_arr(&bytes[32..40])),
        legislative_uri_digest: read_arr(&bytes[40..72]), fiscal_crest_digest: read_arr(&bytes[72..104]),
        payload_merkle_root: read_arr(&bytes[104..136]), cbor_ld_len: u32::from_le_bytes(read_arr(&bytes[136..140])),
        _reserved_hdr: u32::from_le_bytes(read_arr(&bytes[140..144])), witnesses: witness_slots,
        cbor_ld_payload: read_arr::<CARTRIDGE_CBOR_CAPACITY>(&bytes[592..CARTRIDGE_BYTES]),
    };
    if usize::from(cartridge.witness_count) != count { return Err("wire witness count mismatch".into()); }
    let mut witnesses = Vec::with_capacity(count);
    for i in 0..count {
        let pk_start = CARTRIDGE_BYTES + i * WITNESS_WIRE_BYTES;
        witnesses.push(FiduciaryMlDsaWitness {
            fiduciary_public_key: read_arr::<MLDSA65_PK_BYTES>(&bytes[pk_start..pk_start + MLDSA65_PK_BYTES]),
            signature: read_arr::<MLDSA65_SIG_BYTES>(&bytes[pk_start + MLDSA65_PK_BYTES..pk_start + WITNESS_WIRE_BYTES]),
        });
    }
    Ok((cartridge, witnesses))
}

fn parse_mldsa65_pk_hex_bytes(raw: &str, flag: &str) -> Result<[u8; MLDSA65_PK_BYTES], Box<dyn std::error::Error>> {
    let trimmed = raw.trim().strip_prefix("0x").unwrap_or(raw.trim());
    if trimmed.len() != MLDSA65_PK_BYTES * 2 { return Err(format!("{flag} must be {} hex chars", MLDSA65_PK_BYTES * 2).into()); }
    let decoded = hex::decode(trimmed).map_err(|e| format!("invalid {flag} hex: {e}"))?;
    Ok(read_arr(&decoded))
}

fn load_trusted_pk(pk_path: Option<&Path>, pk_hex: Option<&str>, label: &str) -> Result<([u8; MLDSA65_PK_BYTES], [u8; 32]), Box<dyn std::error::Error>> {
    let bytes = match (pk_path, pk_hex) {
        (Some(path), None) => {
            let raw = fs::read(path).map_err(|e| format!("failed to read trusted {label} pk '{}': {e}", path.display()))?;
            if raw.len() == MLDSA65_PK_BYTES { read_arr(&raw) }
            else if let Ok(text) = std::str::from_utf8(&raw) { parse_mldsa65_pk_hex_bytes(text, &format!("--trusted-{label}-pk file"))? }
            else { return Err(format!("trusted {label} pk must be {MLDSA65_PK_BYTES} bytes or {} hex chars", MLDSA65_PK_BYTES * 2).into()); }
        }
        (None, Some(hex_str)) => parse_mldsa65_pk_hex_bytes(hex_str, &format!("--trusted-{label}-pk-hex"))?,
        _ => return Err(format!("specify exactly one of --trusted-{label}-pk or --trusted-{label}-pk-hex").into()),
    };
    let digest = *blake3::hash(&bytes).as_bytes();
    Ok((bytes, digest))
}

fn decode_vk(pk_bytes: &[u8; MLDSA65_PK_BYTES]) -> Result<ml_dsa::VerifyingKey<MlDsa65>, Box<dyn std::error::Error>> {
    let enc = ml_dsa::EncodedVerifyingKey::<MlDsa65>::try_from(pk_bytes.as_slice())
        .map_err(|_| "invalid ML-DSA-65 verifying key length")?;
    Ok(ml_dsa::VerifyingKey::<MlDsa65>::decode(&enc))
}

/// Verifies an offline RFC 8949 §4.2 CBOR-LD `AuditorAssurancePackage` and optional Tier-B `.hmc` bundle.
pub fn handle_verify_assurance(
    bundle_path: &Path, trusted_steward_pk: Option<&Path>, trusted_steward_pk_hex: Option<&str>,
    trusted_fiduciary_pk: Option<&Path>, trusted_fiduciary_pk_hex: Option<&str>, hmc_bundle_path: Option<&Path>,
) -> Result<(), Box<dyn std::error::Error>> {
    let (steward_pk_bytes, steward_pin) = load_trusted_pk(trusted_steward_pk, trusted_steward_pk_hex, "steward")?;
    let (_, fiduciary_pin) = load_trusted_pk(trusted_fiduciary_pk, trusted_fiduciary_pk_hex, "fiduciary")?;
    let bytes = fs::read(bundle_path).map_err(|e| format!("failed to read assurance bundle '{}': {e}", bundle_path.display()))?;
    let summary = verify_assurance_bundle_offline_pinned(&bytes, &[steward_pin], &[fiduciary_pin])
        .map_err(|e| format!("assurance verification failed: {e:?}"))?;
    if let Some(hmc_path) = hmc_bundle_path {
        let hmc_bytes = fs::read(hmc_path).map_err(|e| format!("failed to read --hmc-bundle '{}': {e}", hmc_path.display()))?;
        let steward_vk = decode_vk(&steward_pk_bytes)?;
        let verified = hmc_kit::verify_tier_b_hmc(&hmc_bytes, &steward_vk)
            .map_err(|e| format!("Tier-B HMC verification failed: {e:?}"))?;
        if verified.header.merkle_root != summary.hmc_assurance_bundle_root {
            return Err("HMC bundle Merkle root does not match signed hmc_assurance_bundle_root".into());
        }
    }
    println!("ASSA 5000 / ISSA 5000 Assurance Bundle Verified (ML-DSA-65, pinned keys)");
    println!("  Bundle: {} | Lot: {} | HMC Checked: {}", bundle_path.display(), hex::encode(summary.esg_contribution_lot_id), hmc_bundle_path.is_some());
    Ok(())
}

/// Compiles a Turtle fiscal instrument bound to `--fiscal-seal` and signs with `1..=4` env/file seeds.
pub fn handle_compile_instrument(
    input_ttl: &Path, output_q42: &Path, fiscal_seal_path: &Path, effective_from: u64, effective_to: u64,
    seed_hex_envs: &[String], seed_files: &[PathBuf],
) -> Result<(), Box<dyn std::error::Error>> {
    let turtle = fs::read_to_string(input_ttl).map_err(|e| format!("failed to read '{}': {e}", input_ttl.display()))?;
    let fiscal_crest_digest = load_and_verify_fiscal_seal_digest(fiscal_seal_path)?;
    let seeds = load_seeds(seed_hex_envs, seed_files)?;
    let mut cartridge = compile_instrument_turtle_with_interval(&turtle, effective_from, effective_to, fiscal_crest_digest)
        .map_err(|e| format!("instrument compilation failed: {e:?}"))?;
    let (mut witnesses, mut pk_digests) = (Vec::with_capacity(seeds.len()), Vec::with_capacity(seeds.len()));
    for seed in seeds {
        let sk = ExpandedSigningKey::<MlDsa65>::from_seed(&seed.into());
        let w = sign_cartridge_mldsa_witness(&cartridge, &sk).map_err(|e| format!("ML-DSA-65 sign failed: {e:?}"))?;
        pk_digests.push(attach_mldsa_witness(&mut cartridge, &w, effective_from).map_err(|e| format!("attach failed: {e:?}"))?);
        witnesses.push(w);
    }
    let status = verify_instrument_cartridge_mldsa(&cartridge, effective_from, &pk_digests, &witnesses, witnesses.len())
        .map_err(|e| format!("post-compile ML-DSA-65 self-verify failed: {e:?}"))?;
    let encoded = encode_signed_instrument_bytes(&cartridge, &witnesses)?;
    if let Some(parent) = output_q42.parent().filter(|p| !p.as_os_str().is_empty()) { fs::create_dir_all(parent)?; }
    fs::write(output_q42, &encoded).map_err(|e| format!("failed to write '{}': {e}", output_q42.display()))?;
    println!("Compiled {:?} -> {} ({} bytes, {} witnesses, CARF={}, DCRR={})", INSTRUMENT_MAGIC, output_q42.display(), encoded.len(), witnesses.len(), status.carf_active, status.dcrr_active);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hmc_kit::{write_tier_b_hmc, HmcStreamInput, STREAM_ID_TOKEN_SEMANTICS_Q42};
    use qualia_esg::assurance::{build_and_sign_assurance_package, encode_assurance_bundle_bytes, ASSURANCE_BUNDLE_MAX_BYTES};
    use qualia_esg::{
        compute_cohort_commitment, compute_retirement_signing_digest, issue_dual_facet_esg_lot,
        q_hash, retire_esg_lot, sign_esg_quorum_ticket, DualFacetIssuanceRequest, EnergySourceClass,
        EsgRetirementRequest, LeU128, NonNettingAttestation, RetiredLotRegistry,
        RetirementFinalityProof, ASSA_5000_ALIGNMENT, CTX_ESG_RETIREMENT_BUYER, ISSA_5000_ALIGNMENT,
        REPORTING_PERIOD_FY2026_27, SDG_07_CLEAN_ENERGY, SDG_13_CLIMATE_ACTION,
    };
    use qualia_snow::{SNOW_ALPHA, SNOW_K};

    const SAMPLE_TTL: &str = "qinst:AuUs2027 a qinst:DoubleTaxAgreementInstrument ;\n    qinst:authoritativeLegislationUri <https://www.legislation.gov.au/F2027L00701> ;\n    qtax:sourceState 36 ;\n    qtax:residenceState 840 ;\n    qtax:royaltyCapBasisPoints 500 ;\n    qtax:indirectTaxB2cBasisPoints 1000 ;\n    qinst:treatyInForce true ;\n    qtax:carfPosture qtax:ReportableSettlementExchangeEvent .\n";

    fn write_test_10d_seal(path: &Path) {
        let payload = [0xABu8; 64];
        let mut buf = vec![0u8; 128];
        buf[0..4].copy_from_slice(&MAGIC_10D_V2); buf[4..6].copy_from_slice(&2u16.to_le_bytes());
        buf[8..10].copy_from_slice(&0x0306u16.to_le_bytes()); buf[16..20].copy_from_slice(&(128u32).to_le_bytes());
        buf[32..64].copy_from_slice(blake3::hash(&payload).as_bytes()); buf[64..128].copy_from_slice(&payload);
        fs::write(path, buf).unwrap();
    }

    #[test]
    fn compile_multi_witness_with_real_fiscal_seal_and_seed_files() {
        let dir = tempfile::tempdir().unwrap();
        let (ttl, seal, out, s1, s2) = (dir.path().join("i.ttl"), dir.path().join("c.10d"), dir.path().join("i.q42"), dir.path().join("1.seed"), dir.path().join("2.seed"));
        fs::write(&ttl, SAMPLE_TTL).unwrap(); write_test_10d_seal(&seal);
        fs::write(&s1, [0x11u8; 32]).unwrap(); fs::write(&s2, "22".repeat(32)).unwrap();
        let from = 1_814_400_000u64;
        handle_compile_instrument(&ttl, &out, &seal, from, from + 86_400, &[], &[s1, s2]).unwrap();
        let raw = fs::read(&out).unwrap();
        assert_eq!(raw.len(), CARTRIDGE_BYTES + 2 * WITNESS_WIRE_BYTES);
        let (cart, ws) = decode_signed_instrument_bytes(&raw).unwrap();
        assert_eq!((cart.magic, ws.len()), (INSTRUMENT_MAGIC, 2));
        assert_eq!(cart.fiscal_crest_digest, *blake3::hash(&fs::read(&seal).unwrap()).as_bytes());
        assert_ne!(cart.fiscal_crest_digest, *blake3::hash(SAMPLE_TTL.as_bytes()).as_bytes());
        let pins: Vec<[u8; 32]> = ws.iter().map(|w| *blake3::hash(&w.fiduciary_public_key).as_bytes()).collect();
        let status = verify_instrument_cartridge_mldsa(&cart, from + 60, &pins, &ws, 2).unwrap();
        assert!(status.carf_active && status.dcrr_active);
        assert!(handle_compile_instrument(&ttl, &out, &seal, from, from + 86_400, &[], &[]).is_err());
    }

    #[test]
    fn verify_assurance_checks_hmc_chunk_hashes_against_signed_root() {
        let dir = tempfile::tempdir().unwrap();
        let (hmc_path, bundle_path) = (dir.path().join("ev.hmc"), dir.path().join("a.cbor"));
        let stew_sk = ExpandedSigningKey::<MlDsa65>::from_seed(&[0xA1u8; 32].into());
        let fid_sk = ExpandedSigningKey::<MlDsa65>::from_seed(&[0xB2u8; 32].into());
        let buyer_sk = ExpandedSigningKey::<MlDsa65>::from_seed(&[0xC3u8; 32].into());
        let buyer_pk: [u8; MLDSA65_PK_BYTES] = read_arr(buyer_sk.verifying_key().encode().as_slice());
        let buyer_id = *blake3::hash(&buyer_pk).as_bytes();
        let mut hmc_buf = vec![0u8; 16_384];
        let streams = [HmcStreamInput { stream_id: STREAM_ID_TOKEN_SEMANTICS_Q42, codec: 0, flags: 0, stride_bytes: 48, payload: &[0x42; 96] }];
        let hmc_len = write_tier_b_hmc(&streams, 77, 0, &stew_sk, &stew_sk.verifying_key(), &mut hmc_buf).unwrap();
        fs::write(&hmc_path, &hmc_buf[..hmc_len]).unwrap();
        let hmc_root = hmc_kit::verify_tier_b_hmc(&hmc_buf[..hmc_len], &stew_sk.verifying_key()).unwrap().header.merkle_root;

        let mut members = [[0u8; 32]; 28];
        for (i, slot) in members.iter_mut().enumerate() { slot[0] = (i as u8) + 1; slot[31] = 0x5A; }
        let cohort_commit = compute_cohort_commitment(&members).unwrap();
        let mut lot = issue_dual_facet_esg_lot(&DualFacetIssuanceRequest {
            worker_mutual_credit_id: [0x11u8; 32], credit_domain_iri_id: q_hash("https://ns.webcivics.net/vital-work#RegionalResilienceDuty"),
            spendable_micro_units: LeU128::from_u64(5_624_000), cohort_geohash_coarse: 0x0620_2612, cohort_contributor_count: 28,
            cohort_membership_commitment: cohort_commit, cohort_member_digests: &members, hmc_assurance_bundle_root: hmc_root,
            sdg_and_aasb_taxonomy_mask: (SDG_07_CLEAN_ENERGY | SDG_13_CLIMATE_ACTION | ASSA_5000_ALIGNMENT | ISSA_5000_ALIGNMENT) as u64,
            reporting_period_code: REPORTING_PERIOD_FY2026_27, energy_source_class: EnergySourceClass::CurtailedOrOffGridSolar,
            now_epoch: 1_798_700_000, humanitarian_override: None, trusted_fiduciary_pk_digests: &[], forward_committed: false,
        }).unwrap();
        let ret_req = EsgRetirementRequest {
            buyer_entity_commitment: buyer_id, reporting_period_code: REPORTING_PERIOD_FY2026_27,
            pouw_checkpoint_hash: [0x44u8; 32], retired_at_epoch: 1_798_761_600, non_netting: NonNettingAttestation::canonical_clean_hands(),
            cohort_membership_commitment: cohort_commit, energy_source_class: EnergySourceClass::CurtailedOrOffGridSolar,
        };
        let buyer_sig: [u8; MLDSA65_SIG_BYTES] = read_arr(buyer_sk.sign_deterministic(&compute_retirement_signing_digest(&lot, &ret_req), CTX_ESG_RETIREMENT_BUYER).unwrap().encode().as_slice());
        let mut q_pins = [[0u8; 32]; SNOW_K];
        let mut tickets = Vec::with_capacity(SNOW_ALPHA);
        for i in 0..SNOW_K {
            let qsk = ExpandedSigningKey::<MlDsa65>::from_seed(&[0x50u8.wrapping_add(i as u8); 32].into());
            q_pins[i] = *blake3::hash(qsk.verifying_key().encode().as_slice()).as_bytes();
            if i < SNOW_ALPHA {
                let mut tid = [0u8; 32]; tid[0] = (i as u8) + 1;
                tickets.push(sign_esg_quorum_ticket(ret_req.pouw_checkpoint_hash, tid, ret_req.retired_at_epoch, ret_req.retired_at_epoch + 100, 0x0620, &qsk).unwrap());
            }
        }
        let mut reg_slots = [[0u8; 32]; 4];
        let mut reg = RetiredLotRegistry::new(&mut reg_slots);
        let finality = RetirementFinalityProof { buyer_vk_bytes: buyer_pk, buyer_signature: buyer_sig, finality_epoch: ret_req.retired_at_epoch, quorum_tickets: &tickets, trusted_quorum_pks: &q_pins };
        let cert = retire_esg_lot(&mut lot, &ret_req, &finality, &mut reg).unwrap();
        let pkg = build_and_sign_assurance_package(&lot, &cert, EnergySourceClass::CurtailedOrOffGridSolar, cohort_commit, &stew_sk, &fid_sk).unwrap();
        let mut buf = vec![0u8; ASSURANCE_BUNDLE_MAX_BYTES];
        let len = encode_assurance_bundle_bytes(&pkg, &mut buf).unwrap();
        fs::write(&bundle_path, &buf[..len]).unwrap();
        let (stew_hex, fid_hex) = (hex::encode(pkg.steward_public_key), hex::encode(pkg.fiduciary_public_key));
        handle_verify_assurance(&bundle_path, None, Some(&stew_hex), None, Some(&fid_hex), Some(&hmc_path)).unwrap();
        let mut bad_hmc = fs::read(&hmc_path).unwrap(); bad_hmc[192] ^= 0x01; fs::write(&hmc_path, bad_hmc).unwrap();
        assert!(handle_verify_assurance(&bundle_path, None, Some(&stew_hex), None, Some(&fid_hex), Some(&hmc_path)).is_err());
    }
}
