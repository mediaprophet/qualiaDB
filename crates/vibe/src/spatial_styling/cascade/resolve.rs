// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Iterative fail-closed `.hmc` cascade resolution with per-scope monotonic
//! colorimetric contract inheritance and membrane-gated environmental propagation.

use crate::spatial_styling::cascade::types::{
    CascadeError, CascadeNode, ColorimetricContract, HmcStyleScope, ProvSignatureVerifier,
    ResolvedCascade, ResolvedProperty, StyleDeclaration, StyleValue, MAX_CASCADE_DEPTH,
};
use crate::spatial_styling::shadow_membrane::{
    compose_membranes, evaluate_crossing, filter_inherited_intensity, CrossingPayload,
    MembraneChannel, MembraneDecision, PortDirection, PortRule, ShadowMembranePortContract,
};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

fn validate_style_value(scope_id: &str, name: &str, value: &StyleValue) -> Result<(), CascadeError> {
    let finite = match value {
        StyleValue::Scalar(v) => v.is_finite(),
        StyleValue::Vec3(vs) => vs.iter().all(|v| v.is_finite()),
        StyleValue::Token(_) => true,
    };
    if !finite {
        return Err(CascadeError::NonFiniteStyleValue {
            scope_id: scope_id.to_string(),
            property: name.to_string(),
        });
    }
    Ok(())
}

fn validate_colorimetric_decl(
    node: &CascadeNode,
    depth: usize,
    decl: &StyleDeclaration,
    active_contract: &mut ColorimetricContract,
) -> Result<(), CascadeError> {
    match decl.property.name.as_str() {
        "colorimetric.peak_nits" => {
            let StyleValue::Scalar(nits) = decl.value else {
                return Err(CascadeError::ColorimetricOverrideRejected {
                    scope_id: node.id.clone(),
                });
            };
            if !nits.is_finite() || nits <= 0.0 || nits > active_contract.peak_nits {
                return Err(CascadeError::PeakNitsExceeded {
                    scope_id: node.id.clone(),
                    requested: nits,
                    ceiling: active_contract.peak_nits,
                });
            }
            active_contract.peak_nits = nits;
        }
        "colorimetric.working_space" => {
            let is_valid_root =
                depth == 0 && matches!(&decl.value, StyleValue::Token(t) if t == "ACEScg");
            if !is_valid_root {
                return Err(CascadeError::ColorimetricOverrideRejected {
                    scope_id: node.id.clone(),
                });
            }
        }
        "colorimetric.display_transform" => {
            let is_valid_root =
                depth == 0 && matches!(&decl.value, StyleValue::Token(t) if t == "AgX");
            if !is_valid_root {
                return Err(CascadeError::ColorimetricOverrideRejected {
                    scope_id: node.id.clone(),
                });
            }
        }
        _ => {}
    }
    Ok(())
}

fn scale_channel_value(
    scope_id: &str,
    prop_name: &str,
    value: &mut StyleValue,
    raw: f32,
    effective: f32,
) -> Result<(), CascadeError> {
    if raw <= 0.0 {
        return Ok(());
    }
    let ratio = effective / raw;
    if !ratio.is_finite() {
        return Err(CascadeError::NonFiniteStyleValue {
            scope_id: scope_id.to_string(),
            property: prop_name.to_string(),
        });
    }
    match value {
        StyleValue::Scalar(ref mut s) => {
            *s *= ratio;
            if !s.is_finite() {
                return Err(CascadeError::NonFiniteStyleValue {
                    scope_id: scope_id.to_string(),
                    property: prop_name.to_string(),
                });
            }
        }
        StyleValue::Vec3(ref mut vs) => {
            for c in vs.iter_mut() {
                *c *= ratio;
                if !c.is_finite() {
                    return Err(CascadeError::NonFiniteStyleValue {
                        scope_id: scope_id.to_string(),
                        property: prop_name.to_string(),
                    });
                }
            }
        }
        StyleValue::Token(_) => {
            return Err(CascadeError::InvalidChannelValue {
                scope_id: scope_id.to_string(),
                property: prop_name.to_string(),
            });
        }
    }
    Ok(())
}

fn extract_channel_magnitude(
    scope_id: &str,
    prop_name: &str,
    value: &StyleValue,
) -> Result<f32, CascadeError> {
    match value {
        StyleValue::Scalar(s) => Ok(s.abs()),
        StyleValue::Vec3(vs) => Ok(vs[0].abs().max(vs[1].abs()).max(vs[2].abs())),
        StyleValue::Token(_) => Err(CascadeError::InvalidChannelValue {
            scope_id: scope_id.to_string(),
            property: prop_name.to_string(),
        }),
    }
}

struct TraversalFrame<'a> {
    node: &'a CascadeNode,
    eff_membrane: ShadowMembranePortContract,
    active_contract: ColorimetricContract,
    local_env: BTreeMap<MembraneChannel, f32>,
    depth: usize,
}

/// Iteratively resolve an `.hmc` cascade tree under an immutable root colorimetric contract.
pub fn resolve_cascade(
    root: &CascadeNode,
    root_contract: &ColorimetricContract,
    verifier: &dyn ProvSignatureVerifier,
) -> Result<ResolvedCascade, CascadeError> {
    root_contract.validate()?;
    if root.scope != HmcStyleScope::RootWorld {
        return Err(CascadeError::InvalidRootScope(root.scope));
    }
    let mut initial_contract = *root_contract;
    if let Some(ov) = &root.contract_override {
        initial_contract.verify_child_override(ov, &root.id)?;
        initial_contract = *ov;
    }
    let root_membrane = root
        .membrane
        .clone()
        .unwrap_or_else(|| ShadowMembranePortContract::open_biome(&root.id));
    let mut properties: BTreeMap<(String, String), ResolvedProperty> = BTreeMap::new();
    let mut scope_environment: BTreeMap<String, BTreeMap<MembraneChannel, f32>> = BTreeMap::new();
    let mut blocked_inherited_channels: BTreeMap<String, BTreeSet<MembraneChannel>> =
        BTreeMap::new();
    let mut stack = vec![TraversalFrame {
        node: root,
        eff_membrane: root_membrane,
        active_contract: initial_contract,
        local_env: BTreeMap::new(),
        depth: 0,
    }];

    while let Some(TraversalFrame {
        node,
        eff_membrane,
        mut active_contract,
        mut local_env,
        depth,
    }) = stack.pop()
    {
        if depth > MAX_CASCADE_DEPTH {
            return Err(CascadeError::MaxDepthExceeded(depth));
        }
        if depth != 0 && node.scope == HmcStyleScope::RootWorld {
            return Err(CascadeError::InvalidScopeTransition {
                parent: HmcStyleScope::RootWorld,
                child: node.scope,
            });
        }
        for decl in &node.declarations {
            validate_style_value(&node.id, &decl.property.name, &decl.value)?;
            validate_colorimetric_decl(node, depth, decl, &mut active_contract)?;
            let mut value = decl.value.clone();
            if let Some(ch) = decl.property.channel {
                let raw = extract_channel_magnitude(&node.id, &decl.property.name, &value)?;
                if ch.is_security_restricted() || decl.is_outbound_export {
                    let dir = if decl.is_outbound_export {
                        PortDirection::Outbound
                    } else {
                        PortDirection::Inbound
                    };
                    let decision = evaluate_crossing(
                        &eff_membrane,
                        &CrossingPayload {
                            channel: ch,
                            direction: dir,
                            intensity: raw,
                        },
                    )?;
                    if let MembraneDecision::Passed { effective_intensity } = decision {
                        scale_channel_value(
                            &node.id,
                            &decl.property.name,
                            &mut value,
                            raw,
                            effective_intensity,
                        )?;
                    }
                } else {
                    match filter_inherited_intensity(&eff_membrane, ch, raw)? {
                        MembraneDecision::Blocked { channel } => {
                            blocked_inherited_channels
                                .entry(node.id.clone())
                                .or_default()
                                .insert(channel);
                            continue;
                        }
                        MembraneDecision::Passed { effective_intensity } => {
                            scale_channel_value(
                                &node.id,
                                &decl.property.name,
                                &mut value,
                                raw,
                                effective_intensity,
                            )?;
                            local_env.insert(ch, effective_intensity);
                        }
                    }
                }
            }
            let key = (decl.property.target_entity.clone(), decl.property.name.clone());
            let digest = decl.statement_digest();
            let candidate = ResolvedProperty {
                value,
                source_scope: node.id.clone(),
                specificity: decl.specificity.clone(),
                statement_digest: digest,
            };
            match properties.get(&key) {
                None => {
                    properties.insert(key, candidate);
                }
                Some(existing) => {
                    let ord = candidate.specificity.compare_with_tiebreak(
                        &existing.specificity,
                        verifier,
                        &candidate.statement_digest,
                        &existing.statement_digest,
                    )?;
                    if ord == Ordering::Greater {
                        properties.insert(key, candidate);
                    }
                }
            }
        }
        scope_environment.insert(node.id.clone(), local_env.clone());
        for child in node.children.iter().rev() {
            if !node.scope.can_be_parent_of(child.scope) {
                return Err(CascadeError::InvalidScopeTransition {
                    parent: node.scope,
                    child: child.scope,
                });
            }
            let child_contract = match &child.contract_override {
                Some(ov) => {
                    active_contract.verify_child_override(ov, &child.id)?;
                    *ov
                }
                None => active_contract,
            };
            let (next_membrane, mut child_env) = match &child.membrane {
                Some(m) => {
                    let composed = compose_membranes(&eff_membrane, m)?;
                    let mut filtered = BTreeMap::new();
                    for (&ch, &val) in &local_env {
                        match filter_inherited_intensity(m, ch, val)? {
                            MembraneDecision::Blocked { channel } => {
                                blocked_inherited_channels
                                    .entry(child.id.clone())
                                    .or_default()
                                    .insert(channel);
                            }
                            MembraneDecision::Passed { effective_intensity } => {
                                filtered.insert(ch, effective_intensity);
                            }
                        }
                    }
                    (composed, filtered)
                }
                None => (eff_membrane.clone(), local_env.clone()),
            };
            child_env.retain(|&ch, _| {
                !matches!(
                    next_membrane.rule_for(PortDirection::Inbound, ch),
                    None | Some(PortRule::Block)
                )
            });
            stack.push(TraversalFrame {
                node: child,
                eff_membrane: next_membrane,
                active_contract: child_contract,
                local_env: child_env,
                depth: depth + 1,
            });
        }
    }

    Ok(ResolvedCascade {
        root_contract: *root_contract,
        properties,
        scope_environment,
        blocked_inherited_channels,
    })
}
