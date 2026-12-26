// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! BCH CashVM / CashTokens opcodes (CHIP-2021-02 / CHIP-2021-03), BIP-62 minimaldata push/read,
//! CashTokens prefix encode/decode, and canonical versioned, kind-tagged 83-byte `"QL42"` anchors.

// CashTokens prefix and Lokad anchor constants.
pub const PREFIX_TOKEN: u8 = 0xef;
pub const OP_RETURN: u8 = 0x6a;
pub const LOKAD_ID_QUALIA: [u8; 4] = *b"QL42";

// Minimaldata, control-flow, stack, splice, arithmetic, and crypto opcodes.
pub const OP_0: u8 = 0x00;
pub const OP_PUSHDATA1: u8 = 0x4c;
pub const OP_PUSHDATA2: u8 = 0x4d;
pub const OP_PUSHDATA4: u8 = 0x4e;
pub const OP_1NEGATE: u8 = 0x4f;
pub const OP_1: u8 = 0x51;
pub const OP_2: u8 = 0x52;
pub const OP_3: u8 = 0x53;
pub const OP_4: u8 = 0x54;
pub const OP_16: u8 = 0x60;
pub const OP_IF: u8 = 0x63;
pub const OP_ELSE: u8 = 0x67;
pub const OP_ENDIF: u8 = 0x68;
pub const OP_VERIFY: u8 = 0x69;
pub const OP_DROP: u8 = 0x75;
pub const OP_DUP: u8 = 0x76;
pub const OP_NIP: u8 = 0x77;
pub const OP_ROT: u8 = 0x7b;
pub const OP_SWAP: u8 = 0x7c;
pub const OP_TUCK: u8 = 0x7d;
pub const OP_CAT: u8 = 0x7e;
pub const OP_SPLIT: u8 = 0x7f;
pub const OP_NUM2BIN: u8 = 0x80;
pub const OP_BIN2NUM: u8 = 0x81;
pub const OP_EQUAL: u8 = 0x87;
pub const OP_EQUALVERIFY: u8 = 0x88;
pub const OP_ADD: u8 = 0x93;
pub const OP_SUB: u8 = 0x94;
pub const OP_NUMEQUAL: u8 = 0x9c;
pub const OP_NUMEQUALVERIFY: u8 = 0x9d;
pub const OP_LESSTHAN: u8 = 0x9f;
pub const OP_LESSTHANOREQUAL: u8 = 0xa1;
pub const OP_SHA256: u8 = 0xa8;
pub const OP_HASH256: u8 = 0xaa;
pub const OP_CHECKDATASIG: u8 = 0xba;
pub const OP_CHECKDATASIGVERIFY: u8 = 0xbb;

// BCH CHIP-2021-02 native introspection opcodes.
pub const OP_INPUTINDEX: u8 = 0xc0;
pub const OP_ACTIVEBYTECODE: u8 = 0xc1;
pub const OP_TXVERSION: u8 = 0xc2;
pub const OP_TXINPUTCOUNT: u8 = 0xc3;
pub const OP_TXOUTPUTCOUNT: u8 = 0xc4;
pub const OP_TXLOCKTIME: u8 = 0xc5;
pub const OP_UTXOVALUE: u8 = 0xc6;
pub const OP_UTXOBYTECODE: u8 = 0xc7;
pub const OP_OUTPOINTTXHASH: u8 = 0xc8;
pub const OP_OUTPOINTINDEX: u8 = 0xc9;
pub const OP_INPUTBYTECODE: u8 = 0xca;
pub const OP_INPUTSEQUENCENUMBER: u8 = 0xcb;
pub const OP_OUTPUTVALUE: u8 = 0xcc;
pub const OP_OUTPUTBYTECODE: u8 = 0xcd;

// BCH CHIP-2021-03 CashTokens introspection opcodes.
pub const OP_UTXOTOKENCATEGORY: u8 = 0xce;
pub const OP_UTXOTOKENCOMMITMENT: u8 = 0xcf;
pub const OP_UTXOTOKENAMOUNT: u8 = 0xd0;
pub const OP_OUTPUTTOKENCATEGORY: u8 = 0xd1;
pub const OP_OUTPUTTOKENCOMMITMENT: u8 = 0xd2;
pub const OP_OUTPUTTOKENAMOUNT: u8 = 0xd3;

// CashTokens prefix bitfield and capability constants.
pub const TOKEN_BITFIELD_RESERVED: u8 = 0x80;
pub const TOKEN_BITFIELD_HAS_AMOUNT: u8 = 0x40;
pub const TOKEN_BITFIELD_HAS_NFT: u8 = 0x20;
pub const TOKEN_BITFIELD_HAS_COMMITMENT_LEN: u8 = 0x10;
pub const TOKEN_CAPABILITY_NONE: u8 = 0x00;
pub const TOKEN_CAPABILITY_MUTABLE: u8 = 0x01;
pub const TOKEN_CAPABILITY_MINTING: u8 = 0x02;
pub const TOKEN_CAPABILITY_MASK: u8 = 0x0f;
pub const TOKEN_MAX_COMMITMENT_LEN: usize = 40;
pub const TOKEN_MAX_FUNGIBLE_AMOUNT: u64 = i64::MAX as u64;

/// Exact byte length of a mutable CashTokens NFT recoupment state commitment.
pub const NFT_COMMITMENT_LEN: usize = 40;
/// Exact byte length of the `"QL42"` payload (`4B magic + 1B version|kind + 75B body`).
pub const QL42_PAYLOAD_LEN: usize = 80;
/// Exact byte length of the canonical minimaldata `OP_RETURN` anchor (`0x6a 0x4c 0x50 || 80B`).
pub const QL42_ANCHOR_LEN: usize = 83;
/// Canonical `"QL42"` v1 anchor version nibble (`[7] = (version << 4) | kind`).
pub const QL42_VERSION_V1: u8 = 0x01;
/// Packed version+kind tag byte (`[7]`) for `Ql42AnchorKind::EpochRoot` v1.
pub const QL42_TAG_EPOCH_ROOT_V1: u8 = (QL42_VERSION_V1 << 4) | 0x01;
/// Packed version+kind tag byte (`[7]`) for `Ql42AnchorKind::TaxEscrow` v1.
pub const QL42_TAG_TAX_ESCROW_V1: u8 = (QL42_VERSION_V1 << 4) | 0x02;

/// Errors emitted by CashVM encoding, token prefixes, covenants, and `"QL42"` anchors.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CashVmError {
    BufferTooSmall, DataTooLarge, NonMinimalPush, InvalidScriptEncoding, UnexpectedEof,
    IntegerExceedsScript64Bit, InvalidCommitmentLength, InvalidTokenPrefix, InvalidPubkey,
    LicenseGraphMismatch, NonMonotonicNonce { prev: u64, next: u64 },
    ArithmeticOverflow, TaxExceedsGross, InvalidSplitPlan, RecoupmentMismatch,
    RecoupmentCapExceeded, InsufficientOutputs, OutputMismatch { index: usize },
    ConservationMismatch, InvalidAnchorLength, InvalidAnchorPrefix, InvalidLokadId,
    UnsupportedAnchorVersion { version: u8 }, InvalidAnchorKind { kind: u8 }, NonZeroReservedByte,
}

#[inline]
pub(crate) fn write_byte(out: &mut [u8], pos: &mut usize, b: u8) -> Result<(), CashVmError> {
    let next = pos.checked_add(1).ok_or(CashVmError::BufferTooSmall)?;
    if next > out.len() { return Err(CashVmError::BufferTooSmall); }
    out[*pos] = b; *pos = next; Ok(())
}

#[inline]
pub(crate) fn write_slice(out: &mut [u8], pos: &mut usize, bytes: &[u8]) -> Result<(), CashVmError> {
    let next = pos.checked_add(bytes.len()).ok_or(CashVmError::BufferTooSmall)?;
    if next > out.len() { return Err(CashVmError::BufferTooSmall); }
    out[*pos..next].copy_from_slice(bytes); *pos = next; Ok(())
}

/// Encodes `data` into `out` starting at `*pos` using canonical BIP-62 minimaldata push rules.
pub fn push_minimal_data(out: &mut [u8], pos: &mut usize, data: &[u8]) -> Result<(), CashVmError> {
    let len = data.len();
    if len == 0 { return write_byte(out, pos, OP_0); }
    if len == 1 {
        let b = data[0];
        if (1..=16).contains(&b) { return write_byte(out, pos, 0x50 + b); }
        if b == 0x81 { return write_byte(out, pos, OP_1NEGATE); }
        write_byte(out, pos, 1)?;
        return write_byte(out, pos, b);
    }
    if len <= 75 {
        write_byte(out, pos, len as u8)?;
    } else if len <= 255 {
        write_byte(out, pos, OP_PUSHDATA1)?; write_byte(out, pos, len as u8)?;
    } else if len <= 65_535 {
        write_byte(out, pos, OP_PUSHDATA2)?; write_slice(out, pos, &(len as u16).to_le_bytes())?;
    } else {
        let len_u32 = u32::try_from(len).map_err(|_| CashVmError::DataTooLarge)?;
        write_byte(out, pos, OP_PUSHDATA4)?; write_slice(out, pos, &len_u32.to_le_bytes())?;
    }
    write_slice(out, pos, data)
}

/// Encodes a non-negative `LeU128` constrained to BCH CashVM 8-byte signed Script range (`0..=i64::MAX`).
pub fn push_script_int_u128(out: &mut [u8], pos: &mut usize, value: qualia_vault::LeU128) -> Result<(), CashVmError> {
    let v = value.to_u128();
    if v > i64::MAX as u128 { return Err(CashVmError::IntegerExceedsScript64Bit); }
    if v == 0 { return push_minimal_data(out, pos, &[]); }
    let raw = (v as u64).to_le_bytes();
    let mut len = 8usize;
    while len > 0 && raw[len - 1] == 0 { len -= 1; }
    let mut buf = [0u8; 9];
    buf[..len].copy_from_slice(&raw[..len]);
    if (buf[len - 1] & 0x80) != 0 { buf[len] = 0x00; len += 1; }
    if len > 8 { return Err(CashVmError::IntegerExceedsScript64Bit); }
    push_minimal_data(out, pos, &buf[..len])
}

fn read_push_slice<'a>(script: &'a [u8], pos: &mut usize, n: usize, min_n: usize) -> Result<&'a [u8], CashVmError> {
    if n < min_n { return Err(CashVmError::NonMinimalPush); }
    let end = pos.checked_add(n).ok_or(CashVmError::UnexpectedEof)?;
    if end > script.len() { return Err(CashVmError::UnexpectedEof); }
    let slice = &script[*pos..end]; *pos = end; Ok(slice)
}

const SMALL_INT_PUSHES: [[u8; 1]; 16] = [[1],[2],[3],[4],[5],[6],[7],[8],[9],[10],[11],[12],[13],[14],[15],[16]];

/// Reads one canonical minimaldata push from `script` starting at `*pos`.
pub fn read_minimal_data<'a>(script: &'a [u8], pos: &mut usize) -> Result<&'a [u8], CashVmError> {
    if *pos >= script.len() { return Err(CashVmError::UnexpectedEof); }
    let op = script[*pos]; *pos += 1;
    match op {
        OP_0 => Ok(&[]),
        OP_1NEGATE => Ok(&[0x81]),
        OP_1..=OP_16 => Ok(&SMALL_INT_PUSHES[(op - OP_1) as usize]),
        1..=75 => {
            let slice = read_push_slice(script, pos, op as usize, 1)?;
            if slice.len() == 1 && ((1..=16).contains(&slice[0]) || slice[0] == 0x81) {
                return Err(CashVmError::NonMinimalPush);
            }
            Ok(slice)
        }
        OP_PUSHDATA1 => {
            if *pos >= script.len() { return Err(CashVmError::UnexpectedEof); }
            let n = script[*pos] as usize; *pos += 1; read_push_slice(script, pos, n, 76)
        }
        OP_PUSHDATA2 => {
            let end = pos.checked_add(2).ok_or(CashVmError::UnexpectedEof)?;
            if end > script.len() { return Err(CashVmError::UnexpectedEof); }
            let n = u16::from_le_bytes([script[*pos], script[*pos + 1]]) as usize; *pos = end;
            read_push_slice(script, pos, n, 256)
        }
        OP_PUSHDATA4 => {
            let end = pos.checked_add(4).ok_or(CashVmError::UnexpectedEof)?;
            if end > script.len() { return Err(CashVmError::UnexpectedEof); }
            let n = u32::from_le_bytes([script[*pos], script[*pos + 1], script[*pos + 2], script[*pos + 3]]) as usize;
            *pos = end; read_push_slice(script, pos, n, 65_536)
        }
        _ => Err(CashVmError::InvalidScriptEncoding),
    }
}

/// CashTokens NFT capability discriminant per CHIP-2021-03.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum TokenCapability {
    Immutable = TOKEN_CAPABILITY_NONE,
    Mutable = TOKEN_CAPABILITY_MUTABLE,
    Minting = TOKEN_CAPABILITY_MINTING,
}
impl TokenCapability {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            TOKEN_CAPABILITY_NONE => Some(Self::Immutable),
            TOKEN_CAPABILITY_MUTABLE => Some(Self::Mutable),
            TOKEN_CAPABILITY_MINTING => Some(Self::Minting),
            _ => None,
        }
    }
}

/// Decoded CashTokens output prefix (mutable NFT, immutable NFT, minting NFT, or fungible-only).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CashTokensPrefix<'a> {
    pub category: [u8; 32],
    pub nft: Option<(TokenCapability, &'a [u8])>,
    pub fungible_amount: u64,
}

fn write_compact_size(out: &mut [u8], pos: &mut usize, v: u64) -> Result<(), CashVmError> {
    match v {
        0..=0xfc => write_byte(out, pos, v as u8),
        0xfd..=0xffff => { write_byte(out, pos, 0xfd)?; write_slice(out, pos, &(v as u16).to_le_bytes()) }
        0x1_0000..=0xffff_ffff => { write_byte(out, pos, 0xfe)?; write_slice(out, pos, &(v as u32).to_le_bytes()) }
        _ => { write_byte(out, pos, 0xff)?; write_slice(out, pos, &v.to_le_bytes()) }
    }
}

fn read_compact_size(bytes: &[u8], pos: &mut usize) -> Result<u64, CashVmError> {
    if *pos >= bytes.len() { return Err(CashVmError::UnexpectedEof); }
    let tag = bytes[*pos]; *pos += 1;
    match tag {
        0..=0xfc => Ok(u64::from(tag)),
        0xfd => {
            let end = pos.checked_add(2).ok_or(CashVmError::UnexpectedEof)?;
            if end > bytes.len() { return Err(CashVmError::UnexpectedEof); }
            let v = u16::from_le_bytes([bytes[*pos], bytes[*pos + 1]]); *pos = end;
            if v < 0xfd { return Err(CashVmError::InvalidTokenPrefix); } Ok(u64::from(v))
        }
        0xfe => {
            let end = pos.checked_add(4).ok_or(CashVmError::UnexpectedEof)?;
            if end > bytes.len() { return Err(CashVmError::UnexpectedEof); }
            let v = u32::from_le_bytes([bytes[*pos], bytes[*pos + 1], bytes[*pos + 2], bytes[*pos + 3]]); *pos = end;
            if v < 0x1_0000 { return Err(CashVmError::InvalidTokenPrefix); } Ok(u64::from(v))
        }
        0xff => {
            let end = pos.checked_add(8).ok_or(CashVmError::UnexpectedEof)?;
            if end > bytes.len() { return Err(CashVmError::UnexpectedEof); }
            let mut b = [0u8; 8]; b.copy_from_slice(&bytes[*pos..end]); *pos = end;
            let v = u64::from_le_bytes(b);
            if v <= 0xffff_ffff { return Err(CashVmError::InvalidTokenPrefix); } Ok(v)
        }
    }
}

/// Encodes any valid CHIP-2021-03 CashTokens prefix (mutable/immutable/minting NFT or fungible-only).
pub fn encode_cashtokens_prefix_v2(prefix: &CashTokensPrefix<'_>, out: &mut [u8]) -> Result<usize, CashVmError> {
    if prefix.nft.is_none() && prefix.fungible_amount == 0 { return Err(CashVmError::InvalidTokenPrefix); }
    if prefix.fungible_amount > TOKEN_MAX_FUNGIBLE_AMOUNT { return Err(CashVmError::IntegerExceedsScript64Bit); }
    let mut bf = if prefix.fungible_amount > 0 { TOKEN_BITFIELD_HAS_AMOUNT } else { 0 };
    if let Some((cap, commitment)) = prefix.nft {
        if commitment.len() > TOKEN_MAX_COMMITMENT_LEN { return Err(CashVmError::InvalidCommitmentLength); }
        bf |= TOKEN_BITFIELD_HAS_NFT | cap.as_u8();
        if !commitment.is_empty() { bf |= TOKEN_BITFIELD_HAS_COMMITMENT_LEN; }
    }
    let mut pos = 0usize;
    write_byte(out, &mut pos, PREFIX_TOKEN)?; write_slice(out, &mut pos, &prefix.category)?; write_byte(out, &mut pos, bf)?;
    if let Some((_, commitment)) = prefix.nft {
        if !commitment.is_empty() { write_byte(out, &mut pos, commitment.len() as u8)?; write_slice(out, &mut pos, commitment)?; }
    }
    if prefix.fungible_amount > 0 { write_compact_size(out, &mut pos, prefix.fungible_amount)?; }
    Ok(pos)
}

/// Encodes a mutable CashTokens output prefix (`0xef || category || bitfield || len || state`).
pub fn encode_cashtokens_prefix(
    token_category: &[u8; 32], nft_commitment: &[u8; NFT_COMMITMENT_LEN], fungible_amount: u64, out: &mut [u8],
) -> Result<usize, CashVmError> {
    encode_cashtokens_prefix_v2(&CashTokensPrefix {
        category: *token_category, nft: Some((TokenCapability::Mutable, nft_commitment)), fungible_amount,
    }, out)
}

/// Decodes and validates a CHIP-2021-03 CashTokens prefix, returning `(prefix, bytes_consumed)`.
pub fn decode_cashtokens_prefix(bytes: &[u8]) -> Result<(CashTokensPrefix<'_>, usize), CashVmError> {
    if bytes.len() < 34 || bytes[0] != PREFIX_TOKEN { return Err(CashVmError::InvalidTokenPrefix); }
    let mut category = [0u8; 32]; category.copy_from_slice(&bytes[1..33]);
    let bf = bytes[33];
    if (bf & TOKEN_BITFIELD_RESERVED) != 0 { return Err(CashVmError::InvalidTokenPrefix); }
    let (has_amount, has_nft, has_len) = ((bf & TOKEN_BITFIELD_HAS_AMOUNT) != 0, (bf & TOKEN_BITFIELD_HAS_NFT) != 0, (bf & TOKEN_BITFIELD_HAS_COMMITMENT_LEN) != 0);
    let cap_bits = bf & TOKEN_CAPABILITY_MASK;
    if !has_nft && (!has_amount || has_len || cap_bits != 0) { return Err(CashVmError::InvalidTokenPrefix); }
    let mut pos = 34usize;
    let nft = if has_nft {
        let cap = TokenCapability::from_u8(cap_bits).ok_or(CashVmError::InvalidTokenPrefix)?;
        let commitment = if has_len {
            if pos >= bytes.len() { return Err(CashVmError::UnexpectedEof); }
            let clen = usize::from(bytes[pos]); pos += 1;
            if clen == 0 || clen > TOKEN_MAX_COMMITMENT_LEN { return Err(CashVmError::InvalidCommitmentLength); }
            let end = pos.checked_add(clen).ok_or(CashVmError::UnexpectedEof)?;
            if end > bytes.len() { return Err(CashVmError::UnexpectedEof); }
            let s = &bytes[pos..end]; pos = end; s
        } else { &bytes[pos..pos] };
        Some((cap, commitment))
    } else { None };
    let fungible_amount = if has_amount {
        let amt = read_compact_size(bytes, &mut pos)?;
        if amt == 0 || amt > TOKEN_MAX_FUNGIBLE_AMOUNT { return Err(CashVmError::InvalidTokenPrefix); }
        amt
    } else { 0 };
    Ok((CashTokensPrefix { category, nft, fungible_amount }, pos))
}

/// Anchor kind discriminant packed into the low nibble of byte `[7] = (version << 4) | kind`.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Ql42AnchorKind { EpochRoot = 0x01, TaxEscrow = 0x02 }

/// Canonical versioned, kind-tagged 83-byte `"QL42"` payload (`[0..7] = 6a 4c 50 "QL42"`, `[7] = (ver<<4)|kind`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Ql42AnchorPayload {
    EpochRoot { epoch_root: [u8; 32], nquin_digest: [u8; 32], epoch: u64, flags: u16 },
    TaxEscrow { rail_mode: u8, escrow_state: u8, flags: u8, epoch: u64, plan_digest: [u8; 32], anchor_blake3: [u8; 32] },
}

/// Encodes a `Ql42AnchorPayload` into its exact 83-byte minimaldata `OP_RETURN` script.
pub fn encode_ql42_anchor(anchor: &Ql42AnchorPayload) -> [u8; QL42_ANCHOR_LEN] {
    let mut payload = [0u8; QL42_PAYLOAD_LEN];
    payload[0..4].copy_from_slice(&LOKAD_ID_QUALIA);
    match anchor {
        Ql42AnchorPayload::EpochRoot { epoch_root, nquin_digest, epoch, flags } => {
            payload[4] = QL42_TAG_EPOCH_ROOT_V1;
            payload[5..37].copy_from_slice(epoch_root); payload[37..69].copy_from_slice(nquin_digest);
            payload[69..77].copy_from_slice(&epoch.to_le_bytes());
            payload[77..79].copy_from_slice(&flags.to_le_bytes()); payload[79] = 0;
        }
        Ql42AnchorPayload::TaxEscrow { rail_mode, escrow_state, flags, epoch, plan_digest, anchor_blake3 } => {
            payload[4] = QL42_TAG_TAX_ESCROW_V1;
            payload[5] = *rail_mode; payload[6] = *escrow_state; payload[7] = *flags;
            payload[8..16].copy_from_slice(&epoch.to_le_bytes());
            payload[16..48].copy_from_slice(plan_digest); payload[48..80].copy_from_slice(anchor_blake3);
        }
    }
    let (mut out, mut pos) = ([0u8; QL42_ANCHOR_LEN], 0usize);
    let _ = write_byte(&mut out, &mut pos, OP_RETURN);
    let _ = push_minimal_data(&mut out, &mut pos, &payload);
    debug_assert_eq!(pos, QL42_ANCHOR_LEN);
    out
}

/// Decodes and validates a canonical 83-byte `"QL42"` anchor, rejecting unknown version/kind bytes.
pub fn decode_ql42_anchor(script: &[u8]) -> Result<Ql42AnchorPayload, CashVmError> {
    if script.len() != QL42_ANCHOR_LEN { return Err(CashVmError::InvalidAnchorLength); }
    if script[0] != OP_RETURN { return Err(CashVmError::InvalidAnchorPrefix); }
    let mut pos = 1usize;
    let payload = read_minimal_data(script, &mut pos)?;
    if pos != script.len() || payload.len() != QL42_PAYLOAD_LEN { return Err(CashVmError::InvalidAnchorLength); }
    if payload[0..4] != LOKAD_ID_QUALIA { return Err(CashVmError::InvalidLokadId); }
    let (version, kind) = (payload[4] >> 4, payload[4] & 0x0f);
    if version != QL42_VERSION_V1 { return Err(CashVmError::UnsupportedAnchorVersion { version }); }
    match kind {
        0x01 => {
            if payload[79] != 0 { return Err(CashVmError::NonZeroReservedByte); }
            let (mut epoch_root, mut nquin_digest, mut ep) = ([0u8; 32], [0u8; 32], [0u8; 8]);
            epoch_root.copy_from_slice(&payload[5..37]); nquin_digest.copy_from_slice(&payload[37..69]);
            ep.copy_from_slice(&payload[69..77]);
            Ok(Ql42AnchorPayload::EpochRoot { epoch_root, nquin_digest, epoch: u64::from_le_bytes(ep), flags: u16::from_le_bytes([payload[77], payload[78]]) })
        }
        0x02 => {
            let (mut ep, mut plan_digest, mut anchor_blake3) = ([0u8; 8], [0u8; 32], [0u8; 32]);
            ep.copy_from_slice(&payload[8..16]); plan_digest.copy_from_slice(&payload[16..48]);
            anchor_blake3.copy_from_slice(&payload[48..80]);
            Ok(Ql42AnchorPayload::TaxEscrow { rail_mode: payload[5], escrow_state: payload[6], flags: payload[7], epoch: u64::from_le_bytes(ep), plan_digest, anchor_blake3 })
        }
        _ => Err(CashVmError::InvalidAnchorKind { kind }),
    }
}

/// Convenience struct for the `EpochRoot` variant of the canonical 83-byte `"QL42"` anchor.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Ql42Anchor { pub epoch_root: [u8; 32], pub nquin_digest: [u8; 32], pub epoch: u64, pub flags: u16 }

/// Builds a canonical 83-byte `EpochRoot` v1 `"QL42"` `OP_RETURN` anchor script.
pub fn build_ql42_anchor(anchor: &Ql42Anchor) -> [u8; QL42_ANCHOR_LEN] {
    encode_ql42_anchor(&Ql42AnchorPayload::EpochRoot { epoch_root: anchor.epoch_root, nquin_digest: anchor.nquin_digest, epoch: anchor.epoch, flags: anchor.flags })
}

/// Parses a canonical 83-byte `EpochRoot` v1 `"QL42"` anchor, rejecting other kinds/versions.
pub fn parse_ql42_anchor(script: &[u8]) -> Result<Ql42Anchor, CashVmError> {
    match decode_ql42_anchor(script)? {
        Ql42AnchorPayload::EpochRoot { epoch_root, nquin_digest, epoch, flags } => Ok(Ql42Anchor { epoch_root, nquin_digest, epoch, flags }),
        Ql42AnchorPayload::TaxEscrow { .. } => Err(CashVmError::InvalidAnchorKind { kind: Ql42AnchorKind::TaxEscrow as u8 }),
    }
}
