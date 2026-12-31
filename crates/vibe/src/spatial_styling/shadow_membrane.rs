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

/// Maximum allowed linear bloom gain on a `PostBloom` membrane port.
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
    /// Construct a deterministic custom channel key from an IRI string.
    pub fn custom(iri: &str) -> Self {
        Self::Custom(fnv1a_64(iri.as_bytes()))
    }

    /// Returns `true` for buffer-escape channels that third-party `.hmc` scopes may never open.
    pub const fn is_forbidden_buffer_escape(self) -> bool {
        matches!(self, Self::DepthBuffer | Self::ForeignBufferRead)
    }

    /// Returns `true` for channels subject to strict security gating.
    pub const fn is_security_restricted(self) -> bool {
        matches!(
            self,
            Self::DepthBuffer | Self::ForeignBufferRead | Self::PostBloom
        )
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
    /// Block crossing completely.
    Block,
}

impl PortRule {
    /// Validate finiteness and bounds for `channel`.
    pub fn validate(self, channel: MembraneChannel) -> Result<(), MembraneError> {
        match self {
            Self::Block => Ok(()),
            Self::Allow { max_gain } => {
                if channel.is_forbidden_buffer_escape() {
                    return Err(MembraneError::ForbiddenSecurityChannel(channel));
                }
                if !max_gain.is_finite() || max_gain < 0.0 {
                    return Err(MembraneError::InvalidGain {
                        channel,
                        value: max_gain,
                    });
                }
                if channel == MembraneChannel::PostBloom && max_gain > MAX_BOUNDED_BLOOM_GAIN {
                    return Err(MembraneError::UnboundedBloomRejected {
                        requested: max_gain,
                        ceiling: MAX_BOUNDED_BLOOM_GAIN,
                    });
                }
                Ok(())
            }
            Self::Attenuate { factor } => {
                if channel.is_forbidden_buffer_escape() {
                    return Err(MembraneError::ForbiddenSecurityChannel(channel));
                }
                if !factor.is_finite() || !(0.0..=1.0).contains(&factor) {
                    return Err(MembraneError::InvalidGain {
                        channel,
                        value: factor,
                    });
                }
                Ok(())
            }
        }
    }

    /// Tighten two sequential hop rules (child can never weaken parent restrictions).
    pub fn compose(self, next: Self) -> Self {
        match (self, next) {
            (Self::Block, _) | (_, Self::Block) => Self::Block,
            (Self::Allow { max_gain: a }, Self::Allow { max_gain: b }) => {
                Self::Allow { max_gain: a.min(b) }
            }
            (Self::Allow { max_gain }, Self::Attenuate { factor })
            | (Self::Attenuate { factor }, Self::Allow { max_gain }) => Self::Attenuate {
                factor: (factor * max_gain.min(1.0)).clamp(0.0, 1.0),
            },
            (Self::Attenuate { factor: a }, Self::Attenuate { factor: b }) => Self::Attenuate {
                factor: (a * b).clamp(0.0, 1.0),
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
    /// Construct an empty fail-closed membrane (all undeclared channels blocked).
    pub fn new(scope_id: impl Into<String>) -> Self {
        Self {
            scope_id: scope_id.into(),
            inbound_rules: BTreeMap::new(),
            outbound_rules: BTreeMap::new(),
        }
    }

    /// Root outdoor biome preset: passes environmental fields, keeps security escapes blocked.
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
        c.inbound_rules.insert(MembraneChannel::DepthBuffer, PortRule::Block);
        c.outbound_rules.insert(MembraneChannel::DepthBuffer, PortRule::Block);
        c.inbound_rules.insert(MembraneChannel::ForeignBufferRead, PortRule::Block);
        c.outbound_rules.insert(MembraneChannel::ForeignBufferRead, PortRule::Block);
        c.inbound_rules.insert(MembraneChannel::PostBloom, PortRule::Block);
        c.outbound_rules.insert(MembraneChannel::PostBloom, PortRule::Block);
        c
    }

    /// Indoor museum preset: inherits attenuated ambient acoustics and skylight, blocks rain/wind.
    pub fn indoor_museum(scope_id: impl Into<String>, acoustics_factor: f32) -> Result<Self, MembraneError> {
        let mut c = Self::new(scope_id);
        c.declare_port(
            PortDirection::Inbound,
            MembraneChannel::AmbientAcoustics,
            PortRule::Attenuate {
                factor: acoustics_factor,
            },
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

    /// Register or tighten a port rule with fail-closed security validation.
    pub fn declare_port(
        &mut self,
        direction: PortDirection,
        channel: MembraneChannel,
        rule: PortRule,
    ) -> Result<(), MembraneError> {
        rule.validate(channel)?;
        if matches!(direction, PortDirection::Inbound | PortDirection::Bidirectional) {
            self.inbound_rules.insert(channel, rule);
        }
        if matches!(direction, PortDirection::Outbound | PortDirection::Bidirectional) {
            self.outbound_rules.insert(channel, rule);
        }
        Ok(())
    }

    /// Lookup the rule for a given direction and channel.
    pub fn rule_for(&self, direction: PortDirection, channel: MembraneChannel) -> Option<PortRule> {
        match direction {
            PortDirection::Inbound => self.inbound_rules.get(&channel).copied(),
            PortDirection::Outbound => self.outbound_rules.get(&channel).copied(),
            PortDirection::Bidirectional => {
                match (
                    self.inbound_rules.get(&channel).copied(),
                    self.outbound_rules.get(&channel).copied(),
                ) {
                    (Some(a), Some(b)) => Some(a.compose(b)),
                    _ => None,
                }
            }
        }
    }

    /// Deterministic snapshot of all inbound rules.
    pub fn inbound_rules(&self) -> &BTreeMap<MembraneChannel, PortRule> {
        &self.inbound_rules
    }

    /// Deterministic snapshot of all outbound rules.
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
    UndeclaredPort {
        scope_id: String,
        direction: PortDirection,
        channel: MembraneChannel,
    },
    PortBlocked {
        scope_id: String,
        direction: PortDirection,
        channel: MembraneChannel,
    },
    InvalidGain {
        channel: MembraneChannel,
        value: f32,
    },
    InvalidIntensity {
        channel: MembraneChannel,
        value: f32,
    },
    UnboundedBloomRejected {
        requested: f32,
        ceiling: f32,
    },
    GainCeilingExceeded {
        scope_id: String,
        channel: MembraneChannel,
        requested: f32,
        ceiling: f32,
    },
}

/// Compose two membranes across a parent -> child nesting hop (intersection / tightening only).
pub fn compose_membranes(
    parent: &ShadowMembranePortContract,
    child: &ShadowMembranePortContract,
) -> Result<ShadowMembranePortContract, MembraneError> {
    let mut composed = ShadowMembranePortContract::new(format!("{}>{}", parent.scope_id, child.scope_id));

    for (&ch, &p_rule) in &parent.inbound_rules {
        let rule = match child.inbound_rules.get(&ch).copied() {
            Some(c_rule) => p_rule.compose(c_rule),
            None => PortRule::Block, // fail-closed when child omits port declaration
        };
        if !matches!(rule, PortRule::Block) {
            rule.validate(ch)?;
        }
        composed.inbound_rules.insert(ch, rule);
    }
    for &ch in child.inbound_rules.keys() {
        composed.inbound_rules.entry(ch).or_insert(PortRule::Block);
    }

    for (&ch, &p_rule) in &parent.outbound_rules {
        let rule = match child.outbound_rules.get(&ch).copied() {
            Some(c_rule) => p_rule.compose(c_rule),
            None => PortRule::Block,
        };
        if !matches!(rule, PortRule::Block) {
            rule.validate(ch)?;
        }
        composed.outbound_rules.insert(ch, rule);
    }
    for &ch in child.outbound_rules.keys() {
        composed.outbound_rules.entry(ch).or_insert(PortRule::Block);
    }

    Ok(composed)
}

/// Strict fail-closed crossing check (rejects forbidden, undeclared, blocked, or over-gain requests).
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
    match rule {
        PortRule::Block => Err(MembraneError::PortBlocked {
            scope_id: contract.scope_id.clone(),
            direction: payload.direction,
            channel: payload.channel,
        }),
        PortRule::Allow { max_gain } => {
            if payload.channel == MembraneChannel::PostBloom && payload.intensity > max_gain {
                return Err(MembraneError::UnboundedBloomRejected {
                    requested: payload.intensity,
                    ceiling: max_gain,
                });
            }
            if payload.intensity > max_gain {
                return Err(MembraneError::GainCeilingExceeded {
                    scope_id: contract.scope_id.clone(),
                    channel: payload.channel,
                    requested: payload.intensity,
                    ceiling: max_gain,
                });
            }
            Ok(MembraneDecision::Passed {
                effective_intensity: payload.intensity,
            })
        }
        PortRule::Attenuate { factor } => Ok(MembraneDecision::Passed {
            effective_intensity: payload.intensity * factor,
        }),
    }
}

/// Propagate an inherited environmental signal cleanly across a membrane (blocked returns `Blocked`).
pub fn filter_inherited_intensity(
    contract: &ShadowMembranePortContract,
    channel: MembraneChannel,
    intensity: f32,
) -> Result<MembraneDecision, MembraneError> {
    if !intensity.is_finite() || intensity < 0.0 {
        return Err(MembraneError::InvalidIntensity {
            channel,
            value: intensity,
        });
    }
    if channel.is_forbidden_buffer_escape() {
        return Err(MembraneError::ForbiddenSecurityChannel(channel));
    }
    match contract.rule_for(PortDirection::Inbound, channel) {
        None | Some(PortRule::Block) => Ok(MembraneDecision::Blocked { channel }),
        Some(PortRule::Allow { max_gain }) => Ok(MembraneDecision::Passed {
            effective_intensity: intensity.min(max_gain),
        }),
        Some(PortRule::Attenuate { factor }) => Ok(MembraneDecision::Passed {
            effective_intensity: intensity * factor,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn museum_blocks_rain_and_inherits_acoustics_two_hops() {
        let biome = ShadowMembranePortContract::open_biome("world:temperate");
        let museum = ShadowMembranePortContract::indoor_museum("room:museum", 0.4).unwrap();
        let mut alcove = ShadowMembranePortContract::new("obj:gallery_alcove");
        alcove
            .declare_port(
                PortDirection::Inbound,
                MembraneChannel::AmbientAcoustics,
                PortRule::Attenuate { factor: 0.5 },
            )
            .unwrap();
        alcove
            .declare_port(
                PortDirection::Inbound,
                MembraneChannel::Precipitation,
                PortRule::Allow { max_gain: 1.0 },
            )
            .unwrap();

        let hop1 = compose_membranes(&biome, &museum).unwrap();
        let hop2 = compose_membranes(&hop1, &alcove).unwrap();

        match filter_inherited_intensity(&hop2, MembraneChannel::AmbientAcoustics, 1.0).unwrap() {
            MembraneDecision::Passed { effective_intensity } => {
                assert!((effective_intensity - 0.2).abs() < 1e-5);
            }
            other => panic!("expected passed acoustics, got {other:?}"),
        }
        // Child alcove attempted to re-open precipitation, but parent museum's Block wins.
        assert_eq!(
            filter_inherited_intensity(&hop2, MembraneChannel::Precipitation, 1.0).unwrap(),
            MembraneDecision::Blocked {
                channel: MembraneChannel::Precipitation
            }
        );
    }

    #[test]
    fn rejects_security_escapes_and_unbounded_bloom() {
        let mut rogue = ShadowMembranePortContract::new("rogue");
        assert!(matches!(
            rogue.declare_port(
                PortDirection::Outbound,
                MembraneChannel::DepthBuffer,
                PortRule::Allow { max_gain: 1.0 },
            ),
            Err(MembraneError::ForbiddenSecurityChannel(MembraneChannel::DepthBuffer))
        ));
        assert!(matches!(
            rogue.declare_port(
                PortDirection::Outbound,
                MembraneChannel::ForeignBufferRead,
                PortRule::Attenuate { factor: 0.5 },
            ),
            Err(MembraneError::ForbiddenSecurityChannel(MembraneChannel::ForeignBufferRead))
        ));
        assert!(matches!(
            rogue.declare_port(
                PortDirection::Outbound,
                MembraneChannel::PostBloom,
                PortRule::Allow { max_gain: 4.5 },
            ),
            Err(MembraneError::UnboundedBloomRejected { .. })
        ));
        assert!(matches!(
            evaluate_crossing(
                &rogue,
                &CrossingPayload {
                    channel: MembraneChannel::WindField,
                    direction: PortDirection::Inbound,
                    intensity: 1.0,
                }
            ),
            Err(MembraneError::UndeclaredPort { .. })
        ));
    }
}
