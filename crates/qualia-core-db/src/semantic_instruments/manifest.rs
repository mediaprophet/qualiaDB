//! Logical instrument manifest (cold metadata). Not a dataset volume.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::category::{seed_notice_is_labelled, ContentCategory};
use super::errors::InstrumentError;

/// Canonical collectable format version (`v1.0.0`) aligned with v1.9 `qinst:SemanticInstrument`.
pub const COLLECTABLE_FORMAT_VERSION: &str = "1.0.0";

/// Legacy collectable format version accepted on read for backward compatibility.
pub const LEGACY_COLLECTABLE_FORMAT_VERSION: &str = "0.1.0-demo";

/// Canonical v1.9 `qinst:SemanticInstrument` class specializing `si:SemanticInstrument`.
pub const QINST_SEMANTIC_INSTRUMENT_CLASS: &str =
    "https://ns.civics.au/qualiadb/semantic-instruments#SemanticInstrument";

/// Base `si:SemanticInstrument` class IRI.
pub const SI_SEMANTIC_INSTRUMENT_CLASS: &str =
    "https://ns.webizen.org/semantic-instrument/SemanticInstrument";

/// Canonical finite-recoupment ODRL policy URI (`mediaprophet/license`).
pub const PC_PAYDOWN_POLICY_URI: &str = "https://ns.civics.au/license/PC-PAYDOWN-1.0";

const KEY_SPECIALIZES_SI: &str = "specializes_si";
const KEY_INSTRUMENT_CLASS: &str = "instrument_class";
const KEY_WGSL_ENTRY_POINT: &str = "wgsl_entry_point";
const KEY_WESL_MODULE_PATH: &str = "wesl_module_path";
const KEY_GOVERNS_TRAIT: &str = "governs_trait_or_phenomenon";
const KEY_ODRL_POLICY_URI: &str = "odrl_policy_uri";
const KEY_PROV_ATTRIBUTED: &str = "prov_was_attributed_to";

fn default_instrument_class() -> String {
    SI_SEMANTIC_INSTRUMENT_CLASS.to_string()
}

/// Returns true for either canonical `"1.0.0"` or legacy `"0.1.0-demo"` manifests.
pub fn is_supported_format_version(version: &str) -> bool {
    version == COLLECTABLE_FORMAT_VERSION || version == LEGACY_COLLECTABLE_FORMAT_VERSION
}

/// Optional v1.9 `qinst:SemanticInstrument` specialization metadata stored as flattened
/// top-level JSON keys on [`InstrumentManifest`] for zero-breakage backward compatibility.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QinstSpecializationMetadata {
    pub specializes_si: bool,
    #[serde(default = "default_instrument_class")]
    pub instrument_class: String,
    pub wgsl_entry_point: Option<String>,
    pub wesl_module_path: Option<String>,
    pub governs_trait_or_phenomenon: Option<String>,
    pub odrl_policy_uri: Option<String>,
    pub prov_was_attributed_to: Option<String>,
}

impl Default for QinstSpecializationMetadata {
    fn default() -> Self {
        Self {
            specializes_si: false,
            instrument_class: default_instrument_class(),
            wgsl_entry_point: None,
            wesl_module_path: None,
            governs_trait_or_phenomenon: None,
            odrl_policy_uri: None,
            prov_was_attributed_to: None,
        }
    }
}

/// In-memory manifest. Extra keys (including v1.9 `qinst:` specialization metadata)
/// are preserved at top-level JSON via `#[serde(flatten)]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstrumentManifest {
    pub format_version: String,
    pub instrument_id: String,
    pub release_id: String,
    pub version: String,
    pub name: String,
    pub purpose: String,
    pub content_category: ContentCategory,
    pub prohibited_interpretation: String,
    pub domain: String,
    pub ontology_reference: String,
    pub entry_point: String,
    pub citation: String,
    pub honesty_notice: String,
    pub incomplete_input: String,
    pub result_kind: String,
    pub licence: String,
    pub authored_by: String,
    pub accessible_text: String,
    pub visual_media_type: String,
    /// Digest of the HMC bytes excluding this field's own value is computed
    /// after members are packed; stored here once known.
    #[serde(default)]
    pub content_digest: String,
    #[serde(default, flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl InstrumentManifest {
    /// Extracts v1.9 `qinst:SemanticInstrument` specialization metadata from top-level fields.
    pub fn qinst_metadata(&self) -> QinstSpecializationMetadata {
        let specializes_si = self.specializes_si();
        let instrument_class = self
            .extra_str(KEY_INSTRUMENT_CLASS)
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| {
                if specializes_si {
                    QINST_SEMANTIC_INSTRUMENT_CLASS.to_string()
                } else {
                    SI_SEMANTIC_INSTRUMENT_CLASS.to_string()
                }
            });
        QinstSpecializationMetadata {
            specializes_si,
            instrument_class,
            wgsl_entry_point: self.wgsl_entry_point().map(ToOwned::to_owned),
            wesl_module_path: self.wesl_module_path().map(ToOwned::to_owned),
            governs_trait_or_phenomenon: self.governs_trait_or_phenomenon().map(ToOwned::to_owned),
            odrl_policy_uri: self.odrl_policy_uri().map(ToOwned::to_owned),
            prov_was_attributed_to: self.prov_was_attributed_to().map(ToOwned::to_owned),
        }
    }

    /// Writes v1.9 `qinst:SemanticInstrument` specialization metadata into flattened manifest keys.
    pub fn set_qinst_metadata(&mut self, meta: &QinstSpecializationMetadata) {
        self.extra.insert(
            KEY_SPECIALIZES_SI.into(),
            serde_json::Value::Bool(meta.specializes_si),
        );
        self.extra.insert(
            KEY_INSTRUMENT_CLASS.into(),
            serde_json::Value::String(meta.instrument_class.clone()),
        );
        set_opt_str(&mut self.extra, KEY_WGSL_ENTRY_POINT, &meta.wgsl_entry_point);
        set_opt_str(&mut self.extra, KEY_WESL_MODULE_PATH, &meta.wesl_module_path);
        set_opt_str(
            &mut self.extra,
            KEY_GOVERNS_TRAIT,
            &meta.governs_trait_or_phenomenon,
        );
        set_opt_str(&mut self.extra, KEY_ODRL_POLICY_URI, &meta.odrl_policy_uri);
        set_opt_str(
            &mut self.extra,
            KEY_PROV_ATTRIBUTED,
            &meta.prov_was_attributed_to,
        );
    }

    /// Builder helper attaching v1.9 `qinst:` specialization metadata.
    pub fn with_qinst_metadata(mut self, meta: &QinstSpecializationMetadata) -> Self {
        self.set_qinst_metadata(meta);
        self
    }

    pub fn specializes_si(&self) -> bool {
        self.extra
            .get(KEY_SPECIALIZES_SI)
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
            || self.extra_str(KEY_INSTRUMENT_CLASS) == Some(QINST_SEMANTIC_INSTRUMENT_CLASS)
    }

    pub fn instrument_class(&self) -> &str {
        self.extra_str(KEY_INSTRUMENT_CLASS).unwrap_or_else(|| {
            if self.specializes_si() {
                QINST_SEMANTIC_INSTRUMENT_CLASS
            } else {
                SI_SEMANTIC_INSTRUMENT_CLASS
            }
        })
    }

    pub fn wgsl_entry_point(&self) -> Option<&str> {
        self.extra_str(KEY_WGSL_ENTRY_POINT)
    }

    pub fn wesl_module_path(&self) -> Option<&str> {
        self.extra_str(KEY_WESL_MODULE_PATH)
    }

    pub fn governs_trait_or_phenomenon(&self) -> Option<&str> {
        self.extra_str(KEY_GOVERNS_TRAIT)
    }

    pub fn odrl_policy_uri(&self) -> Option<&str> {
        self.extra_str(KEY_ODRL_POLICY_URI)
    }

    pub fn prov_was_attributed_to(&self) -> Option<&str> {
        self.extra_str(KEY_PROV_ATTRIBUTED)
    }

    fn extra_str(&self, key: &str) -> Option<&str> {
        self.extra
            .get(key)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    /// Validates required manifest fields and `qinst:` governance metadata when present.
    pub fn validate(&self) -> Result<(), InstrumentError> {
        let required = [
            ("format_version", self.format_version.as_str()),
            ("instrument_id", self.instrument_id.as_str()),
            ("release_id", self.release_id.as_str()),
            ("version", self.version.as_str()),
            ("name", self.name.as_str()),
            ("purpose", self.purpose.as_str()),
            (
                "prohibited_interpretation",
                self.prohibited_interpretation.as_str(),
            ),
            ("domain", self.domain.as_str()),
            ("ontology_reference", self.ontology_reference.as_str()),
            ("entry_point", self.entry_point.as_str()),
            ("citation", self.citation.as_str()),
            ("honesty_notice", self.honesty_notice.as_str()),
            ("incomplete_input", self.incomplete_input.as_str()),
            ("result_kind", self.result_kind.as_str()),
            ("licence", self.licence.as_str()),
            ("authored_by", self.authored_by.as_str()),
            ("accessible_text", self.accessible_text.as_str()),
            ("visual_media_type", self.visual_media_type.as_str()),
        ];
        for (name, value) in required {
            if value.trim().is_empty() {
                return Err(InstrumentError::MissingField(name));
            }
        }
        if self.instrument_id == self.release_id {
            return Err(InstrumentError::Canonical(
                "instrument_id and release_id must differ".into(),
            ));
        }
        if self.content_category.requires_seed_label()
            && !seed_notice_is_labelled(&self.honesty_notice)
        {
            return Err(InstrumentError::DemoUnlabelled);
        }
        if self.specializes_si() || self.wgsl_entry_point().is_some() {
            if self.odrl_policy_uri().is_none() {
                return Err(InstrumentError::MissingField("odrl_policy_uri"));
            }
            if self.prov_was_attributed_to().is_none() {
                return Err(InstrumentError::MissingField("prov_was_attributed_to"));
            }
        }
        Ok(())
    }
}

fn set_opt_str(
    extra: &mut BTreeMap<String, serde_json::Value>,
    key: &str,
    val: &Option<String>,
) {
    match val {
        Some(s) if !s.trim().is_empty() => {
            extra.insert(key.into(), serde_json::Value::String(s.clone()));
        }
        _ => {
            extra.remove(key);
        }
    }
}
