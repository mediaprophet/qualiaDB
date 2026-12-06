//! Credential transport codecs (from `0.0.19-g3-cbor-ld`) — encode/decode a
//! [`Credential`] to alternative carriers. Uses the unified
//! `Credential` type from the parent module (the branch's duplicate was dropped).

use super::Credential;

#[derive(Debug)]
pub enum CodecError {
    SerializationError(String),
}

/// Encode/decode a Verifiable Credential to/from a transport representation.
pub trait CredentialCodec {
    /// Encodes a credential.
    fn encode(&self, credential: &Credential) -> Result<Vec<u8>, CodecError>;
    /// Decodes a credential.
    fn decode(&self, payload: &[u8]) -> Result<Credential, CodecError>;
}

/// OpenBadges v3 carrier: adds the OB context + type, then JSON-encodes.
pub struct OpenBadgeCodec;

const OB_CONTEXT: &str = "https://purl.imsglobal.org/spec/ob/v3p0/context-3.0.3.json";

impl CredentialCodec for OpenBadgeCodec {
    /// Encodes a credential.
    fn encode(&self, credential: &Credential) -> Result<Vec<u8>, CodecError> {
        let mut c = credential.clone();
        if !c.context.iter().any(|s| s == OB_CONTEXT) {
            c.context.push(OB_CONTEXT.to_string());
        }
        if !c.types.iter().any(|s| s == "OpenBadgeCredential") {
            c.types.push("OpenBadgeCredential".to_string());
        }
        serde_json::to_vec(&c)
            .map_err(|e| CodecError::SerializationError(format!("OpenBadge encoding failed: {e}")))
    }

    /// Decodes a credential.
    fn decode(&self, payload: &[u8]) -> Result<Credential, CodecError> {
        let credential: Credential = serde_json::from_slice(payload).map_err(|e| {
            CodecError::SerializationError(format!("OpenBadge decoding failed: {e}"))
        })?;
        if !credential.types.iter().any(|s| s == "OpenBadgeCredential") {
            return Err(CodecError::SerializationError(
                "Not a valid OpenBadgeCredential".to_string(),
            ));
        }
        Ok(credential)
    }
}

/// PDF carrier: embeds the credential JSON as a `/Metadata` stream in a minimal PDF.
pub struct PdfCodec;

impl CredentialCodec for PdfCodec {
    /// Encodes a credential.
    fn encode(&self, credential: &Credential) -> Result<Vec<u8>, CodecError> {
        let json = serde_json::to_string(credential)
            .map_err(|e| CodecError::SerializationError(format!("PDF encoding failed: {e}")))?;

        let mut pdf = Vec::new();
        pdf.extend_from_slice(b"%PDF-1.7\n");
        pdf.extend_from_slice(b"%\xE2\xE3\xCF\xD3\n");
        pdf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
        pdf.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n");
        pdf.extend_from_slice(b"3 0 obj\n");
        pdf.extend_from_slice(
            format!(
                "<< /Type /Metadata /Subtype /XML /Length {} >>\n",
                json.len()
            )
            .as_bytes(),
        );
        pdf.extend_from_slice(b"stream\n");
        pdf.extend_from_slice(json.as_bytes());
        pdf.extend_from_slice(b"\nendstream\nendobj\n");
        pdf.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n0000000015 00000 n \n0000000066 00000 n \n0000000125 00000 n \n");
        pdf.extend_from_slice(b"trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n250\n%%EOF\n");
        Ok(pdf)
    }

    /// Decodes a credential.
    fn decode(&self, payload: &[u8]) -> Result<Credential, CodecError> {
        let s = String::from_utf8_lossy(payload);
        if let Some(start) = s.find("stream\n{") {
            let json_start = start + 7;
            if let Some(end) = s[json_start..].find("\nendstream") {
                return serde_json::from_str(&s[json_start..json_start + end]).map_err(|e| {
                    CodecError::SerializationError(format!("PDF decoding failed: {e}"))
                });
            }
        }
        Err(CodecError::SerializationError(
            "Could not locate VC in PDF payload".to_string(),
        ))
    }
}

/// Strict RFC 8949 §4.2.1 Deterministic CBOR-LD codec for Verifiable Credentials.
///
/// Guarantees byte-identical output independent of `HashMap` iteration order,
/// and rejects indefinite-length items, unsorted/duplicate map keys, non-minimal
/// integers, oversized length claims, and trailing garbage bytes fail-closed.
pub struct CborLdCodec;

/// Alias for [`CborLdCodec`].
pub type DeterministicCborLdCodec = CborLdCodec;

const MAX_CBORLD_ITEM_LEN: usize = 256 * 1024;

fn put_cbor_head(out: &mut Vec<u8>, major: u8, val: u64) {
    let m = major << 5;
    if val < 24 {
        out.push(m | (val as u8));
    } else if val <= u8::MAX as u64 {
        out.push(m | 24);
        out.push(val as u8);
    } else if val <= u16::MAX as u64 {
        out.push(m | 25);
        out.extend_from_slice(&(val as u16).to_be_bytes());
    } else if val <= u32::MAX as u64 {
        out.push(m | 26);
        out.extend_from_slice(&(val as u32).to_be_bytes());
    } else {
        out.push(m | 27);
        out.extend_from_slice(&val.to_be_bytes());
    }
}

fn put_cbor_text(out: &mut Vec<u8>, s: &str) {
    put_cbor_head(out, 3, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}

fn put_cbor_bytes(out: &mut Vec<u8>, b: &[u8]) {
    put_cbor_head(out, 2, b.len() as u64);
    out.extend_from_slice(b);
}

/// RFC 8949 §4.2.1 canonical map-key comparison: shorter encoded byte length first,
/// then lexicographical UTF-8 order.
fn canonical_key_cmp(a: &str, b: &str) -> core::cmp::Ordering {
    a.len().cmp(&b.len()).then_with(|| a.as_bytes().cmp(b.as_bytes()))
}

struct CborLdReader<'a> {
    src: &'a [u8],
    pos: usize,
}

impl<'a> CborLdReader<'a> {
    fn new(src: &'a [u8]) -> Self {
        Self { src, pos: 0 }
    }

    fn read_head(&mut self) -> Result<(u8, u64), CodecError> {
        let first = *self
            .src
            .get(self.pos)
            .ok_or_else(|| CodecError::SerializationError("truncated CBOR-LD".into()))?;
        self.pos += 1;
        let major = first >> 5;
        let info = first & 0x1F;
        let val = match info {
            0..=23 => info as u64,
            24 => {
                let b = *self
                    .src
                    .get(self.pos)
                    .ok_or_else(|| CodecError::SerializationError("truncated u8".into()))?;
                self.pos += 1;
                if b < 24 {
                    return Err(CodecError::SerializationError("non-minimal u8".into()));
                }
                b as u64
            }
            25 => {
                let sl = self
                    .src
                    .get(self.pos..self.pos + 2)
                    .ok_or_else(|| CodecError::SerializationError("truncated u16".into()))?;
                self.pos += 2;
                let v = u16::from_be_bytes(sl.try_into().unwrap());
                if v <= u8::MAX as u16 {
                    return Err(CodecError::SerializationError("non-minimal u16".into()));
                }
                v as u64
            }
            26 => {
                let sl = self
                    .src
                    .get(self.pos..self.pos + 4)
                    .ok_or_else(|| CodecError::SerializationError("truncated u32".into()))?;
                self.pos += 4;
                let v = u32::from_be_bytes(sl.try_into().unwrap());
                if v <= u16::MAX as u32 {
                    return Err(CodecError::SerializationError("non-minimal u32".into()));
                }
                v as u64
            }
            27 => {
                let sl = self
                    .src
                    .get(self.pos..self.pos + 8)
                    .ok_or_else(|| CodecError::SerializationError("truncated u64".into()))?;
                self.pos += 8;
                let v = u64::from_be_bytes(sl.try_into().unwrap());
                if v <= u32::MAX as u64 {
                    return Err(CodecError::SerializationError("non-minimal u64".into()));
                }
                v
            }
            _ => {
                return Err(CodecError::SerializationError(
                    "indefinite-length or reserved CBOR-LD item rejected".into(),
                ))
            }
        };
        Ok((major, val))
    }

    fn read_text(&mut self) -> Result<String, CodecError> {
        let (major, len_u64) = self.read_head()?;
        if major != 3 || len_u64 > MAX_CBORLD_ITEM_LEN as u64 {
            return Err(CodecError::SerializationError("invalid CBOR-LD text".into()));
        }
        let len = len_u64 as usize;
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| CodecError::SerializationError("length overflow".into()))?;
        let slice = self
            .src
            .get(self.pos..end)
            .ok_or_else(|| CodecError::SerializationError("truncated text".into()))?;
        self.pos = end;
        String::from_utf8(slice.to_vec())
            .map_err(|_| CodecError::SerializationError("invalid UTF-8".into()))
    }

    fn read_bytes(&mut self) -> Result<Vec<u8>, CodecError> {
        let (major, len_u64) = self.read_head()?;
        if major != 2 || len_u64 > MAX_CBORLD_ITEM_LEN as u64 {
            return Err(CodecError::SerializationError("invalid CBOR-LD bytes".into()));
        }
        let len = len_u64 as usize;
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| CodecError::SerializationError("length overflow".into()))?;
        let slice = self
            .src
            .get(self.pos..end)
            .ok_or_else(|| CodecError::SerializationError("truncated bytes".into()))?;
        self.pos = end;
        Ok(slice.to_vec())
    }

    fn read_text_array(&mut self) -> Result<Vec<String>, CodecError> {
        let (major, count_u64) = self.read_head()?;
        if major != 4 || count_u64 > 1024 {
            return Err(CodecError::SerializationError("invalid CBOR-LD array".into()));
        }
        let mut out = Vec::with_capacity(count_u64 as usize);
        for _ in 0..count_u64 {
            out.push(self.read_text()?);
        }
        Ok(out)
    }

    fn read_sorted_map_len(&mut self) -> Result<usize, CodecError> {
        let (major, count_u64) = self.read_head()?;
        if major != 5 || count_u64 > 1024 {
            return Err(CodecError::SerializationError("invalid CBOR-LD map".into()));
        }
        Ok(count_u64 as usize)
    }

    fn read_proof(&mut self) -> Result<super::Proof, CodecError> {
        let count = self.read_sorted_map_len()?;
        if count != 5 {
            return Err(CodecError::SerializationError("invalid proof map len".into()));
        }
        let mut prev_key: Option<String> = None;
        let mut proof_type = None;
        let mut created = None;
        let mut verification_method = None;
        let mut proof_purpose = None;
        let mut proof_value = None;

        for _ in 0..count {
            let k = self.read_text()?;
            if let Some(ref prev) = prev_key {
                if canonical_key_cmp(prev, &k) != core::cmp::Ordering::Less {
                    return Err(CodecError::SerializationError("unsorted/duplicate proof key".into()));
                }
            }
            match k.as_str() {
                "type" => proof_type = Some(self.read_text()?),
                "created" => created = Some(self.read_text()?),
                "proofValue" => {
                    let sig_bytes = self.read_bytes()?;
                    proof_value = Some(crate::crypto::fiduciary_crypto::MlDsaSignature {
                        sig_bytes,
                    });
                }
                "proofPurpose" => proof_purpose = Some(self.read_text()?),
                "verificationMethod" => verification_method = Some(self.read_text()?),
                _ => return Err(CodecError::SerializationError("unknown proof key".into())),
            }
            prev_key = Some(k);
        }

        Ok(super::Proof {
            proof_type: proof_type.ok_or_else(|| CodecError::SerializationError("missing type".into()))?,
            created: created.ok_or_else(|| CodecError::SerializationError("missing created".into()))?,
            verification_method: verification_method.ok_or_else(|| CodecError::SerializationError("missing verificationMethod".into()))?,
            proof_purpose: proof_purpose.ok_or_else(|| CodecError::SerializationError("missing proofPurpose".into()))?,
            proof_value: proof_value.ok_or_else(|| CodecError::SerializationError("missing proofValue".into()))?,
        })
    }
}

impl CredentialCodec for CborLdCodec {
    fn encode(&self, credential: &Credential) -> Result<Vec<u8>, CodecError> {
        let mut out = Vec::with_capacity(512);
        let top_fields = if credential.proof.is_some() { 7 } else { 6 };
        put_cbor_head(&mut out, 5, top_fields);

        // RFC 8949 §4.2.1 canonical order (length first, then lexicographical):
        // "id"(2), "type"(4), "proof"(5, optional), "issuer"(6), "@context"(8), "issuanceDate"(12), "credentialSubject"(17)
        put_cbor_text(&mut out, "id");
        put_cbor_text(&mut out, &credential.id);

        put_cbor_text(&mut out, "type");
        put_cbor_head(&mut out, 4, credential.types.len() as u64);
        for t in &credential.types {
            put_cbor_text(&mut out, t);
        }

        if let Some(ref p) = credential.proof {
            put_cbor_text(&mut out, "proof");
            put_cbor_head(&mut out, 5, 5);
            // Canonical key order: "type"(4), "created"(7), "proofValue"(10), "proofPurpose"(12), "verificationMethod"(18)
            put_cbor_text(&mut out, "type");
            put_cbor_text(&mut out, &p.proof_type);
            put_cbor_text(&mut out, "created");
            put_cbor_text(&mut out, &p.created);
            put_cbor_text(&mut out, "proofValue");
            put_cbor_bytes(&mut out, &p.proof_value.sig_bytes);
            put_cbor_text(&mut out, "proofPurpose");
            put_cbor_text(&mut out, &p.proof_purpose);
            put_cbor_text(&mut out, "verificationMethod");
            put_cbor_text(&mut out, &p.verification_method);
        }

        put_cbor_text(&mut out, "issuer");
        put_cbor_text(&mut out, &credential.issuer);

        put_cbor_text(&mut out, "@context");
        put_cbor_head(&mut out, 4, credential.context.len() as u64);
        for c in &credential.context {
            put_cbor_text(&mut out, c);
        }

        put_cbor_text(&mut out, "issuanceDate");
        put_cbor_text(&mut out, &credential.issuance_date);

        put_cbor_text(&mut out, "credentialSubject");
        let mut sorted_subject: Vec<(&String, &String)> = credential.credential_subject.iter().collect();
        sorted_subject.sort_by(|(a, _), (b, _)| canonical_key_cmp(a, b));
        put_cbor_head(&mut out, 5, sorted_subject.len() as u64);
        for (k, v) in sorted_subject {
            put_cbor_text(&mut out, k);
            put_cbor_text(&mut out, v);
        }

        Ok(out)
    }

    fn decode(&self, payload: &[u8]) -> Result<Credential, CodecError> {
        let mut r = CborLdReader::new(payload);
        let count = r.read_sorted_map_len()?;
        if count != 6 && count != 7 {
            return Err(CodecError::SerializationError("invalid credential map len".into()));
        }

        let mut prev_key: Option<String> = None;
        let mut id = None;
        let mut types = None;
        let mut proof = None;
        let mut issuer = None;
        let mut context = None;
        let mut issuance_date = None;
        let mut credential_subject = None;

        for _ in 0..count {
            let k = r.read_text()?;
            if let Some(ref prev) = prev_key {
                if canonical_key_cmp(prev, &k) != core::cmp::Ordering::Less {
                    return Err(CodecError::SerializationError(
                        "non-canonical or duplicate CBOR-LD map key".into(),
                    ));
                }
            }
            match k.as_str() {
                "id" => id = Some(r.read_text()?),
                "type" => types = Some(r.read_text_array()?),
                "proof" => proof = Some(r.read_proof()?),
                "issuer" => issuer = Some(r.read_text()?),
                "@context" => context = Some(r.read_text_array()?),
                "issuanceDate" => issuance_date = Some(r.read_text()?),
                "credentialSubject" => {
                    let sub_len = r.read_sorted_map_len()?;
                    let mut map = std::collections::HashMap::with_capacity(sub_len);
                    let mut sub_prev: Option<String> = None;
                    for _ in 0..sub_len {
                        let sk = r.read_text()?;
                        if let Some(ref sp) = sub_prev {
                            if canonical_key_cmp(sp, &sk) != core::cmp::Ordering::Less {
                                return Err(CodecError::SerializationError(
                                    "non-canonical credentialSubject key order".into(),
                                ));
                            }
                        }
                        let sv = r.read_text()?;
                        map.insert(sk.clone(), sv);
                        sub_prev = Some(sk);
                    }
                    credential_subject = Some(map);
                }
                _ => return Err(CodecError::SerializationError("unknown credential key".into())),
            }
            prev_key = Some(k);
        }

        if r.pos != r.src.len() {
            return Err(CodecError::SerializationError("trailing bytes after CBOR-LD".into()));
        }

        Ok(Credential {
            context: context.ok_or_else(|| CodecError::SerializationError("missing @context".into()))?,
            id: id.ok_or_else(|| CodecError::SerializationError("missing id".into()))?,
            types: types.ok_or_else(|| CodecError::SerializationError("missing type".into()))?,
            issuer: issuer.ok_or_else(|| CodecError::SerializationError("missing issuer".into()))?,
            issuance_date: issuance_date
                .ok_or_else(|| CodecError::SerializationError("missing issuanceDate".into()))?,
            credential_subject: credential_subject
                .ok_or_else(|| CodecError::SerializationError("missing credentialSubject".into()))?,
            proof,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn test_credential() -> Credential {
        let mut subject = HashMap::new();
        subject.insert("id".to_string(), "did:example:123".to_string());
        subject.insert("achievement".to_string(), "Course Completion".to_string());
        Credential {
            context: vec!["https://www.w3.org/2018/credentials/v1".to_string()],
            id: "http://example.edu/credentials/3732".to_string(),
            types: vec!["VerifiableCredential".to_string()],
            issuer: "https://example.edu/issuers/565049".to_string(),
            issuance_date: "2010-01-01T19:23:24Z".to_string(),
            credential_subject: subject,
            proof: None,
        }
    }

    #[test]
    fn openbadge_roundtrip() {
        let codec = OpenBadgeCodec;
        let cred = test_credential();
        let encoded = codec.encode(&cred).expect("encode");
        let decoded = codec.decode(&encoded).expect("decode");
        assert!(decoded.types.iter().any(|s| s == "OpenBadgeCredential"));
        assert!(decoded.context.iter().any(|s| s == OB_CONTEXT));
        assert_eq!(decoded.id, cred.id);
    }

    #[test]
    fn pdf_roundtrip() {
        let codec = PdfCodec;
        let cred = test_credential();
        let encoded = codec.encode(&cred).expect("encode");
        assert!(encoded.starts_with(b"%PDF-1.7"));
        assert!(encoded.ends_with(b"%%EOF\n"));
        let decoded = codec.decode(&encoded).expect("decode");
        assert_eq!(decoded.id, cred.id);
        assert_eq!(decoded.issuer, cred.issuer);
    }
}
