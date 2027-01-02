//! Content-addressed HMC packaging and zero-copy resolution for compiled render assets.

use super::compile_10d::CompiledAsset;
use std::collections::BTreeMap;

#[derive(Debug)]
pub enum HmcAssetPackageError {
    Bundle(crate::bundle::BundleError),
    TextureDigestMismatch([u8; 32]),
    TextureResourceMissing([u8; 32]),
    TextureMetadataConflict([u8; 32]),
    NoAssets,
}

impl std::fmt::Display for HmcAssetPackageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bundle(error) => write!(f, "HMC package: {error}"),
            Self::TextureDigestMismatch(digest) => write!(
                f,
                "HMC package: texture payload digest mismatch for {}",
                hex::encode(digest)
            ),
            Self::TextureResourceMissing(digest) => write!(
                f,
                "HMC package: texture resource is missing for {}",
                hex::encode(digest)
            ),
            Self::TextureMetadataConflict(digest) => write!(
                f,
                "HMC package: conflicting metadata for shared texture {}",
                hex::encode(digest)
            ),
            Self::NoAssets => write!(f, "HMC package: no compiled assets were supplied"),
        }
    }
}

impl std::error::Error for HmcAssetPackageError {}

impl From<crate::bundle::BundleError> for HmcAssetPackageError {
    fn from(value: crate::bundle::BundleError) -> Self {
        Self::Bundle(value)
    }
}

impl CompiledAsset {
    /// Consume this asset into an HMC pack containing its `.10d` and each referenced original
    /// texture payload. Texture keys are global SHA-256 paths, so identical images can be shared
    /// across assets by an HMC pack assembler that de-duplicates resources before insertion.
    pub fn build_hmc_bundle(self, asset_entry_key: &str) -> Result<Vec<u8>, HmcAssetPackageError> {
        build_hmc_bundle([(asset_entry_key.to_owned(), self)])
    }
}

/// Package one or more assets in a canonical order and store each equal image digest once.
/// All payloads remain original encoded bytes; this builder does not decode or transcode images.
pub fn build_hmc_bundle<I>(assets: I) -> Result<Vec<u8>, HmcAssetPackageError>
where
    I: IntoIterator<Item = (String, CompiledAsset)>,
{
    use sha2::{Digest, Sha256};

    let mut assets = assets.into_iter().collect::<Vec<_>>();
    if assets.is_empty() {
        return Err(HmcAssetPackageError::NoAssets);
    }
    assets.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    if assets
        .iter()
        .any(|(key, _)| key.is_empty() || key.as_bytes().contains(&0))
    {
        return Err(HmcAssetPackageError::Bundle(
            crate::bundle::BundleError::EmptyKey,
        ));
    }
    if let Some(pair) = assets.windows(2).find(|pair| pair[0].0 == pair[1].0) {
        return Err(HmcAssetPackageError::Bundle(
            crate::bundle::BundleError::DuplicateKey(pair[0].0.clone()),
        ));
    }

    let mut writer = crate::bundle::BundleWriter::new();
    let mut textures = BTreeMap::new();
    for (asset_key, asset) in assets {
        writer.add_file(asset_key, "10d", asset.container_10d, None)?;
        for dependency in asset.texture_dependencies {
            let actual: [u8; 32] = Sha256::digest(&dependency.bytes).into();
            if actual != dependency.digest {
                return Err(HmcAssetPackageError::TextureDigestMismatch(
                    dependency.digest,
                ));
            }
            if let Some(existing) = textures.get(&dependency.digest) {
                let existing: &super::assets::TextureDependency = existing;
                if existing.mime_type != dependency.mime_type || existing.bytes != dependency.bytes
                {
                    return Err(HmcAssetPackageError::TextureMetadataConflict(
                        dependency.digest,
                    ));
                }
            } else {
                textures.insert(dependency.digest, dependency);
            }
        }
    }
    for (_, dependency) in textures {
        writer.add_file(
            texture_hmc_key(&dependency.digest),
            dependency.mime_type,
            dependency.bytes,
            None,
        )?;
    }
    Ok(writer.build()?)
}

/// Stable HMC key for a content-addressed source image.
pub fn texture_hmc_key(digest: &[u8; 32]) -> String {
    format!("textures/sha256/{}", hex::encode(digest))
}

/// Stable HMC key for a tiled Sparse Virtual Texture (SVT) KTX2 pyramid.
pub fn svt_texture_hmc_key(digest: &[u8; 32]) -> String {
    format!("textures/svt/{}.ktx2", hex::encode(digest))
}

/// Stable HMC key for a lossless 16-bit HALF OpenEXR 2.0 mastering layer.
pub fn exr_texture_hmc_key(digest: &[u8; 32]) -> String {
    format!("textures/exr/{}.exr", hex::encode(digest))
}

/// Stable HMC key for a lossless Procedural Material DAG recipe JSON.
pub fn material_dag_hmc_key(digest: &[u8; 32]) -> String {
    format!("materials/dag/{}.json", hex::encode(digest))
}

/// Borrowed image payload resolved from an integrity-checked HMC bundle.
pub struct HmcTextureResource<'a> {
    pub digest: [u8; 32],
    pub mime_type: &'a str,
    pub bytes: &'a [u8],
}

fn resolve_hmc_key_verified<'a>(
    bundle: &'a crate::bundle::BundleReader<'a>,
    key: &str,
    digest: &[u8; 32],
) -> Result<HmcTextureResource<'a>, HmcAssetPackageError> {
    let bytes = bundle
        .get(key)
        .ok_or(HmcAssetPackageError::TextureResourceMissing(*digest))?;
    if !bundle.verify_entry(key) {
        return Err(HmcAssetPackageError::TextureDigestMismatch(*digest));
    }
    let entry = bundle
        .entry(key)
        .ok_or(HmcAssetPackageError::TextureResourceMissing(*digest))?;
    if entry.sha256.as_slice() != digest.as_slice() {
        return Err(HmcAssetPackageError::TextureDigestMismatch(*digest));
    }
    Ok(HmcTextureResource {
        digest: *digest,
        mime_type: &entry.kind,
        bytes,
    })
}

const COOKED_KTX2_VARIANTS: [&str; 4] = [
    "rgba8.ktx2",
    "zstd.ktx2",
    "bc7.ktx2",
    "etc2.ktx2",
];

/// Validate optional CBOR/JSON TOC metadata bindings against `expected_hex`.
/// Returns `Ok(true)` when metadata binds the logical digest, `Ok(false)` when no binding
/// field is present, and `Err(())` on parse error or digest mismatch.
fn verify_cooked_ktx2_meta_binding(meta: &[u8], expected_hex: &str) -> Result<bool, ()> {
    let first_non_ws = meta.iter().copied().find(|b| !b.is_ascii_whitespace());
    if first_non_ws == Some(b'{') {
        struct BindingMapVisitor<'a> {
            expected_hex: &'a str,
        }
        impl<'de> serde::de::Visitor<'de> for BindingMapVisitor<'_> {
            type Value = bool;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a JSON object with optional unique logical texture binding keys")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::MapAccess<'de>,
            {
                let mut saw_logical_id = false;
                let mut saw_source_sha = false;
                while let Some(key) = map.next_key::<String>()? {
                    let seen_slot = match key.as_str() {
                        "logical_texture_id" => Some(&mut saw_logical_id),
                        "source_logical_sha256" => Some(&mut saw_source_sha),
                        _ => None,
                    };
                    if let Some(seen) = seen_slot {
                        if *seen {
                            return Err(serde::de::Error::custom("duplicate binding key"));
                        }
                        let text: String = map.next_value()?;
                        if !text.eq_ignore_ascii_case(self.expected_hex) {
                            return Err(serde::de::Error::custom("binding digest mismatch"));
                        }
                        *seen = true;
                    } else {
                        let _: serde::de::IgnoredAny = map.next_value()?;
                    }
                }
                Ok(saw_logical_id || saw_source_sha)
            }
        }
        let mut deserializer = serde_json::Deserializer::from_slice(meta);
        let saw_binding = serde::Deserializer::deserialize_map(
            &mut deserializer,
            BindingMapVisitor { expected_hex },
        )
        .map_err(|_| ())?;
        deserializer.end().map_err(|_| ())?;
        return Ok(saw_binding);
    }

    let mut cursor = std::io::Cursor::new(meta);
    let root: ciborium::Value = ciborium::from_reader(&mut cursor).map_err(|_| ())?;
    if (cursor.position() as usize) != meta.len() {
        return Err(());
    }
    let ciborium::Value::Map(entries) = root else {
        return Err(());
    };
    let mut saw_logical_id = false;
    let mut saw_source_sha = false;
    for (k, v) in &entries {
        let ciborium::Value::Text(key) = k else {
            continue;
        };
        let seen_slot = match key.as_str() {
            "logical_texture_id" => Some(&mut saw_logical_id),
            "source_logical_sha256" => Some(&mut saw_source_sha),
            _ => None,
        };
        if let Some(seen) = seen_slot {
            if *seen {
                return Err(());
            }
            let ciborium::Value::Text(text) = v else {
                return Err(());
            };
            if !text.eq_ignore_ascii_case(expected_hex) {
                return Err(());
            }
            *seen = true;
        }
    }
    Ok(saw_logical_id || saw_source_sha)
}

fn resolve_hmc_cooked_ktx2_verified<'a>(
    bundle: &'a crate::bundle::BundleReader<'a>,
    key: &str,
    digest: &[u8; 32],
    expected_hex: &str,
) -> Result<HmcTextureResource<'a>, HmcAssetPackageError> {
    let bytes = bundle
        .get(key)
        .ok_or(HmcAssetPackageError::TextureResourceMissing(*digest))?;
    if !bundle.verify_entry(key) {
        return Err(HmcAssetPackageError::TextureDigestMismatch(*digest));
    }
    let entry = bundle
        .entry(key)
        .ok_or(HmcAssetPackageError::TextureResourceMissing(*digest))?;
    let sha_matches = entry.sha256.as_slice() == digest.as_slice();
    match entry.meta.as_deref() {
        Some(meta) => {
            let meta_bound = verify_cooked_ktx2_meta_binding(meta, expected_hex)
                .map_err(|()| HmcAssetPackageError::TextureDigestMismatch(*digest))?;
            if !meta_bound && !sha_matches {
                return Err(HmcAssetPackageError::TextureDigestMismatch(*digest));
            }
        }
        None => {
            if !sha_matches {
                return Err(HmcAssetPackageError::TextureDigestMismatch(*digest));
            }
        }
    }
    Ok(HmcTextureResource {
        digest: *digest,
        mime_type: &entry.kind,
        bytes,
    })
}

/// Resolve a MAT image digest from HMC by its stable SHA-256 key (`textures/sha256/<hex>`),
/// falling back to canonical SVT (`textures/svt/<hex>.ktx2`), EXR (`textures/exr/<hex>.exr`),
/// and cooked KTX2 variants (`textures/ktx2/<hex>/{rgba8,zstd,bc7,etc2}.ktx2`) while strictly
/// enforcing bundle SHA-256 integrity and metadata logical-digest binding.
pub fn resolve_hmc_texture_resource<'a>(
    bundle: &'a crate::bundle::BundleReader<'a>,
    digest: &[u8; 32],
) -> Result<HmcTextureResource<'a>, HmcAssetPackageError> {
    let sha_key = texture_hmc_key(digest);
    if bundle.entry(&sha_key).is_some() {
        return resolve_hmc_key_verified(bundle, &sha_key, digest);
    }
    let svt_key = svt_texture_hmc_key(digest);
    if bundle.entry(&svt_key).is_some() {
        return resolve_hmc_key_verified(bundle, &svt_key, digest);
    }
    let exr_key = exr_texture_hmc_key(digest);
    if bundle.entry(&exr_key).is_some() {
        return resolve_hmc_key_verified(bundle, &exr_key, digest);
    }
    let hex_digest = hex::encode(digest);
    for variant in COOKED_KTX2_VARIANTS {
        let cooked_key = format!("textures/ktx2/{hex_digest}/{variant}");
        if bundle.entry(&cooked_key).is_some() {
            return resolve_hmc_cooked_ktx2_verified(bundle, &cooked_key, digest, &hex_digest);
        }
    }
    Err(HmcAssetPackageError::TextureResourceMissing(*digest))
}

/// Resolve a tiled SVT KTX2 pyramid (`textures/svt/<hex>.ktx2`) with strict SHA-256 verification.
pub fn resolve_hmc_svt_texture_resource<'a>(
    bundle: &'a crate::bundle::BundleReader<'a>,
    digest: &[u8; 32],
) -> Result<HmcTextureResource<'a>, HmcAssetPackageError> {
    resolve_hmc_key_verified(bundle, &svt_texture_hmc_key(digest), digest)
}

/// Resolve a 16-bit OpenEXR layer (`textures/exr/<hex>.exr`) with strict SHA-256 verification.
pub fn resolve_hmc_exr_texture_resource<'a>(
    bundle: &'a crate::bundle::BundleReader<'a>,
    digest: &[u8; 32],
) -> Result<HmcTextureResource<'a>, HmcAssetPackageError> {
    resolve_hmc_key_verified(bundle, &exr_texture_hmc_key(digest), digest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::assets::TextureDependency;
    use sha2::{Digest, Sha256};

    fn asset_with_texture(bytes: &[u8], mime_type: &str) -> CompiledAsset {
        let mut asset = crate::render::compile_10d::compile_asset(
            b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n",
            Some("obj"),
            "urn:test:package-fixture",
            "obj",
        )
        .unwrap();
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        asset.texture_dependencies.push(TextureDependency {
            digest,
            mime_type: mime_type.to_owned(),
            bytes: bytes.to_vec(),
        });
        asset
    }

    #[test]
    fn multi_asset_bundle_sorts_assets_and_deduplicates_shared_images() {
        let shared_payload = [7, 8, 9, 10];
        let asset_a = asset_with_texture(&shared_payload, "image/png");
        let asset_b = asset_a.clone();
        let forward = build_hmc_bundle(vec![
            ("assets/b.10d".to_owned(), asset_b.clone()),
            ("assets/a.10d".to_owned(), asset_a.clone()),
        ])
        .unwrap();
        let reverse = build_hmc_bundle(vec![
            ("assets/a.10d".to_owned(), asset_a),
            ("assets/b.10d".to_owned(), asset_b),
        ])
        .unwrap();
        assert_eq!(forward, reverse);

        let bundle = crate::bundle::BundleReader::parse(&forward).unwrap();
        assert_eq!(bundle.entries().len(), 3);
        assert_eq!(bundle.entries()[0].key, "assets/a.10d");
        assert_eq!(bundle.entries()[1].key, "assets/b.10d");
        let digest: [u8; 32] = Sha256::digest(shared_payload).into();
        let resource = resolve_hmc_texture_resource(&bundle, &digest).unwrap();
        assert_eq!(resource.bytes, shared_payload);
        assert_eq!(resource.mime_type, "image/png");
    }

    #[test]
    fn shared_digest_with_conflicting_mime_is_rejected() {
        let payload = [7, 8, 9, 10];
        let png = asset_with_texture(&payload, "image/png");
        let webp = asset_with_texture(&payload, "image/webp");
        assert!(matches!(
            build_hmc_bundle(vec![
                ("assets/a.10d".to_owned(), png),
                ("assets/b.10d".to_owned(), webp),
            ]),
            Err(HmcAssetPackageError::TextureMetadataConflict(_))
        ));
    }

    #[test]
    fn resolve_hmc_svt_and_exr_fallback_order() {
        let payload = b"shared-payload-bytes";
        let digest: [u8; 32] = Sha256::digest(payload).into();

        // EXR only
        let mut w_exr = crate::bundle::BundleWriter::new();
        w_exr
            .add_file(exr_texture_hmc_key(&digest), "image/x-exr", payload.to_vec(), None)
            .unwrap();
        let bytes_exr = w_exr.build().unwrap();
        let b_exr = crate::bundle::BundleReader::parse(&bytes_exr).unwrap();
        let res_exr = resolve_hmc_texture_resource(&b_exr, &digest).unwrap();
        assert_eq!(res_exr.mime_type, "image/x-exr");
        assert_eq!(res_exr.bytes, payload);

        // SVT beats EXR
        let mut w_svt = crate::bundle::BundleWriter::new();
        w_svt
            .add_file(exr_texture_hmc_key(&digest), "image/x-exr", payload.to_vec(), None)
            .unwrap();
        w_svt
            .add_file(svt_texture_hmc_key(&digest), "image/ktx2", payload.to_vec(), None)
            .unwrap();
        let bytes_svt = w_svt.build().unwrap();
        let b_svt = crate::bundle::BundleReader::parse(&bytes_svt).unwrap();
        let res_svt = resolve_hmc_texture_resource(&b_svt, &digest).unwrap();
        assert_eq!(res_svt.mime_type, "image/ktx2");

        // SHA-256 beats SVT and EXR
        let mut w_sha = crate::bundle::BundleWriter::new();
        w_sha
            .add_file(exr_texture_hmc_key(&digest), "image/x-exr", payload.to_vec(), None)
            .unwrap();
        w_sha
            .add_file(svt_texture_hmc_key(&digest), "image/ktx2", payload.to_vec(), None)
            .unwrap();
        w_sha
            .add_file(texture_hmc_key(&digest), "image/png", payload.to_vec(), None)
            .unwrap();
        let bytes_sha = w_sha.build().unwrap();
        let b_sha = crate::bundle::BundleReader::parse(&bytes_sha).unwrap();
        let res_sha = resolve_hmc_texture_resource(&b_sha, &digest).unwrap();
        assert_eq!(res_sha.mime_type, "image/png");

        assert!(resolve_hmc_svt_texture_resource(&b_sha, &digest).is_ok());
        assert!(resolve_hmc_exr_texture_resource(&b_sha, &digest).is_ok());
    }

    #[test]
    fn resolve_hmc_cooked_ktx2_by_logical_digest() {
        let source_bytes = b"original-png-source";
        let logical_digest: [u8; 32] = Sha256::digest(source_bytes).into();
        let logical_hex = hex::encode(logical_digest);
        let cooked_bytes = b"cooked-ktx2-payload-different-sha";
        let wrong_hex = hex::encode([0xAAu8; 32]);

        // CBOR logical_texture_id binding succeeds across variants
        for variant in COOKED_KTX2_VARIANTS {
            let mut meta = Vec::new();
            ciborium::into_writer(
                &ciborium::Value::Map(vec![(
                    ciborium::Value::Text("logical_texture_id".into()),
                    ciborium::Value::Text(logical_hex.clone()),
                )]),
                &mut meta,
            )
            .unwrap();
            let mut w = crate::bundle::BundleWriter::new();
            w.add_file(
                format!("textures/ktx2/{logical_hex}/{variant}"),
                "image/ktx2",
                cooked_bytes.to_vec(),
                Some(meta),
            )
            .unwrap();
            let bytes = w.build().unwrap();
            let bundle = crate::bundle::BundleReader::parse(&bytes).unwrap();
            let res = resolve_hmc_texture_resource(&bundle, &logical_digest).unwrap();
            assert_eq!(res.digest, logical_digest);
            assert_eq!(res.mime_type, "image/ktx2");
            assert_eq!(res.bytes, cooked_bytes);
        }

        // JSON source_logical_sha256 binding succeeds
        let json_meta = serde_json::json!({ "source_logical_sha256": logical_hex })
            .to_string()
            .into_bytes();
        let mut w_json = crate::bundle::BundleWriter::new();
        w_json
            .add_file(
                format!("textures/ktx2/{logical_hex}/zstd.ktx2"),
                "image/ktx2",
                cooked_bytes.to_vec(),
                Some(json_meta),
            )
            .unwrap();
        let bytes_json = w_json.build().unwrap();
        let bundle_json = crate::bundle::BundleReader::parse(&bytes_json).unwrap();
        let res_json = resolve_hmc_texture_resource(&bundle_json, &logical_digest).unwrap();
        assert_eq!(res_json.bytes, cooked_bytes);

        // Missing metadata when entry sha256 != digest fails closed
        let mut w_nometa = crate::bundle::BundleWriter::new();
        w_nometa
            .add_file(
                format!("textures/ktx2/{logical_hex}/rgba8.ktx2"),
                "image/ktx2",
                cooked_bytes.to_vec(),
                None,
            )
            .unwrap();
        let bytes_nometa = w_nometa.build().unwrap();
        let bundle_nometa = crate::bundle::BundleReader::parse(&bytes_nometa).unwrap();
        assert!(matches!(
            resolve_hmc_texture_resource(&bundle_nometa, &logical_digest),
            Err(HmcAssetPackageError::TextureDigestMismatch(_))
        ));

        // Mismatched metadata fails closed
        let bad_meta = serde_json::json!({ "logical_texture_id": wrong_hex })
            .to_string()
            .into_bytes();
        let mut w_bad = crate::bundle::BundleWriter::new();
        w_bad
            .add_file(
                format!("textures/ktx2/{logical_hex}/bc7.ktx2"),
                "image/ktx2",
                cooked_bytes.to_vec(),
                Some(bad_meta),
            )
            .unwrap();
        let bytes_bad = w_bad.build().unwrap();
        let bundle_bad = crate::bundle::BundleReader::parse(&bytes_bad).unwrap();
        assert!(matches!(
            resolve_hmc_texture_resource(&bundle_bad, &logical_digest),
            Err(HmcAssetPackageError::TextureDigestMismatch(_))
        ));
    }

    #[test]
    fn verify_cooked_ktx2_meta_rejects_trailing_cbor_bytes_and_duplicate_keys() {
        let expected_hex = hex::encode([0x11u8; 32]);
        let wrong_hex = hex::encode([0x22u8; 32]);

        // Valid CBOR with both binding keys once each succeeds.
        let mut valid_cbor = Vec::new();
        ciborium::into_writer(
            &ciborium::Value::Map(vec![
                (
                    ciborium::Value::Text("logical_texture_id".into()),
                    ciborium::Value::Text(expected_hex.clone()),
                ),
                (
                    ciborium::Value::Text("source_logical_sha256".into()),
                    ciborium::Value::Text(expected_hex.clone()),
                ),
            ]),
            &mut valid_cbor,
        )
        .unwrap();
        assert_eq!(
            verify_cooked_ktx2_meta_binding(&valid_cbor, &expected_hex),
            Ok(true)
        );

        // Trailing bytes after root CBOR map fail closed.
        let mut trailing_cbor = valid_cbor.clone();
        trailing_cbor.push(0x00);
        assert_eq!(
            verify_cooked_ktx2_meta_binding(&trailing_cbor, &expected_hex),
            Err(())
        );

        // Duplicate CBOR keys fail closed even when identical, and when mismatched.
        for (key, second_val) in [
            ("logical_texture_id", expected_hex.clone()),
            ("logical_texture_id", wrong_hex.clone()),
            ("source_logical_sha256", expected_hex.clone()),
            ("source_logical_sha256", wrong_hex.clone()),
        ] {
            let mut dup_cbor = Vec::new();
            ciborium::into_writer(
                &ciborium::Value::Map(vec![
                    (
                        ciborium::Value::Text(key.into()),
                        ciborium::Value::Text(expected_hex.clone()),
                    ),
                    (
                        ciborium::Value::Text(key.into()),
                        ciborium::Value::Text(second_val),
                    ),
                ]),
                &mut dup_cbor,
            )
            .unwrap();
            assert_eq!(
                verify_cooked_ktx2_meta_binding(&dup_cbor, &expected_hex),
                Err(()),
                "expected duplicate CBOR key {key} to be rejected"
            );
        }

        // Duplicate JSON keys fail closed even when identical, and when mismatched (or escaped).
        for raw_json in [
            format!(
                r#"{{"logical_texture_id":"{expected_hex}","logical_texture_id":"{expected_hex}"}}"#
            ),
            format!(
                r#"{{"logical_texture_id":"{wrong_hex}","logical_texture_id":"{expected_hex}"}}"#
            ),
            format!(
                r#"{{"source_logical_sha256":"{expected_hex}","source_logical_sha256":"{expected_hex}"}}"#
            ),
            format!(
                r#"{{"source_logical_sha256":"{wrong_hex}","source_logical_sha256":"{expected_hex}"}}"#
            ),
            format!(
                r#"{{"logical_texture_id":"{expected_hex}","\u006cogical_texture_id":"{expected_hex}"}}"#
            ),
        ] {
            assert_eq!(
                verify_cooked_ktx2_meta_binding(raw_json.as_bytes(), &expected_hex),
                Err(()),
                "expected duplicate JSON key payload to be rejected: {raw_json}"
            );
        }

        // Valid JSON with both binding keys once each and an unrelated field succeeds.
        let valid_json = format!(
            r#"{{"extra":{{"nested":[1,true,null]}},"logical_texture_id":"{expected_hex}","source_logical_sha256":"{expected_hex}"}}"#
        );
        assert_eq!(
            verify_cooked_ktx2_meta_binding(valid_json.as_bytes(), &expected_hex),
            Ok(true)
        );
    }

    #[test]
    fn resolve_hmc_key_verified_rejects_tampered_digest() {
        let payload = b"legit-texture-bytes";
        let real_digest: [u8; 32] = Sha256::digest(payload).into();
        let other_digest: [u8; 32] = Sha256::digest(b"different-bytes").into();
        let mut w = crate::bundle::BundleWriter::new();
        w.add_file(texture_hmc_key(&other_digest), "image/png", payload.to_vec(), None)
            .unwrap();
        let bytes = w.build().unwrap();
        let bundle = crate::bundle::BundleReader::parse(&bytes).unwrap();
        assert!(matches!(
            resolve_hmc_texture_resource(&bundle, &other_digest),
            Err(HmcAssetPackageError::TextureDigestMismatch(_))
        ));
        assert!(matches!(
            resolve_hmc_svt_texture_resource(&bundle, &real_digest),
            Err(HmcAssetPackageError::TextureResourceMissing(_))
        ));
    }

    #[test]
    fn material_dag_hmc_key_roundtrip() {
        let payload = br#"{"nodes":[]}"#;
        let digest: [u8; 32] = Sha256::digest(payload).into();
        let key = material_dag_hmc_key(&digest);
        assert_eq!(key, format!("materials/dag/{}.json", hex::encode(digest)));
        let mut w = crate::bundle::BundleWriter::new();
        w.add_file(key.clone(), "application/json", payload.to_vec(), None)
            .unwrap();
        let bytes = w.build().unwrap();
        let bundle = crate::bundle::BundleReader::parse(&bytes).unwrap();
        assert!(bundle.verify_entry(&key));
        assert_eq!(bundle.get(&key).unwrap(), payload);
    }
}
