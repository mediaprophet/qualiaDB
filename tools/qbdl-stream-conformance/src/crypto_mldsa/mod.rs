#[path = "../../../../crates/qualia-core-db/src/crypto/network/mldsa/dispatch.rs"]
mod dispatch;
#[path = "../../../../crates/qualia-core-db/src/crypto/network/mldsa/validation.rs"]
mod validation;
#[path = "../../../../crates/qualia-core-db/src/crypto/network/mldsa/variant.rs"]
pub mod variant;
#[path = "../../../../crates/qualia-core-db/src/crypto/network/mldsa/legacy.rs"]
pub mod legacy;

pub use legacy::{generate_keypair, sign, verify};
