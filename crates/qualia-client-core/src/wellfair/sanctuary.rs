//! Sanctuary vault state — setup, lock, decoy session (SAF-01..20; no destructive PIN).

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::journal::JournalEntry;

pub const SANCTUARY_PREFS_FILE: &str = "wellfair/sanctuary_prefs.json";
const ARGON2_HASH_PREFIX: &str = "argon2id$";

/// Journal kinds hidden while Sanctuary is locked (including decoy session).
pub const SANCTUARY_PROTECTED_KINDS: &[&str] = &["therapy_note", "sanctuary_note", "welfare_case"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SanctuaryPrefs {
    pub enabled: bool,
    pub locked: bool,
    pub decoy_session: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub real_pin_hash_hex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decoy_pin_hash_hex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armed_at_unix: Option<u32>,
}

impl Default for SanctuaryPrefs {
    fn default() -> Self {
        Self {
            enabled: false,
            locked: false,
            decoy_session: false,
            real_pin_hash_hex: None,
            decoy_pin_hash_hex: None,
            armed_at_unix: None,
        }
    }
}

impl SanctuaryPrefs {
    /// Returns a copy with PIN hashes scrubbed so host API responses never expose them.
    pub fn sanitized(&self) -> Self {
        Self {
            enabled: self.enabled,
            locked: self.locked,
            decoy_session: self.decoy_session,
            real_pin_hash_hex: None,
            decoy_pin_hash_hex: None,
            armed_at_unix: self.armed_at_unix,
        }
    }
}

/// Hashes a PIN using salted Argon2id (native) or salted SHA-256 (wasm32 fallback).
///
/// Format: `argon2id$<16-byte-salt-hex>$<32-byte-key-hex>` (native) or
/// `salted_sha256$<16-byte-salt-hex>$<32-byte-digest-hex>` (wasm32).
pub fn hash_pin(pin: &str) -> String {
    let salt = uuid::Uuid::new_v4().into_bytes();
    hash_pin_with_salt(pin, &salt)
}

fn hash_pin_with_salt(pin: &str, salt: &[u8; 16]) -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use qualia_core_db::crypto::sanctuary_crypto::{
            derive_sanctuary_key_material_argon2, ARGON2_M_COST_KIB, ARGON2_P_COST, ARGON2_T_COST,
        };
        if let Ok(mat) = derive_sanctuary_key_material_argon2(
            pin.as_bytes(),
            salt,
            ARGON2_M_COST_KIB,
            ARGON2_T_COST,
            ARGON2_P_COST,
        ) {
            return format!(
                "{ARGON2_HASH_PREFIX}{}${}",
                hex::encode(salt),
                hex::encode(mat.cipher_key)
            );
        }
    }
    let mut h = Sha256::new();
    h.update(salt);
    h.update(pin.as_bytes());
    format!("salted_sha256${}${}", hex::encode(salt), hex::encode(h.finalize()))
}

/// Verifies a PIN against a stored hash (supports salted Argon2id, salted SHA-256,
/// and legacy unsalted SHA-256 hex for transparent upgrade on unlock).
pub fn verify_pin(pin: &str, stored: &str) -> bool {
    if let Some(rest) = stored.strip_prefix(ARGON2_HASH_PREFIX) {
        let mut parts = rest.split('$');
        let (Some(salt_hex), Some(_expected_hex)) = (parts.next(), parts.next()) else {
            return false;
        };
        let Ok(salt_bytes) = hex::decode(salt_hex) else {
            return false;
        };
        if salt_bytes.len() != 16 {
            return false;
        }
        let mut salt = [0u8; 16];
        salt.copy_from_slice(&salt_bytes);
        return constant_time_eq_str(&hash_pin_with_salt(pin, &salt), stored);
    }
    if let Some(rest) = stored.strip_prefix("salted_sha256$") {
        let mut parts = rest.split('$');
        let (Some(salt_hex), Some(expected_hex)) = (parts.next(), parts.next()) else {
            return false;
        };
        let Ok(salt_bytes) = hex::decode(salt_hex) else {
            return false;
        };
        let mut h = Sha256::new();
        h.update(&salt_bytes);
        h.update(pin.as_bytes());
        return constant_time_eq_str(&hex::encode(h.finalize()), expected_hex);
    }
    // Legacy unsalted SHA-256 hex (transparently upgraded on successful unlock).
    let legacy = hex::encode(Sha256::digest(pin.as_bytes()));
    constant_time_eq_str(&legacy, stored)
}

fn constant_time_eq_str(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Loads prefs.
pub fn load_prefs(storage_root: impl AsRef<Path>) -> SanctuaryPrefs {
    let path = storage_root.as_ref().join(SANCTUARY_PREFS_FILE);
    if !path.exists() {
        return SanctuaryPrefs::default();
    }
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Saves prefs.
pub fn save_prefs(storage_root: impl AsRef<Path>, prefs: &SanctuaryPrefs) -> std::io::Result<()> {
    let path = storage_root.as_ref().join(SANCTUARY_PREFS_FILE);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json =
        serde_json::to_string_pretty(prefs).map_err(|e| std::io::Error::other(e.to_string()))?;
    fs::write(&path, json)
}

/// Sets up sanctuary.
pub fn setup_sanctuary(
    storage_root: impl AsRef<Path>,
    real_pin: &str,
    decoy_pin: &str,
    now_unix: u32,
) -> Result<SanctuaryPrefs, String> {
    if real_pin.len() < 4 || decoy_pin.len() < 4 {
        return Err("PIN must be at least 4 characters".into());
    }
    if real_pin == decoy_pin {
        return Err("Decoy PIN must differ from the real unlock PIN".into());
    }
    let prefs = SanctuaryPrefs {
        enabled: true,
        locked: false,
        decoy_session: false,
        real_pin_hash_hex: Some(hash_pin(real_pin)),
        decoy_pin_hash_hex: Some(hash_pin(decoy_pin)),
        armed_at_unix: Some(now_unix),
    };
    save_prefs(storage_root, &prefs).map_err(|e| e.to_string())?;
    Ok(prefs)
}

/// Locks sanctuary.
pub fn lock_sanctuary(storage_root: impl AsRef<Path>) -> Result<SanctuaryPrefs, String> {
    let mut prefs = load_prefs(&storage_root);
    if !prefs.enabled {
        return Err("Sanctuary is not set up".into());
    }
    prefs.locked = true;
    prefs.decoy_session = false;
    save_prefs(&storage_root, &prefs).map_err(|e| e.to_string())?;
    Ok(prefs)
}

/// Unlocks sanctuary.
pub fn unlock_sanctuary(
    storage_root: impl AsRef<Path>,
    pin: &str,
) -> Result<SanctuaryPrefs, String> {
    let mut prefs = load_prefs(&storage_root);
    if !prefs.enabled {
        return Err("Sanctuary is not set up".into());
    }
    let real = prefs.real_pin_hash_hex.as_deref();
    let decoy = prefs.decoy_pin_hash_hex.as_deref();
    if let Some(stored) = real {
        if verify_pin(pin, stored) {
            prefs.locked = false;
            prefs.decoy_session = false;
            // Transparently upgrade legacy unsalted SHA-256 hash to salted Argon2id.
            if !stored.starts_with(ARGON2_HASH_PREFIX) {
                prefs.real_pin_hash_hex = Some(hash_pin(pin));
            }
            save_prefs(&storage_root, &prefs).map_err(|e| e.to_string())?;
            return Ok(prefs);
        }
    }
    if let Some(stored) = decoy {
        if verify_pin(pin, stored) {
            prefs.locked = true;
            prefs.decoy_session = true;
            if !stored.starts_with(ARGON2_HASH_PREFIX) {
                prefs.decoy_pin_hash_hex = Some(hash_pin(pin));
            }
            save_prefs(&storage_root, &prefs).map_err(|e| e.to_string())?;
            return Ok(prefs);
        }
    }
    Err("Incorrect PIN".into())
}

/// `true` when sanctuary-protected-kind.
pub fn is_sanctuary_protected_kind(kind: &str) -> bool {
    SANCTUARY_PROTECTED_KINDS.contains(&kind)
}

/// Applies sanctuary-projection.
pub fn apply_sanctuary_projection(
    prefs: &SanctuaryPrefs,
    entries: Vec<JournalEntry>,
) -> Vec<JournalEntry> {
    if !prefs.enabled || !prefs.locked {
        return entries;
    }
    entries
        .into_iter()
        .filter(|e| !is_sanctuary_protected_kind(&e.kind))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wellfair::journal::JournalEntry;

    fn entry(kind: &str) -> JournalEntry {
        JournalEntry {
            id: format!("urn:test:{kind}"),
            kind: kind.into(),
            asserted_time_unix: 0,
            asserted_instant: wellfare_core::record::InstantBridge::default(),
            evidence_type: "SelfReported".into(),
            sensitivity: "Classified".into(),
            blob_hash: None,
            source: "test".into(),
            committed_unix: 0,
            summary: None,
        }
    }

    #[test]
    fn locked_sanctuary_hides_protected_kinds() {
        let prefs = SanctuaryPrefs {
            enabled: true,
            locked: true,
            decoy_session: false,
            ..Default::default()
        };
        let rows = vec![entry("weight"), entry("therapy_note"), entry("life_event")];
        let out = apply_sanctuary_projection(&prefs, rows);
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|e| !is_sanctuary_protected_kind(&e.kind)));
    }

    #[test]
    fn decoy_pin_keeps_locked_with_decoy_flag() {
        let dir = tempfile::tempdir().unwrap();
        setup_sanctuary(dir.path(), "real-pin-1", "decoy-pin-2", 10).unwrap();
        lock_sanctuary(dir.path()).unwrap();
        let prefs = unlock_sanctuary(dir.path(), "decoy-pin-2").unwrap();
        assert!(prefs.locked);
        assert!(prefs.decoy_session);
    }

    #[test]
    fn real_pin_unlocks() {
        let dir = tempfile::tempdir().unwrap();
        setup_sanctuary(dir.path(), "real-pin-1", "decoy-pin-2", 10).unwrap();
        lock_sanctuary(dir.path()).unwrap();
        let prefs = unlock_sanctuary(dir.path(), "real-pin-1").unwrap();
        assert!(!prefs.locked);
        assert!(!prefs.decoy_session);
    }
}
