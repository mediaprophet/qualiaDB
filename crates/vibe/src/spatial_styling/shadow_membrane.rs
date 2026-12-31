// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! SHACL Shadow-Boundary Membrane port contracts between `.hmc` scopes.
//!
//! Enforces explicit fail-closed isolation so nested scopes (such as an indoor
//! museum capsule) can inherit ambient acoustics while blocking outdoor rain,
//! wind, unauthorized cross-container depth/buffer reads, and unbounded bloom.

use crate::spatial_styling::fnv1a_64;
use std::collections::BTreeMap;

/// Maximum allowed linear bloom gain or intensity on a `PostBloom` membrane port.
pub const MAX_BOUNDED_BLOOM_GAIN: f32 = 1.0;

/// Physical or security-boundary channel governed by a shadow membrane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MembraneChannel {
    AmbientAcoustics,
    Precipitation,
    WindField,
    SolarRadiance,
    ThermalFlux,
    DepthBuffer,
    ForeignBufferRead,
    PostBloom,
    Custom(u64),
}

impl MembraneChannel {
    pub fn custom(iri: &str) -> Self {
        Self::Custom(fnv1a_64(iri.as_bytes()))
    }

    pub const fn is_forbidden_buffer_escape(self) -> bool {
        matches!(self, Self::DepthBuffer | Self::ForeignBufferRead)
    }

    pub const fn is_security_restricted(self) -> bool {
        matches!(self, Self::DepthBuffer | Self::ForeignBufferRead | Self::PostBloom)
    }
}

/// Direction of a membrane port declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PortDirection {
    Inbound,
    Outbound,
    Bidirectional,
}

/// Transfer rule applied to signals crossing a declared membrane port.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PortRule {
    /// Allow crossing up to `max_gain` (finite, `>= 0.0`).
    Allow { max_gain: f32 },
    /// Multiply crossing intensity by `factor` in `[0.0, 1.0]`.
    Attenuate { factor: f32 },
    /// Multiply crossing intensity by `factor` in `[0.0, 1.0]` AND enforce hard `max_gain` ceiling.
    AttenuateCapped { factor: f32, max_gain: f32 },
    /// Block crossing completely.
    Block,
}

impl PortRule {
    /// Validate finiteness and bounds for `channel`.
    pub fn validate(self, channel: MembraneChannel) -> Result<(), MembraneError> {
        let check_gain = |max_gain: f32| -> Result<(), MembraneError> {
            if !max_gain.is_finite() || max_gain < 0.0 {
                return Err(MembraneError::InvalidGain { channel, value: max_gain });
            }
            if channel == MembraneChannel::PostBloom && max_gain > MAX_BOUNDED_BLOOM_GAIN {
                return Err(MembraneError::UnboundedBloomRejected {
                    requested: max_gain,
                    ceiling: MAX_BOUNDED_BLOOM_GAIN,
                });
            }
            Ok(())
        };
        match self {
            Self::Block => Ok(()),
            Self::Allow { max_gain } => {
                if channel.is_forbidden_buffer_escape() {
                    return Err(MembraneError::ForbiddenSecurityChannel(channel));
                }
                check_gain(max_gain)
            }
            Self::Attenuate { factor } => {
                if channel.is_forbidden_buffer_escape() {
                    return Err(MembraneError::ForbiddenSecurityChannel(channel));
                }
                if !factor.is_finite() || !(0.0..=1.0).contains(&factor) {
                    return Err(MembraneError::InvalidGain { channel, value: factor });
                }
                Ok(())
            }
            Self::AttenuateCapped { factor, max_gain } => {
                if channel.is_forbidden_buffer_escape() {
                    return Err(MembraneError::ForbiddenSecurityChannel(channel));
                }
                if !factor.is_finite() || !(0.0..=1.0).contains(&factor) {
                    return Err(MembraneError::InvalidGain { channel, value: factor });
                }
                check_gain(max_gain)
            }
        }
    }

    /// Tighten two sequential hop rules while preserving both attenuation factor and gain ceiling.
    pub fn compose(self, next: Self) -> Self {
        match (self, next) {
            (Self::Block, _) | (_, Self::Block) => Self::Block,
            (Self::Allow { max_gain: a }, Self::Allow { max_gain: b }) => {
                Self::Allow { max_gain: a.min(b) }
            }
            (Self::Attenuate { factor: a }, Self::Attenuate { factor: b }) => {
                Self::Attenuate { factor: (a * b).clamp(0.0, 1.0) }
            }
            (Self::Allow { max_gain }, Self::Attenuate { factor })
            | (Self::Attenuate { factor }, Self::Allow { max_gain }) => Self::AttenuateCapped {
                factor: factor.clamp(0.0, 1.0),
                max_gain,
            },
            (Self::AttenuateCapped { factor, max_gain: a }, Self::Allow { max_gain: b })
            | (Self::Allow { max_gain: b }, Self::AttenuateCapped { factor, max_gain: a }) => {
                Self::AttenuateCapped {
                    factor: factor.clamp(0.0, 1.0),
                    max_gain: a.min(b),
                }
            }
            (Self::AttenuateCapped { factor: a, max_gain }, Self::Attenuate { factor: b })
            | (Self::Attenuate { factor: b }, Self::AttenuateCapped { factor: a, max_gain }) => {
                Self::AttenuateCapped {
                    factor: (a * b).clamp(0.0, 1.0),
                    max_gain,
                }
            }
            (
                Self::AttenuateCapped { factor: a, max_gain: g1 },
                Self::AttenuateCapped { factor: b, max_gain: g2 },
            ) => Self::AttenuateCapped {
                factor: (a * b).clamp(0.0, 1.0),
                max_gain: g1.min(g2),
            },
        }
    }
}

/// Fail-closed SHACL Shadow-Boundary Membrane port contract attached to an `.hmc` scope.
#[derive(Debug, Clone, PartialEq)]
pub struct ShadowMembranePortContract {
    pub scope_id: String,
    inbound_rules: BTreeMap<MembraneChannel, PortRule>,
    outbound_rules: BTreeMap<MembraneChannel, PortRule>,
}

impl ShadowMembranePortContract {
    pub fn new(scope_id: impl Into<String>) -> Self {
        Self {
            scope_id: scope_id.into(),
            inbound_rules: BTreeMap::new(),
            outbound_rules: BTreeMap::new(),
        }
    }

    /// Root outdoor biome preset: passes normalized environmental fields, blocks buffer escapes.
    pub fn open_biome(scope_id: impl Into<String>) -> Self {
        let mut c = Self::new(scope_id);
        for ch in [
            MembraneChannel::AmbientAcoustics,
            MembraneChannel::Precipitation,
            MembraneChannel::WindField,
            MembraneChannel::SolarRadiance,
            MembraneChannel::ThermalFlux,
        ] {
            c.inbound_rules.insert(ch, PortRule::Allow { max_gain: 1.0 });
            c.outbound_rules.insert(ch, PortRule::Allow { max_gain: 1.0 });
        }
        for blocked in [
            MembraneChannel::DepthBuffer,
            MembraneChannel::ForeignBufferRead,
            MembraneChannel::PostBloom,
        ] {
            c.inbound_rules.insert(blocked, PortRule::Block);
            c.outbound_rules.insert(blocked, PortRule::Block);
        }
        c
    }

    /// Indoor museum preset: inherits attenuated ambient acoustics and skylight, blocks rain/wind.
    pub fn indoor_museum(
        scope_id: impl Into<String>,
        acoustics_factor: f32,
    ) -> Result<Self, MembraneError> {
        let mut c = Self::new(scope_id);
        c.declare_port(
            PortDirection::Inbound,
            MembraneChannel::AmbientAcoustics,
            PortRule::Attenuate { factor: acoustics_factor },
        )?;
        c.declare_port(
            PortDirection::Inbound,
            MembraneChannel::SolarRadiance,
            PortRule::Attenuate { factor: 0.35 },
        )?;
        c.declare_port(
            PortDirection::Inbound,
            MembraneChannel::ThermalFlux,
            PortRule::Attenuate { factor: 0.25 },
        )?;
        for blocked in [
            MembraneChannel::Precipitation,
            MembraneChannel::WindField,
            MembraneChannel::DepthBuffer,
            MembraneChannel::ForeignBufferRead,
            MembraneChannel::PostBloom,
        ] {
            c.declare_port(PortDirection::Bidirectional, blocked, PortRule::Block)?;
        }
        Ok(c)
    }

    /// Register or monotonically tighten a port rule (never silently widens an existing rule).
    pub fn declare_port(
        &mut self,
        direction: PortDirection,
        channel: MembraneChannel,
        rule: PortRule,
    ) -> Result<(), MembraneError> {
        rule.validate(channel)?;
        let tighten = |map: &mut BTreeMap<MembraneChannel, PortRule>| {
            let next = match map.get(&channel).copied() {
                Some(existing) => existing.compose(rule),
                None => rule,
            };
            map.insert(channel, next);
        };
        if matches!(direction, PortDirection::Inbound | PortDirection::Bidirectional) {
            tighten(&mut self.inbound_rules);
        }
        if matches!(direction, PortDirection::Outbound | PortDirection::Bidirectional) {
            tighten(&mut self.outbound_rules);
        }
        Ok(())
    }

    pub fn rule_for(&self, direction: PortDirection, channel: MembraneChannel) -> Option<PortRule> {
        match direction {
            PortDirection::Inbound => self.inbound_rules.get(&channel).copied(),
            PortDirection::Outbound => self.outbound_rules.get(&channel).copied(),
            PortDirection::Bidirectional => match (
                self.inbound_rules.get(&channel).copied(),
                self.outbound_rules.get(&channel).copied(),
            ) {
                (Some(a), Some(b)) => Some(a.compose(b)),
                _ => None,
            },
        }
    }

    pub fn inbound_rules(&self) -> &BTreeMap<MembraneChannel, PortRule> {
        &self.inbound_rules
    }

    pub fn outbound_rules(&self) -> &BTreeMap<MembraneChannel, PortRule> {
        &self.outbound_rules
    }
}

/// Signal crossing request evaluated against a [`ShadowMembranePortContract`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossingPayload {
    pub channel: MembraneChannel,
    pub direction: PortDirection,
    pub intensity: f32,
}

/// Outcome of evaluating a membrane boundary crossing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MembraneDecision {
    Passed { effective_intensity: f32 },
    Blocked { channel: MembraneChannel },
}

/// Errors returned on fail-closed membrane violations.
#[derive(Debug, Clone, PartialEq)]
pub enum MembraneError {
    ForbiddenSecurityChannel(MembraneChannel),
    UndeclaredPort { scope_id: String, direction: PortDirection, channel: MembraneChannel },
    PortBlocked { scope_id: String, direction: PortDirection, channel: MembraneChannel },
    InvalidGain { channel: MembraneChannel, value: f32 },
    InvalidIntensity { channel: MembraneChannel, value: f32 },
    UnboundedBloomRejected { requested: f32, ceiling: f32 },
    GainCeilingExceeded { scope_id: String, channel: MembraneChannel, requested: f32, ceiling: f32 },
}

/// Compose two membranes across a parent -> child nesting hop (intersection / tightening only).
pub fn compose_membranes(
    parent: &ShadowMembranePortContract,
    child: &ShadowMembranePortContract,
) -> Result<ShadowMembranePortContract, MembraneError> {
    let mut composed =
        ShadowMembranePortContract::new(format!("{}>{}", parent.scope_id, child.scope_id));
    let merge = |p_map: &BTreeMap<MembraneChannel, PortRule>,
                 c_map: &BTreeMap<MembraneChannel, PortRule>,
                 out: &mut BTreeMap<MembraneChannel, PortRule>|
     -> Result<(), MembraneError> {
        for (&ch, &p_rule) in p_map {
            let rule = match c_map.get(&ch).copied() {
                Some(c_rule) => p_rule.compose(c_rule),
                None => PortRule::Block,
            };
            if !matches!(rule, PortRule::Block) {
                rule.validate(ch)?;
            }
            out.insert(ch, rule);
        }
        for &ch in c_map.keys() {
            out.entry(ch).or_insert(PortRule::Block);
        }
        Ok(())
    };
    merge(&parent.inbound_rules, &child.inbound_rules, &mut composed.inbound_rules)?;
    merge(&parent.outbound_rules, &child.outbound_rules, &mut composed.outbound_rules)?;
    Ok(composed)
}

fn check_bloom_bound(channel: MembraneChannel, value: f32) -> Result<(), MembraneError> {
    if channel == MembraneChannel::PostBloom && value > MAX_BOUNDED_BLOOM_GAIN {
        return Err(MembraneError::UnboundedBloomRejected {
            requested: value,
            ceiling: MAX_BOUNDED_BLOOM_GAIN,
        });
    }
    Ok(())
}

/// Strict fail-closed crossing check (rejects forbidden, undeclared, blocked, bloom, or over-gain).
pub fn evaluate_crossing(
    contract: &ShadowMembranePortContract,
    payload: &CrossingPayload,
) -> Result<MembraneDecision, MembraneError> {
    if !payload.intensity.is_finite() || payload.intensity < 0.0 {
        return Err(MembraneError::InvalidIntensity {
            channel: payload.channel,
            value: payload.intensity,
        });
    }
    if payload.channel.is_forbidden_buffer_escape() {
        return Err(MembraneError::ForbiddenSecurityChannel(payload.channel));
    }
    let rule = contract
        .rule_for(payload.direction, payload.channel)
        .ok_or_else(|| MembraneError::UndeclaredPort {
            scope_id: contract.scope_id.clone(),
            direction: payload.direction,
            channel: payload.channel,
        })?;
    if matches!(rule, PortRule::Block) {
        return Err(MembraneError::PortBlocked {
            scope_id: contract.scope_id.clone(),
            direction: payload.direction,
            channel: payload.channel,
        });
    }
    check_bloom_bound(payload.channel, payload.intensity)?;
    let effective = match rule {
        PortRule::Block => unreachable!(),
        PortRule::Allow { max_gain } => {
            if payload.intensity > max_gain {
                return Err(MembraneError::GainCeilingExceeded {
                    scope_id: contract.scope_id.clone(),
                    channel: payload.channel,
                    requested: payload.intensity,
                    ceiling: max_gain,
                });
            }
            payload.intensity
        }
        PortRule::Attenuate { factor } => payload.intensity * factor,
        PortRule::AttenuateCapped { factor, max_gain } => {
            let eff = payload.intensity * factor;
            if payload.intensity > max_gain || eff > max_gain {
                return Err(MembraneError::GainCeilingExceeded {
                    scope_id: contract.scope_id.clone(),
                    channel: payload.channel,
                    requested: payload.intensity,
                    ceiling: max_gain,
                });
            }
            eff
        }
    };
    check_bloom_bound(payload.channel, effective)?;
    Ok(MembraneDecision::Passed {
        effective_intensity: effective,
    })
}

/// Propagate an inherited environmental signal cleanly across a membrane (blocked returns `Blocked`).
pub fn filter_inherited_intensity(
    contract: &ShadowMembranePortContract,
    channel: MembraneChannel,
    intensity: f32,
) -> Result<MembraneDecision, MembraneError> {
    if !intensity.is_finite() || intensity < 0.0 {
        return Err(MembraneError::InvalidIntensity { channel, value: intensity });
    }
    if channel.is_forbidden_buffer_escape() {
        return Err(MembraneError::ForbiddenSecurityChannel(channel));
    }
    let Some(rule) = contract.rule_for(PortDirection::Inbound, channel) else {
        return Ok(MembraneDecision::Blocked { channel });
    };
    if matches!(rule, PortRule::Block) {
        return Ok(MembraneDecision::Blocked { channel });
    }
    check_bloom_bound(channel, intensity)?;
    let effective = match rule {
        PortRule::Block => unreachable!(),
        PortRule::Allow { max_gain } => intensity.min(max_gain),
        PortRule::Attenuate { factor } => intensity * factor,
        PortRule::AttenuateCapped { factor, max_gain } => (intensity * factor).min(max_gain),
    };
    check_bloom_bound(channel, effective)?;
    Ok(MembraneDecision::Passed {
        effective_intensity: effective,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn museum_blocks_rain_and_inherits_acoustics_two_hops() {
        let biome = ShadowMembranePortContract::open_biome("world:temperate");
        let museum = ShadowMembranePortContract::indoor_museum("room:museum", 0.4).unwrap();
        let mut alcove = ShadowMembranePortContract::new("obj:gallery_alcove");
        alcove.declare_port(PortDirection::Inbound, MembraneChannel::AmbientAcoustics, PortRule::Attenuate { factor: 0.5 }).unwrap();
        alcove.declare_port(PortDirection::Inbound, MembraneChannel::Precipitation, PortRule::Allow { max_gain: 1.0 }).unwrap();
        let hop2 = compose_membranes(&compose_membranes(&biome, &museum).unwrap(), &alcove).unwrap();
        match filter_inherited_intensity(&hop2, MembraneChannel::AmbientAcoustics, 1.0).unwrap() {
            MembraneDecision::Passed { effective_intensity } => assert!((effective_intensity - 0.2).abs() < 1e-5),
            other => panic!("expected passed acoustics, got {other:?}"),
        }
        assert_eq!(filter_inherited_intensity(&hop2, MembraneChannel::Precipitation, 1.0).unwrap(), MembraneDecision::Blocked { channel: MembraneChannel::Precipitation });
    }

    #[test]
    fn bloom_attenuate_and_declare_port_tightening_regressions() {
        let mut m = ShadowMembranePortContract::new("bloom_test");
        m.declare_port(PortDirection::Inbound, MembraneChannel::PostBloom, PortRule::Attenuate { factor: 1.0 }).unwrap();
        assert!(matches!(evaluate_crossing(&m, &CrossingPayload { channel: MembraneChannel::PostBloom, direction: PortDirection::Inbound, intensity: 1000.0 }), Err(MembraneError::UnboundedBloomRejected { .. })));
        assert!(matches!(filter_inherited_intensity(&m, MembraneChannel::PostBloom, 1000.0), Err(MembraneError::UnboundedBloomRejected { .. })));

        // Allow { 0.5 } + Attenuate { 1.0 } must reject intensity 10.0.
        let mut c1 = ShadowMembranePortContract::new("c1");
        c1.declare_port(PortDirection::Inbound, MembraneChannel::AmbientAcoustics, PortRule::Allow { max_gain: 0.5 }).unwrap();
        c1.declare_port(PortDirection::Inbound, MembraneChannel::AmbientAcoustics, PortRule::Attenuate { factor: 1.0 }).unwrap();
        assert!(matches!(evaluate_crossing(&c1, &CrossingPayload { channel: MembraneChannel::AmbientAcoustics, direction: PortDirection::Inbound, intensity: 10.0 }), Err(MembraneError::GainCeilingExceeded { .. })));

        // Allow { 5.0 } + Attenuate { 0.5 } must reject intensity 100.0.
        let mut c2 = ShadowMembranePortContract::new("c2");
        c2.declare_port(PortDirection::Inbound, MembraneChannel::AmbientAcoustics, PortRule::Allow { max_gain: 5.0 }).unwrap();
        c2.declare_port(PortDirection::Inbound, MembraneChannel::AmbientAcoustics, PortRule::Attenuate { factor: 0.5 }).unwrap();
        assert!(matches!(evaluate_crossing(&c2, &CrossingPayload { channel: MembraneChannel::AmbientAcoustics, direction: PortDirection::Inbound, intensity: 100.0 }), Err(MembraneError::GainCeilingExceeded { .. })));

        // declare_port must never overwrite Block with Allow.
        let mut b = ShadowMembranePortContract::new("b");
        b.declare_port(PortDirection::Inbound, MembraneChannel::Precipitation, PortRule::Block).unwrap();
        b.declare_port(PortDirection::Inbound, MembraneChannel::Precipitation, PortRule::Allow { max_gain: 1.0 }).unwrap();
        assert_eq!(b.rule_for(PortDirection::Inbound, MembraneChannel::Precipitation), Some(PortRule::Block));
        assert!(matches!(evaluate_crossing(&b, &CrossingPayload { channel: MembraneChannel::Precipitation, direction: PortDirection::Inbound, intensity: 0.5 }), Err(MembraneError::PortBlocked { .. })));
    }
}
