// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Post-quantum Rate-Limiting Nullifiers (RLN) over the Mersenne prime field `M31 = 2^31 - 1`.

use shake::digest::{ExtendableOutput, Update, XofReader};
use shake::Shake256;

use crate::abi::M31_PRIME;

/// A single linear Shamir share `(epoch_slot, x, y = a_0 + a_1 * x mod M31)`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct RlnShare {
    /// Discrete velocity epoch slot identifier.
    pub epoch_slot: u32,
    /// Transaction digest mapped into `M31`.
    pub x: u32,
    /// Linear polynomial evaluation `f_slot(x) mod M31`.
    pub y: u32,
}

/// Reduces a 64-bit unsigned integer modulo `M31_PRIME` (`2^31 - 1`).
#[inline]
pub const fn m31_reduce(x: u64) -> u32 {
    let p = M31_PRIME as u64;
    let first = (x & p) + (x >> 31);
    let second = (first & p) + (first >> 31);
    let r = second as u32;
    if r >= M31_PRIME {
        r - M31_PRIME
    } else {
        r
    }
}

/// Field addition in `M31`.
#[inline]
pub const fn m31_add(a: u32, b: u32) -> u32 {
    m31_reduce((a as u64) + (b as u64))
}

/// Field subtraction in `M31`.
#[inline]
pub const fn m31_sub(a: u32, b: u32) -> u32 {
    let ar = m31_reduce(a as u64);
    let br = m31_reduce(b as u64);
    if ar >= br {
        ar - br
    } else {
        M31_PRIME - (br - ar)
    }
}

/// Field multiplication in `M31`.
#[inline]
pub const fn m31_mul(a: u32, b: u32) -> u32 {
    m31_reduce((a as u64) * (b as u64))
}

/// Multiplicative inverse in `M31` via Fermat's Little Theorem (`a^(p - 2) mod p`).
///
/// Returns `None` when `a == 0 (mod M31_PRIME)`.
pub const fn m31_inv(a: u32) -> Option<u32> {
    let mut base = m31_reduce(a as u64);
    if base == 0 {
        return None;
    }
    let mut exp = M31_PRIME - 2;
    let mut acc = 1u32;
    while exp > 0 {
        if (exp & 1) != 0 {
            acc = m31_mul(acc, base);
        }
        exp >>= 1;
        if exp > 0 {
            base = m31_mul(base, base);
        }
    }
    Some(acc)
}

/// Deterministically maps a 32-byte transaction digest into an `M31` x-coordinate via `SHAKE-256`.
pub fn digest_to_m31_x(digest: &[u8; 32]) -> u32 {
    let mut hasher = Shake256::default();
    hasher.update(b"qualia-vault/rln-x/v1\0");
    hasher.update(digest);
    let mut reader = hasher.finalize_xof();
    let mut buf = [0u8; 8];
    reader.read(&mut buf);
    m31_reduce(u64::from_le_bytes(buf))
}

/// Derives the per-slot polynomial slope `a_1 = SHAKE-256(slash_key || epoch_slot) mod M31`.
pub fn derive_slot_slope(slash_key: u32, epoch_slot: u32) -> u32 {
    let canonical_key = m31_reduce(slash_key as u64);
    let mut hasher = Shake256::default();
    hasher.update(b"qualia-vault/rln-slope/v1\0");
    hasher.update(&canonical_key.to_le_bytes());
    hasher.update(&epoch_slot.to_le_bytes());
    let mut reader = hasher.finalize_xof();
    let mut buf = [0u8; 8];
    reader.read(&mut buf);
    m31_reduce(u64::from_le_bytes(buf))
}

/// Evaluates `y = slash_key + a_1 * x (mod M31)` for `(epoch_slot, msg_digest)`.
pub fn evaluate_rln_share(slash_key: u32, epoch_slot: u32, msg_digest: &[u8; 32]) -> RlnShare {
    let a0 = m31_reduce(slash_key as u64);
    let a1 = derive_slot_slope(a0, epoch_slot);
    let x = digest_to_m31_x(msg_digest);
    let y = m31_add(a0, m31_mul(a1, x));
    RlnShare { epoch_slot, x, y }
}

/// Returns `true` when two shares occupy the same `epoch_slot` with distinct `x` coordinates.
#[inline]
pub const fn is_same_slot_double_spend(s1: &RlnShare, s2: &RlnShare) -> bool {
    s1.epoch_slot == s2.epoch_slot && m31_reduce(s1.x as u64) != m31_reduce(s2.x as u64)
}

/// Recovers `slash_key = a_0` from two conflicting shares in the same `epoch_slot` via Lagrange interpolation.
///
/// Returns `None` if the shares belong to different slots or share the same `x (mod M31_PRIME)`.
pub const fn recover_slash_key(s1: &RlnShare, s2: &RlnShare) -> Option<u32> {
    if !is_same_slot_double_spend(s1, s2) {
        return None;
    }
    let dx = m31_sub(s2.x, s1.x);
    let inv_dx = match m31_inv(dx) {
        Some(v) => v,
        None => return None,
    };
    let dy = m31_sub(s2.y, s1.y);
    let slope = m31_mul(dy, inv_dx);
    Some(m31_sub(s1.y, m31_mul(slope, s1.x)))
}
