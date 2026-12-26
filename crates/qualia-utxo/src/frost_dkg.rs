// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Stateful RFC 9591 `frost-secp256k1-tr` `t-of-n` distributed key generation (`dkg_part1`,
//! `dkg_part2`, `dkg_part3`), Round 1 / Round 2 signing coordinator, and 2-of-3 quorum helper.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use frost_secp256k1_tr as frost;
use frost::keys::dkg;
use frost::keys::{KeyPackage, PublicKeyPackage};
use frost::rand_core::{CryptoRng, RngCore};
use frost::{round1, round2, Identifier, SigningPackage};

use crate::frost_musig::FrostMuSigError;

/// Verified RFC 9591 `frost-secp256k1-tr` quorum signature bundle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrostQuorumSignature {
    pub verifying_key_bytes: Vec<u8>,
    pub signature_bytes: Vec<u8>,
    pub audit_digest: [u8; 32],
}

/// Participant state retained between DKG Round 1 (`dkg_part1`) and Round 2 (`dkg_part2`).
pub struct FrostDkgRound1State {
    pub identifier: Identifier,
    secret: dkg::round1::SecretPackage,
    pub package: dkg::round1::Package,
}

/// Participant state retained between DKG Round 2 (`dkg_part2`) and finalization (`dkg_part3`).
pub struct FrostDkgRound2State {
    pub identifier: Identifier,
    secret: dkg::round2::SecretPackage,
    pub round1_packages: BTreeMap<Identifier, dkg::round1::Package>,
    pub out_packages: BTreeMap<Identifier, dkg::round2::Package>,
}

/// Finalized long-lived key share and group public key package for a DKG participant.
pub struct FrostParticipantKeys {
    pub key_package: KeyPackage,
    pub pubkey_package: PublicKeyPackage,
}

fn participant_id(index_1_based: u16) -> Result<Identifier, FrostMuSigError> {
    if index_1_based == 0 { return Err(FrostMuSigError::InvalidParameters); }
    Identifier::try_from(index_1_based).map_err(|_| FrostMuSigError::InvalidParameters)
}

/// Executes FROST DKG Round 1 for participant `participant_index` (`1..=max_signers`).
pub fn dkg_part1<R: RngCore + CryptoRng>(
    participant_index: u16, max_signers: u16, min_signers: u16, rng: &mut R,
) -> Result<FrostDkgRound1State, FrostMuSigError> {
    if min_signers < 2 || min_signers > max_signers || participant_index == 0 || participant_index > max_signers {
        return Err(FrostMuSigError::InvalidParameters);
    }
    let identifier = participant_id(participant_index)?;
    let (secret, package) = dkg::part1(identifier, max_signers, min_signers, rng)
        .map_err(|_| FrostMuSigError::FrostProtocolFailed)?;
    Ok(FrostDkgRound1State { identifier, secret, package })
}

/// Executes FROST DKG Round 2 given broadcast Round 1 packages from all other participants.
pub fn dkg_part2(
    state: FrostDkgRound1State,
    other_round1_packages: &BTreeMap<Identifier, dkg::round1::Package>,
) -> Result<FrostDkgRound2State, FrostMuSigError> {
    if other_round1_packages.contains_key(&state.identifier) {
        return Err(FrostMuSigError::DuplicateParticipant);
    }
    let (secret, out_packages) = dkg::part2(state.secret, other_round1_packages)
        .map_err(|_| FrostMuSigError::FrostProtocolFailed)?;
    Ok(FrostDkgRound2State {
        identifier: state.identifier, secret,
        round1_packages: other_round1_packages.clone(), out_packages,
    })
}

/// Executes FROST DKG Round 3 given confidential Round 2 packages addressed to this participant.
pub fn dkg_part3(
    state: &FrostDkgRound2State,
    incoming_round2_packages: &BTreeMap<Identifier, dkg::round2::Package>,
) -> Result<FrostParticipantKeys, FrostMuSigError> {
    if incoming_round2_packages.contains_key(&state.identifier) {
        return Err(FrostMuSigError::DuplicateParticipant);
    }
    if incoming_round2_packages.len() != state.round1_packages.len() {
        return Err(FrostMuSigError::InsufficientParticipants);
    }
    let (key_package, pubkey_package) = dkg::part3(&state.secret, &state.round1_packages, incoming_round2_packages)
        .map_err(|_| FrostMuSigError::FrostProtocolFailed)?;
    Ok(FrostParticipantKeys { key_package, pubkey_package })
}

/// Generates a participant's Round 1 secret signing nonces and public commitments.
pub fn frost_round1_commit<R: RngCore + CryptoRng>(
    key_package: &KeyPackage, rng: &mut R,
) -> (round1::SigningNonces, round1::SigningCommitments) {
    round1::commit(key_package.signing_share(), rng)
}

/// Generates a participant's Round 2 signature share against the coordinator's `SigningPackage`.
pub fn frost_round2_sign(
    signing_package: &SigningPackage, nonces: &round1::SigningNonces, key_package: &KeyPackage,
) -> Result<round2::SignatureShare, FrostMuSigError> {
    round2::sign(signing_package, nonces, key_package).map_err(|_| FrostMuSigError::FrostProtocolFailed)
}

/// Stateful `t-of-n` FROST Round 1 / Round 2 signing coordinator.
pub struct FrostSigningCoordinator {
    message: [u8; 32],
    pubkey_package: PublicKeyPackage,
    min_signers: usize,
    commitments: BTreeMap<Identifier, round1::SigningCommitments>,
    shares: BTreeMap<Identifier, round2::SignatureShare>,
}

impl FrostSigningCoordinator {
    pub fn new(message: [u8; 32], pubkey_package: PublicKeyPackage, min_signers: u16) -> Result<Self, FrostMuSigError> {
        if min_signers < 2 { return Err(FrostMuSigError::InvalidParameters); }
        Ok(Self {
            message, pubkey_package, min_signers: usize::from(min_signers),
            commitments: BTreeMap::new(), shares: BTreeMap::new(),
        })
    }

    pub fn record_round1_commitment(
        &mut self, identifier: Identifier, commitment: round1::SigningCommitments,
    ) -> Result<(), FrostMuSigError> {
        if !self.pubkey_package.verifying_shares().contains_key(&identifier) {
            return Err(FrostMuSigError::UnknownParticipant);
        }
        if self.commitments.contains_key(&identifier) { return Err(FrostMuSigError::DuplicateParticipant); }
        self.commitments.insert(identifier, commitment);
        Ok(())
    }

    pub fn build_signing_package(&self) -> Result<SigningPackage, FrostMuSigError> {
        if self.commitments.len() < self.min_signers { return Err(FrostMuSigError::InsufficientParticipants); }
        Ok(SigningPackage::new(self.commitments.clone(), &self.message))
    }

    pub fn record_round2_share(
        &mut self, identifier: Identifier, share: round2::SignatureShare,
    ) -> Result<(), FrostMuSigError> {
        if !self.commitments.contains_key(&identifier) { return Err(FrostMuSigError::UnknownParticipant); }
        if self.shares.contains_key(&identifier) { return Err(FrostMuSigError::DuplicateParticipant); }
        self.shares.insert(identifier, share);
        Ok(())
    }

    pub fn aggregate_and_verify(&self) -> Result<FrostQuorumSignature, FrostMuSigError> {
        if self.shares.len() < self.min_signers || self.shares.len() != self.commitments.len() {
            return Err(FrostMuSigError::InsufficientParticipants);
        }
        let pkg = self.build_signing_package()?;
        let group_sig = frost::aggregate(&pkg, &self.shares, &self.pubkey_package)
            .map_err(|_| FrostMuSigError::FrostProtocolFailed)?;
        self.pubkey_package.verifying_key().verify(&self.message, &group_sig)
            .map_err(|_| FrostMuSigError::InvalidSignature)?;
        Ok(FrostQuorumSignature {
            verifying_key_bytes: self.pubkey_package.verifying_key().serialize().map_err(|_| FrostMuSigError::FrostProtocolFailed)?,
            signature_bytes: group_sig.serialize().map_err(|_| FrostMuSigError::FrostProtocolFailed)?,
            audit_digest: self.message,
        })
    }
}

/// Runs RFC 9591 `frost-secp256k1-tr` 2-of-3 dealer keygen, round1/round2 signing, aggregate, and verify.
pub fn frost_sign_and_verify_2_of_3<R: RngCore + CryptoRng>(
    audit_digest: [u8; 32], signer_indices: (usize, usize), rng: &mut R,
) -> Result<FrostQuorumSignature, FrostMuSigError> {
    if signer_indices.0 >= 3 || signer_indices.1 >= 3 || signer_indices.0 == signer_indices.1 {
        return Err(FrostMuSigError::InvalidSignerSelection);
    }
    let (shares, pubkey_package) = frost::keys::generate_with_dealer(3, 2, frost::keys::IdentifierList::Default, &mut *rng)
        .map_err(|_| FrostMuSigError::FrostProtocolFailed)?;
    let mut kps = Vec::with_capacity(3);
    for (_, ss) in shares { kps.push(KeyPackage::try_from(ss).map_err(|_| FrostMuSigError::FrostProtocolFailed)?); }
    let chosen = [&kps[signer_indices.0], &kps[signer_indices.1]];
    let mut coord = FrostSigningCoordinator::new(audit_digest, pubkey_package, 2)?;
    let mut nonces = Vec::with_capacity(2);
    for kp in chosen {
        let (n, c) = frost_round1_commit(kp, rng);
        coord.record_round1_commitment(*kp.identifier(), c)?;
        nonces.push((*kp.identifier(), n));
    }
    let pkg = coord.build_signing_package()?;
    for (kp, (id, n)) in chosen.iter().zip(nonces.iter()) {
        coord.record_round2_share(*id, frost_round2_sign(&pkg, n, kp)?)?;
    }
    coord.aggregate_and_verify()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frost_musig::nquin_audit_digest;
    use qualia_vault::NQuin;
    use shake::digest::{ExtendableOutput, Update, XofReader};

    struct ShakeRng(shake::Shake256Reader);
    impl RngCore for ShakeRng {
        fn next_u32(&mut self) -> u32 { let mut b = [0u8; 4]; self.fill_bytes(&mut b); u32::from_le_bytes(b) }
        fn next_u64(&mut self) -> u64 { let mut b = [0u8; 8]; self.fill_bytes(&mut b); u64::from_le_bytes(b) }
        fn fill_bytes(&mut self, dest: &mut [u8]) { self.0.read(dest); }
        fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), frost::rand_core::Error> { self.fill_bytes(dest); Ok(()) }
    }
    impl CryptoRng for ShakeRng {}

    fn seeded_rng(label: &[u8]) -> ShakeRng {
        let mut xof = shake::Shake256::default();
        xof.update(label);
        ShakeRng(xof.finalize_xof())
    }

    fn run_dkg_and_sign(n: u16, t: u16, signers_1_based: &[u16], digest: [u8; 32], seed: &[u8]) {
        let mut rng = seeded_rng(seed);
        let mut r1_states = Vec::new();
        let mut r1_pkgs = BTreeMap::new();
        for idx in 1..=n {
            let st = dkg_part1(idx, n, t, &mut rng).unwrap();
            r1_pkgs.insert(st.identifier, st.package.clone());
            r1_states.push(st);
        }
        let mut r2_states = Vec::new();
        for st in r1_states {
            let mut others = r1_pkgs.clone();
            others.remove(&st.identifier);
            r2_states.push(dkg_part2(st, &others).unwrap());
        }
        let mut keys_by_id = BTreeMap::new();
        let mut group_pkg = None;
        for st in &r2_states {
            let mut incoming = BTreeMap::new();
            for sender in &r2_states {
                if sender.identifier != st.identifier {
                    incoming.insert(sender.identifier, sender.out_packages[&st.identifier].clone());
                }
            }
            let pk = dkg_part3(st, &incoming).unwrap();
            if let Some(ref g) = group_pkg {
                assert_eq!(*g, pk.pubkey_package.verifying_key().serialize().unwrap());
            } else {
                group_pkg = Some(pk.pubkey_package.verifying_key().serialize().unwrap());
            }
            keys_by_id.insert(st.identifier, pk);
        }
        let first_id = participant_id(signers_1_based[0]).unwrap();
        let mut coord = FrostSigningCoordinator::new(digest, keys_by_id[&first_id].pubkey_package.clone(), t).unwrap();
        let mut nonces = Vec::new();
        for &idx in signers_1_based {
            let id = participant_id(idx).unwrap();
            let (nonce, commit) = frost_round1_commit(&keys_by_id[&id].key_package, &mut rng);
            coord.record_round1_commitment(id, commit).unwrap();
            nonces.push((id, nonce));
        }
        let pkg = coord.build_signing_package().unwrap();
        for (idx, (id, nonce)) in signers_1_based.iter().zip(nonces.iter()) {
            let id_chk = participant_id(*idx).unwrap();
            assert_eq!(*id, id_chk);
            let share = frost_round2_sign(&pkg, nonce, &keys_by_id[id].key_package).unwrap();
            coord.record_round2_share(*id, share).unwrap();
        }
        let qsig = coord.aggregate_and_verify().unwrap();
        assert_eq!(qsig.verifying_key_bytes, group_pkg.unwrap());
        let vk = frost::VerifyingKey::deserialize(&qsig.verifying_key_bytes).unwrap();
        let sig = frost::Signature::deserialize(&qsig.signature_bytes).unwrap();
        vk.verify(&digest, &sig).unwrap();
        assert!(vk.verify(&[0xFF; 32], &sig).is_err());
    }

    #[test]
    fn frost_dkg_2_of_3_and_3_of_5_and_threshold_enforcement() {
        let digest = nquin_audit_digest(&[
            NQuin { subject_id: 10, predicate_id: 20, object_id: 30, graph_context_id: 40, temporal_epoch: 50, flags_and_tier: 1 },
            NQuin { subject_id: 11, predicate_id: 21, object_id: 31, graph_context_id: 40, temporal_epoch: 51, flags_and_tier: 1 },
        ]);
        run_dkg_and_sign(3, 2, &[1, 3], digest, b"qualia-utxo/frost-dkg-2of3/v1");
        run_dkg_and_sign(5, 3, &[2, 4, 5], digest, b"qualia-utxo/frost-dkg-3of5/v1");
        let mut rng = seeded_rng(b"qualia-utxo/frost-dealer-2of3/v1");
        assert!(frost_sign_and_verify_2_of_3(digest, (0, 2), &mut rng).is_ok());
        assert_eq!(frost_sign_and_verify_2_of_3(digest, (1, 1), &mut rng), Err(FrostMuSigError::InvalidSignerSelection));
        assert_eq!(dkg_part1(1, 2, 3, &mut rng).err(), Some(FrostMuSigError::InvalidParameters));
    }
}
