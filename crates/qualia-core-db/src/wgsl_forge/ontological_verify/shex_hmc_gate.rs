//! Stage 1 ShEx validation: cyclic/streaming `.hmc` shape pruning and membrane port contracts.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//! Zero-heap, strictly iterative verifier over `&[NQuin]` enforcing anti-dual-typing on
//! `WireframeStub`, exclusive membrane port ownership, conflict-free port declarations, and
//! transitive multi-hop channel-injection denial across nested `.hmc` capsules.

use crate::NQuin;

use super::{predicates as P, unpack_bool, unpack_int, MAX_HMC_CAPSULES};

pub const MAX_HMC_DEPTH: u8 = 8;
pub const MAX_MEMBRANE_PORTS: usize = 64;
const MAX_CONTAINMENT_EDGES: usize = 64;
const MAX_CHANNEL_INJECTIONS: usize = 64;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MembraneChannel {
    Acoustics = 1, AmbientRadiance = 2, ThermalOffset = 3, MoistureFilm = 4,
    Precipitation = 5, WindField = 6, GeometryProxy = 7, SpectralIrradiance = 8,
}

impl MembraneChannel {
    #[inline]
    pub const fn decode(raw: u64) -> Option<Self> {
        if let Some(code) = unpack_int(raw) {
            return match code {
                1 => Some(Self::Acoustics), 2 => Some(Self::AmbientRadiance),
                3 => Some(Self::ThermalOffset), 4 => Some(Self::MoistureFilm),
                5 => Some(Self::Precipitation), 6 => Some(Self::WindField),
                7 => Some(Self::GeometryProxy), 8 => Some(Self::SpectralIrradiance),
                _ => None,
            };
        }
        match raw {
            P::CH_ACOUSTICS => Some(Self::Acoustics), P::CH_AMBIENT_RADIANCE => Some(Self::AmbientRadiance),
            P::CH_THERMAL_OFFSET => Some(Self::ThermalOffset), P::CH_MOISTURE_FILM => Some(Self::MoistureFilm),
            P::CH_PRECIPITATION => Some(Self::Precipitation), P::CH_WIND_FIELD => Some(Self::WindField),
            P::CH_GEOMETRY_PROXY => Some(Self::GeometryProxy), P::CH_SPECTRAL_IRRADIANCE => Some(Self::SpectralIrradiance),
            _ => None,
        }
    }

    #[inline]
    const fn bit(self) -> u8 { 1u8 << ((self as u8) - 1) }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortDirection { Inbound = 1, Outbound = 2, Bidirectional = 3 }

impl PortDirection {
    #[inline]
    pub const fn decode(raw: u64) -> Option<Self> {
        match unpack_int(raw) {
            Some(1) => Some(Self::Inbound),
            Some(2) => Some(Self::Outbound),
            Some(3) => Some(Self::Bidirectional),
            _ => None,
        }
    }

    #[inline]
    pub const fn accepts_inbound(self) -> bool {
        matches!(self, Self::Inbound | Self::Bidirectional)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ShexGateSummary {
    pub validated_capsules: usize,
    pub validated_ports: usize,
    pub pruned_stubs: usize,
    pub max_observed_depth: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShexGateError {
    ZeroIdentifier { predicate: u64 },
    DualTypedWireframeStub { subject: u64 },
    StubHasForbiddenAssertion { subject: u64, predicate: u64 },
    MalformedPort { port_id: u64 },
    PortOwnershipConflict { port_id: u64, existing_owner: u64, new_owner: u64 },
    ConflictingPortDeclaration { port_id: u64, predicate: u64 },
    DanglingPort { capsule_id: u64, port_id: u64 },
    UnknownParentCapsule { parent_id: u64, child_id: u64 },
    UnknownChildCapsule { parent_id: u64, child_id: u64 },
    CycleDetected { parent_id: u64, child_id: u64 },
    CyclicDepthExceeded { capsule_id: u64, depth: u8, max_depth: u8 },
    DeniedChannelInjection { parent_id: u64, child_id: u64, channel: MembraneChannel },
    TableFull { kind: &'static str, capacity: usize },
}

#[derive(Clone, Copy, Default)]
struct CapsuleSlot {
    id: u64,
    is_stub: bool,
    is_capsule: bool,
    is_other_type: bool,
    forbidden_pred: u64,
    has_incoming_edge: bool,
}

#[derive(Clone, Copy, Default)]
struct PortSlot {
    id: u64,
    owner: u64,
    typed_port: bool,
    direction: Option<PortDirection>,
    channel: Option<MembraneChannel>,
    allowed: Option<bool>,
}

fn find_cap(slots: &[CapsuleSlot; MAX_HMC_CAPSULES], len: usize, id: u64) -> Option<usize> {
    (0..len).find(|&i| slots[i].id == id)
}

fn add_cap(slots: &mut [CapsuleSlot; MAX_HMC_CAPSULES], len: &mut usize, id: u64) -> Result<usize, ShexGateError> {
    if id == 0 {
        return Err(ShexGateError::ZeroIdentifier { predicate: P::RDF_TYPE });
    }
    if let Some(i) = find_cap(slots, *len, id) {
        return Ok(i);
    }
    if *len >= MAX_HMC_CAPSULES {
        return Err(ShexGateError::TableFull { kind: "hmc_capsules", capacity: MAX_HMC_CAPSULES });
    }
    let idx = *len;
    slots[idx] = CapsuleSlot { id, ..CapsuleSlot::default() };
    *len += 1;
    Ok(idx)
}

fn add_port(ports: &mut [PortSlot; MAX_MEMBRANE_PORTS], len: &mut usize, id: u64) -> Result<usize, ShexGateError> {
    if id == 0 {
        return Err(ShexGateError::ZeroIdentifier { predicate: P::HAS_MEMBRANE_PORT });
    }
    if let Some(i) = (0..*len).find(|&i| ports[i].id == id) {
        return Ok(i);
    }
    if *len >= MAX_MEMBRANE_PORTS {
        return Err(ShexGateError::TableFull { kind: "membrane_ports", capacity: MAX_MEMBRANE_PORTS });
    }
    let idx = *len;
    ports[idx] = PortSlot { id, ..PortSlot::default() };
    *len += 1;
    Ok(idx)
}

#[inline]
fn set_port_field<T: Copy + PartialEq>(
    slot: &mut Option<T>,
    val: T,
    port_id: u64,
    predicate: u64,
) -> Result<(), ShexGateError> {
    match *slot {
        Some(prev) if prev != val => Err(ShexGateError::ConflictingPortDeclaration { port_id, predicate }),
        _ => { *slot = Some(val); Ok(()) }
    }
}

#[inline]
fn mark_non_stub(
    slots: &mut [CapsuleSlot; MAX_HMC_CAPSULES],
    len: &mut usize,
    subject: u64,
    pred: u64,
) -> Result<(), ShexGateError> {
    if subject == 0 {
        return Ok(());
    }
    if let Some(i) = find_cap(slots, *len, subject) {
        if slots[i].forbidden_pred == 0 {
            slots[i].forbidden_pred = pred;
        }
    } else if *len < MAX_HMC_CAPSULES {
        slots[*len] = CapsuleSlot { id: subject, forbidden_pred: pred, ..CapsuleSlot::default() };
        *len += 1;
    }
    Ok(())
}

#[inline]
fn check_port_complete(p: &PortSlot) -> Result<(), ShexGateError> {
    if !p.typed_port || p.direction.is_none() || p.channel.is_none() || p.allowed.is_none() {
        return Err(ShexGateError::MalformedPort { port_id: p.id });
    }
    Ok(())
}

/// Validate `.hmc` capsule nesting, `WireframeStub` exclusivity/pruning, port ownership, and
/// transitive multi-hop channel-injection denial. Zero-heap and strictly iterative.
pub fn validate_shex_hmc_graph(quins: &[NQuin], max_cycle_depth: u8) -> Result<ShexGateSummary, ShexGateError> {
    let mut caps = [CapsuleSlot::default(); MAX_HMC_CAPSULES];
    let mut ports = [PortSlot::default(); MAX_MEMBRANE_PORTS];
    let mut port_refs = [(0u64, 0u64); MAX_MEMBRANE_PORTS];
    let mut edges = [(0u64, 0u64); MAX_CONTAINMENT_EDGES];
    let mut injections = [(0u64, MembraneChannel::Acoustics); MAX_CHANNEL_INJECTIONS];
    let (mut cap_len, mut port_len, mut ref_len, mut edge_len, mut inj_len) = (0, 0, 0, 0, 0);

    for q in quins {
        let p = q.predicate;
        match p {
            P::RDF_TYPE => match q.object {
                P::CLASS_HMC_CAPSULE => { let i = add_cap(&mut caps, &mut cap_len, q.subject)?; caps[i].is_capsule = true; }
                P::CLASS_WIREFRAME_STUB => { let i = add_cap(&mut caps, &mut cap_len, q.subject)?; caps[i].is_stub = true; }
                P::CLASS_MEMBRANE_PORT => {
                    let ci = add_cap(&mut caps, &mut cap_len, q.subject)?;
                    caps[ci].is_other_type = true;
                    let pi = add_port(&mut ports, &mut port_len, q.subject)?;
                    ports[pi].typed_port = true;
                }
                P::CLASS_P64_SURROGATE | P::CLASS_EMF_BINDING | P::CLASS_M64_BINDING | P::CLASS_QAC_BINDING | P::CLASS_HOLO_10D_BINDING => {
                    let i = add_cap(&mut caps, &mut cap_len, q.subject)?;
                    caps[i].is_other_type = true;
                }
                _ => {}
            },
            P::CONTAINS_CAPSULE => {
                if q.subject == 0 || q.object == 0 { return Err(ShexGateError::ZeroIdentifier { predicate: p }); }
                if edge_len >= MAX_CONTAINMENT_EDGES {
                    return Err(ShexGateError::TableFull { kind: "containment_edges", capacity: MAX_CONTAINMENT_EDGES });
                }
                edges[edge_len] = (q.subject, q.object);
                edge_len += 1;
                mark_non_stub(&mut caps, &mut cap_len, q.subject, p)?;
            }
            P::HAS_MEMBRANE_PORT => {
                if q.subject == 0 || q.object == 0 { return Err(ShexGateError::ZeroIdentifier { predicate: p }); }
                if ref_len >= MAX_MEMBRANE_PORTS {
                    return Err(ShexGateError::TableFull { kind: "port_refs", capacity: MAX_MEMBRANE_PORTS });
                }
                let pi = add_port(&mut ports, &mut port_len, q.object)?;
                if ports[pi].owner != 0 && ports[pi].owner != q.subject {
                    return Err(ShexGateError::PortOwnershipConflict {
                        port_id: q.object, existing_owner: ports[pi].owner, new_owner: q.subject,
                    });
                }
                ports[pi].owner = q.subject;
                port_refs[ref_len] = (q.subject, q.object);
                ref_len += 1;
                mark_non_stub(&mut caps, &mut cap_len, q.subject, p)?;
            }
            P::PORT_DIRECTION => {
                let d = PortDirection::decode(q.object).ok_or(ShexGateError::MalformedPort { port_id: q.subject })?;
                let i = add_port(&mut ports, &mut port_len, q.subject)?;
                set_port_field(&mut ports[i].direction, d, q.subject, p)?;
                mark_non_stub(&mut caps, &mut cap_len, q.subject, p)?;
            }
            P::PORT_CHANNEL => {
                let c = MembraneChannel::decode(q.object).ok_or(ShexGateError::MalformedPort { port_id: q.subject })?;
                let i = add_port(&mut ports, &mut port_len, q.subject)?;
                set_port_field(&mut ports[i].channel, c, q.subject, p)?;
                mark_non_stub(&mut caps, &mut cap_len, q.subject, p)?;
            }
            P::PORT_ALLOWED => {
                let a = unpack_bool(q.object).ok_or(ShexGateError::MalformedPort { port_id: q.subject })?;
                let i = add_port(&mut ports, &mut port_len, q.subject)?;
                set_port_field(&mut ports[i].allowed, a, q.subject, p)?;
                mark_non_stub(&mut caps, &mut cap_len, q.subject, p)?;
            }
            P::INJECTS_CHANNEL => {
                let c = MembraneChannel::decode(q.object).ok_or(ShexGateError::MalformedPort { port_id: q.subject })?;
                if inj_len >= MAX_CHANNEL_INJECTIONS {
                    return Err(ShexGateError::TableFull { kind: "channel_injections", capacity: MAX_CHANNEL_INJECTIONS });
                }
                injections[inj_len] = (q.subject, c);
                inj_len += 1;
                mark_non_stub(&mut caps, &mut cap_len, q.subject, p)?;
            }
            _ if p == P::MODEL_CHECKPOINT_DIGEST || p == P::P64_SURROGATE_KIND || p == P::P64_WEIGHT_BYTES
                || p == P::P64_INSTRUCTION_UNITS || p == P::P64_LOW_RANK_R || p == P::REQUESTS_SCENE_DEPTH
                || p == P::REQUESTS_BUFFER || p == P::HAS_UNBOUNDED_LOOP || p == P::LOOP_BOUND
                || p == P::MAX_RAYMARCH_STEPS || p == P::INSTRUCTION_COUNT || p == P::OVERRIDES_COLORIMETRIC =>
            {
                mark_non_stub(&mut caps, &mut cap_len, q.subject, p)?;
            }
            _ => {}
        }
    }

    // Anti-dual-typing guard for WireframeStub (order-independent).
    for c in &caps[..cap_len] {
        if c.is_stub && (c.is_capsule || c.is_other_type) {
            return Err(ShexGateError::DualTypedWireframeStub { subject: c.id });
        }
        if c.is_stub && c.forbidden_pred != 0 {
            return Err(ShexGateError::StubHasForbiddenAssertion { subject: c.id, predicate: c.forbidden_pred });
        }
    }

    for &(cap_id, port_id) in &port_refs[..ref_len] {
        let idx = (0..port_len).find(|&p| ports[p].id == port_id)
            .ok_or(ShexGateError::DanglingPort { capsule_id: cap_id, port_id })?;
        check_port_complete(&ports[idx])?;
    }
    for p in &ports[..port_len] {
        check_port_complete(p)?;
    }

    let mut pruned_stubs = 0usize;
    let mut chan_mask = [0u8; MAX_HMC_CAPSULES];
    for &(inj_parent, ch) in &injections[..inj_len] {
        if let Some(idx) = find_cap(&caps, cap_len, inj_parent) {
            chan_mask[idx] |= ch.bit();
        }
    }
    for &(parent_id, child_id) in &edges[..edge_len] {
        let parent_idx = find_cap(&caps, cap_len, parent_id)
            .ok_or(ShexGateError::UnknownParentCapsule { parent_id, child_id })?;
        if !caps[parent_idx].is_capsule || caps[parent_idx].is_stub {
            return Err(ShexGateError::UnknownParentCapsule { parent_id, child_id });
        }
        let child_idx = find_cap(&caps, cap_len, child_id)
            .ok_or(ShexGateError::UnknownChildCapsule { parent_id, child_id })?;
        if caps[child_idx].is_stub {
            pruned_stubs += 1;
            continue;
        }
        if !caps[child_idx].is_capsule {
            return Err(ShexGateError::UnknownChildCapsule { parent_id, child_id });
        }
        caps[child_idx].has_incoming_edge = true;
    }

    // Iterative 3-color DFS cycle & depth guard before transitive channel propagation.
    let mut color = [0u8; MAX_HMC_CAPSULES];
    let mut stack = [(0usize, 0u8, 0usize); MAX_HMC_CAPSULES];
    let mut max_observed_depth = 0u8;
    for roots_only in [true, false] {
        for start in 0..cap_len {
            let c = caps[start];
            if c.is_stub || !c.is_capsule || color[start] != 0 || (roots_only && c.has_incoming_edge) {
                continue;
            }
            max_observed_depth = run_dfs(
                start, &caps, cap_len, &edges, edge_len, max_cycle_depth,
                &mut color, &mut stack, max_observed_depth,
            )?;
        }
    }

    // Bounded transitive fixpoint propagating parent channel injections to nested descendants.
    for _ in 0..MAX_HMC_CAPSULES {
        let mut changed = false;
        for &(parent_id, child_id) in &edges[..edge_len] {
            let Some(p_idx) = find_cap(&caps, cap_len, parent_id) else { continue };
            let Some(c_idx) = find_cap(&caps, cap_len, child_id) else { continue };
            if caps[c_idx].is_stub {
                continue;
            }
            let incoming = chan_mask[p_idx];
            if incoming == 0 {
                continue;
            }
            for pt in &ports[..port_len] {
                if pt.owner == child_id && pt.direction.is_some_and(PortDirection::accepts_inbound) && pt.allowed == Some(false) {
                    if let Some(ch) = pt.channel {
                        if (incoming & ch.bit()) != 0 {
                            return Err(ShexGateError::DeniedChannelInjection { parent_id, child_id, channel: ch });
                        }
                    }
                }
            }
            let merged = chan_mask[c_idx] | incoming;
            if merged != chan_mask[c_idx] {
                chan_mask[c_idx] = merged;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let validated_capsules = caps[..cap_len].iter().filter(|c| c.is_capsule && !c.is_stub).count();
    Ok(ShexGateSummary { validated_capsules, validated_ports: port_len, pruned_stubs, max_observed_depth })
}

#[allow(clippy::too_many_arguments)]
fn run_dfs(
    root: usize,
    caps: &[CapsuleSlot; MAX_HMC_CAPSULES],
    cap_len: usize,
    edges: &[(u64, u64); MAX_CONTAINMENT_EDGES],
    edge_len: usize,
    max_cycle_depth: u8,
    color: &mut [u8; MAX_HMC_CAPSULES],
    stack: &mut [(usize, u8, usize); MAX_HMC_CAPSULES],
    mut max_depth_seen: u8,
) -> Result<u8, ShexGateError> {
    color[root] = 1;
    stack[0] = (root, 0, 0);
    let mut sp = 1usize;
    while sp > 0 {
        let (node, depth, next_edge) = stack[sp - 1];
        if depth > max_cycle_depth {
            return Err(ShexGateError::CyclicDepthExceeded { capsule_id: caps[node].id, depth, max_depth: max_cycle_depth });
        }
        max_depth_seen = max_depth_seen.max(depth);
        let mut pushed = false;
        for e in next_edge..edge_len {
            if edges[e].0 != caps[node].id { continue; }
            let child_id = edges[e].1;
            let Some(child_idx) = find_cap(caps, cap_len, child_id) else { continue };
            if caps[child_idx].is_stub { continue; }
            if color[child_idx] == 1 {
                return Err(ShexGateError::CycleDetected { parent_id: caps[node].id, child_id });
            }
            if color[child_idx] == 0 {
                let d = depth.saturating_add(1);
                if d > max_cycle_depth {
                    return Err(ShexGateError::CyclicDepthExceeded { capsule_id: child_id, depth: d, max_depth: max_cycle_depth });
                }
                stack[sp - 1].2 = e + 1;
                color[child_idx] = 1;
                stack[sp] = (child_idx, d, 0);
                sp += 1;
                pushed = true;
                break;
            }
        }
        if !pushed { color[node] = 2; sp -= 1; }
    }
    Ok(max_depth_seen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wgsl_forge::ontological_verify::{make_ns3_quin as mq, pack_bool, pack_int};

    #[test]
    fn prunes_stub_and_blocks_dual_typing_hijack_overwrite_and_two_hop_injection() {
        let q_dual = [
            mq(1, P::RDF_TYPE, P::CLASS_HMC_CAPSULE, 1, 0),
            mq(1, P::RDF_TYPE, P::CLASS_WIREFRAME_STUB, 1, 0),
        ];
        assert!(matches!(validate_shex_hmc_graph(&q_dual, MAX_HMC_DEPTH), Err(ShexGateError::DualTypedWireframeStub { subject: 1 })));

        let q_stub_p64 = [
            mq(2, P::RDF_TYPE, P::CLASS_WIREFRAME_STUB, 1, 0),
            mq(2, P::P64_WEIGHT_BYTES, pack_int(1024), 1, 0),
        ];
        assert!(matches!(validate_shex_hmc_graph(&q_stub_p64, MAX_HMC_DEPTH), Err(ShexGateError::StubHasForbiddenAssertion { subject: 2, .. })));

        let q_hijack = [
            mq(1, P::RDF_TYPE, P::CLASS_HMC_CAPSULE, 1, 0),
            mq(2, P::RDF_TYPE, P::CLASS_HMC_CAPSULE, 1, 0),
            mq(1, P::HAS_MEMBRANE_PORT, 99, 1, 0),
            mq(2, P::HAS_MEMBRANE_PORT, 99, 1, 0),
            mq(99, P::RDF_TYPE, P::CLASS_MEMBRANE_PORT, 1, 0),
            mq(99, P::PORT_DIRECTION, pack_int(1), 1, 0),
            mq(99, P::PORT_CHANNEL, P::CH_PRECIPITATION, 1, 0),
            mq(99, P::PORT_ALLOWED, pack_bool(false), 1, 0),
        ];
        assert!(matches!(validate_shex_hmc_graph(&q_hijack, MAX_HMC_DEPTH), Err(ShexGateError::PortOwnershipConflict { port_id: 99, .. })));

        let q_overwrite = [
            mq(1, P::RDF_TYPE, P::CLASS_HMC_CAPSULE, 1, 0),
            mq(1, P::HAS_MEMBRANE_PORT, 99, 1, 0),
            mq(99, P::RDF_TYPE, P::CLASS_MEMBRANE_PORT, 1, 0),
            mq(99, P::PORT_DIRECTION, pack_int(1), 1, 0),
            mq(99, P::PORT_CHANNEL, P::CH_PRECIPITATION, 1, 0),
            mq(99, P::PORT_ALLOWED, pack_bool(false), 1, 0),
            mq(99, P::PORT_ALLOWED, pack_bool(true), 1, 0),
        ];
        assert!(matches!(validate_shex_hmc_graph(&q_overwrite, MAX_HMC_DEPTH), Err(ShexGateError::ConflictingPortDeclaration { port_id: 99, predicate: P::PORT_ALLOWED })));

        let q_2hop = [
            mq(1, P::RDF_TYPE, P::CLASS_HMC_CAPSULE, 1, 0),
            mq(2, P::RDF_TYPE, P::CLASS_HMC_CAPSULE, 1, 0),
            mq(3, P::RDF_TYPE, P::CLASS_HMC_CAPSULE, 1, 0),
            mq(1, P::CONTAINS_CAPSULE, 2, 1, 0),
            mq(2, P::CONTAINS_CAPSULE, 3, 1, 0),
            mq(1, P::INJECTS_CHANNEL, P::CH_PRECIPITATION, 1, 0),
            mq(3, P::HAS_MEMBRANE_PORT, 99, 1, 0),
            mq(99, P::RDF_TYPE, P::CLASS_MEMBRANE_PORT, 1, 0),
            mq(99, P::PORT_DIRECTION, pack_int(1), 1, 0),
            mq(99, P::PORT_CHANNEL, P::CH_PRECIPITATION, 1, 0),
            mq(99, P::PORT_ALLOWED, pack_bool(false), 1, 0),
        ];
        assert!(matches!(validate_shex_hmc_graph(&q_2hop, MAX_HMC_DEPTH), Err(ShexGateError::DeniedChannelInjection { parent_id: 2, child_id: 3, channel: MembraneChannel::Precipitation })));
    }
}
