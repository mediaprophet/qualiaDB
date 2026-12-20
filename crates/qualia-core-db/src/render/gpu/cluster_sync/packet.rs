//! `WP-SOTA-22` Phase 2a: Exact 134-byte `FrameSyncPacket` (`QFSP` + Castagnoli `CRC32C`),
//! QECP/CRY-02 session-authenticated envelopes (`AuthenticatedSyncFrame`), and `K = 1`
//! zero-network in-process fast-path dispatch.
//!
//! Binary wire layout matches `anvil-core/src/cluster_sync.rs` byte-for-byte.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use core::fmt;
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::crypto::network::kdf::{hkdf_sha384, hmac_sha384, hmac_sha384_verify};

pub const FRAME_SYNC_MAGIC: [u8; 4] = *b"QFSP";
pub const FRAME_SYNC_VERSION: u16 = 1;
pub const FRAME_SYNC_PACKET_MAX_BYTES: usize = 2048;
pub const FRAME_SYNC_WIRE_BYTES: usize = 134;
pub const AUTHENTICATED_SYNC_FRAME_BYTES: usize = 8 + FRAME_SYNC_WIRE_BYTES + 48;

const FLAG_QECP_AUTHENTICATED: u8 = 1 << 0;
const QECP_SYNC_KDF_SALT: &[u8] = b"qualia-cluster-sync-qecp-cry02-v1";
const QECP_SYNC_MAC_DOMAIN: &[u8] = b"QFSP-QECP-v1";

/// Fault-isolated cluster presentation and scheduling policy (`anvil-core` parity).
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClusterSyncPolicy {
    StrictGenlock = 0,
    #[default]
    SoftPace = 1,
    HeadlessTilePool = 2,
}

impl ClusterSyncPolicy {
    pub const fn as_canonical_tag(self) -> &'static str {
        match self {
            Self::StrictGenlock => "strict-genlock",
            Self::SoftPace => "soft-pace",
            Self::HeadlessTilePool => "headless-tile-pool",
        }
    }
}

/// Ordered clock and swap-barrier synchronization degradation ladder (`anvil-core` parity).
#[repr(u8)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClockSyncLadder {
    #[default]
    LocalSwapGroup = 0,
    HardwareGenlock = 1,
    Ieee1588Ptp = 2,
    SoftPaceLan = 3,
}

impl ClockSyncLadder {
    pub const fn as_canonical_tag(self) -> &'static str {
        match self {
            Self::LocalSwapGroup => "local-swap-group",
            Self::HardwareGenlock => "hardware-genlock",
            Self::Ieee1588Ptp => "ieee-1588-ptp",
            Self::SoftPaceLan => "soft-pace-lan",
        }
    }

    /// Select the strongest synchronization rung available for `host_count` hosts.
    pub const fn select_strongest(host_count: usize, hardware_genlock_available: bool, ptp_available: bool) -> Self {
        if host_count <= 1 {
            Self::LocalSwapGroup
        } else if hardware_genlock_available {
            Self::HardwareGenlock
        } else if ptp_available {
            Self::Ieee1588Ptp
        } else {
            Self::SoftPaceLan
        }
    }
}

/// Fail-closed validation, codec, QECP auth, reduction, and scheduling errors.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ClusterSyncError {
    InvalidMagic,
    UnsupportedVersion(u16),
    PacketTooLarge { actual: usize, max: usize },
    InvalidPacketLength { expected: usize, actual: usize },
    BufferTooSmall { required: usize, capacity: usize },
    ChecksumMismatch,
    UnknownSyncPolicy(u8),
    UnknownClockLadder(u8),
    InvalidFlags(u8),
    NonZeroReservedByte(u8),
    NonFiniteFloat,
    InvalidSunDirection,
    InvalidCameraMotor,
    ZeroMasterDigest,
    ZeroHostCount,
    ZeroGpuCount,
    ZeroDisplayCount,
    LocalSwapGroupAcrossNetworkedHosts,
    UnauthenticatedNetworkPacket,
    MissingQecpSessionKey,
    EmptySessionSecret,
    SessionIdMismatch { expected: u64, actual: u64 },
    AuthenticationFailed,
    EmptyExposureInput,
    InvalidExposureSummary,
    SampleCountOverflow,
    ZeroTiles,
    NoOnlineWorkers,
    InvalidWorkerEmaMs,
    DuplicateWorkerSlot { host_index: u32, adapter_index: u32 },
    InvalidHostIndex { host_index: u32, host_count: u32 },
    InvalidDeadlineMs,
    InvalidTelemetry,
    SeamGateFailed,
}

impl fmt::Display for ClusterSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ClusterSyncError::{self:?}")
    }
}

impl std::error::Error for ClusterSyncError {}

pub fn is_zero_digest(digest: &[u8; 32]) -> bool {
    digest.iter().all(|&b| b == 0)
}

pub(crate) fn validate_sun_and_camera(sun_direction: &[f32; 3], camera_pose_pga: &[f32; 8]) -> Result<(), ClusterSyncError> {
    if sun_direction.iter().any(|v| !v.is_finite()) || camera_pose_pga.iter().any(|v| !v.is_finite()) {
        return Err(ClusterSyncError::NonFiniteFloat);
    }
    let sun_sq: f32 = sun_direction.iter().map(|v| v * v).sum();
    if !sun_sq.is_finite() || sun_sq <= 1e-12 {
        return Err(ClusterSyncError::InvalidSunDirection);
    }
    let rotor_sq: f32 = camera_pose_pga[..4].iter().map(|v| v * v).sum();
    if !rotor_sq.is_finite() || rotor_sq <= 1e-12 {
        return Err(ClusterSyncError::InvalidCameraMotor);
    }
    Ok(())
}

/// Compact deterministic control-plane broadcast packet (`134 B <= 2 KiB`), byte-identical to
/// `anvil-core::cluster_sync::FrameSyncPacket`.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct FrameSyncPacket {
    pub version: u16,
    pub frame_index: u64,
    pub sim_time_ns: u64,
    pub ptp_epoch_ns: u64,
    pub rig_exposure_ev: f32,
    pub sun_direction: [f32; 3],
    pub wind_seed: u64,
    pub camera_pose_pga: [f32; 8],
    pub master_sha256: [u8; 32],
    pub sync_policy: ClusterSyncPolicy,
    pub clock_ladder: ClockSyncLadder,
    pub host_count: u32,
    pub display_count: u32,
    pub qecp_authenticated: bool,
    pub crc32c: u32,
}

impl FrameSyncPacket {
    pub const fn requires_network_broadcast(&self) -> bool {
        self.host_count > 1
    }

    pub fn validate(&self) -> Result<(), ClusterSyncError> {
        if self.version != FRAME_SYNC_VERSION { return Err(ClusterSyncError::UnsupportedVersion(self.version)); }
        if !self.rig_exposure_ev.is_finite() { return Err(ClusterSyncError::NonFiniteFloat); }
        validate_sun_and_camera(&self.sun_direction, &self.camera_pose_pga)?;
        if is_zero_digest(&self.master_sha256) { return Err(ClusterSyncError::ZeroMasterDigest); }
        if self.host_count == 0 { return Err(ClusterSyncError::ZeroHostCount); }
        if self.display_count == 0 { return Err(ClusterSyncError::ZeroDisplayCount); }
        if self.host_count > 1 && self.clock_ladder == ClockSyncLadder::LocalSwapGroup {
            return Err(ClusterSyncError::LocalSwapGroupAcrossNetworkedHosts);
        }
        if self.host_count > 1 && !self.qecp_authenticated {
            return Err(ClusterSyncError::UnauthenticatedNetworkPacket);
        }
        Ok(())
    }

    pub fn encode_bytes(&self, out: &mut [u8]) -> Result<usize, ClusterSyncError> {
        self.validate()?;
        if out.len() < FRAME_SYNC_WIRE_BYTES {
            return Err(ClusterSyncError::BufferTooSmall { required: FRAME_SYNC_WIRE_BYTES, capacity: out.len() });
        }
        out[0..4].copy_from_slice(&FRAME_SYNC_MAGIC);
        out[4..6].copy_from_slice(&self.version.to_le_bytes());
        out[6..14].copy_from_slice(&self.frame_index.to_le_bytes());
        out[14..22].copy_from_slice(&self.sim_time_ns.to_le_bytes());
        out[22..30].copy_from_slice(&self.ptp_epoch_ns.to_le_bytes());
        out[30..34].copy_from_slice(&self.rig_exposure_ev.to_le_bytes());
        write_f32_slice(&mut out[34..46], &self.sun_direction);
        out[46..54].copy_from_slice(&self.wind_seed.to_le_bytes());
        write_f32_slice(&mut out[54..86], &self.camera_pose_pga);
        out[86..118].copy_from_slice(&self.master_sha256);
        (out[118], out[119], out[120], out[121]) =
            (self.sync_policy as u8, self.clock_ladder as u8, u8::from(self.qecp_authenticated), 0);
        out[122..126].copy_from_slice(&self.host_count.to_le_bytes());
        out[126..130].copy_from_slice(&self.display_count.to_le_bytes());
        let crc = compute_crc32c(&out[..130]);
        out[130..134].copy_from_slice(&crc.to_le_bytes());
        Ok(FRAME_SYNC_WIRE_BYTES)
    }

    pub fn encode_fixed(&self) -> Result<[u8; FRAME_SYNC_WIRE_BYTES], ClusterSyncError> {
        let mut buf = [0u8; FRAME_SYNC_WIRE_BYTES];
        let written = self.encode_bytes(&mut buf)?;
        debug_assert_eq!(written, FRAME_SYNC_WIRE_BYTES);
        Ok(buf)
    }

    pub fn decode_bytes(bytes: &[u8]) -> Result<Self, ClusterSyncError> {
        if bytes.len() > FRAME_SYNC_PACKET_MAX_BYTES {
            return Err(ClusterSyncError::PacketTooLarge { actual: bytes.len(), max: FRAME_SYNC_PACKET_MAX_BYTES });
        }
        if bytes.len() != FRAME_SYNC_WIRE_BYTES {
            return Err(ClusterSyncError::InvalidPacketLength { expected: FRAME_SYNC_WIRE_BYTES, actual: bytes.len() });
        }
        if bytes[0..4] != FRAME_SYNC_MAGIC { return Err(ClusterSyncError::InvalidMagic); }
        let stored_crc = u32::from_le_bytes(read_u8x4(bytes, 130));
        if compute_crc32c(&bytes[..130]) != stored_crc { return Err(ClusterSyncError::ChecksumMismatch); }
        let sync_policy = match bytes[118] {
            0 => ClusterSyncPolicy::StrictGenlock,
            1 => ClusterSyncPolicy::SoftPace,
            2 => ClusterSyncPolicy::HeadlessTilePool,
            other => return Err(ClusterSyncError::UnknownSyncPolicy(other)),
        };
        let clock_ladder = match bytes[119] {
            0 => ClockSyncLadder::LocalSwapGroup,
            1 => ClockSyncLadder::HardwareGenlock,
            2 => ClockSyncLadder::Ieee1588Ptp,
            3 => ClockSyncLadder::SoftPaceLan,
            other => return Err(ClusterSyncError::UnknownClockLadder(other)),
        };
        if (bytes[120] & !FLAG_QECP_AUTHENTICATED) != 0 { return Err(ClusterSyncError::InvalidFlags(bytes[120])); }
        if bytes[121] != 0 { return Err(ClusterSyncError::NonZeroReservedByte(bytes[121])); }
        let mut master_sha256 = [0u8; 32];
        master_sha256.copy_from_slice(&bytes[86..118]);
        let pkt = Self {
            version: u16::from_le_bytes([bytes[4], bytes[5]]),
            frame_index: u64::from_le_bytes(read_u8x8(bytes, 6)),
            sim_time_ns: u64::from_le_bytes(read_u8x8(bytes, 14)),
            ptp_epoch_ns: u64::from_le_bytes(read_u8x8(bytes, 22)),
            rig_exposure_ev: f32::from_le_bytes(read_u8x4(bytes, 30)),
            sun_direction: read_f32_array::<3>(&bytes[34..46]),
            wind_seed: u64::from_le_bytes(read_u8x8(bytes, 46)),
            camera_pose_pga: read_f32_array::<8>(&bytes[54..86]),
            master_sha256,
            sync_policy,
            clock_ladder,
            host_count: u32::from_le_bytes(read_u8x4(bytes, 122)),
            display_count: u32::from_le_bytes(read_u8x4(bytes, 126)),
            qecp_authenticated: (bytes[120] & FLAG_QECP_AUTHENTICATED) != 0,
            crc32c: stored_crc,
        };
        pkt.validate()?;
        Ok(pkt)
    }
}

/// Session-scoped QECP/CRY-02 authentication key derived via HKDF-SHA-384 (zeroized on drop).
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct QecpSyncSessionKey {
    session_id: u64,
    mac_key: [u8; 48],
}

impl fmt::Debug for QecpSyncSessionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QecpSyncSessionKey")
            .field("session_id", &self.session_id)
            .field("mac_key", &"<redacted>")
            .finish()
    }
}

impl QecpSyncSessionKey {
    pub fn derive(session_id: u64, qlink_shared_secret: &[u8]) -> Result<Self, ClusterSyncError> {
        if qlink_shared_secret.is_empty() || qlink_shared_secret.iter().all(|&b| b == 0) {
            return Err(ClusterSyncError::EmptySessionSecret);
        }
        let mut info = [0u8; 20];
        info[..12].copy_from_slice(b"QFSP-KEY-v1:");
        info[12..20].copy_from_slice(&session_id.to_le_bytes());
        let mut mac_key = [0u8; 48];
        hkdf_sha384(Some(QECP_SYNC_KDF_SALT), qlink_shared_secret, &info, &mut mac_key)
            .map_err(|_| ClusterSyncError::AuthenticationFailed)?;
        Ok(Self { session_id, mac_key })
    }

    pub const fn session_id(&self) -> u64 {
        self.session_id
    }

    pub fn is_zeroized(&self) -> bool {
        self.mac_key.iter().all(|&b| b == 0)
    }
}

/// Fail-closed QECP/CRY-02 authenticated broadcast envelope binding the 134-byte `FrameSyncPacket`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthenticatedSyncFrame {
    pub session_id: u64,
    pub packet_bytes: [u8; FRAME_SYNC_WIRE_BYTES],
    pub mac_sha384: [u8; 48],
}

impl AuthenticatedSyncFrame {
    pub fn seal(packet: &FrameSyncPacket, key: &QecpSyncSessionKey) -> Result<Self, ClusterSyncError> {
        if key.is_zeroized() { return Err(ClusterSyncError::EmptySessionSecret); }
        if packet.host_count <= 1 { return Err(ClusterSyncError::InvalidTelemetry); }
        if !packet.qecp_authenticated { return Err(ClusterSyncError::UnauthenticatedNetworkPacket); }
        let packet_bytes = packet.encode_fixed()?;
        let mac_input = build_mac_input(key.session_id, &packet_bytes);
        let mut mac_sha384 = [0u8; 48];
        hmac_sha384(&key.mac_key, &mac_input, &mut mac_sha384)
            .map_err(|_| ClusterSyncError::AuthenticationFailed)?;
        Ok(Self { session_id: key.session_id, packet_bytes, mac_sha384 })
    }

    pub fn verify_and_decode(&self, key: &QecpSyncSessionKey) -> Result<FrameSyncPacket, ClusterSyncError> {
        if key.is_zeroized() { return Err(ClusterSyncError::EmptySessionSecret); }
        if self.session_id != key.session_id {
            return Err(ClusterSyncError::SessionIdMismatch { expected: key.session_id, actual: self.session_id });
        }
        let mac_input = build_mac_input(self.session_id, &self.packet_bytes);
        hmac_sha384_verify(&key.mac_key, &mac_input, &self.mac_sha384)
            .map_err(|_| ClusterSyncError::AuthenticationFailed)?;
        let pkt = FrameSyncPacket::decode_bytes(&self.packet_bytes)?;
        if pkt.host_count <= 1 || !pkt.qecp_authenticated {
            return Err(ClusterSyncError::UnauthenticatedNetworkPacket);
        }
        Ok(pkt)
    }

    pub fn to_wire_bytes(&self) -> [u8; AUTHENTICATED_SYNC_FRAME_BYTES] {
        let mut out = [0u8; AUTHENTICATED_SYNC_FRAME_BYTES];
        out[0..8].copy_from_slice(&self.session_id.to_le_bytes());
        out[8..8 + FRAME_SYNC_WIRE_BYTES].copy_from_slice(&self.packet_bytes);
        out[8 + FRAME_SYNC_WIRE_BYTES..].copy_from_slice(&self.mac_sha384);
        out
    }

    pub fn from_wire_bytes(bytes: &[u8]) -> Result<Self, ClusterSyncError> {
        if bytes.len() > FRAME_SYNC_PACKET_MAX_BYTES {
            return Err(ClusterSyncError::PacketTooLarge { actual: bytes.len(), max: FRAME_SYNC_PACKET_MAX_BYTES });
        }
        if bytes.len() != AUTHENTICATED_SYNC_FRAME_BYTES {
            return Err(ClusterSyncError::InvalidPacketLength {
                expected: AUTHENTICATED_SYNC_FRAME_BYTES,
                actual: bytes.len(),
            });
        }
        let mut packet_bytes = [0u8; FRAME_SYNC_WIRE_BYTES];
        packet_bytes.copy_from_slice(&bytes[8..8 + FRAME_SYNC_WIRE_BYTES]);
        let mut mac_sha384 = [0u8; 48];
        mac_sha384.copy_from_slice(&bytes[8 + FRAME_SYNC_WIRE_BYTES..]);
        Ok(Self { session_id: u64::from_le_bytes(read_u8x8(bytes, 0)), packet_bytes, mac_sha384 })
    }
}

/// Dispatch result proving `K = 1` zero-network fast path vs `K > 1` QECP network broadcast.
#[derive(Clone, Debug, PartialEq)]
pub enum SyncDispatchResult {
    ZeroNetLocal {
        frame_index: u64,
        sim_time_ns: u64,
        rig_exposure_ev: f32,
        master_sha256: [u8; 32],
        frame_sync_bytes: u32,
        clock_ladder: ClockSyncLadder,
    },
    NetworkBroadcast {
        packet: FrameSyncPacket,
        envelope: AuthenticatedSyncFrame,
        frame_sync_bytes: u32,
    },
}

fn build_mac_input(session_id: u64, packet_bytes: &[u8; FRAME_SYNC_WIRE_BYTES]) -> [u8; 12 + 8 + FRAME_SYNC_WIRE_BYTES] {
    let mut out = [0u8; 12 + 8 + FRAME_SYNC_WIRE_BYTES];
    out[..12].copy_from_slice(QECP_SYNC_MAC_DOMAIN);
    out[12..20].copy_from_slice(&session_id.to_le_bytes());
    out[20..].copy_from_slice(packet_bytes);
    out
}

fn write_f32_slice(dst: &mut [u8], vals: &[f32]) {
    for (i, v) in vals.iter().enumerate() { dst[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes()); }
}

fn read_f32_array<const N: usize>(src: &[u8]) -> [f32; N] {
    let mut out = [0.0_f32; N];
    for (i, slot) in out.iter_mut().enumerate() { *slot = f32::from_le_bytes(read_u8x4(src, i * 4)); }
    out
}

/// Castagnoli CRC32C (`0x82F6_3B78`), bit-exact with `anvil-core::cluster_sync::compute_crc32c`.
pub const fn compute_crc32c(bytes: &[u8]) -> u32 {
    let (mut crc, mut i) = (0xFFFF_FFFF_u32, 0);
    while i < bytes.len() {
        crc ^= bytes[i] as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = (crc >> 1) ^ (0x82F6_3B78 & (crc & 1).wrapping_neg());
            bit += 1;
        }
        i += 1;
    }
    !crc
}

#[inline]
const fn read_u8x4(b: &[u8], o: usize) -> [u8; 4] { [b[o], b[o + 1], b[o + 2], b[o + 3]] }

#[inline]
const fn read_u8x8(b: &[u8], o: usize) -> [u8; 8] {
    [b[o], b[o + 1], b[o + 2], b[o + 3], b[o + 4], b[o + 5], b[o + 6], b[o + 7]]
}
