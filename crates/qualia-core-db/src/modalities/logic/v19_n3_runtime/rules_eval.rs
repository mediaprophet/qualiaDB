//! Deterministic Forward-Chaining Evaluator for QualiaDB v1.9 N3Logic Rules.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//!
//! Uses a stack-allocated fixed-capacity binding table ([`StackBindings`]) so
//! premise unification performs zero heap allocations per candidate match,
//! honoring the 42 MiB Prolog Sentinel bounded-memory discipline.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    CompiledV19Rule, FactTriple, ForensicHarmDirective, N3EvalReport, PatternTerm, PatternTriple,
    MAX_BINDING_SLOTS, MAX_DERIVED_TRIPLES, MAX_FIXPOINT_ROUNDS,
};

/// Stack-allocated variable binding table (zero heap allocation during unification).
#[derive(Debug, Clone, Copy)]
pub struct StackBindings<'a> {
    slots: [(&'a str, &'a str, bool); MAX_BINDING_SLOTS],
    len: usize,
}

impl<'a> StackBindings<'a> {
    /// Empty binding table.
    #[inline]
    pub const fn new() -> Self {
        Self {
            slots: [("", "", false); MAX_BINDING_SLOTS],
            len: 0,
        }
    }

    /// Look up a bound variable value `(value, is_literal)`.
    #[inline]
    pub fn get(&self, var: &str) -> Option<(&'a str, bool)> {
        let mut i = 0;
        while i < self.len {
            if self.slots[i].0 == var {
                return Some((self.slots[i].1, self.slots[i].2));
            }
            i += 1;
        }
        None
    }

    /// Bind `var` to `(val, is_literal)`, verifying consistency if already bound.
    /// Returns `false` on conflict or capacity overflow.
    #[inline]
    pub fn bind(&mut self, var: &'a str, val: &'a str, is_literal: bool) -> bool {
        if let Some((existing, _)) = self.get(var) {
            return existing == val;
        }
        if self.len >= MAX_BINDING_SLOTS {
            return false;
        }
        self.slots[self.len] = (var, val, is_literal);
        self.len += 1;
        true
    }

    /// Number of bound variables.
    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    /// True if no variables are bound.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl Default for StackBindings<'_> {
    fn default() -> Self {
        Self::new()
    }
}

/// Zero-heap stack-buffered premise matcher over borrowed facts.
///
/// Writes every satisfying [`StackBindings`] into `out_matches` and returns the
/// number of matches written (capped at `out_matches.len()`).
pub fn match_premise_stack<'a>(
    premise: &'a [PatternTriple],
    facts: &'a [FactTriple],
    out_matches: &mut [StackBindings<'a>],
) -> usize {
    let mut count = 0usize;
    let initial = StackBindings::new();
    match_step(premise, 0, facts, initial, out_matches, &mut count);
    count
}

fn match_step<'a>(
    premise: &'a [PatternTriple],
    idx: usize,
    facts: &'a [FactTriple],
    bindings: StackBindings<'a>,
    out: &mut [StackBindings<'a>],
    count: &mut usize,
) {
    if *count >= out.len() {
        return;
    }
    if idx >= premise.len() {
        out[*count] = bindings;
        *count += 1;
        return;
    }

    let pat = &premise[idx];

    // Built-in N3 predicate: `log:equalTo`
    if matches!(&pat.predicate, PatternTerm::Uri(p) if p == "log:equalTo") {
        if let Some(next_b) = eval_log_equal_to(&pat.subject, &pat.object, bindings) {
            match_step(premise, idx + 1, facts, next_b, out, count);
        }
        return;
    }

    for fact in facts {
        if let Some(next_b) = unify_triple(pat, fact, bindings) {
            match_step(premise, idx + 1, facts, next_b, out, count);
            if *count >= out.len() {
                return;
            }
        }
    }
}

fn eval_log_equal_to<'a>(
    lhs: &'a PatternTerm,
    rhs: &'a PatternTerm,
    mut bindings: StackBindings<'a>,
) -> Option<StackBindings<'a>> {
    let lval = resolve_const_or_bound(lhs, &bindings);
    let rval = resolve_const_or_bound(rhs, &bindings);
    match (lval, rval) {
        (Some((lv, _)), Some((rv, _))) => {
            if lv == rv {
                Some(bindings)
            } else {
                None
            }
        }
        (Some((lv, lit)), None) => {
            if let PatternTerm::Variable(v) = rhs {
                if bindings.bind(v.as_str(), lv, lit) {
                    return Some(bindings);
                }
            }
            None
        }
        (None, Some((rv, lit))) => {
            if let PatternTerm::Variable(v) = lhs {
                if bindings.bind(v.as_str(), rv, lit) {
                    return Some(bindings);
                }
            }
            None
        }
        (None, None) => None,
    }
}

fn resolve_const_or_bound<'a>(
    term: &'a PatternTerm,
    bindings: &StackBindings<'a>,
) -> Option<(&'a str, bool)> {
    match term {
        PatternTerm::Variable(v) => bindings.get(v.as_str()),
        PatternTerm::Uri(u) | PatternTerm::BlankTemplate(u) => Some((u.as_str(), false)),
        PatternTerm::Literal(l) => Some((l.as_str(), true)),
    }
}

fn unify_triple<'a>(
    pat: &'a PatternTriple,
    fact: &'a FactTriple,
    mut bindings: StackBindings<'a>,
) -> Option<StackBindings<'a>> {
    if !unify_term(&pat.subject, fact.subject.as_str(), false, &mut bindings) {
        return None;
    }
    if !unify_term(&pat.predicate, fact.predicate.as_str(), false, &mut bindings) {
        return None;
    }
    if !unify_term(
        &pat.object,
        fact.object.as_str(),
        fact.object_is_literal,
        &mut bindings,
    ) {
        return None;
    }
    Some(bindings)
}

#[inline]
fn unify_term<'a>(
    pat: &'a PatternTerm,
    val: &'a str,
    is_literal: bool,
    bindings: &mut StackBindings<'a>,
) -> bool {
    match pat {
        PatternTerm::Variable(v) => bindings.bind(v.as_str(), val, is_literal),
        PatternTerm::Uri(u) => u.as_str() == val,
        PatternTerm::Literal(l) => l.as_str() == val,
        PatternTerm::BlankTemplate(b) => b.as_str() == val,
    }
}

/// Deterministic skolem blank-node identifier derived from `(rule_id, blank_name, bindings)`
/// so repeated fixpoint passes produce the exact same node IRI and terminate cleanly.
fn skolemize_blank(rule_id: &str, blank_template: &str, bindings: &StackBindings<'_>) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    const PRIME: u64 = 0x0000_0100_0000_01B3;
    let mut feed = |s: &str| {
        for &b in s.as_bytes() {
            hash ^= b as u64;
            hash = hash.wrapping_mul(PRIME);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(PRIME);
    };
    feed(rule_id);
    feed(blank_template);
    // Sort binding pairs by variable name for deterministic hash regardless of match order.
    let mut pairs: [(&str, &str); MAX_BINDING_SLOTS] = [("", ""); MAX_BINDING_SLOTS];
    let n = bindings.len;
    for (i, slot) in bindings.slots[..n].iter().enumerate() {
        pairs[i] = (slot.0, slot.1);
    }
    pairs[..n].sort_unstable_by_key(|p| p.0);
    for &(k, v) in &pairs[..n] {
        feed(k);
        feed(v);
    }
    let stem = blank_template.strip_prefix("_:").unwrap_or(blank_template);
    format!("_:{rule_id}_{stem}_{hash:016x}")
}

fn instantiate_term(
    term: &PatternTerm,
    rule_id: &str,
    bindings: &StackBindings<'_>,
) -> Option<(String, bool)> {
    match term {
        PatternTerm::Variable(v) => bindings.get(v.as_str()).map(|(val, lit)| (val.to_string(), lit)),
        PatternTerm::Uri(u) => Some((u.clone(), false)),
        PatternTerm::Literal(l) => Some((l.clone(), true)),
        PatternTerm::BlankTemplate(b) => Some((skolemize_blank(rule_id, b, bindings), false)),
    }
}

/// Execute bounded deterministic forward-chaining over `rules` and `initial_facts`.
pub fn run_forward_chaining(
    rules: &[CompiledV19Rule],
    initial_facts: &[FactTriple],
) -> N3EvalReport {
    let mut knowledge: BTreeSet<FactTriple> = initial_facts.iter().cloned().collect();
    let mut derived: BTreeSet<FactTriple> = BTreeSet::new();
    let mut fired_rules: BTreeSet<String> = BTreeSet::new();
    let mut harm_rule_map: BTreeMap<String, String> = BTreeMap::new();
    let mut rounds_executed = 0usize;
    let mut truncated = false;

    const MAX_MATCHES_PER_RULE: usize = 64;

    for _round in 0..MAX_FIXPOINT_ROUNDS {
        rounds_executed += 1;
        let snapshot: Vec<FactTriple> = knowledge.iter().cloned().collect();
        let mut newly_added = Vec::new();

        for rule in rules {
            let mut match_buf = [StackBindings::new(); MAX_MATCHES_PER_RULE];
            let match_count = match_premise_stack(&rule.premise, &snapshot, &mut match_buf);

            for bindings in &match_buf[..match_count] {
                // Rule 2 distinct-parent guard: avoid self-pairing (?parentA == ?parentB)
                // when two distinct parents exist, while still allowing valid parent pairs.
                if rule.id == "v19_rule_2" {
                    if let (Some((pa, _)), Some((pb, _))) =
                        (bindings.get("?parentA"), bindings.get("?parentB"))
                    {
                        if pa == pb {
                            continue;
                        }
                    }
                }

                let mut produced_any_for_match = false;
                for c_pat in &rule.conclusion {
                    let Some((s, _)) = instantiate_term(&c_pat.subject, &rule.id, bindings) else {
                        continue;
                    };
                    let Some((p, _)) = instantiate_term(&c_pat.predicate, &rule.id, bindings) else {
                        continue;
                    };
                    let Some((o, o_lit)) = instantiate_term(&c_pat.object, &rule.id, bindings)
                    else {
                        continue;
                    };
                    let triple = FactTriple {
                        subject: s.clone(),
                        predicate: p,
                        object: o,
                        object_is_literal: o_lit,
                    };
                    if triple.predicate == "a" && triple.object == "qdb:ForensicHarmRecord" {
                        harm_rule_map.entry(s).or_insert_with(|| rule.id.clone());
                    }
                    if !knowledge.contains(&triple) {
                        produced_any_for_match = true;
                        newly_added.push(triple);
                    }
                }
                if produced_any_for_match {
                    fired_rules.insert(rule.id.clone());
                }
            }
        }

        if newly_added.is_empty() {
            break;
        }
        for triple in newly_added {
            if derived.len() >= MAX_DERIVED_TRIPLES {
                truncated = true;
                break;
            }
            knowledge.insert(triple.clone());
            derived.insert(triple);
        }
        if truncated {
            break;
        }
    }

    let derived_vec: Vec<FactTriple> = derived.into_iter().collect();
    let forensic_harm_records = extract_harm_directives(&derived_vec, &harm_rule_map);

    N3EvalReport {
        rules_loaded: rules.len(),
        rounds_executed,
        fired_rules: fired_rules.into_iter().collect(),
        derived_triples: derived_vec,
        forensic_harm_records,
        truncated,
    }
}

fn extract_harm_directives(
    derived: &[FactTriple],
    harm_rule_map: &BTreeMap<String, String>,
) -> Vec<ForensicHarmDirective> {
    let mut harm_nodes: BTreeSet<&str> = BTreeSet::new();
    for t in derived {
        if t.predicate == "a" && t.object == "qdb:ForensicHarmRecord" {
            harm_nodes.insert(t.subject.as_str());
        }
    }

    let mut directives = Vec::with_capacity(harm_nodes.len());
    for node in harm_nodes {
        let mut classifications = Vec::new();
        let mut human_rights_references = Vec::new();
        let mut required_graph_correction = None;
        let mut accountable_system_operator = None;
        let mut primary_source = None;

        for t in derived.iter().filter(|t| t.subject == node) {
            match t.predicate.as_str() {
                "qdb:harmClassification" => classifications.push(t.object.clone()),
                "qdb:humanRightsReference" => human_rights_references.push(t.object.clone()),
                "qdb:requiredGraphCorrection" => required_graph_correction = Some(t.object.clone()),
                "qdb:accountableSystemOperator" => {
                    accountable_system_operator = Some(t.object.clone())
                }
                "prov:hadPrimarySource" => primary_source = Some(t.object.clone()),
                _ => {}
            }
        }

        directives.push(ForensicHarmDirective {
            harm_node: node.to_string(),
            rule_id: harm_rule_map
                .get(node)
                .cloned()
                .unwrap_or_else(|| "unknown".into()),
            classifications,
            human_rights_references,
            required_graph_correction,
            accountable_system_operator,
            primary_source,
        });
    }
    directives
}
