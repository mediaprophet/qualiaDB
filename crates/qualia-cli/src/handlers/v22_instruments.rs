// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! CLI handlers for `verify-assurance` (`ASSA 5000` / `ISSA 5000` offline `ML-DSA-65` bundles)
//! and `compile-instrument` (4 KiB-aligned `SemanticInstrumentCartridge` compiler + signer).

use std::fs;
use std::path::Path;

use ml_dsa::{ExpandedSigningKey, MlDsa65};
use qualia_esg::assurance::verify_assurance_bundle_pinned;
use qualia_tax::instrument_compiler::{
    compile_and_sign_instrument_turtle, verify_instrument_cartridge_mldsa, FiduciaryMlDsaWitness,
    FiduciaryWitnessSlot, SemanticInstrumentCartridge, CARTRIDGE_CBOR_CAPACITY, INSTRUMENT_MAGIC,
    MAX_WITNESS_SLOTS,
};

const CARTRIDGE_BYTES: usize = 4_096;
const MLDSA65_PK_BYTES: usize = 1_952;
const MLDSA65_SIG_BYTES: usize = 3_309;
const SIGNED_INSTRUMENT_BYTES: usize = CARTRIDGE_BYTES + MLDSA65_PK_BYTES + MLDSA65_SIG_BYTES;

fn parse_seed_or_entropy(seed_hex: Option<&str>) -> Result<[u8; 32], Box<dyn std::error::Error>> {
    let mut seed = [0u8; 32];
    if let Some(raw) = seed_hex {
        let trimmed = raw.trim().strip_prefix("0x").unwrap_or(raw.trim());
        let decoded = hex::decode(trimmed)
            .map_err(|e| format!("invalid --seed-hex value: {e}"))?;
        if decoded.len() != 32 {
            return Err(format!("--seed-hex must decode to 32 bytes (got {})", decoded.len()).into());
        }
        seed.copy_from_slice(&decoded);
    } else {
        getrandom::fill(&mut seed).map_err(|e| format!("OS entropy failure: {e}"))?;
    }
    Ok(seed)
}

/// Encodes a 4 KiB `SemanticInstrumentCartridge` plus detached `FiduciaryMlDsaWitness` without `unsafe`.
pub fn encode_signed_instrument_bytes(
    cartridge: &SemanticInstrumentCartridge,
    witness: &FiduciaryMlDsaWitness,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(SIGNED_INSTRUMENT_BYTES);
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
    out.extend_from_slice(&witness.fiduciary_public_key);
    out.extend_from_slice(&witness.signature);
    out
}

fn read_arr<const N: usize>(slice: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    out.copy_from_slice(slice);
    out
}

/// Decodes a signed `.q42` instrument cartridge and detached `ML-DSA-65` witness from bytes.
pub fn decode_signed_instrument_bytes(
    bytes: &[u8],
) -> Result<(SemanticInstrumentCartridge, FiduciaryMlDsaWitness), Box<dyn std::error::Error>> {
    if bytes.len() != SIGNED_INSTRUMENT_BYTES {
        return Err(format!(
            "invalid signed instrument length: expected {SIGNED_INSTRUMENT_BYTES} bytes, got {}",
            bytes.len()
        )
        .into());
    }
    let mut witnesses = [FiduciaryWitnessSlot::EMPTY; MAX_WITNESS_SLOTS];
    for (i, slot) in witnesses.iter_mut().enumerate() {
        let base = 144 + i * 112;
        *slot = FiduciaryWitnessSlot {
            fiduciary_pk_digest: read_arr(&bytes[base..base + 32]),
            signature_digest: read_arr(&bytes[base + 32..base + 64]),
            attestation_digest: read_arr(&bytes[base + 64..base + 96]),
            attested_epoch: u64::from_le_bytes(read_arr(&bytes[base + 96..base + 104])),
            witness_flags: u32::from_le_bytes(read_arr(&bytes[base + 104..base + 108])),
            _reserved_pad: u32::from_le_bytes(read_arr(&bytes[base + 108..base + 112])),
        };
    }
    let cartridge = SemanticInstrumentCartridge {
        magic: read_arr(&bytes[0..8]),
        version: u16::from_le_bytes(read_arr(&bytes[8..10])),
        source_iso3166: u16::from_le_bytes(read_arr(&bytes[10..12])),
        residence_iso3166: u16::from_le_bytes(read_arr(&bytes[12..14])),
        royalty_cap_bps_u16: u16::from_le_bytes(read_arr(&bytes[14..16])),
        gst_b2c_bps_u16: u16::from_le_bytes(read_arr(&bytes[16..18])),
        carf_posture: bytes[18],
        witness_count: bytes[19],
        flags: u32::from_le_bytes(read_arr(&bytes[20..24])),
        effective_from_epoch: u64::from_le_bytes(read_arr(&bytes[24..32])),
        effective_until_epoch: u64::from_le_bytes(read_arr(&bytes[32..40])),
        legislative_uri_digest: read_arr(&bytes[40..72]),
        fiscal_crest_digest: read_arr(&bytes[72..104]),
        payload_merkle_root: read_arr(&bytes[104..136]),
        cbor_ld_len: u32::from_le_bytes(read_arr(&bytes[136..140])),
        _reserved_hdr: u32::from_le_bytes(read_arr(&bytes[140..144])),
        witnesses,
        cbor_ld_payload: read_arr::<CARTRIDGE_CBOR_CAPACITY>(&bytes[592..CARTRIDGE_BYTES]),
    };
    let pk_start = CARTRIDGE_BYTES;
    let sig_start = pk_start + MLDSA65_PK_BYTES;
    let witness = FiduciaryMlDsaWitness {
        fiduciary_public_key: read_arr::<MLDSA65_PK_BYTES>(&bytes[pk_start..sig_start]),
        signature: read_arr::<MLDSA65_SIG_BYTES>(&bytes[sig_start..SIGNED_INSTRUMENT_BYTES]),
    };
    Ok((cartridge, witness))
}

fn parse_mldsa65_pk_hex(raw: &str, flag: &str) -> Result<[u8; 32], Box<dyn std::error::Error>> {
    let trimmed = raw.trim().strip_prefix("0x").unwrap_or(raw.trim());
    if trimmed.len() != MLDSA65_PK_BYTES * 2 {
        return Err(format!(
            "{flag} must be {} hex chars (got {})",
            MLDSA65_PK_BYTES * 2,
            trimmed.len()
        )
        .into());
    }
    let decoded = hex::decode(trimmed).map_err(|e| format!("invalid {flag} hex: {e}"))?;
    Ok(*blake3::hash(&decoded).as_bytes())
}

fn load_trusted_pk_digest(
    pk_path: Option<&Path>,
    pk_hex: Option<&str>,
    label: &str,
) -> Result<[u8; 32], Box<dyn std::error::Error>> {
    match (pk_path, pk_hex) {
        (Some(path), None) => {
            let raw = fs::read(path)
                .map_err(|e| format!("failed to read trusted {label} pk '{}': {e}", path.display()))?;
            if raw.len() == MLDSA65_PK_BYTES {
                Ok(*blake3::hash(&raw).as_bytes())
            } else if let Ok(text) = std::str::from_utf8(&raw) {
                parse_mldsa65_pk_hex(text, &format!("--trusted-{label}-pk file"))
            } else {
                Err(format!(
                    "trusted {label} pk file '{}' must be {MLDSA65_PK_BYTES} raw bytes or {} hex chars (got {} bytes)",
                    path.display(),
                    MLDSA65_PK_BYTES * 2,
                    raw.len()
                )
                .into())
            }
        }
        (None, Some(hex_str)) => parse_mldsa65_pk_hex(hex_str, &format!("--trusted-{label}-pk-hex")),
        _ => Err(format!(
            "specify exactly one of --trusted-{label}-pk or --trusted-{label}-pk-hex"
        )
        .into()),
    }
}

/// Verifies an offline RFC 8949 §4.2 CBOR-LD `AuditorAssurancePackage` using real `ML-DSA-65`
/// pinned against explicit caller-supplied steward and fiduciary verifying keys.
pub fn handle_verify_assurance(
    bundle_path: &Path,
    trusted_steward_pk: Option<&Path>,
    trusted_steward_pk_hex: Option<&str>,
    trusted_fiduciary_pk: Option<&Path>,
    trusted_fiduciary_pk_hex: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let steward_pin = load_trusted_pk_digest(trusted_steward_pk, trusted_steward_pk_hex, "steward")?;
    let fiduciary_pin =
        load_trusted_pk_digest(trusted_fiduciary_pk, trusted_fiduciary_pk_hex, "fiduciary")?;
    let bytes = fs::read(bundle_path)
        .map_err(|e| format!("failed to read assurance bundle '{}': {e}", bundle_path.display()))?;
    let summary = verify_assurance_bundle_pinned(&bytes, &[steward_pin], &[fiduciary_pin])
        .map_err(|e| format!("assurance verification failed: {e:?}"))?;

    println!("ASSA 5000 / ISSA 5000 Assurance Bundle Verified (ML-DSA-65, pinned keys)");
    println!("  Bundle Path:        {}", bundle_path.display());
    println!("  Lot ID:             {}", hex::encode(summary.esg_contribution_lot_id));
    println!("  HMC Root:           {}", hex::encode(summary.hmc_assurance_bundle_root));
    println!("  Package Digest:     {}", hex::encode(summary.package_digest));
    println!("  Steward PK Digest:  {}", hex::encode(summary.steward_pk_digest));
    println!("  Fiduciary PK Digest:{}", hex::encode(summary.fiduciary_pk_digest));
    println!("  Cohort k-Anonymity: {}", summary.cohort_contributor_count);
    println!("  Reporting Period:   {}", summary.reporting_period_code);
    println!("  Forbids Netting:    {}", summary.forbids_internal_netting);
    Ok(())
}

/// Compiles a Turtle fiscal instrument into a 4 KiB-aligned `SemanticInstrumentCartridge`,
/// signs it with `ML-DSA-65`, self-verifies the witness, and writes the `.q42` output.
pub fn handle_compile_instrument(
    input_ttl: &Path,
    output_q42: &Path,
    effective_from: u64,
    effective_to: u64,
    seed_hex: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let turtle = fs::read_to_string(input_ttl)
        .map_err(|e| format!("failed to read Turtle instrument '{}': {e}", input_ttl.display()))?;
    let seed = parse_seed_or_entropy(seed_hex)?;
    let sk = ExpandedSigningKey::<MlDsa65>::from_seed(&seed.into());
    let fiscal_crest_digest = *blake3::hash(turtle.as_bytes()).as_bytes();

    let (cartridge, witness) = compile_and_sign_instrument_turtle(
        &turtle,
        effective_from,
        effective_to,
        fiscal_crest_digest,
        &sk,
        effective_from,
    )
    .map_err(|e| format!("instrument compilation/signing failed: {e:?}"))?;

    let pk_digest = *blake3::hash(&witness.fiduciary_public_key).as_bytes();
    verify_instrument_cartridge_mldsa(&cartridge, effective_from, &[pk_digest], &[witness.clone()], 1)
        .map_err(|e| format!("post-compile ML-DSA-65 self-verification failed: {e:?}"))?;

    let encoded = encode_signed_instrument_bytes(&cartridge, &witness);
    if let Some(parent) = output_q42.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::write(output_q42, &encoded)
        .map_err(|e| format!("failed to write signed cartridge '{}': {e}", output_q42.display()))?;

    println!("Compiled & Signed SemanticInstrumentCartridge ({:?})", INSTRUMENT_MAGIC);
    println!("  Input Turtle:       {}", input_ttl.display());
    println!("  Output Q42:         {} ({} bytes)", output_q42.display(), encoded.len());
    println!("  Jurisdiction Pair:  {} -> {}", cartridge.source_iso3166, cartridge.residence_iso3166);
    println!("  Effective Epoch:    {}..={}", effective_from, effective_to);
    println!("  Fiduciary PK Digest:{}", hex::encode(pk_digest));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_esg::assurance::{
        build_and_sign_assurance_package, encode_assurance_bundle_bytes, ASSURANCE_BUNDLE_MAX_BYTES,
    };
    use qualia_esg::{
        issue_dual_facet_esg_lot, q_hash, retire_esg_lot, DualFacetIssuanceRequest,
        EnergySourceClass, EsgRetirementRequest, LeU128, NonNettingAttestation,
        ASSA_5000_ALIGNMENT, ISSA_5000_ALIGNMENT, REPORTING_PERIOD_FY2026_27, SDG_07_CLEAN_ENERGY,
        SDG_13_CLIMATE_ACTION,
    };
    use qualia_tax::instrument_compiler::{INSTRUMENT_FLAG_CARF_ACTIVE, INSTRUMENT_FLAG_DCRR_ACTIVE};

    const SAMPLE_TTL: &str = "\
qinst:authoritativeLegislationUri <https://www.legislation.gov.au/F2027L00701> ;
qtax:sourceState 36 ;
qtax:residenceState 840 ;
qtax:royaltyCapBasisPoints 500 ;
qtax:indirectTaxB2cBasisPoints 1000 ;
qinst:treatyInForce true ;
qtax:carfPosture qtax:ReportableSettlementExchangeEvent .
";

    #[test]
    fn compile_instrument_handler_roundtrip_and_tamper_rejection() {
        let dir = tempfile::tempdir().unwrap();
        let ttl_path = dir.path().join("instrument.ttl");
        let q42_path = dir.path().join("instrument.q42");
        fs::write(&ttl_path, SAMPLE_TTL).unwrap();

        let seed_hex = "11".repeat(32);
        let from = 1_814_400_000u64;
        let to = from + 31_536_000;
        handle_compile_instrument(&ttl_path, &q42_path, from, to, Some(&seed_hex)).unwrap();

        let raw = fs::read(&q42_path).unwrap();
        assert_eq!(raw.len(), SIGNED_INSTRUMENT_BYTES);
        assert_eq!(&raw[0..8], &INSTRUMENT_MAGIC);
        let (cartridge, witness) = decode_signed_instrument_bytes(&raw).unwrap();
        let pk_digest = *blake3::hash(&witness.fiduciary_public_key).as_bytes();
        assert_ne!(cartridge.flags & (INSTRUMENT_FLAG_CARF_ACTIVE | INSTRUMENT_FLAG_DCRR_ACTIVE), 0);
        verify_instrument_cartridge_mldsa(&cartridge, from + 60, &[pk_digest], &[witness], 1).unwrap();

        let mut tampered_cbor = raw.clone();
        tampered_cbor[600] ^= 0x01;
        let (bad_cart, bad_wit) = decode_signed_instrument_bytes(&tampered_cbor).unwrap();
        assert!(verify_instrument_cartridge_mldsa(&bad_cart, from + 60, &[pk_digest], &[bad_wit], 1).is_err());

        let mut tampered_sig = raw;
        tampered_sig[CARTRIDGE_BYTES + MLDSA65_PK_BYTES + 4] ^= 0x01;
        let (ok_cart, forged_wit) = decode_signed_instrument_bytes(&tampered_sig).unwrap();
        assert!(verify_instrument_cartridge_mldsa(&ok_cart, from + 60, &[pk_digest], &[forged_wit], 1).is_err());

        assert!(handle_compile_instrument(&ttl_path, &q42_path, from, to, Some("abcd")).is_err());
    }

    #[test]
    fn verify_assurance_handler_roundtrip_and_tamper_rejection() {
        let dir = tempfile::tempdir().unwrap();
        let bundle_path = dir.path().join("assurance.cbor");
        let tampered_path = dir.path().join("tampered.cbor");

        let stew_sk = ExpandedSigningKey::<MlDsa65>::from_seed(&[0xA1u8; 32].into());
        let fid_sk = ExpandedSigningKey::<MlDsa65>::from_seed(&[0xB2u8; 32].into());
        let mut lot = issue_dual_facet_esg_lot(&DualFacetIssuanceRequest {
            worker_mutual_credit_id: [0x11u8; 32],
            credit_domain_iri_id: q_hash("https://ns.webcivics.net/vital-work#RegionalResilienceDuty"),
            spendable_micro_units: LeU128::from_u64(5_624_000),
            cohort_geohash_coarse: 0x0620_2612,
            cohort_contributor_count: 28,
            hmc_assurance_bundle_root: [0x22u8; 32],
            sdg_and_aasb_taxonomy_mask: (SDG_07_CLEAN_ENERGY | SDG_13_CLIMATE_ACTION | ASSA_5000_ALIGNMENT | ISSA_5000_ALIGNMENT) as u64,
            reporting_period_code: REPORTING_PERIOD_FY2026_27,
            energy_source_class: EnergySourceClass::CurtailedOrOffGridSolar,
            humanitarian_or_research_override: false,
            forward_committed: false,
        })
        .unwrap();
        let cert = retire_esg_lot(
            &mut lot,
            &EsgRetirementRequest {
                buyer_entity_commitment: [0x33u8; 32],
                reporting_period_code: REPORTING_PERIOD_FY2026_27,
                pouw_checkpoint_hash: [0x44u8; 32],
                retired_at_epoch: 1_798_761_600,
                non_netting: NonNettingAttestation::canonical_clean_hands(),
            },
        )
        .unwrap();

        let pkg = build_and_sign_assurance_package(&lot, &cert, &stew_sk, &fid_sk).unwrap();
        let mut buf = [0u8; ASSURANCE_BUNDLE_MAX_BYTES];
        let len = encode_assurance_bundle_bytes(&pkg, &mut buf).unwrap();
        fs::write(&bundle_path, &buf[..len]).unwrap();

        let stew_pk_path = dir.path().join("steward.pk");
        let fid_pk_path = dir.path().join("fiduciary.pk");
        let stew_hex_path = dir.path().join("steward.hex");
        let bad_len_path = dir.path().join("bad_len.pk");
        let stew_hex = hex::encode(pkg.steward_public_key);
        let fid_hex = hex::encode(pkg.fiduciary_public_key);
        fs::write(&stew_pk_path, pkg.steward_public_key).unwrap();
        fs::write(&fid_pk_path, pkg.fiduciary_public_key).unwrap();
        fs::write(&stew_hex_path, format!("{stew_hex}\n")).unwrap();
        fs::write(&bad_len_path, [0xAAu8; 64]).unwrap();

        handle_verify_assurance(&bundle_path, Some(&stew_pk_path), None, Some(&fid_pk_path), None).unwrap();
        handle_verify_assurance(&bundle_path, Some(&stew_hex_path), None, None, Some(&fid_hex)).unwrap();
        assert!(handle_verify_assurance(&bundle_path, None, Some(&stew_hex), None, Some(&fid_hex)).is_ok());

        // Reject untrusted/swapped keys, missing keys, and malformed key inputs.
        assert!(handle_verify_assurance(&bundle_path, Some(&fid_pk_path), None, Some(&fid_pk_path), None).is_err());
        assert!(handle_verify_assurance(&bundle_path, Some(&stew_pk_path), None, Some(&stew_pk_path), None).is_err());
        assert!(handle_verify_assurance(&bundle_path, None, None, Some(&fid_pk_path), None).is_err());
        assert!(handle_verify_assurance(&bundle_path, Some(&bad_len_path), None, Some(&fid_pk_path), None).is_err());
        assert!(handle_verify_assurance(&bundle_path, None, Some("abcd"), None, Some(&fid_hex)).is_err());

        let mut bad = buf[..len].to_vec();
        bad[len - 1] ^= 0x01;
        fs::write(&tampered_path, &bad).unwrap();
        assert!(handle_verify_assurance(&tampered_path, Some(&stew_pk_path), None, Some(&fid_pk_path), None).is_err());
    }
}
