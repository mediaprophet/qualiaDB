//! Default crypto and ZK proof methods for `Host`.

macro_rules! define_vibe_host_crypto_zk_methods {
    () => {
    // â”€â”€ Crypto operations (T-crypto) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

    /// Compute a cryptographic hash (T-crypto). The algorithm is one of
    /// "SHA-256", "SHA-512", "BLAKE3". The data is a String (UTF-8) or
    /// hex-encoded String. Returns a Record `{ algorithm, hex, bytes }`.
    /// Default: E702 (no crypto provider on this host).
    fn crypto_hash(
        &mut self,
        _algorithm: &str,
        _data: &str,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "crypto.hash not available on this host",
        ))
    }

    /// Derive a key using HKDF-SHA256 (T-crypto). Returns the derived
    /// key as a hex-encoded String. Default: E702.
    fn crypto_hkdf(
        &mut self,
        _ikm: &str,
        _info: &str,
        _length: u64,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "crypto.hkdf not available on this host",
        ))
    }

    /// AEAD encrypt (T-crypto). Returns a Record
    /// `{ algorithm, ciphertext_hex, tag_hex, nonce_hex }`.
    /// Default: E702.
    fn crypto_aead_encrypt(
        &mut self,
        _algorithm: &str,
        _key_hex: &str,
        _nonce_hex: &str,
        _plaintext: &str,
        _aad: &str,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "crypto.aead_encrypt not available on this host",
        ))
    }

    /// AEAD decrypt (T-crypto). Returns the plaintext as a String, or
    /// an error if decryption fails. Default: E702.
    fn crypto_aead_decrypt(
        &mut self,
        _algorithm: &str,
        _key_hex: &str,
        _nonce_hex: &str,
        _ciphertext_hex: &str,
        _tag_hex: &str,
        _aad: &str,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "crypto.aead_decrypt not available on this host",
        ))
    }

    /// Sign data with a key (T-crypto). The key_id identifies the key
    /// in the host's key vault. Returns a Record
    /// `{ key_id, signature_hex, algorithm }`. Default: E702.
    fn crypto_sign(&mut self, _key_id: &str, _data: &str, span: Span) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "crypto.sign not available on this host",
        ))
    }

    /// Verify a signature (T-crypto). Returns Bool. Default: E702.
    fn crypto_verify(
        &mut self,
        _key_id: &str,
        _data: &str,
        _signature_hex: &str,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "crypto.verify not available on this host",
        ))
    }

    /// Generate a new key (T-crypto). The algorithm is one of "Ed25519",
    /// "ML-DSA-65". Returns the key_id String. Default: E702.
    fn crypto_generate_key(&mut self, _algorithm: &str, span: Span) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "crypto.generate_key not available on this host",
        ))
    }

    // â”€â”€ ZK proof operations (zk-SNARKs) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

    /// Prove, in zero knowledge, that a private `value` satisfies
    /// `value >= threshold`. Returns a Record
    /// `{ proof_hex, vk_hex, proof_id, circuit_id }`.
    /// Default: E702 (no ZK proof system on this host).
    fn zk_prove_threshold(
        &mut self,
        _value: u64,
        _threshold: u64,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "zk.prove_threshold not available on this host",
        ))
    }

    /// Verify a ZK threshold proof against a public `threshold`.
    /// Returns Bool. Default: E702.
    fn zk_verify_threshold(
        &mut self,
        _proof_hex: &str,
        _vk_hex: &str,
        _threshold: u64,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "zk.verify_threshold not available on this host",
        ))
    }

    /// Prove, in zero knowledge, that a private `value` satisfies
    /// `lo <= value <= hi`. Returns a Record
    /// `{ proof_hex, vk_hex, proof_id, circuit_id }`.
    /// Default: E702.
    fn zk_prove_range(
        &mut self,
        _value: u64,
        _lo: u64,
        _hi: u64,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "zk.prove_range not available on this host",
        ))
    }

    /// Verify a ZK range proof against public bounds `lo` and `hi`.
    /// Returns Bool. Default: E702.
    fn zk_verify_range(
        &mut self,
        _proof_hex: &str,
        _vk_hex: &str,
        _lo: u64,
        _hi: u64,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "zk.verify_range not available on this host",
        ))
    }

    /// Prove a matrix multiplication: given public A, B, and claimed
    /// C = AÂ·B, prove the multiplication is correct without revealing
    /// the witness. Returns a Record `{ valid, result }`.
    /// Default: E702.
    fn zk_prove_matmul(
        &mut self,
        _m: u64,
        _k: u64,
        _n: u64,
        _a: &[i128],
        _b: &[i128],
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "zk.prove_matmul not available on this host",
        ))
    }

    /// List all registered ZK circuits. Returns a List of circuit IDs.
    /// Default: E702.
    fn zk_list_circuits(&mut self, span: Span) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "zk.list_circuits not available on this host",
        ))
    }

    };
}
