//! Anti-dissociative and human-rights nomenclature diagnostics for VibeScript source.
//!
//! Flags legacy CG terms and prohibited terminology in `.vibe` comments, strings,
//! and identifiers, recommending canonical v1.9 QualiaDB / Webizen vocabulary.

use crate::span::Span;

/// A single nomenclature warning located by UTF-8 byte span in VibeScript source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NomenclatureWarning {
    pub code: &'static str,
    pub span: Span,
    pub matched: String,
    pub message: String,
    pub replacement: &'static str,
}

struct NomenclatureRule {
    code: &'static str,
    needle_lower: &'static str,
    replacement: &'static str,
    rationale: &'static str,
}

const RULES: &[NomenclatureRule] = &[
    NomenclatureRule {
        code: "N001",
        needle_lower: "3d asset",
        replacement: "Characterized Form (STEM-E) or Engineered Twin",
        rationale: "deprecated legacy CG term; living taxa are Characterized Forms (STEM-E) and manufactured artifacts are Engineered Twins",
    },
    NomenclatureRule {
        code: "N002",
        needle_lower: "3d scene",
        replacement: "Characterized Place (STEP)",
        rationale: "deprecated legacy CG term; use Characterized Place (STEP) for synthesized places",
    },
    NomenclatureRule {
        code: "N003",
        needle_lower: "living form",
        replacement: "Characterized Form (STEM-E)",
        rationale: "deprecated anti-dissociative term; use Characterized Form (STEM-E)",
    },
    NomenclatureRule {
        code: "N004",
        needle_lower: "living world",
        replacement: "Characterized Place (STEP)",
        rationale: "deprecated anti-dissociative term; use Characterized Place (STEP)",
    },
    NomenclatureRule {
        code: "N005",
        needle_lower: "trueform",
        replacement: "Characterized Form (STEM-E)",
        rationale: "deprecated legacy term; use Characterized Form (STEM-E)",
    },
    NomenclatureRule {
        code: "N006",
        needle_lower: concat!("self-", "sover", "eign"),
        replacement: "fiduciary / guardianship / human-agency",
        rationale: "prohibited identity vocabulary; use human-rights, fiduciary, guardianship, and human-agency terminology exclusively",
    },
    NomenclatureRule {
        code: "N007",
        needle_lower: concat!("sover", "eign"),
        replacement: "fiduciary / guardianship / human-agency",
        rationale: "prohibited identity vocabulary; use human-rights, fiduciary, guardianship, and human-agency terminology exclusively",
    },
];

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric()
}

fn spans_overlap(a: Span, b: Span) -> bool {
    a.start < b.end && b.start < a.end
}

/// Scan raw `.vibe` source text (including comments, strings, and identifiers)
/// for deprecated CG or prohibited nomenclature terms.
pub fn scan_nomenclature(src: &str) -> Vec<NomenclatureWarning> {
    let lower = src.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut warnings: Vec<NomenclatureWarning> = Vec::new();

    for rule in RULES {
        let needle = rule.needle_lower;
        let nlen = needle.len();
        let mut cursor = 0usize;
        while cursor + nlen <= lower.len() {
            let Some(rel) = lower[cursor..].find(needle) else {
                break;
            };
            let start = cursor + rel;
            let end = start + nlen;
            cursor = end;

            let left_ok = start == 0 || !is_word_byte(bytes[start - 1]);
            let is_prohibited_root = rule.code == "N006" || rule.code == "N007";
            let (right_ok, span_end) = if is_prohibited_root {
                let mut e = end;
                while e < bytes.len() && bytes[e].is_ascii_alphabetic() {
                    e += 1;
                }
                (true, e)
            } else if end == bytes.len() || !is_word_byte(bytes[end]) {
                (true, end)
            } else if bytes[end] == b's'
                && (end + 1 == bytes.len() || !is_word_byte(bytes[end + 1]))
            {
                (true, end + 1)
            } else {
                (false, end)
            };
            if !left_ok || !right_ok {
                continue;
            }
            let span = Span::new(start as u32, span_end as u32);
            if warnings.iter().any(|w| spans_overlap(w.span, span)) {
                continue;
            }
            let matched = src.get(start..span_end).unwrap_or(needle).to_string();
            let message = format!(
                "Deprecated/prohibited nomenclature `{matched}`: {}; use `{}`.",
                rule.rationale, rule.replacement
            );
            warnings.push(NomenclatureWarning {
                code: rule.code,
                span,
                matched,
                message,
                replacement: rule.replacement,
            });
        }
    }

    warnings.sort_by_key(|w| (w.span.start, w.span.end));
    warnings
}
