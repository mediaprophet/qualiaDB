// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Post-quantum width-4 24-round Hades/Poseidon-M31 (`R_f = 8`, `R_p = 16`, `S(z) = z^5`,
//! Davies-Meyer) arithmetic circuit over `GF(M31_PRIME)` for 3-party ZKBoo RLN opening proofs.

use zeroize::Zeroize;

use crate::abi::M31_PRIME;
use crate::ct_eq_16;
use crate::rln::{m31_add, m31_mul, m31_reduce, RlnShare};

/// Secret witness field count: `[a0, a0_inv, k0, k1, k2, k3, a1_inv]`.
pub const RLN_ZK_WITNESS_LEN: usize = 7;
/// Full rounds per Poseidon-M31 permutation (`4` initial + `4` final).
pub const POSEIDON_FULL_ROUNDS: usize = 8;
/// Partial rounds per Poseidon-M31 permutation (`16` middle rounds with `S(z) = z^5` on lane 0).
pub const POSEIDON_PARTIAL_ROUNDS: usize = 16;
/// Total rounds per Poseidon-M31 permutation (`R_f + R_p = 24`, algebraic degree `5^24 > 2^55`).
pub const POSEIDON_TOTAL_ROUNDS: usize = POSEIDON_FULL_ROUNDS + POSEIDON_PARTIAL_ROUNDS;
/// Multiplication gates per width-4 Poseidon-M31 permutation (`(8*4 + 16*1) * 3 = 144`).
pub const POSEIDON_PERM_MULTS: usize = (POSEIDON_FULL_ROUNDS * 4 + POSEIDON_PARTIAL_ROUNDS) * 3;
/// Total `GF(M31_PRIME)` multiplication gates per circuit eval (`1 + 144 + 144 + 1 + 144 = 434`).
pub const RLN_ZK_MULTS: usize = 1 + 3 * POSEIDON_PERM_MULTS + 1;
/// Total public output field elements: `[1, c0[0..4], 1, c1[0..4], share.y]`.
pub const RLN_ZK_OUT_LEN: usize = 11;

/// Provably MDS circulant `4x4` linear layer over `GF(M31_PRIME)` (`det = -35 mod M31_PRIME`).
/// All 69 square minors (`1x1..=4x4`) are non-zero mod `M31_PRIME` and cost 0 MPC mults.
pub const MDS_4X4: [[u32; 4]; 4] = [
    [2, 3, 1, 1],
    [1, 2, 3, 1],
    [1, 1, 2, 3],
    [3, 1, 1, 2],
];

/// Domain tag binding canonical 32-byte `c0` session anchors (Poseidon-M31 v3).
pub(crate) const ANCHOR_C0_TAG: &[u8] = b"qualia-vault/rln-c0-anchor/v3\0";
/// Domain tag binding canonical 32-byte `c1` per-slot commitments (Poseidon-M31 v3).
pub(crate) const ANCHOR_C1_TAG: &[u8] = b"qualia-vault/rln-c1-commit/v3\0";

/// 288 pairwise-distinct NUMS `BLAKE3`-derived round constants in `1..M31_PRIME`
/// (`BLAKE3("qualia-vault/poseidon-m31/rc-{c0,slope,c1}/v1\0" || round || lane || ctr)`).
const RC_C0: [[u32; 4]; POSEIDON_TOTAL_ROUNDS] = [
    [0x56CDCCA2, 0x637051C0, 0x3AF865DF, 0x30EF866B], [0x290EDF6E, 0x2E109EA6, 0x09F9E3E3, 0x3B0454DF],
    [0x20FB141B, 0x3796292B, 0x0ED1BAA2, 0x188BFD27], [0x21624B59, 0x5124D894, 0x0C0F4E8E, 0x3C0B3FD8],
    [0x622CF5A5, 0x347043A8, 0x3F974A6C, 0x7EE0D33C], [0x5236F396, 0x7CC036AC, 0x23EEEAE8, 0x18B6732F],
    [0x23ABBE9A, 0x7FD682EE, 0x6A8BA626, 0x0B4262C8], [0x1ED6AC2E, 0x0234F087, 0x4A8D0CAD, 0x68FBD522],
    [0x5BB810C6, 0x69535DFD, 0x7BD4A040, 0x3A549C6F], [0x4335DFA1, 0x115C8689, 0x62EB1F83, 0x4FAA8065],
    [0x64F8949F, 0x6BAB2B49, 0x35F7FE97, 0x6239AC87], [0x6A05E5CE, 0x1C167E56, 0x284F508C, 0x69D60C10],
    [0x61EBCF18, 0x0808D22A, 0x4D96FA6A, 0x25B7501A], [0x391BF006, 0x6D397821, 0x4B740919, 0x23F52801],
    [0x10E2ECBE, 0x3A0F808E, 0x2056AE3F, 0x2CD42733], [0x5B539502, 0x66A5CDF8, 0x388EF4A0, 0x2B607AF8],
    [0x4D83E19B, 0x04C874BC, 0x35DE11AD, 0x2B27723C], [0x4CD002B7, 0x57B6151E, 0x47A6E3BF, 0x6F06CC53],
    [0x3F83F00D, 0x5A86C701, 0x11C845DA, 0x5E85CDA8], [0x259E772D, 0x5A19B6FE, 0x3D9968A7, 0x48B770E3],
    [0x02C1D6EB, 0x4F5D8F24, 0x217F1491, 0x6A1EA77D], [0x300351DF, 0x42DA82EC, 0x7CF05792, 0x797F0182],
    [0x7F7AF6D0, 0x338F4C35, 0x0E64C85A, 0x4463966C], [0x06ABE264, 0x3C9FE643, 0x71BDA221, 0x1F9A7050],
];
const RC_SLOPE: [[u32; 4]; POSEIDON_TOTAL_ROUNDS] = [
    [0x7052E1D7, 0x6CDA5065, 0x23584AB2, 0x7DDE5717], [0x4444BE5B, 0x6A018FC2, 0x678CE2C6, 0x603318A9],
    [0x564705B8, 0x1B0D9866, 0x78E4FD8B, 0x75C32250], [0x7D2F1AD6, 0x4FAE4C20, 0x1499C349, 0x6DF57620],
    [0x3E423176, 0x2724198A, 0x6F9075FD, 0x5534F6B4], [0x2E41FEA5, 0x72C3A5D1, 0x3A64EFDE, 0x01374F99],
    [0x09977FA3, 0x69AC823E, 0x173C55AF, 0x587FBBEE], [0x00CD870C, 0x19608C0B, 0x5C39387D, 0x63DC2C43],
    [0x09E34320, 0x29BECF2B, 0x58B9D031, 0x1B04ECEA], [0x66AB137B, 0x5192B45C, 0x5DB116B5, 0x46900FBA],
    [0x1961CEB9, 0x269FD9CB, 0x04DCDE4C, 0x3ED339A9], [0x7918F189, 0x7FD694E0, 0x0AB4CF76, 0x7EF102BE],
    [0x2925C177, 0x5FF3097C, 0x012306FC, 0x5332ABF7], [0x37EE27C3, 0x2DFA4E26, 0x7D255BF3, 0x6C69F422],
    [0x4B35D00E, 0x28281705, 0x79AF6BE2, 0x2DB9D1EE], [0x6E6D88BC, 0x49D54F5E, 0x0309C9A5, 0x71855D44],
    [0x03439941, 0x4FE63E5E, 0x53E4FCBA, 0x6365D560], [0x766A9253, 0x39AB0B35, 0x2E97E8F7, 0x7AF42690],
    [0x43B8BA3D, 0x7980ACFA, 0x2AF05143, 0x39BD05EE], [0x38F7AB65, 0x3BE73E21, 0x0A4EBC80, 0x5B3335A2],
    [0x267DF7F7, 0x76997F0D, 0x5C196E62, 0x45537DCF], [0x6A6F58EE, 0x49E0DB67, 0x04E65755, 0x424C1675],
    [0x3FAB022A, 0x507A73D6, 0x74784018, 0x7D3FC759], [0x60FAC9DF, 0x4F55E75E, 0x028FA60D, 0x44AC1D21],
];
const RC_C1: [[u32; 4]; POSEIDON_TOTAL_ROUNDS] = [
    [0x425A3C9C, 0x2F78FBD8, 0x49FF6828, 0x67BB82B1], [0x0F0B926E, 0x4276E5AA, 0x58435153, 0x044ACD03],
    [0x2AEB984C, 0x17FB7BD7, 0x40632346, 0x5636CA81], [0x7492366D, 0x358091CD, 0x5587B13C, 0x7B0FE671],
    [0x2C632BD0, 0x11C16AFE, 0x596B833F, 0x1BC17D70], [0x28DEBD3E, 0x64BCD9EE, 0x5CFFB97E, 0x5ED26688],
    [0x5247226C, 0x6798C9E4, 0x2B16416E, 0x4C48BD37], [0x408F6818, 0x29DA2A23, 0x2EDBB71A, 0x35C5049B],
    [0x797F9F83, 0x171BE031, 0x6A9B8763, 0x19563990], [0x061E8560, 0x2413F2DE, 0x0E354DE2, 0x3500B2B0],
    [0x49F82D20, 0x45F3BE71, 0x13F44012, 0x0D9B7D25], [0x0EBC088B, 0x30443F07, 0x3360087B, 0x00830D35],
    [0x1DBDC616, 0x2FE4C951, 0x540F6CC4, 0x350F99B5], [0x1924F2E4, 0x74AE75A7, 0x7FAB41FD, 0x3FD9A43D],
    [0x04248548, 0x13F5AD11, 0x394DE3BD, 0x3DA8271C], [0x07F367FE, 0x10766835, 0x0E458E5A, 0x041C1454],
    [0x7FBFEE9A, 0x24B2A1B0, 0x2CF951F1, 0x5E063B85], [0x38A365BF, 0x0AC33CEB, 0x58277333, 0x7B6896A5],
    [0x6065226A, 0x32A6249F, 0x7F80A0B6, 0x3967E98F], [0x42F5AB5F, 0x4B0076A7, 0x060BD251, 0x378824F6],
    [0x4D000299, 0x71EFA367, 0x520A73E8, 0x61FF862C], [0x437A2CFF, 0x493AA80B, 0x519C6DAA, 0x4A6C7CFC],
    [0x0B6D19AF, 0x15B1EE76, 0x5BBB41C8, 0x3044AF28], [0x627CE6E2, 0x58BEE1E8, 0x572C5A28, 0x65A7D6AF],
];

const _: () = {
    assert!(RLN_ZK_MULTS == 434);
    let mut r = 0;
    while r < POSEIDON_TOTAL_ROUNDS {
        let mut i = 0;
        while i < 4 {
            assert!(RC_C0[r][i] > 0 && RC_C0[r][i] < M31_PRIME);
            assert!(RC_SLOPE[r][i] > 0 && RC_SLOPE[r][i] < M31_PRIME);
            assert!(RC_C1[r][i] > 0 && RC_C1[r][i] < M31_PRIME);
            assert!(RC_C0[r][i] != RC_SLOPE[r][i] && RC_C0[r][i] != RC_C1[r][i] && RC_SLOPE[r][i] != RC_C1[r][i]);
            i += 1;
        }
        r += 1;
    }
};

#[inline]
const fn mds_apply_1(s: [u32; 4]) -> [u32; 4] {
    // Circulant [[2, 3, 1, 1], [1, 2, 3, 1], [1, 1, 2, 3], [3, 1, 1, 2]]: sum + s[i] + 2*s[(i+1)&3].
    let sum = m31_add(m31_add(s[0], s[1]), m31_add(s[2], s[3]));
    [
        m31_add(m31_add(sum, s[0]), m31_add(s[1], s[1])),
        m31_add(m31_add(sum, s[1]), m31_add(s[2], s[2])),
        m31_add(m31_add(sum, s[2]), m31_add(s[3], s[3])),
        m31_add(m31_add(sum, s[3]), m31_add(s[0], s[0])),
    ]
}

#[inline]
const fn m31_mul_share(a_i: u32, b_i: u32, a_j: u32, b_j: u32, r_i: u32, r_j: u32) -> u32 {
    // 2 * (2^31 - 1)^2 < 2^63, so both partial sums fit cleanly in u64 with zero overflow.
    let t1 = m31_reduce((a_i as u64) * (b_i as u64) + (a_i as u64) * (b_j as u64));
    let t2 = m31_reduce((a_j as u64) * (b_i as u64) + (r_i as u64));
    m31_reduce((t1 as u64) + (t2 as u64) + ((M31_PRIME - r_j) as u64))
}

#[inline]
fn next_m31_unbiased(buf: &[u8], pos: &mut usize, xof: &mut blake3::OutputReader) -> u32 {
    loop {
        let v = if *pos + 4 <= buf.len() {
            let p = *pos;
            *pos = p + 4;
            u32::from_le_bytes([buf[p], buf[p + 1], buf[p + 2], buf[p + 3]]) & M31_PRIME
        } else {
            let mut extra = [0u8; 4];
            xof.fill(&mut extra);
            u32::from_le_bytes(extra) & M31_PRIME
        };
        if v < M31_PRIME { return v; }
    }
}

fn derive_four_m31(tag: &[u8], a: &[u8]) -> [u32; 4] {
    let mut h = blake3::Hasher::new();
    h.update(tag);
    h.update(a);
    let mut xof = h.finalize_xof();
    let mut buf = [0u8; 24];
    xof.fill(&mut buf);
    let mut pos = 0usize;
    let out = core::array::from_fn(|_| next_m31_unbiased(&buf, &mut pos, &mut xof));
    buf.zeroize();
    out
}

/// Deterministically derives `(k0, k1, k2, k3)` in `GF(M31_PRIME)^4` from `entity_blinding_salt`.
#[inline]
pub(crate) fn derive_blinding_keys(entity_blinding_salt: &[u8; 32]) -> [u32; 4] {
    derive_four_m31(b"qualia-vault/rln-k-keys/v2\0", entity_blinding_salt)
}

/// Deterministically derives `(s0, s1, s2, s3)` in `GF(M31_PRIME)^4` from `session_context`.
#[inline]
pub(crate) fn derive_session_words(session_context: &[u8; 32]) -> [u32; 4] {
    derive_four_m31(b"qualia-vault/rln-session/v2\0", session_context)
}

/// Deterministically derives `(slot0, slot1, slot2, slot3)` in `GF(M31_PRIME)^4` from `epoch_slot`.
#[inline]
pub(crate) fn derive_slot_words(epoch_slot: u32) -> [u32; 4] {
    derive_four_m31(b"qualia-vault/rln-slot-words/v2\0", &epoch_slot.to_le_bytes())
}

/// Encodes 4 canonical `M31` words into a domain-bound 32-byte anchor or commitment.
pub(crate) fn encode_anchor_32(tag: &[u8], words: [u32; 4]) -> [u8; 32] {
    let mut out = [0u8; 32];
    for (i, &w) in words.iter().enumerate() {
        debug_assert!(w < M31_PRIME);
        out[i * 4..(i + 1) * 4].copy_from_slice(&w.to_le_bytes());
    }
    let mut h = blake3::Hasher::new();
    h.update(tag);
    h.update(&out[..16]);
    out[16..32].copy_from_slice(&h.finalize().as_bytes()[..16]);
    out
}

/// Decodes and validates a canonical domain-bound 32-byte anchor or commitment.
pub(crate) fn decode_anchor_32(tag: &[u8], bytes: &[u8; 32]) -> Option<[u32; 4]> {
    let mut words = [0u32; 4];
    for (i, slot) in words.iter_mut().enumerate() {
        let b = &bytes[i * 4..(i + 1) * 4];
        let w = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        if w >= M31_PRIME { return None; }
        *slot = w;
    }
    let mut h = blake3::Hasher::new();
    h.update(tag);
    h.update(&bytes[..16]);
    let digest = h.finalize();
    let mut expected = [0u8; 16];
    expected.copy_from_slice(&digest.as_bytes()[..16]);
    let mut actual = [0u8; 16];
    actual.copy_from_slice(&bytes[16..32]);
    if ct_eq_16(&actual, &expected) { Some(words) } else { None }
}

#[inline]
const fn sbox5_plain(z: u32) -> u32 {
    let t1 = m31_mul(z, z);
    let t2 = m31_mul(t1, t1);
    m31_mul(t2, z)
}

fn poseidon4_24_dm_plain(input: [u32; 4], keys: [u32; 4], rc: &[[u32; 4]; POSEIDON_TOTAL_ROUNDS]) -> [u32; 4] {
    let half = POSEIDON_FULL_ROUNDS / 2;
    let mut st = input;
    for (r, rk) in rc.iter().enumerate() {
        for i in 0..4 {
            st[i] = m31_add(m31_add(st[i], keys[i]), rk[i]);
        }
        if r < half || r >= half + POSEIDON_PARTIAL_ROUNDS {
            for lane in &mut st { *lane = sbox5_plain(*lane); }
        } else {
            st[0] = sbox5_plain(st[0]);
        }
        st = mds_apply_1(st);
    }
    core::array::from_fn(|i| m31_add(st[i], input[i]))
}

/// Evaluates the raw width-4 24-round Poseidon-M31 Davies-Meyer `c0` anchor state.
pub(crate) fn eval_c0_state_raw(a0: u32, salt: &[u8; 32], session_ctx: &[u8; 32]) -> [u32; 4] {
    let mut k = derive_blinding_keys(salt);
    let s = derive_session_words(session_ctx);
    let out = poseidon4_24_dm_plain(
        [m31_add(a0, s[0]), m31_add(k[0], s[1]), m31_add(k[1], s[2]), m31_add(k[2], s[3])],
        k, &RC_C0,
    );
    k.zeroize();
    out
}

/// Evaluates the raw width-4 24-round Poseidon-M31 Davies-Meyer slot slope PRF state.
pub(crate) fn eval_slot_state_raw(a0: u32, salt: &[u8; 32], epoch_slot: u32) -> [u32; 4] {
    let mut k = derive_blinding_keys(salt);
    let sl = derive_slot_words(epoch_slot);
    let out = poseidon4_24_dm_plain(
        [m31_add(a0, sl[0]), m31_add(k[0], sl[1]), m31_add(k[1], sl[2]), m31_add(k[2], sl[3])],
        k, &RC_SLOPE,
    );
    k.zeroize();
    out
}

/// Evaluates the hiding deterministic per-slot `c1` state from `(a0, salt, epoch_slot)`.
pub(crate) fn eval_c1_state_raw(a0: u32, salt: &[u8; 32], epoch_slot: u32) -> ([u32; 4], [u32; 4]) {
    let mut k = derive_blinding_keys(salt);
    let sl = derive_slot_words(epoch_slot);
    let st_slope = poseidon4_24_dm_plain(
        [m31_add(a0, sl[0]), m31_add(k[0], sl[1]), m31_add(k[1], sl[2]), m31_add(k[2], sl[3])],
        k, &RC_SLOPE,
    );
    let st_c1 = poseidon4_24_dm_plain(
        [st_slope[0], m31_add(st_slope[1], k[1]), m31_add(st_slope[2], k[2]), m31_add(st_slope[3], k[3])],
        k, &RC_C1,
    );
    k.zeroize();
    (st_slope, st_c1)
}

/// Samples a party's unbiased `GF(M31_PRIME)` witness share and multiplication randomness tape.
pub(crate) fn sample_party_tape(
    seed: &[u8; 32],
    party_idx: u8,
    w_out: &mut [u32; RLN_ZK_WITNESS_LEN],
    r_out: &mut [u32; RLN_ZK_MULTS],
) {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-vault/rln-zkboo-tape/v2\0");
    h.update(&[party_idx]);
    h.update(seed);
    let mut xof = h.finalize_xof();
    let mut buf = [0u8; (RLN_ZK_WITNESS_LEN + RLN_ZK_MULTS) * 4];
    xof.fill(&mut buf);
    let mut pos = 0usize;
    for slot in w_out.iter_mut() { *slot = next_m31_unbiased(&buf, &mut pos, &mut xof); }
    for slot in r_out.iter_mut() { *slot = next_m31_unbiased(&buf, &mut pos, &mut xof); }
    buf.zeroize();
}

/// Computes the binding view commitment `BLAKE3(domain || round || party || seed || [w2] || mults)`.
pub(crate) fn commit_view(
    round_idx: usize,
    party_idx: u8,
    seed: &[u8; 32],
    p2_input: Option<&[u32; RLN_ZK_WITNESS_LEN]>,
    mults: &[u32; RLN_ZK_MULTS],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-vault/rln-zkboo-view/v2\0");
    h.update(&(round_idx as u16).to_le_bytes());
    h.update(&[party_idx]);
    h.update(seed);
    if let Some(w2) = p2_input {
        let mut wb = [0u8; RLN_ZK_WITNESS_LEN * 4];
        for (i, &word) in w2.iter().enumerate() { wb[i * 4..(i + 1) * 4].copy_from_slice(&word.to_le_bytes()); }
        h.update(&wb);
        wb.zeroize();
    }
    let mut mb = [0u8; RLN_ZK_MULTS * 4];
    for (i, &word) in mults.iter().enumerate() { mb[i * 4..(i + 1) * 4].copy_from_slice(&word.to_le_bytes()); }
    h.update(&mb);
    *h.finalize().as_bytes()
}

#[inline]
fn mul3(
    a: [u32; 3], b: [u32; 3], tapes: &[[u32; RLN_ZK_MULTS]; 3],
    mults: &mut [[u32; RLN_ZK_MULTS]; 3], gate: &mut usize,
) -> [u32; 3] {
    let g = *gate;
    let c0 = m31_mul_share(a[0], b[0], a[1], b[1], tapes[0][g], tapes[1][g]);
    let c1 = m31_mul_share(a[1], b[1], a[2], b[2], tapes[1][g], tapes[2][g]);
    let c2 = m31_mul_share(a[2], b[2], a[0], b[0], tapes[2][g], tapes[0][g]);
    mults[0][g] = c0; mults[1][g] = c1; mults[2][g] = c2;
    *gate = g + 1;
    [c0, c1, c2]
}

#[inline]
fn add3(a: [u32; 3], b: [u32; 3]) -> [u32; 3] {
    [m31_add(a[0], b[0]), m31_add(a[1], b[1]), m31_add(a[2], b[2])]
}

#[inline]
fn sbox5_3p(
    z: [u32; 3], tapes: &[[u32; RLN_ZK_MULTS]; 3],
    mults: &mut [[u32; RLN_ZK_MULTS]; 3], gate: &mut usize,
) -> [u32; 3] {
    let t1 = mul3(z, z, tapes, mults, gate);
    let t2 = mul3(t1, t1, tapes, mults, gate);
    mul3(t2, z, tapes, mults, gate)
}

fn poseidon4_24_dm_3p(
    input: [[u32; 3]; 4], keys: [[u32; 3]; 4], rc: &[[u32; 4]; POSEIDON_TOTAL_ROUNDS],
    tapes: &[[u32; RLN_ZK_MULTS]; 3], mults: &mut [[u32; RLN_ZK_MULTS]; 3], gate: &mut usize,
) -> [[u32; 3]; 4] {
    let half = POSEIDON_FULL_ROUNDS / 2;
    let mut st = input;
    for (r, rk) in rc.iter().enumerate() {
        for i in 0..4 {
            st[i] = add3(st[i], keys[i]);
            st[i][0] = m31_add(st[i][0], rk[i]);
        }
        if r < half || r >= half + POSEIDON_PARTIAL_ROUNDS {
            for lane in &mut st { *lane = sbox5_3p(*lane, tapes, mults, gate); }
        } else {
            st[0] = sbox5_3p(st[0], tapes, mults, gate);
        }
        for p in 0..3 {
            let col = mds_apply_1([st[0][p], st[1][p], st[2][p], st[3][p]]);
            for i in 0..4 { st[i][p] = col[i]; }
        }
    }
    core::array::from_fn(|i| add3(st[i], input[i]))
}

/// Evaluates the full 434-gate Poseidon-M31 RLN circuit across all 3 additive MPC parties.
pub(crate) fn eval_three_party(
    w: &[[u32; RLN_ZK_WITNESS_LEN]; 3], tapes: &[[u32; RLN_ZK_MULTS]; 3],
    session_words: &[u32; 4], slot_words: &[u32; 4], share_x: u32,
    mults: &mut [[u32; RLN_ZK_MULTS]; 3], outs: &mut [[u32; RLN_ZK_OUT_LEN]; 3],
) {
    let mut gate = 0usize;
    let wi = |idx: usize| [w[0][idx], w[1][idx], w[2][idx]];
    let keys = [wi(2), wi(3), wi(4), wi(5)];
    let prod_a0 = mul3(wi(0), wi(1), tapes, mults, &mut gate);
    let mut c0_in = [wi(0), wi(2), wi(3), wi(4)];
    for i in 0..4 { c0_in[i][0] = m31_add(c0_in[i][0], session_words[i]); }
    let st_c0 = poseidon4_24_dm_3p(c0_in, keys, &RC_C0, tapes, mults, &mut gate);
    let mut sl_in = [wi(0), wi(2), wi(3), wi(4)];
    for i in 0..4 { sl_in[i][0] = m31_add(sl_in[i][0], slot_words[i]); }
    let st_slope = poseidon4_24_dm_3p(sl_in, keys, &RC_SLOPE, tapes, mults, &mut gate);
    let a1 = st_slope[0];
    let prod_a1 = mul3(a1, wi(6), tapes, mults, &mut gate);
    let c1_in = [a1, add3(st_slope[1], wi(3)), add3(st_slope[2], wi(4)), add3(st_slope[3], wi(5))];
    let st_c1 = poseidon4_24_dm_3p(c1_in, keys, &RC_C1, tapes, mults, &mut gate);
    debug_assert_eq!(gate, RLN_ZK_MULTS);
    for p in 0..3 {
        outs[p][0] = prod_a0[p];
        for i in 0..4 { outs[p][1 + i] = st_c0[i][p]; outs[p][6 + i] = st_c1[i][p]; }
        outs[p][5] = prod_a1[p];
        outs[p][10] = m31_add(w[p][0], m31_mul(share_x, a1[p]));
    }
}

#[inline]
fn mul2(
    a: [u32; 2], b: [u32; 2], tapes: &[[u32; RLN_ZK_MULTS]; 2],
    view_b_mults: &[u32; RLN_ZK_MULTS], mults_a: &mut [u32; RLN_ZK_MULTS], gate: &mut usize,
) -> [u32; 2] {
    let g = *gate;
    let ca = m31_mul_share(a[0], b[0], a[1], b[1], tapes[0][g], tapes[1][g]);
    mults_a[g] = ca;
    *gate = g + 1;
    [ca, view_b_mults[g]]
}

#[inline]
fn add2(a: [u32; 2], b: [u32; 2]) -> [u32; 2] {
    [m31_add(a[0], b[0]), m31_add(a[1], b[1])]
}

#[inline]
fn sbox5_2p(
    z: [u32; 2], tapes: &[[u32; RLN_ZK_MULTS]; 2],
    view_b_mults: &[u32; RLN_ZK_MULTS], mults_a: &mut [u32; RLN_ZK_MULTS], gate: &mut usize,
) -> [u32; 2] {
    let t1 = mul2(z, z, tapes, view_b_mults, mults_a, gate);
    let t2 = mul2(t1, t1, tapes, view_b_mults, mults_a, gate);
    mul2(t2, z, tapes, view_b_mults, mults_a, gate)
}

#[allow(clippy::too_many_arguments)]
fn poseidon4_24_dm_2p(
    input: [[u32; 2]; 4], keys: [[u32; 2]; 4], rc: &[[u32; 4]; POSEIDON_TOTAL_ROUNDS],
    party0_idx: Option<usize>, tapes: &[[u32; RLN_ZK_MULTS]; 2],
    view_b_mults: &[u32; RLN_ZK_MULTS], mults_a: &mut [u32; RLN_ZK_MULTS], gate: &mut usize,
) -> [[u32; 2]; 4] {
    let half = POSEIDON_FULL_ROUNDS / 2;
    let mut st = input;
    for (r, rk) in rc.iter().enumerate() {
        for i in 0..4 {
            st[i] = add2(st[i], keys[i]);
            if let Some(p0) = party0_idx { st[i][p0] = m31_add(st[i][p0], rk[i]); }
        }
        if r < half || r >= half + POSEIDON_PARTIAL_ROUNDS {
            for lane in &mut st { *lane = sbox5_2p(*lane, tapes, view_b_mults, mults_a, gate); }
        } else {
            st[0] = sbox5_2p(st[0], tapes, view_b_mults, mults_a, gate);
        }
        for p in 0..2 {
            let col = mds_apply_1([st[0][p], st[1][p], st[2][p], st[3][p]]);
            for i in 0..4 { st[i][p] = col[i]; }
        }
    }
    core::array::from_fn(|i| add2(st[i], input[i]))
}

/// Evaluates the opened party pair `(e, (e + 1) % 3)` for ZKBoo proof verification.
#[allow(clippy::too_many_arguments)]
pub(crate) fn eval_two_party(
    e: u8, w: &[[u32; RLN_ZK_WITNESS_LEN]; 2], tapes: &[[u32; RLN_ZK_MULTS]; 2],
    view_b_mults: &[u32; RLN_ZK_MULTS], session_words: &[u32; 4], slot_words: &[u32; 4],
    share_x: u32, mults_a: &mut [u32; RLN_ZK_MULTS], outs: &mut [[u32; RLN_ZK_OUT_LEN]; 2],
) {
    let party0_idx = match e { 0 => Some(0), 2 => Some(1), _ => None };
    let mut gate = 0usize;
    let wi = |idx: usize| [w[0][idx], w[1][idx]];
    let keys = [wi(2), wi(3), wi(4), wi(5)];
    let prod_a0 = mul2(wi(0), wi(1), tapes, view_b_mults, mults_a, &mut gate);
    let mut c0_in = [wi(0), wi(2), wi(3), wi(4)];
    if let Some(p0) = party0_idx { for i in 0..4 { c0_in[i][p0] = m31_add(c0_in[i][p0], session_words[i]); } }
    let st_c0 = poseidon4_24_dm_2p(c0_in, keys, &RC_C0, party0_idx, tapes, view_b_mults, mults_a, &mut gate);
    let mut sl_in = [wi(0), wi(2), wi(3), wi(4)];
    if let Some(p0) = party0_idx { for i in 0..4 { sl_in[i][p0] = m31_add(sl_in[i][p0], slot_words[i]); } }
    let st_slope = poseidon4_24_dm_2p(sl_in, keys, &RC_SLOPE, party0_idx, tapes, view_b_mults, mults_a, &mut gate);
    let a1 = st_slope[0];
    let prod_a1 = mul2(a1, wi(6), tapes, view_b_mults, mults_a, &mut gate);
    let c1_in = [a1, add2(st_slope[1], wi(3)), add2(st_slope[2], wi(4)), add2(st_slope[3], wi(5))];
    let st_c1 = poseidon4_24_dm_2p(c1_in, keys, &RC_C1, party0_idx, tapes, view_b_mults, mults_a, &mut gate);
    debug_assert_eq!(gate, RLN_ZK_MULTS);
    for p in 0..2 {
        outs[p][0] = prod_a0[p];
        for i in 0..4 { outs[p][1 + i] = st_c0[i][p]; outs[p][6 + i] = st_c1[i][p]; }
        outs[p][5] = prod_a1[p];
        outs[p][10] = m31_add(w[p][0], m31_mul(share_x, a1[p]));
    }
}

/// Builds the canonical public target output array `[1, c0[0..4], 1, c1[0..4], share.y]`.
pub(crate) fn build_public_outputs(c0: [u32; 4], c1: [u32; 4], share: &RlnShare) -> [u32; RLN_ZK_OUT_LEN] {
    [1, c0[0], c0[1], c0[2], c0[3], 1, c1[0], c1[1], c1[2], c1[3], share.y]
}

#[cfg(test)]
pub(crate) fn nums_rc_arrays() -> (&'static [[u32; 4]; POSEIDON_TOTAL_ROUNDS], &'static [[u32; 4]; POSEIDON_TOTAL_ROUNDS], &'static [[u32; 4]; POSEIDON_TOTAL_ROUNDS]) {
    (&RC_C0, &RC_SLOPE, &RC_C1)
}
