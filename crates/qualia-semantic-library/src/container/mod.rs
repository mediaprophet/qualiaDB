//! The `.hmc` **hypermedia container**: a canonical 4 KB page-aligned `QBDL` v1
//! transparent bundle that packages an original source document together with all
//! of its derived assets (canonical HTML, CML/RDF, plain text, structural chunks,
//! embeddings, extraction metadata) behind one self-describing [`HmcManifest`].
//!
//! Legacy ZIP (`PK\x03\x04`) `.hmc` archives are supported **read-only** for
//! migration import under strict bounded-read limits (no untrusted ZIP-bomb
//! allocations); [`HmcWriter`] exclusively emits canonical `QBDL` v1
//! (`BUNDLE_FLAG_PAGE_ALIGN_4096`) containers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

mod manifest;
pub use manifest::*;

use std::io::{Cursor, Read};
use std::path::Path;

use qualia_core_db::bundle::{
    verify_arrived_range, BundleEntry, BundleReader, BundleWriter, HmcRangeRequest,
    StreamPriorityTier, BUNDLE_MAGIC,
};
use thiserror::Error;

/// Conventional file extension for a hypermedia container.
pub const HMC_EXTENSION: &str = "hmc";
const MANIFEST_NAME: &str = "manifest.json";
const LEGACY_ZIP_MAGIC: [u8; 4] = *b"PK\x03\x04";
/// Bounded ceiling for reading `manifest.json` from a legacy ZIP container (`16 MiB`).
pub const MAX_LEGACY_MANIFEST_BYTES: u64 = 16 * 1024 * 1024;
/// Bounded ceiling for reading any member from a legacy ZIP container (`128 MiB`).
pub const MAX_LEGACY_MEMBER_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum HmcError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("zip (legacy read-only import): {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("container has no {MANIFEST_NAME}")]
    MissingManifest,
    #[error("asset not found: {0}")]
    AssetNotFound(String),
    #[error("integrity: asset {path} blake3 mismatch (manifest {want}, actual {got})")]
    Integrity {
        path: String,
        want: String,
        got: String,
    },
    #[error("invalid container: {0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, HmcError>;

/// BLAKE3 hex of a byte slice — the hashing used throughout the container.
pub fn blake3_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// Builder that accumulates assets in memory and writes a canonical 4 KB-aligned
/// `QBDL` v1 `.hmc` bundle in one shot.
pub struct HmcWriter {
    manifest: HmcManifest,
    /// (parcel key inside bundle, bytes)
    members: Vec<(String, Vec<u8>)>,
}

impl HmcWriter {
    /// Start a container from the (already-hashed) source description and bytes.
    pub fn new(mut source: SourceInfo, source_bytes: &[u8]) -> Self {
        source.blake3 = blake3_hex(source_bytes);
        source.size_bytes = source_bytes.len() as u64;
        let manifest = HmcManifest::new(source.clone());

        let mut w = HmcWriter {
            manifest,
            members: Vec::new(),
        };
        let path = format!("{}/{}", AssetKind::Source.dir(), sanitize(&source.filename));
        w.push_asset(
            AssetKind::Source,
            &path,
            &source.mime.clone(),
            source_bytes.to_vec(),
        );
        w
    }

    fn push_asset(&mut self, kind: AssetKind, path: &str, mime: &str, bytes: Vec<u8>) {
        let entry = AssetEntry {
            path: path.to_string(),
            kind,
            mime: mime.to_string(),
            blake3: blake3_hex(&bytes),
            bytes: bytes.len() as u64,
        };
        if let Some(i) = self.manifest.assets.iter().position(|a| a.path == path) {
            self.manifest.assets[i] = entry;
            if let Some(m) = self.members.iter_mut().find(|(p, _)| p == path) {
                m.1 = bytes;
                return;
            }
        } else {
            self.manifest.assets.push(entry);
        }
        self.members.push((path.to_string(), bytes));
    }

    /// Add a derived asset under its conventional directory using `name`
    /// (e.g. `document.html`). Returns the parcel key.
    pub fn add_derived(
        &mut self,
        kind: AssetKind,
        name: &str,
        mime: &str,
        bytes: Vec<u8>,
    ) -> String {
        let path = format!("{}/{}", kind.dir(), sanitize(name));
        self.push_asset(kind, &path, mime, bytes);
        path
    }

    /// Mutable access to the manifest to set pipeline/status/tags before finalize.
    pub fn manifest_mut(&mut self) -> &mut HmcManifest {
        &mut self.manifest
    }

    /// Serialize the manifest + all members into canonical 4 KB page-aligned `QBDL` v1 bytes.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let manifest_json = serde_json::to_vec_pretty(&self.manifest)?;
        let mut writer = BundleWriter::new().with_page_align_4096(true);
        writer
            .add_file(MANIFEST_NAME, "manifest", manifest_json, None)
            .map_err(|e| HmcError::Invalid(e.to_string()))?;

        for (path, bytes) in &self.members {
            let kind = self.member_entry_kind(path);
            writer
                .add_file(path.as_str(), kind, bytes.clone(), None)
                .map_err(|e| HmcError::Invalid(e.to_string()))?;
        }
        writer.build().map_err(|e| HmcError::Invalid(e.to_string()))
    }

    fn member_entry_kind(&self, path: &str) -> &'static str {
        match self
            .manifest
            .assets
            .iter()
            .find(|a| a.path == path)
            .map(|a| a.kind)
        {
            Some(AssetKind::Source) => "source",
            Some(AssetKind::Html) => "html",
            Some(AssetKind::Text) => "text",
            Some(AssetKind::Cml) => "cml",
            Some(AssetKind::Chunks) => "chunks",
            Some(AssetKind::Embeddings) => "embeddings",
            Some(AssetKind::Meta) => "meta",
            Some(AssetKind::Other) | None => "parcel",
        }
    }

    /// Write the container to `dir/<doc_id>.hmc` and return the path.
    pub fn write_to_dir(&self, dir: &Path) -> Result<std::path::PathBuf> {
        std::fs::create_dir_all(dir)?;
        let out = dir.join(format!("{}.{}", self.manifest.doc_id, HMC_EXTENSION));
        std::fs::write(&out, self.to_bytes()?)?;
        Ok(out)
    }

    /// Manifest.
    pub fn manifest(&self) -> &HmcManifest {
        &self.manifest
    }

    /// Load an existing container (canonical `QBDL` v1 or deprecated legacy ZIP) back
    /// into a writer so an enrichment pass can re-emit it as canonical `QBDL` v1.
    pub fn reopen(path: &Path) -> Result<Self> {
        let mut c = HmcContainer::open(path)?;
        let manifest = c.manifest().clone();
        let mut members = Vec::with_capacity(manifest.assets.len());
        for a in &manifest.assets {
            members.push((a.path.clone(), c.read_asset_bytes(&a.path)?));
        }
        Ok(HmcWriter { manifest, members })
    }
}

enum HmcBackend {
    /// Pre-validated `QBDL` v1 buffer + cached directory index (validated once at open,
    /// avoiding O(N^2) whole-file CRC-32C re-computation on each `read_asset_bytes`).
    Qbdl {
        raw: Vec<u8>,
        entries: Vec<BundleEntry>,
    },
    /// Deprecated read-only migration backend for legacy ZIP `.hmc` containers.
    LegacyZip(zip::ZipArchive<Cursor<Vec<u8>>>),
}

/// Read side: opens a `.hmc` (canonical `QBDL` v1 or deprecated read-only legacy ZIP),
/// exposes the manifest, and reads assets on demand.
pub struct HmcContainer {
    manifest: HmcManifest,
    backend: HmcBackend,
}

impl HmcContainer {
    /// Opens a `.hmc` file from disk.
    pub fn open(path: &Path) -> Result<Self> {
        Self::from_bytes(std::fs::read(path)?)
    }

    /// Parses canonical `QBDL` v1 `.hmc` bytes, or falls back to deprecated read-only
    /// legacy ZIP import when bytes start with `PK\x03\x04`.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self> {
        if bytes.starts_with(&BUNDLE_MAGIC) {
            let (manifest, entries) = {
                let reader =
                    BundleReader::parse(&bytes).map_err(|e| HmcError::Invalid(e.to_string()))?;
                let manifest_bytes = reader
                    .get(MANIFEST_NAME)
                    .ok_or(HmcError::MissingManifest)?;
                if !reader.verify_entry(MANIFEST_NAME) {
                    return Err(HmcError::Invalid(format!(
                        "SHA-256 mismatch on {MANIFEST_NAME}"
                    )));
                }
                let manifest: HmcManifest = serde_json::from_slice(manifest_bytes)?;
                if manifest.format != "hmc" {
                    return Err(HmcError::Invalid(format!(
                        "unexpected format `{}`",
                        manifest.format
                    )));
                }
                (manifest, reader.entries().to_vec())
            };
            return Ok(HmcContainer {
                manifest,
                backend: HmcBackend::Qbdl {
                    raw: bytes,
                    entries,
                },
            });
        }

        if bytes.starts_with(&LEGACY_ZIP_MAGIC) {
            #[allow(deprecated)]
            return Self::from_legacy_zip_readonly(bytes);
        }

        Err(HmcError::Invalid(
            "unrecognized container magic (expected canonical QBDL v1 .hmc)".into(),
        ))
    }

    /// Deprecated read-only import path for legacy ZIP `.hmc` archives.
    #[deprecated(
        note = "Legacy ZIP .hmc format is read-only for migration; re-emit as canonical QBDL v1 via HmcWriter"
    )]
    fn from_legacy_zip_readonly(bytes: Vec<u8>) -> Result<Self> {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
        let manifest: HmcManifest = {
            let f = archive
                .by_name(MANIFEST_NAME)
                .map_err(|_| HmcError::MissingManifest)?;
            let raw = read_bounded_legacy(f, MAX_LEGACY_MANIFEST_BYTES, MANIFEST_NAME)?;
            serde_json::from_slice(&raw)?
        };
        if manifest.format != "hmc" {
            return Err(HmcError::Invalid(format!(
                "unexpected format `{}`",
                manifest.format
            )));
        }
        Ok(HmcContainer {
            manifest,
            backend: HmcBackend::LegacyZip(archive),
        })
    }

    /// Returns `true` if backed by canonical `QBDL` v1 (`false` for deprecated legacy ZIP imports).
    pub fn is_canonical_qbdl(&self) -> bool {
        matches!(self.backend, HmcBackend::Qbdl { .. })
    }

    /// Manifest.
    pub fn manifest(&self) -> &HmcManifest {
        &self.manifest
    }

    /// Raw bytes of a stored member by its parcel key (`O(entry_len)` on `QBDL` v1).
    pub fn read_asset_bytes(&mut self, path: &str) -> Result<Vec<u8>> {
        match &mut self.backend {
            HmcBackend::Qbdl { raw, entries } => {
                let entry = entries
                    .iter()
                    .find(|e| e.key == path)
                    .ok_or_else(|| HmcError::AssetNotFound(path.to_string()))?;
                let start = usize::try_from(entry.offset)
                    .map_err(|_| HmcError::Invalid(format!("offset overflow on '{path}'")))?;
                let len = usize::try_from(entry.length)
                    .map_err(|_| HmcError::Invalid(format!("length overflow on '{path}'")))?;
                let end = start
                    .checked_add(len)
                    .ok_or_else(|| HmcError::Invalid(format!("range overflow on '{path}'")))?;
                let slice = raw
                    .get(start..end)
                    .ok_or_else(|| HmcError::Invalid(format!("entry '{path}' out of bounds")))?;
                let expected_sha256: [u8; 32] = entry
                    .sha256
                    .as_slice()
                    .try_into()
                    .map_err(|_| HmcError::Invalid(format!("invalid sha256 length on '{path}'")))?;
                let req = HmcRangeRequest {
                    entry_key: entry.key.clone(),
                    entry_kind: entry.kind.clone(),
                    tier: StreamPriorityTier::Tier0SemanticAndProcedural,
                    offset: entry.offset,
                    length: entry.length,
                    expected_sha256: Some(expected_sha256),
                    expected_crc32c: None,
                    section_type_raw: None,
                };
                verify_arrived_range(&req, slice)
                    .map_err(|e| HmcError::Invalid(format!("SHA-256 verification failed on '{path}': {e}")))?;
                Ok(slice.to_vec())
            }
            HmcBackend::LegacyZip(archive) => {
                let f = archive
                    .by_name(path)
                    .map_err(|_| HmcError::AssetNotFound(path.to_string()))?;
                read_bounded_legacy(f, MAX_LEGACY_MEMBER_BYTES, path)
            }
        }
    }

    /// Bytes of the first asset of a given kind.
    pub fn read_kind(&mut self, kind: AssetKind) -> Result<Vec<u8>> {
        let path = self
            .manifest
            .asset_of(kind)
            .map(|a| a.path.clone())
            .ok_or_else(|| HmcError::AssetNotFound(format!("kind {:?}", kind)))?;
        self.read_asset_bytes(&path)
    }

    /// Verify every asset's stored bytes hash to the value recorded in the
    /// manifest. Returns `Ok(())` on a clean container.
    pub fn verify(&mut self) -> Result<()> {
        let entries: Vec<(String, String)> = self
            .manifest
            .assets
            .iter()
            .map(|a| (a.path.clone(), a.blake3.clone()))
            .collect();
        for (path, want) in entries {
            let got = blake3_hex(&self.read_asset_bytes(&path)?);
            if got != want {
                return Err(HmcError::Integrity { path, want, got });
            }
        }
        Ok(())
    }
}

/// Bounded streaming read for legacy ZIP members — never trusts untrusted `f.size()`
/// to pre-allocate memory and fails closed if decompressed bytes exceed `max_bytes`.
fn read_bounded_legacy<R: Read>(reader: R, max_bytes: u64, label: &str) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let cap = max_bytes.saturating_add(1);
    reader.take(cap).read_to_end(&mut out)?;
    if out.len() as u64 > max_bytes {
        return Err(HmcError::Invalid(format!(
            "legacy ZIP entry '{label}' exceeds bounded limit ({max_bytes} bytes)"
        )));
    }
    Ok(out)
}

/// Make a filename safe as a parcel key component (no traversal, no
/// backslashes, no leading slash, no `.` or `..`).
fn sanitize(name: &str) -> String {
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(name)
        .trim()
        .replace('\u{0}', "");
    if base.is_empty() || base == "." || base == ".." {
        "unnamed".to_string()
    } else {
        base
    }
}

#[cfg(test)]
mod tests;
