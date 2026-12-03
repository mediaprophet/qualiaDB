//! Personal & relational directory — three-layer user-organised `.q42` engine
//! plus backward-compatible unified view over legacy [`Actor`] + [`ChatContact`] stores.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::agreements::Agreement;
use crate::social_connect::ChatContact;
use crate::state::{app_meta_dir, Actor};

#[path = "directory_q42_store.rs"]
pub mod directory_q42_store;
#[path = "directory_user_ontology.rs"]
pub mod directory_user_ontology;

pub use directory_q42_store::*;
pub use directory_user_ontology::*;

/// A directory category — an organisational unit / facet. Built-in defaults remain
/// available for legacy callers; [`UserOrganisedDirectoryStore`] seeds them as
/// mutable, dismissible `dir:Proposed` starter suggestions.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DirectoryCategory {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub builtin: bool,
}

/// The legacy built-in categories. `people` is the catch-all every entry falls into.
pub fn builtin_categories() -> Vec<DirectoryCategory> {
    let mk = |id: &str, label: &str, kind: &str| DirectoryCategory {
        id: id.into(), label: label.into(), kind: kind.into(), builtin: true,
    };
    vec![
        mk("people", "People", "people"),
        mk("health", "Health practitioners", "health"),
        mk("cooperative", "Cooperative", "cooperative"),
        mk("organizations", "Organizations", "organization"),
        mk("agents", "Agents", "agent"),
        mk("family-friends", "Family & friends", "personal"),
    ]
}

/// One unified addressbook entry (a Party), joined across the directory-actor + chat-contact stores by DID.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DirectoryEntry {
    pub did: String,
    pub display_name: String,
    pub kinds: Vec<String>,
    pub organization: Option<String>,
    pub verification_status: String,
    pub front_door_did: Option<String>,
    pub sources: Vec<String>,
    pub categories: Vec<String>,
    pub agreement_ids: Vec<String>,
    #[serde(default)]
    pub who_kind: String,
    #[serde(default)]
    pub nym_address: Option<String>,
}

/// The whole categorised directory returned to the UI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DirectoryView {
    pub categories: Vec<DirectoryCategory>,
    pub entries: Vec<DirectoryEntry>,
}

fn categories_path() -> PathBuf { app_meta_dir().join("directory_categories.json") }
fn assignments_path() -> PathBuf { app_meta_dir().join("directory_assignments.json") }

fn load_custom_categories() -> Vec<DirectoryCategory> {
    fs::read_to_string(categories_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save_custom_categories(cats: &[DirectoryCategory]) -> Result<(), String> {
    let path = categories_path();
    if let Some(p) = path.parent() { fs::create_dir_all(p).map_err(|e| e.to_string())?; }
    fs::write(path, serde_json::to_string_pretty(cats).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

fn load_assignments() -> BTreeMap<String, Vec<String>> {
    fs::read_to_string(assignments_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save_assignments(a: &BTreeMap<String, Vec<String>>) -> Result<(), String> {
    let path = assignments_path();
    if let Some(p) = path.parent() { fs::create_dir_all(p).map_err(|e| e.to_string())?; }
    fs::write(path, serde_json::to_string_pretty(a).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// All categories: built-in + user-created.
pub fn list_categories() -> Vec<DirectoryCategory> {
    let mut cats = builtin_categories();
    for c in load_custom_categories() {
        if !cats.iter().any(|e| e.id == c.id) { cats.push(c); }
    }
    cats
}

fn is_combining_mark(c: char) -> bool {
    matches!(c, '\u{0300}'..='\u{036F}' | '\u{1AB0}'..='\u{1AFF}' | '\u{1DC0}'..='\u{1DFF}' | '\u{20D0}'..='\u{20FF}' | '\u{FE20}'..='\u{FE2F}')
}

/// Converts a category label into a lossless Unicode-preserving slug ID.
/// Uses `char::is_alphanumeric()` + `to_lowercase()`, falling back to deterministic
/// FNV-1a hex (`u-<16hex>`) only when zero alphanumeric codepoints exist.
pub fn slugify(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.is_empty() { return String::new(); }
    let mut out = String::with_capacity(trimmed.len());
    let (mut in_word, mut pending_sep) = (false, false);
    for c in trimmed.chars() {
        if c.is_alphanumeric() {
            if pending_sep && in_word { out.push('-'); }
            for lc in c.to_lowercase() { out.push(lc); }
            in_word = true;
            pending_sep = false;
        } else if in_word && is_combining_mark(c) {
            out.push(c);
        } else if in_word {
            pending_sep = true;
        }
    }
    if out.is_empty() { format!("u-{:016x}", qualia_core_db::q_hash(trimmed)) } else { out }
}

/// Create a custom category. Idempotent by slug; errors if the slug already exists.
pub fn create_category(label: &str) -> Result<DirectoryCategory, String> {
    let label = label.trim();
    if label.is_empty() { return Err("category label is empty".into()); }
    let id = slugify(label);
    if id.is_empty() { return Err("category label has no usable characters".into()); }
    if list_categories().iter().any(|c| c.id == id) { return Err(format!("a category '{label}' already exists")); }
    let cat = DirectoryCategory { id, label: label.to_string(), kind: "custom".into(), builtin: false };
    let mut custom = load_custom_categories();
    custom.push(cat.clone());
    save_custom_categories(&custom)?;
    Ok(cat)
}

/// Set the categories an entry (by DID) belongs to; empty clears explicit assignment.
pub fn set_entry_categories(did: &str, categories: Vec<String>) -> Result<(), String> {
    let valid: HashSet<String> = list_categories().into_iter().map(|c| c.id).collect();
    let cleaned: Vec<String> = categories.into_iter().map(|c| c.trim().to_string()).filter(|c| valid.contains(c)).collect();
    let mut a = load_assignments();
    if cleaned.is_empty() { a.remove(did); } else { a.insert(did.to_string(), cleaned); }
    save_assignments(&a)
}

/// Who-kind of a directory entry (never collapse companies or tools into Human).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhoKind { Human, Organization, Tool }

impl WhoKind {
    /// `str` form.
    pub fn as_str(self) -> &'static str {
        match self { Self::Human => "human", Self::Organization => "organization", Self::Tool => "tool" }
    }
    /// Chrome label — never call a company or bot "a person".
    pub fn chrome_label(self) -> &'static str {
        match self { Self::Human => "Human", Self::Organization => "Organization · legal person", Self::Tool => "Tool" }
    }
    /// Directory sort rank.
    pub fn sort_rank(self) -> u8 {
        match self { Self::Human => 0, Self::Organization => 1, Self::Tool => 2 }
    }
}

fn kind_tokens(kinds: &[String]) -> Vec<String> {
    kinds.iter().flat_map(|k| k.split(|c: char| !c.is_alphanumeric()).map(|s| s.to_lowercase()).filter(|s| !s.is_empty()).collect::<Vec<_>>()).collect()
}

/// Classify who-kind from actor/contact labels.
pub fn classify_who_kind(kinds: &[String], organization: &Option<String>) -> WhoKind {
    let tokens = kind_tokens(kinds);
    let has_tok = |needles: &[&str]| tokens.iter().any(|t| needles.iter().any(|n| t == n));
    if has_tok(&["agent", "ai", "bot", "assistant", "subagent", "chatbot", "llm"]) { return WhoKind::Tool; }
    if has_tok(&["organization", "organisation", "org", "company", "institution", "business", "ngo"]) { return WhoKind::Organization; }
    if kinds.is_empty() && organization.is_some() { return WhoKind::Organization; }
    WhoKind::Human
}

/// Parses who-kind.
pub fn parse_who_kind(raw: &str) -> WhoKind {
    match raw.trim().to_ascii_lowercase().as_str() {
        "organization" | "organisation" | "org" => WhoKind::Organization,
        "tool" | "agent" | "bot" => WhoKind::Tool,
        _ => WhoKind::Human,
    }
}

pub(crate) fn infer_categories(kinds: &[String], organization: &Option<String>) -> Vec<String> {
    let hay = kinds.join(" ").to_lowercase();
    let has = |needle: &str| hay.contains(needle);
    let who = classify_who_kind(kinds, organization);
    let mut cats = vec![match who { WhoKind::Human => "people", WhoKind::Organization => "organizations", WhoKind::Tool => "agents" }.into()];
    if who == WhoKind::Human {
        if has("clinician") || has("practitioner") || has("doctor") || has("health") || has("nurse") || has("therapist") { cats.push("health".into()); }
        if has("cooperative") || has("coop") { cats.push("cooperative".into()); }
        if has("friend") || has("family") { cats.push("family-friends".into()); }
        if organization.is_some() { cats.push("organizations".into()); }
    }
    cats.sort();
    cats.dedup();
    cats
}

fn merge_kinds(dst: &mut Vec<String>, src: Vec<String>) {
    for s in src {
        let s = s.trim().to_string();
        if !s.is_empty() && !dst.iter().any(|d| d.eq_ignore_ascii_case(&s)) { dst.push(s); }
    }
}

fn push_unique(dst: &mut Vec<String>, v: &str) {
    if !dst.iter().any(|d| d == v) { dst.push(v.to_string()); }
}

/// Pure core: merge directory actors + chat contacts into one categorised view.
pub fn build_view_core(
    actors: &[Actor],
    contacts: &[ChatContact],
    assignments: &BTreeMap<String, Vec<String>>,
    categories: Vec<DirectoryCategory>,
    agreements: &[Agreement],
) -> DirectoryView {
    let mut by_did: BTreeMap<String, DirectoryEntry> = BTreeMap::new();
    for a in actors {
        let did = if a.pairwise_did.is_empty() { a.id.clone() } else { a.pairwise_did.clone() };
        let entry = by_did.entry(did.clone()).or_insert_with(|| DirectoryEntry {
            did, display_name: a.name.clone(), kinds: vec![], organization: a.organization.clone(),
            verification_status: a.verification_status.clone(), front_door_did: a.root_did_uri.clone(),
            sources: vec![], categories: vec![], agreement_ids: vec![], who_kind: WhoKind::Human.as_str().into(), nym_address: None,
        });
        if entry.display_name.is_empty() { entry.display_name = a.name.clone(); }
        if entry.organization.is_none() { entry.organization = a.organization.clone(); }
        let mut kinds = vec![a.actor_type.clone()];
        kinds.extend(a.roles.iter().cloned());
        merge_kinds(&mut entry.kinds, kinds);
        push_unique(&mut entry.sources, "directory-actor");
    }
    for c in contacts {
        let entry = by_did.entry(c.did.clone()).or_insert_with(|| DirectoryEntry {
            did: c.did.clone(), display_name: c.display_name.clone(), kinds: vec![], organization: None,
            verification_status: "INVITE_ACCEPTED".into(), front_door_did: None, sources: vec![], categories: vec![],
            agreement_ids: vec![], who_kind: WhoKind::Human.as_str().into(), nym_address: c.nym_address.clone(),
        });
        if entry.display_name.is_empty() { entry.display_name = c.display_name.clone(); }
        if entry.nym_address.is_none() { entry.nym_address = c.nym_address.clone(); }
        merge_kinds(&mut entry.kinds, c.categories.clone());
        push_unique(&mut entry.sources, "contact");
    }
    let mut entries: Vec<DirectoryEntry> = by_did.into_values().map(|mut e| {
        e.categories = match assignments.get(&e.did) {
            Some(cats) if !cats.is_empty() => cats.clone(),
            _ => infer_categories(&e.kinds, &e.organization),
        };
        e.agreement_ids = agreements.iter().filter(|a| a.relationship_did == e.did || a.parties.iter().any(|p| *p == e.did)).map(|a| a.id.clone()).collect();
        e.who_kind = classify_who_kind(&e.kinds, &e.organization).as_str().to_string();
        e
    }).collect();
    entries.sort_by(|a, b| parse_who_kind(&a.who_kind).sort_rank().cmp(&parse_who_kind(&b.who_kind).sort_rank()).then(a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase())));
    DirectoryView { categories, entries }
}

/// Build the unified, categorised directory view over persisted stores.
pub fn build_view(actors: &[Actor], contacts: &[ChatContact]) -> DirectoryView {
    build_view_core(actors, contacts, &load_assignments(), list_categories(), &crate::agreements::list_agreements())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FacetValue { pub value: String, pub label: String, pub count: usize, pub selected: bool }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Facet { pub id: String, pub label: String, pub values: Vec<FacetValue> }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DirectorySearchResult { pub categories: Vec<DirectoryCategory>, pub facets: Vec<Facet>, pub entries: Vec<DirectoryEntry>, pub total: usize, pub query: String }

const FACET_IDS: [&str; 5] = ["category", "kind", "source", "verification", "agreements"];

fn concept_clusters() -> &'static [&'static [&'static str]] {
    &[
        &["doctor", "clinician", "physician", "gp", "practitioner", "medic", "medical", "health", "nurse", "therapist", "care", "psychiatrist", "psychologist", "counsellor"],
        &["cooperative", "coop", "co-op", "member", "collective", "union"],
        &["friend", "family", "personal", "kin", "mate"],
        &["organization", "organisation", "org", "company", "institution", "business", "ngo"],
        &["agent", "ai", "bot", "assistant", "subagent", "sub-agent"],
    ]
}

fn expand_token(tok: &str) -> Vec<String> {
    let t = tok.trim().to_lowercase();
    let mut out = vec![t.clone()];
    if !t.is_empty() {
        for cluster in concept_clusters() {
            if cluster.iter().any(|w| *w == t) { out.extend(cluster.iter().map(|w| w.to_string())); }
        }
    }
    out.sort();
    out.dedup();
    out
}

fn entry_facet_values(e: &DirectoryEntry, facet: &str) -> Vec<String> {
    match facet {
        "category" => e.categories.clone(), "kind" => e.kinds.clone(), "source" => e.sources.clone(),
        "verification" => vec![e.verification_status.clone()],
        "agreements" => vec![if e.agreement_ids.is_empty() { "without" } else { "with" }.into()],
        _ => vec![],
    }
}

fn passes_facets(e: &DirectoryEntry, selected: &BTreeMap<String, Vec<String>>, except: Option<&str>) -> bool {
    selected.iter().all(|(fid, vals)| vals.is_empty() || Some(fid.as_str()) == except || vals.iter().any(|v| entry_facet_values(e, fid).iter().any(|x| x == v)))
}

/// Pure search core: rank entries by concept-expanded query and narrow by selected facets.
pub fn search_core(entries: Vec<DirectoryEntry>, categories: Vec<DirectoryCategory>, query: &str, selected: &BTreeMap<String, Vec<String>>) -> DirectorySearchResult {
    let expanded: Vec<Vec<String>> = query.split_whitespace().map(expand_token).collect();
    let scored: Vec<(DirectoryEntry, i32)> = entries.into_iter().filter_map(|e| {
        let mut parts = vec![e.display_name.clone(), e.did.clone(), e.verification_status.clone()];
        if let Some(o) = &e.organization { parts.push(o.clone()); }
        parts.extend(e.kinds.iter().cloned());
        for c in &e.categories {
            parts.push(c.clone());
            if let Some(cat) = categories.iter().find(|x| &x.id == c) { parts.push(cat.label.clone()); }
        }
        let (text, name_l) = (parts.join(" ").to_lowercase(), e.display_name.to_lowercase());
        let mut score = 0i32;
        for token_exp in &expanded {
            let mut hit = false;
            for w in token_exp {
                if !w.is_empty() && text.contains(w.as_str()) {
                    hit = true;
                    score += if name_l.contains(w.as_str()) { 3 } else { 1 };
                }
            }
            if !hit { return None; }
        }
        Some((e, score))
    }).collect();

    let mut facets = Vec::new();
    for fid in FACET_IDS {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for (e, _) in scored.iter().filter(|(e, _)| passes_facets(e, selected, Some(fid))) {
            for v in entry_facet_values(e, fid) { *counts.entry(v).or_insert(0) += 1; }
        }
        let sel = selected.get(fid).cloned().unwrap_or_default();
        let mut values: Vec<FacetValue> = counts.into_iter().map(|(value, count)| {
            let label = match fid {
                "category" => categories.iter().find(|c| c.id == value).map(|c| c.label.clone()).unwrap_or_else(|| value.clone()),
                "agreements" => if value == "with" { "With agreements" } else { "Without agreements" }.into(),
                _ => value.clone(),
            };
            FacetValue { selected: sel.iter().any(|x| x == &value), value, label, count }
        }).collect();
        values.sort_by(|a, b| b.count.cmp(&a.count).then(a.label.to_lowercase().cmp(&b.label.to_lowercase())));
        if !values.is_empty() {
            let label = match fid { "category" => "Category", "kind" => "Kind", "source" => "Source", "verification" => "Verification", "agreements" => "Agreements", _ => "" }.into();
            facets.push(Facet { id: fid.into(), label, values });
        }
    }

    let mut narrowed: Vec<(DirectoryEntry, i32)> = scored.into_iter().filter(|(e, _)| passes_facets(e, selected, None)).collect();
    narrowed.sort_by(|a, b| b.1.cmp(&a.1).then(parse_who_kind(&a.0.who_kind).sort_rank().cmp(&parse_who_kind(&b.0.who_kind).sort_rank())).then(a.0.display_name.to_lowercase().cmp(&b.0.display_name.to_lowercase())));
    let entries: Vec<DirectoryEntry> = narrowed.into_iter().map(|(e, _)| e).collect();
    let total = entries.len();
    DirectorySearchResult { categories, facets, entries, total, query: query.into() }
}

/// Search the persisted directory: build the unified view, then run [`search_core`].
pub fn search(actors: &[Actor], contacts: &[ChatContact], query: &str, selected: &BTreeMap<String, Vec<String>>) -> DirectorySearchResult {
    let view = build_view(actors, contacts);
    search_core(view.entries, view.categories, query, selected)
}

#[cfg(test)]
#[path = "directory_tests.rs"]
mod tests;
