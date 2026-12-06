//! X25519 adapter. Rejects the all-zero shared secret.

use core::fmt;
use subtle::ConstantTimeEq;
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::{Zeroize, ZeroizeOnDrop};

use super::errors::CryptoError;
use super::hybrid_kem::reject_weak_x25519_point;

#[derive(Zeroize, ZeroizeOnDrop)]
pub struct X25519Secret([u8; 32]);

impl fmt::Debug for X25519Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("X25519Secret([REDACTED])")
    }
}

impl X25519Secret {
    /// Wraps a raw X25519 secret.
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    fn secret(&self) -> StaticSecret {
        StaticSecret::from(self.0)
    }

    /// Derives the public key.
    pub fn public(&self) -> [u8; 32] {
        PublicKey::from(&self.secret()).to_bytes()
    }

    /// X25519 DH with `peer`; fails closed in constant time on low-order or all-zero output.
    pub fn diffie_hellman(&self, peer: &[u8; 32]) -> Result<[u8; 32], CryptoError> {
        reject_weak_x25519_point(peer)?;
        let peer_pk = PublicKey::from(*peer);
        let shared = self.secret().diffie_hellman(&peer_pk);
        let bytes = shared.to_bytes();
        if bool::from(bytes.ct_eq(&[0u8; 32])) {
            return Err(CryptoError::CryptoFailure);
        }
        Ok(bytes)
    }
}

/// Derives the public key from `secret` without holding a lease.
pub fn public_from_secret(secret: &[u8; 32]) -> [u8; 32] {
    X25519Secret::from_bytes(*secret).public()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agreement_is_symmetric() {
        let a = X25519Secret::from_bytes([1u8; 32]);
        let b = X25519Secret::from_bytes([2u8; 32]);
        let sa = a.diffie_hellman(&b.public()).unwrap();
        let sb = b.diffie_hellman(&a.public()).unwrap();
        assert_eq!(sa, sb);
    }
}
