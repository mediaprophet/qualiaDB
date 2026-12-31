//! Stage 1 ShEx validation: cyclic/streaming `.hmc` shape pruning and membrane port contracts.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//! Zero-heap, strictly iterative (zero recursion) verifier over `&[NQuin]`.

use crate::NQuin;

use super::{predicates as P, unpack_bool, unpack_int, MAX_HMC_CAPSULES};

pub const MAX_HMC_DEPTH: u8 = 8;
pub const MAX_MEMBRANE_PORTS: usize = 64;
const MAX_CONTAINMENT_EDGES: usize = 64;
const MAX_CHANNEL_INJECTIONS: usize = 64;

/// Environmental channel passing through a `.hmc` Shadow-Boundary Membrane port.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MembraneChannel {
    Acoustics = 1,
    AmbientRadiance = 2,
    ThermalOffset = 3,
    MoistureFilm = 4,
    Precipitation = 5,
    WindField = 6,
    GeometryProxy = 7,
    SpectralIrradiance = 8,
}

impl MembraneChannel {
    #[inline]
    pub const fn decode(raw: u64) -> Option<Self> {
        if let Some(code) = unpack_int(raw) {
            return match code {
                1 => Some(Self::Acoustics),
                2 => Some(Self::AmbientRadiance),
                3 => Some(Self::ThermalOffset),
                4 => Some(Self::MoistureFilm),
                5 => Some(Self::Precipitation),
                6 => Some(Self::WindField),
                7 => Some(Self::GeometryProxy),
                8 => Some(Self::SpectralIrradiance),
                _ => None,
            };
        }
        match raw {
            P::CH_ACOUSTICS => Some(Self::Acoustics),
            P::CH_AMBIENT_RADIANCE => Some(Self::AmbientRadiance),
            P::CH_THERMAL_OFFSET => Some(Self::ThermalOffset),
            P::CH_MOISTURE_FILM => Some(Self::MoistureFilm),
            P::CH_PRECIPITATION => Some(Self::Precipitation),
            P::CH_WIND_FIELD => Some(Self::WindField),
            P::CH_GEOMETRY_PROXY => Some(Self::GeometryProxy),
            P::CH_SPECTRAL_IRRADIANCE => Some(Self::SpectralIrradiance),
            _ => None,
        }
    }
}

/// Direction of a Shadow-Boundary Membrane port contract.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortDirection {
    Inbound = 1,
    Outbound = 2,
    Bidirectional = 3,
}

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

/// Summary returned by Stage 1 ShEx validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ShexGateSummary {
    pub validated_capsules: usize,
    pub validated_ports: usize,
    pub pruned_stubs: usize,
    pub max_observed_depth: u8,
}

/// Fail-closed Stage 1 ShEx validation errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShexGateError {
    ZeroIdentifier { predicate: u64 },
    MalformedPort { port_id: u64 },
    DanglingPort { capsule_id: u64, port_id: u64 },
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

fn find_capsule(slots: &[CapsuleSlot; MAX_HMC_CAPSULES], len: usize, id: u64) -> Option<usize> {
    (0..len).find(|&i| slots[i].id == id)
}

fn get_or_add_capsule(
    slots: &mut [CapsuleSlot; MAX_HMC_CAPSULES],
    len: &mut usize,
    id: u64,
) -> Result<usize, ShexGateError> {
    if id == 0 {
        return Err(ShexGateError::ZeroIdentifier { predicate: P::RDF_TYPE });
    }
    if let Some(idx) = find_capsule(slots, *len, id) {
        return Ok(idx);
    }
    if *len >= MAX_HMC_CAPSULES {
        return Err(ShexGateError::TableFull { kind: "hmc_capsules", capacity: MAX_HMC_CAPSULES });
    }
    let idx = *len;
    slots[idx] = CapsuleSlot { id, ..CapsuleSlot::default() };
    *len += 1;
    Ok(idx)
}

fn get_or_add_port(
    ports: &mut [PortSlot; MAX_MEMBRANE_PORTS],
    len: &mut usize,
    id: u64,
) -> Result<usize, ShexGateError> {
    if let Some(idx) = (0..*len).find(|&i| ports[i].id == id) {
        return Ok(idx);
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
fn check_port_complete(p: &PortSlot) -> Result<(), ShexGateError> {
    if !p.typed_port || p.direction.is_none() || p.channel.is_none() || p.allowed.is_none() {
        return Err(ShexGateError::MalformedPort { port_id: p.id });
    }
    Ok(())
}

/// Validate `.hmc` capsule nesting, streaming `WireframeStub` pruning, and membrane port contracts.
///
/// Zero-heap and strictly iterative (explicit DFS stack, no recursion).
pub fn validate_shex_hmc_graph(
    quins: &[NQuin],
    max_cycle_depth: u8,
) -> Result<ShexGateSummary, ShexGateError> {
    let mut capsules = [CapsuleSlot::default(); MAX_HMC_CAPSULES];
    let mut ports = [PortSlot::default(); MAX_MEMBRANE_PORTS];
    let mut port_refs = [(0u64, 0u64); MAX_MEMBRANE_PORTS];
    let mut edges = [(0u64, 0u64); MAX_CONTAINMENT_EDGES];
    let mut injections = [(0u64, MembraneChannel::Acoustics); MAX_CHANNEL_INJECTIONS];
    let (mut cap_len, mut port_len, mut ref_len, mut edge_len, mut inj_len) = (0, 0, 0, 0, 0);

    for q in quins {
        match q.predicate {
            P::RDF_TYPE => match q.object {
                P::CLASS_HMC_CAPSULE => {
                    let i = get_or_add_capsule(&mut capsules, &mut cap_len, q.subject)?;
                    capsules[i].is_capsule = true;
                }
                P::CLASS_WIREFRAME_STUB => {
                    let i = get_or_add_capsule(&mut capsules, &mut cap_len, q.subject)?;
                    capsules[i].is_stub = true;
                }
                P::CLASS_MEMBRANE_PORT => {
                    if q.subject == 0 {
                        return Err(ShexGateError::ZeroIdentifier { predicate: P::RDF_TYPE });
                    }
                    let i = get_or_add_port(&mut ports, &mut port_len, q.subject)?;
                    ports[i].typed_port = true;
                }
                _ => {}
            },
            P::CONTAINS_CAPSULE => {
                if q.subject == 0 || q.object == 0 {
                    return Err(ShexGateError::ZeroIdentifier { predicate: P::CONTAINS_CAPSULE });
                }
                if edge_len >= MAX_CONTAINMENT_EDGES {
                    return Err(ShexGateError::TableFull { kind: "containment_edges", capacity: MAX_CONTAINMENT_EDGES });
                }
                edges[edge_len] = (q.subject, q.object);
                edge_len += 1;
            }
            P::HAS_MEMBRANE_PORT => {
                if q.subject == 0 || q.object == 0 {
                    return Err(ShexGateError::ZeroIdentifier { predicate: P::HAS_MEMBRANE_PORT });
                }
                if ref_len >= MAX_MEMBRANE_PORTS {
                    return Err(ShexGateError::TableFull { kind: "port_refs", capacity: MAX_MEMBRANE_PORTS });
                }
                port_refs[ref_len] = (q.subject, q.object);
                ref_len += 1;
                let i = get_or_add_port(&mut ports, &mut port_len, q.object)?;
                ports[i].owner = q.subject;
            }
            P::PORT_DIRECTION => {
                let d = PortDirection::decode(q.object).ok_or(ShexGateError::MalformedPort { port_id: q.subject })?;
                let i = get_or_add_port(&mut ports, &mut port_len, q.subject)?;
                ports[i].direction = Some(d);
            }
            P::PORT_CHANNEL => {
                let c = MembraneChannel::decode(q.object).ok_or(ShexGateError::MalformedPort { port_id: q.subject })?;
                let i = get_or_add_port(&mut ports, &mut port_len, q.subject)?;
                ports[i].channel = Some(c);
            }
            P::PORT_ALLOWED => {
                let a = unpack_bool(q.object).ok_or(ShexGateError::MalformedPort { port_id: q.subject })?;
                let i = get_or_add_port(&mut ports, &mut port_len, q.subject)?;
                ports[i].allowed = Some(a);
            }
            P::INJECTS_CHANNEL => {
                let c = MembraneChannel::decode(q.object).ok_or(ShexGateError::MalformedPort { port_id: q.subject })?;
                if inj_len >= MAX_CHANNEL_INJECTIONS {
                    return Err(ShexGateError::TableFull { kind: "channel_injections", capacity: MAX_CHANNEL_INJECTIONS });
                }
                injections[inj_len] = (q.subject, c);
                inj_len += 1;
            }
            _ => {}
        }
    }

    for &(cap_id, port_id) in &port_refs[..ref_len] {
        let idx = (0..port_len)
            .find(|&p| ports[p].id == port_id)
            .ok_or(ShexGateError::DanglingPort { capsule_id: cap_id, port_id })?;
        check_port_complete(&ports[idx])?;
    }
    for p in &ports[..port_len] {
        check_port_complete(p)?;
    }

    let mut pruned_stubs = 0usize;
    for &(parent_id, child_id) in &edges[..edge_len] {
        let child_idx = find_capsule(&capsules, cap_len, child_id)
            .ok_or(ShexGateError::UnknownChildCapsule { parent_id, child_id })?;
        if capsules[child_idx].is_stub {
            pruned_stubs += 1;
            continue;
        }
        if !capsules[child_idx].is_capsule {
            return Err(ShexGateError::UnknownChildCapsule { parent_id, child_id });
        }
        capsules[child_idx].has_incoming_edge = true;
        for &(inj_parent, ch) in &injections[..inj_len] {
            if inj_parent == parent_id {
                for pt in &ports[..port_len] {
                    if pt.owner == child_id
                        && pt.channel == Some(ch)
                        && pt.direction.is_some_and(PortDirection::accepts_inbound)
                        && pt.allowed == Some(false)
                    {
                        return Err(ShexGateError::DeniedChannelInjection { parent_id, child_id, channel: ch });
                    }
                }
            }
        }
    }

    let mut color = [0u8; MAX_HMC_CAPSULES];
    let mut stack = [(0usize, 0u8, 0usize); MAX_HMC_CAPSULES];
    let mut max_observed_depth = 0u8;
    // Pass 0 visits roots first; pass 1 catches disconnected pure cycles.
    for roots_only in [true, false] {
        for start in 0..cap_len {
            let c = capsules[start];
            if c.is_stub || !c.is_capsule || color[start] != 0 || (roots_only && c.has_incoming_edge) {
                continue;
            }
            max_observed_depth = run_dfs(
                start, &capsules, cap_len, &edges, edge_len, max_cycle_depth,
                &mut color, &mut stack, max_observed_depth,
            )?;
        }
    }

    let validated_capsules = capsules[..cap_len].iter().filter(|c| c.is_capsule && !c.is_stub).count();
    Ok(ShexGateSummary { validated_capsules, validated_ports: port_len, pruned_stubs, max_observed_depth })
}

#[allow(clippy::too_many_arguments)]
fn run_dfs(
    root: usize,
    capsules: &[CapsuleSlot; MAX_HMC_CAPSULES],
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
            return Err(ShexGateError::CyclicDepthExceeded { capsule_id: capsules[node].id, depth, max_depth: max_cycle_depth });
        }
        max_depth_seen = max_depth_seen.max(depth);
        let mut pushed = false;
        for e in next_edge..edge_len {
            if edges[e].0 != capsules[node].id {
                continue;
            }
            let child_id = edges[e].1;
            let Some(child_idx) = find_capsule(capsules, cap_len, child_id) else { continue };
            if capsules[child_idx].is_stub {
                continue;
            }
            if color[child_idx] == 1 {
                return Err(ShexGateError::CycleDetected { parent_id: capsules[node].id, child_id });
            }
            if color[child_idx] == 0 {
                let child_depth = depth.saturating_add(1);
                if child_depth > max_cycle_depth {
                    return Err(ShexGateError::CyclicDepthExceeded { capsule_id: child_id, depth: child_depth, max_depth: max_cycle_depth });
                }
                stack[sp - 1].2 = e + 1;
                color[child_idx] = 1;
                stack[sp] = (child_idx, child_depth, 0);
                sp += 1;
                pushed = true;
                break;
            }
        }
        if !pushed {
            color[node] = 2;
            sp -= 1;
        }
    }
    Ok(max_depth_seen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wgsl_forge::ontological_verify::{make_ns3_quin as mq, pack_bool, pack_int};

    #[test]
    fn prunes_stub_and_rejects_cycles_and_denied_channel() {
        let q_stub = [
            mq(1, P::RDF_TYPE, P::CLASS_HMC_CAPSULE, 1, 0),
            mq(2, P::RDF_TYPE, P::CLASS_WIREFRAME_STUB, 1, 0),
            mq(1, P::CONTAINS_CAPSULE, 2, 1, 0),
        ];
        let s = validate_shex_hmc_graph(&q_stub, MAX_HMC_DEPTH).unwrap();
        assert_eq!((s.validated_capsules, s.pruned_stubs), (1, 1));

        let q_cycle = [
            mq(1, P::RDF_TYPE, P::CLASS_HMC_CAPSULE, 1, 0),
            mq(2, P::RDF_TYPE, P::CLASS_HMC_CAPSULE, 1, 0),
            mq(1, P::CONTAINS_CAPSULE, 2, 1, 0),
            mq(2, P::CONTAINS_CAPSULE, 1, 1, 0),
        ];
        assert!(matches!(validate_shex_hmc_graph(&q_cycle, MAX_HMC_DEPTH), Err(ShexGateError::CycleDetected { .. })));

        let q_deny = [
            mq(1, P::RDF_TYPE, P::CLASS_HMC_CAPSULE, 1, 0),
            mq(2, P::RDF_TYPE, P::CLASS_HMC_CAPSULE, 1, 0),
            mq(1, P::CONTAINS_CAPSULE, 2, 1, 0),
            mq(1, P::INJECTS_CHANNEL, P::CH_PRECIPITATION, 1, 0),
            mq(2, P::HAS_MEMBRANE_PORT, 99, 1, 0),
            mq(99, P::RDF_TYPE, P::CLASS_MEMBRANE_PORT, 1, 0),
            mq(99, P::PORT_DIRECTION, pack_int(1), 1, 0),
            mq(99, P::PORT_CHANNEL, P::CH_PRECIPITATION, 1, 0),
            mq(99, P::PORT_ALLOWED, pack_bool(false), 1, 0),
        ];
        assert!(matches!(
            validate_shex_hmc_graph(&q_deny, MAX_HMC_DEPTH),
            Err(ShexGateError::DeniedChannelInjection { channel: MembraneChannel::Precipitation, .. })
        ));
    }
}
