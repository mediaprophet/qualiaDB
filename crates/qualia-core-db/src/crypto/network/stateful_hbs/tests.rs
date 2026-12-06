//! Unit tests for RFC 8554 stateful HBS, monotonic persistence, rollback, and exhaustion.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::*;
use crate::crypto::network::errors::CryptoError;

#[derive(Clone)]
struct MemStore(u64);
impl MonotonicLeafStore for MemStore {
    fn current_index(&self) -> Result<u64, CryptoError> {
        Ok(self.0)
    }
    fn reserve_next_index(&mut self, min_idx: u64, max: u64) -> Result<u64, CryptoError> {
        if self.0 < min_idx {
            return Err(CryptoError::StaleGeneration);
        }
        if self.0 >= max {
            return Err(CryptoError::BudgetExhausted);
        }
        let r = self.0;
        self.0 += 1;
        Ok(r)
    }
}

#[test]
fn lms_sign_verify_exhaust_and_rollback() {
    let seed = [0x42u8; 32];
    let (mut signer, pk) =
        StatefulHbsSigner::from_seed(StatefulHbsVariant::LmsSha256H5, &seed, MemStore(0)).unwrap();
    for i in 0..32u64 {
        let msg = format!("msg-{i}");
        let sig = signer.sign(msg.as_bytes()).unwrap();
        assert_eq!(sig.leaf_index(), i);
        assert!(pk.verify(msg.as_bytes(), &sig).is_ok());
        if i == 0 {
            assert_eq!(pk.verify(b"msg-tampered", &sig), Err(CryptoError::Unauthorized));
        }
    }
    assert_eq!(signer.remaining_leaves().unwrap(), 0);
    assert_eq!(signer.sign(b"overflow"), Err(CryptoError::BudgetExhausted));

    // Rollback check fails closed
    assert_eq!(
        StatefulHbsSigner::load_with_store(
            StatefulHbsVariant::LmsSha256H5,
            &seed,
            5,
            MemStore(2)
        )
        .err(),
        Some(CryptoError::StaleGeneration)
    );
}
