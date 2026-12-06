//! Hybrid metadata wrap wire framing. Raw secret helpers stay inside the crate.
use super::codec::{Reader, Writer};
use super::{
    Error, MAX_METADATA, RecipientKeyIds, RecipientRecord, WRAP_BYTES, WRAP_CONTEXT_BYTES,
};
#[cfg(any(test, not(target_arch = "wasm32")))]
use crate::crypto::network::{aead, digest::sha384, kdf::hkdf_sha384};
use crate::net::qdnf::types::StrongDigest;
#[cfg(any(test, not(target_arch = "wasm32")))]
use zeroize::{Zeroize, Zeroizing};
#[derive(Clone, Copy)]
pub struct Wrap<'a> {
    bytes: &'a [u8],
    pub auth: StrongDigest,
    pub key_ids: RecipientKeyIds,
    pub ephemeral: &'a [u8; 32],
    pub ciphertext: &'a [u8; 1088],
    pub encrypted_master: &'a [u8; 32],
    pub tag: &'a [u8; 16],
}
impl<'a> Wrap<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        if bytes.len() != WRAP_BYTES {
            return Err(Error::Range);
        }
        let mut r = Reader::new(bytes, b"QBDL-PWR-V1\0")?;
        r.suite()?;
        r.zero()?;
        let auth = r.digest()?;
        let key_ids = RecipientKeyIds {
            ml_kem_768: r.digest()?,
            x25519: r.digest()?,
        };
        let ephemeral: &[u8; 32] = r.take(32)?.try_into().unwrap();
        let ciphertext = r.take(1088)?.try_into().unwrap();
        let encrypted_master = r.take(32)?.try_into().unwrap();
        let tag = r.take(16)?.try_into().unwrap();
        r.end()?;
        for d in [auth, key_ids.ml_kem_768, key_ids.x25519] {
            super::types::nonzero(&d.0)?;
        }
        super::types::nonzero(ephemeral)?;
        Ok(Self {
            bytes,
            auth,
            key_ids,
            ephemeral,
            ciphertext,
            encrypted_master,
            tag,
        })
    }
    pub fn encoded(&self) -> &'a [u8] {
        self.bytes
    }
}
#[derive(Clone, Copy)]
pub struct WrapContext<'a> {
    record: RecipientRecord<'a>,
    length: u64,
    ephemeral: &'a [u8; 32],
    ciphertext: &'a [u8; 1088],
}
impl<'a> WrapContext<'a> {
    pub fn new(
        record: RecipientRecord<'a>,
        metadata_length: u64,
        ephemeral: &'a [u8; 32],
        ciphertext: &'a [u8; 1088],
    ) -> Result<Self, Error> {
        if metadata_length == 0 || metadata_length > MAX_METADATA {
            return Err(Error::Range);
        }
        super::types::nonzero(ephemeral)?;
        Ok(Self {
            record,
            length: metadata_length,
            ephemeral,
            ciphertext,
        })
    }
    pub fn record(&self) -> RecipientRecord<'a> {
        self.record
    }
    pub fn matches(&self, wrap: Wrap<'_>) -> Result<(), Error> {
        if wrap.auth != self.record.id()
            || wrap.key_ids != self.record.key_ids()
            || wrap.ephemeral != self.ephemeral
            || wrap.ciphertext != self.ciphertext
        {
            Err(Error::Unauthorized)
        } else {
            Ok(())
        }
    }
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, Error> {
        let f = self.record.fields();
        let ids = self.record.key_ids();
        let mut w = Writer::new(out, WRAP_CONTEXT_BYTES, b"QBDL-PWC-V1\0")?;
        w.u16(1)?;
        for d in [self.record.id(), f.context, f.descriptor, f.recipient] {
            w.put(&d.0)?;
        }
        w.u64(f.key_epoch)?;
        w.u64(self.length)?;
        w.put(&ids.ml_kem_768.0)?;
        w.put(&ids.x25519.0)?;
        w.put(self.ephemeral)?;
        w.put(self.ciphertext)?;
        w.finish()
    }
}
pub fn encode_wrap(
    c: WrapContext<'_>,
    encrypted: &[u8; 32],
    tag: &[u8; 16],
    out: &mut [u8],
) -> Result<usize, Error> {
    let ids = c.record.key_ids();
    let mut w = Writer::new(out, WRAP_BYTES, b"QBDL-PWR-V1\0")?;
    w.u16(1)?;
    w.u16(0)?;
    w.put(&c.record.id().0)?;
    w.put(&ids.ml_kem_768.0)?;
    w.put(&ids.x25519.0)?;
    w.put(c.ephemeral)?;
    w.put(c.ciphertext)?;
    w.put(encrypted)?;
    w.put(tag)?;
    w.finish()
}
#[cfg(any(test, not(target_arch = "wasm32")))]
fn key(kem: &[u8; 32], dh: &[u8; 32], aad: &[u8], out: &mut [u8; 32]) -> Result<(), Error> {
    super::types::nonzero(dh)?;
    let mut ikm = Zeroizing::new([0; 64]);
    ikm[..32].copy_from_slice(kem);
    ikm[32..].copy_from_slice(dh);
    hkdf_sha384(
        Some(&sha384(aad).0),
        &ikm[..],
        b"qbdl-stream-protected-v1/metadata-wrap-key\0",
        out,
    )
}
#[cfg(any(test, not(target_arch = "wasm32")))]
pub fn seal_master_raw(
    c: WrapContext<'_>,
    kem: &[u8; 32],
    dh: &[u8; 32],
    master: &[u8; 32],
    out: &mut [u8],
) -> Result<usize, Error> {
    super::types::nonzero(master)?;
    if out.len() < WRAP_BYTES {
        return Err(Error::Capacity);
    }
    let mut aad = [0; WRAP_CONTEXT_BYTES];
    c.encode(&mut aad)?;
    let mut kek = Zeroizing::new([0; 32]);
    key(kem, dh, &aad, &mut kek)?;
    let mut encrypted = Zeroizing::new(*master);
    let mut tag = [0; 16];
    aead::encrypt_in_place(&kek, &[0; 12], &aad, &mut encrypted[..], &mut tag)?;
    encode_wrap(c, &encrypted, &tag, out)
}
#[cfg(any(test, not(target_arch = "wasm32")))]
pub fn open_master_raw(
    c: WrapContext<'_>,
    wrap: Wrap<'_>,
    kem: &[u8; 32],
    dh: &[u8; 32],
    out: &mut [u8; 32],
) -> Result<(), Error> {
    out.zeroize();
    c.matches(wrap)?;
    let mut aad = [0; WRAP_CONTEXT_BYTES];
    c.encode(&mut aad)?;
    let mut kek = Zeroizing::new([0; 32]);
    key(kem, dh, &aad, &mut kek)?;
    let mut master = Zeroizing::new(*wrap.encrypted_master);
    aead::decrypt_in_place(&kek, &[0; 12], &aad, &mut master[..], wrap.tag)?;
    super::types::nonzero(&master[..])?;
    out.copy_from_slice(&master[..]);
    Ok(())
}

/// Magic header for multi-recipient PQ-HPKE object-stream master-key wrap bundles (`QPQW\x01`).
const MULTI_PQ_WRAP_MAGIC: [u8; 5] = *b"QPQW\x01";
const MULTI_PQ_MAX_RECIPIENTS: usize = 64;
const MULTI_PQ_INFO_PREFIX: &[u8] = b"qualia:object-stream:multi-pq-v1";

/// Seals a 32-byte `master_key` to multiple post-quantum / hybrid HPKE recipients
/// (`X-Wing`, `ML-KEM-768`, `ML-KEM-1024`) for `.qap`, `.q42`, and `.10d` payloads.
pub fn wrap_multi_recipient_pq(
    recipients: &[(
        crate::crypto::network::hpke_pq::HpkeKem,
        &crate::crypto::network::hpke_pq::HpkePublicKey,
    )],
    master_key: &[u8; 32],
    context_aad: &[u8],
) -> Result<Vec<u8>, Error> {
    use crate::crypto::network::hpke_pq::{seal, HpkeAead, HpkeKdf};
    if recipients.is_empty() || recipients.len() > MULTI_PQ_MAX_RECIPIENTS {
        return Err(Error::Range);
    }
    super::types::nonzero(master_key)?;
    let aad_hash = blake3::hash(context_aad);
    let mut bundle = Vec::with_capacity(5 + 2 + 32 + recipients.len() * 1200);
    bundle.extend_from_slice(&MULTI_PQ_WRAP_MAGIC);
    bundle.extend_from_slice(&(recipients.len() as u16).to_be_bytes());
    bundle.extend_from_slice(aad_hash.as_bytes());

    for (idx, &(kem, pk)) in recipients.iter().enumerate() {
        let mut info = Vec::with_capacity(MULTI_PQ_INFO_PREFIX.len() + 2);
        info.extend_from_slice(MULTI_PQ_INFO_PREFIX);
        info.extend_from_slice(&(idx as u16).to_be_bytes());
        let (enc, ct) = seal(
            kem,
            HpkeKdf::HkdfSha384,
            HpkeAead::Aes256Gcm,
            pk,
            &info,
            context_aad,
            master_key,
        )?;
        let enc_len: u16 = enc.len().try_into().map_err(|_| Error::Range)?;
        let ct_len: u16 = ct.len().try_into().map_err(|_| Error::Range)?;
        bundle.extend_from_slice(&kem.kem_id().to_be_bytes());
        bundle.extend_from_slice(&enc_len.to_be_bytes());
        bundle.extend_from_slice(&ct_len.to_be_bytes());
        bundle.extend_from_slice(&enc);
        bundle.extend_from_slice(&ct);
    }
    Ok(bundle)
}

/// Unwraps the 32-byte `master_key` for recipient `slot_index` from a multi-recipient PQ-HPKE bundle.
/// Fails closed on tampered bundle, wrong AAD, wrong KEM/slot, or unauthorized recipient secret.
pub fn unwrap_multi_recipient_pq(
    bundle: &[u8],
    slot_index: usize,
    expected_kem: crate::crypto::network::hpke_pq::HpkeKem,
    recipient_sk: &crate::crypto::network::hpke_pq::HpkeSecretKey,
    context_aad: &[u8],
) -> Result<[u8; 32], Error> {
    use crate::crypto::network::hpke_pq::{open, HpkeAead, HpkeKdf};
    use subtle::ConstantTimeEq;

    if bundle.len() < 5 + 2 + 32 {
        return Err(Error::Truncated);
    }
    if bundle[0..5] != MULTI_PQ_WRAP_MAGIC {
        return Err(Error::Malformed);
    }
    let count = u16::from_be_bytes([bundle[5], bundle[6]]) as usize;
    if count == 0 || count > MULTI_PQ_MAX_RECIPIENTS {
        return Err(Error::Malformed);
    }
    let expected_aad_hash = blake3::hash(context_aad);
    if !bool::from(bundle[7..39].ct_eq(expected_aad_hash.as_bytes())) {
        return Err(Error::Unauthorized);
    }

    let mut cur = 39usize;
    let mut target: Option<(u16, &[u8], &[u8])> = None;
    for idx in 0..count {
        if cur + 6 > bundle.len() {
            return Err(Error::Truncated);
        }
        let kem_id = u16::from_be_bytes([bundle[cur], bundle[cur + 1]]);
        let enc_len = u16::from_be_bytes([bundle[cur + 2], bundle[cur + 3]]) as usize;
        let ct_len = u16::from_be_bytes([bundle[cur + 4], bundle[cur + 5]]) as usize;
        cur += 6;
        let end = cur
            .checked_add(enc_len)
            .and_then(|v| v.checked_add(ct_len))
            .ok_or(Error::Malformed)?;
        if end > bundle.len() {
            return Err(Error::Truncated);
        }
        let enc = &bundle[cur..cur + enc_len];
        let ct = &bundle[cur + enc_len..end];
        if idx == slot_index {
            target = Some((kem_id, enc, ct));
        }
        cur = end;
    }
    if cur != bundle.len() {
        return Err(Error::Malformed);
    }
    let (kem_id, enc, ct) = target.ok_or(Error::Range)?;
    if kem_id != expected_kem.kem_id() {
        return Err(Error::Unauthorized);
    }
    let mut info = Vec::with_capacity(MULTI_PQ_INFO_PREFIX.len() + 2);
    info.extend_from_slice(MULTI_PQ_INFO_PREFIX);
    info.extend_from_slice(&(slot_index as u16).to_be_bytes());

    let pt = open(
        expected_kem,
        HpkeKdf::HkdfSha384,
        HpkeAead::Aes256Gcm,
        recipient_sk,
        enc,
        &info,
        context_aad,
        ct,
    )?;
    if pt.len() != 32 {
        return Err(Error::Malformed);
    }
    let mut master = [0u8; 32];
    master.copy_from_slice(&pt);
    super::types::nonzero(&master)?;
    Ok(master)
}
