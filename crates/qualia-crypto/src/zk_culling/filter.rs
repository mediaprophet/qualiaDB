//! Tier-1 zero-heap `NQuin` sensitivity culling kernels and Groth16 proof-gated filtering.

use ark_bls12_381::Fr;

use qualia_core_types::NQuin;

use super::verifier::ZkAccessVerifier;
use super::ZkCullingError;

/// Sensitivity class `0`: publicly accessible `NQuin`s (context bits `[56..63]`).
pub const SENSITIVITY_PUBLIC: u8 = NQuin::SENSITIVITY_PUBLIC;
/// Sensitivity class `1`: restricted `NQuin`s requiring clearance >= 1.
pub const SENSITIVITY_RESTRICTED: u8 = NQuin::SENSITIVITY_RESTRICTED;
/// Sensitivity class `2`: classified `NQuin`s requiring clearance >= 2.
pub const SENSITIVITY_CLASSIFIED: u8 = NQuin::SENSITIVITY_CLASSIFIED;

/// Extract the 8-bit sensitivity class from `NQuin.context` bits `[56..63]`.
#[inline(always)]
pub fn quin_sensitivity(q: &NQuin) -> u8 {
    ((q.context >> 56) & 0xFF) as u8
}

/// Tier-1 zero-heap hot kernel: copy `NQuin`s whose sensitivity class is `<= max_clearance`
/// from `input` into caller-supplied `output`, stopping cleanly at `output.len()`.
///
/// Returns the number of `NQuin`s written into `output`. Performs zero heap allocations.
#[inline]
pub fn cull_quins_by_clearance(input: &[NQuin], output: &mut [NQuin], max_clearance: u8) -> usize {
    let cap = output.len();
    if cap == 0 {
        return 0;
    }
    let mut written = 0usize;
    for q in input {
        if quin_sensitivity(q) <= max_clearance {
            output[written] = *q;
            written += 1;
            if written == cap {
                break;
            }
        }
    }
    written
}

/// Unauthenticated Tier-1 zero-heap kernel admitting only `SENSITIVITY_PUBLIC` `NQuin`s.
#[inline]
pub fn cull_quins_public_only(input: &[NQuin], output: &mut [NQuin]) -> usize {
    cull_quins_by_clearance(input, output, SENSITIVITY_PUBLIC)
}

/// Fail-closed Groth16 proof-gated `NQuin` culling.
///
/// Verifies `proof_bytes` against `(policy_root, current_time, requested_clearance as u64)`
/// before touching `output`. If verification returns `Ok(false)` or `Err(_)`, `output` is left
/// completely unmodified (0 `NQuin`s written) and an `Err` is returned.
pub fn cull_quins_with_zk_proof(
    verifier: &ZkAccessVerifier,
    proof_bytes: &[u8],
    policy_root: Fr,
    current_time: u64,
    requested_clearance: u8,
    input: &[NQuin],
    output: &mut [NQuin],
) -> Result<usize, ZkCullingError> {
    let valid = verifier.verify_access(
        proof_bytes,
        policy_root,
        current_time,
        requested_clearance as u64,
    )?;
    if !valid {
        return Err(ZkCullingError::AccessDenied);
    }
    Ok(cull_quins_by_clearance(input, output, requested_clearance))
}
