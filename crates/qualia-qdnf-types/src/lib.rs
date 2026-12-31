// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-dependency `#![no_std]` core QDNF wire, lease, authority-policy, and
//! handshake state types shared between `qualia-crypto` and `qualia-core-db`.

#![no_std]

pub mod errors;
pub mod handles;
pub mod handshake;
pub mod incarnation;
pub mod leases;
pub mod policy;
pub mod types;

pub use errors::QdnfError;
pub use handles::{BufferLease, LeaseHandle};
pub use handshake::{
    HandshakeState, InitiatorShare, ResponderShare, FORBIDDEN_ZERO_RTT, ML_KEM_768_CT_LEN,
    ML_KEM_768_PK_LEN, X25519_LEN,
};
pub use incarnation::CanonicalIncarnation;
pub use leases::{LeaseTable, LEASE_SLOTS};
pub use policy::{
    admit_service, bootstrap_admit, collapse_to_trusted_peer, evaluate_precedence, CachedGrant,
    CompensationClass, ContactState, IndependentFacts, ObservationQuality, Plane, PolicyOutcome,
    ResourceKind, TemporalGrant,
};
pub use types::{
    DniCoordinate, FlowId, Generation, LinkId, ObservedLocator, OperationId, ProfileId, QHashIndex,
    ScopeEpoch, Sequence, StrongDigest,
};
