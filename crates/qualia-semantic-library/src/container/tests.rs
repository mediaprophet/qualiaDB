use super::*;

fn sample_source() -> (SourceInfo, Vec<u8>) {
    let bytes = b"%PDF-1.7 fake source bytes for testing".to_vec();
    let info = SourceInfo {
        filename: "Some Paper (2023).pdf".to_string(),
        mime: "application/pdf".to_string(),
        size_bytes: 0, // recomputed by the writer
        blake3: String::new(),
        title: "Some Paper".to_string(),
        page_count: 12,
    };
    (info, bytes)
}

#[test]
fn round_trips_manifest_and_assets() {
    let (info, src) = sample_source();
    let mut w = HmcWriter::new(info, &src);
    w.add_derived(
        AssetKind::Html,
        "document.html",
        "text/html",
        b"<html>hi</html>".to_vec(),
    );
    w.add_derived(
        AssetKind::Text,
        "document.txt",
        "text/plain",
        b"[[page 1]]\nhi".to_vec(),
    );
    w.manifest_mut().status.extracted = true;
    w.manifest_mut().tags.push("test".to_string());

    let bytes = w.to_bytes().unwrap();
    let mut c = HmcContainer::from_bytes(bytes).unwrap();

    // doc_id == source hash
    assert_eq!(c.manifest().doc_id, blake3_hex(&src));
    assert_eq!(c.manifest().source.size_bytes, src.len() as u64);
    assert!(c.manifest().status.extracted);
    assert_eq!(c.manifest().tags, vec!["test".to_string()]);

    // source survives verbatim
    let back = c.read_kind(AssetKind::Source).unwrap();
    assert_eq!(back, src);

    // derived html readable
    let html = c.read_kind(AssetKind::Html).unwrap();
    assert_eq!(html, b"<html>hi</html>");

    // integrity holds
    c.verify().unwrap();
}

#[test]
fn add_derived_is_idempotent() {
    let (info, src) = sample_source();
    let mut w = HmcWriter::new(info, &src);
    w.add_derived(
        AssetKind::Html,
        "document.html",
        "text/html",
        b"v1".to_vec(),
    );
    w.add_derived(
        AssetKind::Html,
        "document.html",
        "text/html",
        b"v2".to_vec(),
    );

    // only one html asset, latest wins
    let html_assets: Vec<_> = w
        .manifest()
        .assets
        .iter()
        .filter(|a| a.kind == AssetKind::Html)
        .collect();
    assert_eq!(html_assets.len(), 1);

    let mut c = HmcContainer::from_bytes(w.to_bytes().unwrap()).unwrap();
    assert_eq!(c.read_kind(AssetKind::Html).unwrap(), b"v2");
}

#[test]
fn filename_is_sanitized_no_traversal() {
    let mut info = sample_source().0;
    info.filename = "../../etc/evil.pdf".to_string();
    let w = HmcWriter::new(info, b"x");
    let src_asset = w.manifest().asset_of(AssetKind::Source).unwrap();
    assert_eq!(src_asset.path, "source/evil.pdf");

    assert_eq!(sanitize("."), "unnamed");
    assert_eq!(sanitize(".."), "unnamed");
    assert_eq!(sanitize("/foo/bar/.."), "unnamed");
    assert_eq!(sanitize("a\\b\\."), "unnamed");
}

#[test]
fn legacy_bounded_reader_rejects_oversized_stream() {
    let data = vec![b'A'; 1024];
    let err = read_bounded_legacy(data.as_slice(), 512, "bomb.bin").unwrap_err();
    assert!(matches!(err, HmcError::Invalid(_)));
    assert_eq!(
        read_bounded_legacy(data.as_slice(), 1024, "ok.bin").unwrap().len(),
        1024
    );
}

#[test]
fn rejects_non_hmc_archive() {
    // A bare zip with no manifest must fail cleanly.
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        zw.start_file("foo.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        use std::io::Write;
        zw.write_all(b"hi").unwrap();
        zw.finish().unwrap();
    }
    match HmcContainer::from_bytes(buf.into_inner()) {
        Err(HmcError::MissingManifest) => {}
        Ok(_) => panic!("expected MissingManifest, got a valid container"),
        Err(e) => panic!("expected MissingManifest, got {e:?}"),
    }
}

#[test]
fn writer_emits_canonical_4096_qbdl_v1_not_zip() {
    use qualia_core_db::bundle::{
        BundleReader, BUNDLE_FLAG_PAGE_ALIGN_4096, BUNDLE_MAGIC, BUNDLE_PAGE_ALIGN_4096,
    };

    let (info, src) = sample_source();
    let mut w = HmcWriter::new(info, &src);
    w.add_derived(AssetKind::Text, "document.txt", "text/plain", b"hello".to_vec());

    let bytes = w.to_bytes().unwrap();
    assert!(bytes.starts_with(&BUNDLE_MAGIC), "must emit QBDL magic");
    assert!(!bytes.starts_with(b"PK\x03\x04"), "must never emit ZIP magic");

    let reader = BundleReader::parse(&bytes).unwrap();
    assert_ne!(reader.flags() & BUNDLE_FLAG_PAGE_ALIGN_4096, 0);
    assert!(reader.is_page_aligned_4096());
    for entry in reader.entries() {
        assert_eq!(entry.offset % BUNDLE_PAGE_ALIGN_4096 as u64, 0);
        assert!(reader.verify_entry(&entry.key));
    }

    let c = HmcContainer::from_bytes(bytes).unwrap();
    assert!(c.is_canonical_qbdl());
}

#[test]
fn legacy_zip_hmc_opens_readonly_and_reopen_migrates_to_qbdl() {
    use std::io::Write;
    let (mut info, src) = sample_source();
    info.blake3 = blake3_hex(&src);
    info.size_bytes = src.len() as u64;
    let mut manifest = HmcManifest::new(info.clone());
    let src_path = format!("source/{}", sanitize(&info.filename));
    manifest.assets.push(AssetEntry {
        path: src_path.clone(),
        kind: AssetKind::Source,
        mime: info.mime.clone(),
        blake3: info.blake3.clone(),
        bytes: src.len() as u64,
    });

    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default();
        zw.start_file("manifest.json", opts).unwrap();
        zw.write_all(&serde_json::to_vec(&manifest).unwrap()).unwrap();
        zw.start_file(&src_path, opts).unwrap();
        zw.write_all(&src).unwrap();
        zw.finish().unwrap();
    }
    let legacy_bytes = buf.into_inner();
    assert!(legacy_bytes.starts_with(b"PK\x03\x04"));

    let mut legacy = HmcContainer::from_bytes(legacy_bytes.clone()).unwrap();
    assert!(!legacy.is_canonical_qbdl());
    assert_eq!(legacy.read_kind(AssetKind::Source).unwrap(), src);
    legacy.verify().unwrap();

    // Reopen migrates legacy ZIP to canonical QBDL v1 on write.
    let dir = tempfile::tempdir().unwrap();
    let legacy_path = dir.path().join("legacy.hmc");
    std::fs::write(&legacy_path, &legacy_bytes).unwrap();
    let migrated = HmcWriter::reopen(&legacy_path).unwrap().to_bytes().unwrap();
    assert!(migrated.starts_with(b"QBDL"));
}
