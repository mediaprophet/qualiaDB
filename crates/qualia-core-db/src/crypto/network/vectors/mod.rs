//! Official NIST ACVP / KAT suites, IETF X-Wing vectors, and CRY-02.12 independent vectors.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

mod cry02;
mod fips_kat;

pub use cry02::{oracle_transcript_digest, TEST_KEM_SS, TEST_X25519_SS};
