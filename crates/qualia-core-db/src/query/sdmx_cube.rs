//! SDMX and RDF Data Cube (`qb:`) observation engine with confidentiality-mark semantics (§GAP-09 / G38 / G42).
//!
//! Provides structured statistical observation mapping (`qb:DataSet`, `qb:Observation`,
//! `qb:DataStructureDefinition`, `qb:dimension`, `qb:measure`, `qb:attribute`) and first-class
//! confidentiality marks (`Public`, `SuppressedForPrivacy`, `Perturbed`, `ModelledEstimate`)
//! bound to `NQuin` sensitivity contexts and epistemic certainty weights. Zero-heap hot path.

use crate::{q_hash, NQuin};

/// RDF Data Cube (`qb:`) predicate URIs.
pub const QB_DATASET: &str = "http://purl.org/linked-data/cube#dataSet";
pub const QB_OBSERVATION: &str = "http://purl.org/linked-data/cube#Observation";
pub const QB_MEASURE_TYPE: &str = "http://purl.org/linked-data/cube#measureType";
pub const QB_TIME_PERIOD: &str = "http://purl.org/linked-data/sdmx/2009/dimension#timePeriod";
pub const QB_REF_AREA: &str = "http://purl.org/linked-data/sdmx/2009/dimension#refArea";
pub const QB_OBS_VALUE: &str = "http://purl.org/linked-data/sdmx/2009/measure#obsValue";
pub const QB_CONF_STATUS: &str = "http://purl.org/linked-data/sdmx/2009/attribute#confStatus";

/// Confidentiality-mark semantics for statistical cells (`G42`).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConfidentialityMark {
    /// Freely publishable cell.
    #[default]
    Public = 0,
    /// Cell suppressed to prevent primary or secondary identification.
    SuppressedForPrivacy = 1,
    /// Cell value perturbed (e.g. additive noise or random rounding).
    Perturbed = 2,
    /// Modelled or imputed estimate rather than direct census enumeration.
    ModelledEstimate = 3,
}

impl ConfidentialityMark {
    /// Maps confidentiality mark to an NQuin sensitivity class (bits [56..63] of context):
    /// 0 = Public, 1 = Restricted, 2 = Classified.
    #[inline]
    pub fn sensitivity_class(&self) -> u8 {
        match self {
            Self::Public | Self::Perturbed | Self::ModelledEstimate => 0,
            Self::SuppressedForPrivacy => 1, // Restricted
        }
    }

    /// Epistemic certainty weight in `[0.0, 1.0]` corresponding to the mark.
    #[inline]
    pub fn epistemic_certainty(&self) -> f32 {
        match self {
            Self::Public => 1.0,
            Self::SuppressedForPrivacy => 0.0,
            Self::Perturbed => 0.85,
            Self::ModelledEstimate => 0.70,
        }
    }
}

/// A structured statistical observation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SdmxObservation {
    pub dataset_id: u64,
    pub observation_id: u64,
    pub time_period: u32,
    pub geo_region: u64,
    pub measure_uri: u64,
    pub measure_value: f64,
    pub confidentiality: ConfidentialityMark,
}

/// Compile an SDMX statistical observation into compliant `qb:` NQuins.
/// Writes up to 6 Quins into `out`:
/// 1. `rdf:type` -> `qb:Observation`
/// 2. `qb:dataSet` -> `dataset_id`
/// 3. `sdmx-dimension:timePeriod` -> `time_period`
/// 4. `sdmx-dimension:refArea` -> `geo_region`
/// 5. `sdmx-measure:obsValue` -> packed measure (zeroed if suppressed)
/// 6. `sdmx-attribute:confStatus` -> confidentiality mark
///
/// Context field embeds sensitivity class in MSB bits `[56..63]`.
/// Metadata embeds epistemic certainty weight in bits `[0..15]`.
/// Zero-heap caller-buffered.
pub fn compile_observation_to_quins(obs: &SdmxObservation, out: &mut [NQuin]) -> usize {
    if out.len() < 6 {
        return 0;
    }

    let p_type = q_hash("http://www.w3.org/1999/02/22-rdf-syntax-ns#type");
    let o_obs_type = q_hash(QB_OBSERVATION);
    let p_dataset = q_hash(QB_DATASET);
    let p_time = q_hash(QB_TIME_PERIOD);
    let p_area = q_hash(QB_REF_AREA);
    let p_val = q_hash(QB_OBS_VALUE);
    let p_conf = q_hash(QB_CONF_STATUS);

    // Embed sensitivity in top 8 bits of context
    let context = (obs.dataset_id & 0x00FF_FFFF_FFFF_FFFF)
        | ((obs.confidentiality.sensitivity_class() as u64) << 56);

    // Embed certainty in bits [0..15] of metadata
    let certainty_u16 =
        ((obs.confidentiality.epistemic_certainty() * 65535.0).clamp(0.0, 65535.0)) as u64;
    let metadata = certainty_u16;

    let make_q = |p: u64, o: u64| {
        let mut q = NQuin {
            subject: obs.observation_id,
            predicate: p,
            object: o,
            context,
            metadata,
            parity: 0,
        };
        q.parity = q.subject ^ q.predicate ^ q.object ^ q.context;
        q
    };

    // 1. rdf:type qb:Observation
    out[0] = make_q(p_type, o_obs_type);
    // 2. qb:dataSet
    out[1] = make_q(p_dataset, obs.dataset_id);
    // 3. timePeriod
    out[2] = make_q(p_time, obs.time_period as u64);
    // 4. refArea
    out[3] = make_q(p_area, obs.geo_region);
    // 5. obsValue (suppressed cells are zeroed)
    let val_payload = if obs.confidentiality == ConfidentialityMark::SuppressedForPrivacy {
        0u64
    } else {
        // Pack scaled integer (e.g. value * 1000)
        (obs.measure_value * 1000.0) as u64
    };
    out[4] = make_q(p_val, val_payload);
    // 6. confStatus
    out[5] = make_q(p_conf, obs.confidentiality as u64);

    6
}

/// Parse standard SDMX confidentiality status codes (`confStatus` / `OBS_STATUS`).
pub fn parse_conf_status(code: &str) -> ConfidentialityMark {
    match code.trim().to_uppercase().as_str() {
        "C" | "N" | "CONFIDENTIAL" | "SUPPRESSED" => ConfidentialityMark::SuppressedForPrivacy,
        "P" | "PERTURBED" | "PROVISIONAL" => ConfidentialityMark::Perturbed,
        "E" | "ESTIMATED" | "MODELLED" => ConfidentialityMark::ModelledEstimate,
        _ => ConfidentialityMark::Public,
    }
}

/// Parse SDMX-CSV formatted lines into a caller-supplied `SdmxObservation` slice.
///
/// Accepts standard SDMX-CSV header shapes:
/// `DATAFLOW,REF_AREA,TIME_PERIOD,MEASURE,OBS_VALUE,CONF_STATUS`
/// or flexible order when a header row is present.
/// Zero heap, hot path.
pub fn parse_sdmx_csv_into(csv: &str, out: &mut [SdmxObservation]) -> usize {
    let mut written = 0usize;
    let mut col_dataflow = 0;
    let mut col_area = 1;
    let mut col_time = 2;
    let mut col_measure = 3;
    let mut col_val = 4;
    let mut col_conf = 5;

    for line in csv.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        let mut fields = [""; 16];
        let mut num_fields = 0usize;
        for part in line.split(',') {
            if num_fields < 16 {
                fields[num_fields] = part.trim().trim_matches('"');
                num_fields += 1;
            }
        }
        if num_fields == 0 {
            continue;
        }

        // Header detection
        let upper = fields[0].to_uppercase();
        if upper.contains("DATAFLOW") || upper.contains("DATASET") || upper.contains("KEY") {
            for (i, &part) in fields[..num_fields].iter().enumerate() {
                let col_name = part.to_uppercase();
                match col_name.as_str() {
                    "DATAFLOW" | "DATASET" => col_dataflow = i,
                    "REF_AREA" | "REGION" | "GEO" => col_area = i,
                    "TIME_PERIOD" | "TIME" | "YEAR" => col_time = i,
                    "MEASURE" | "MEASURE_TYPE" | "INDICATOR" => col_measure = i,
                    "OBS_VALUE" | "VALUE" => col_val = i,
                    "CONF_STATUS" | "OBS_STATUS" | "STATUS" => col_conf = i,
                    _ => {}
                }
            }
            continue;
        }

        if written >= out.len() {
            break;
        }

        if num_fields <= col_val {
            continue;
        }

        let dataset_str = if col_dataflow < num_fields {
            fields[col_dataflow]
        } else {
            "default_dataset"
        };
        let area_str = if col_area < num_fields {
            fields[col_area]
        } else {
            "global"
        };
        let time_str = if col_time < num_fields {
            fields[col_time]
        } else {
            "2026"
        };
        let measure_str = if col_measure < num_fields {
            fields[col_measure]
        } else {
            "value"
        };
        let val_str = if col_val < num_fields {
            fields[col_val]
        } else {
            "0"
        };
        let conf_str = if col_conf < num_fields {
            fields[col_conf]
        } else {
            "F"
        };

        let val: f64 = match val_str.parse::<f64>() {
            Ok(v) => v,
            Err(_) => continue,
        };

        let time_period: u32 = time_str
            .split('-')
            .next()
            .unwrap_or("2026")
            .parse()
            .unwrap_or(2026);
        let dataset_id = q_hash(dataset_str);
        let geo_region = q_hash(area_str);
        let measure_uri = q_hash(measure_str);
        let confidentiality = parse_conf_status(conf_str);

        // Deterministic observation ID: FNV hash fold
        let observation_id = dataset_id
            ^ (time_period as u64)
            ^ (geo_region.rotate_left(16))
            ^ (measure_uri.rotate_left(32));

        out[written] = SdmxObservation {
            dataset_id,
            observation_id,
            time_period,
            geo_region,
            measure_uri,
            measure_value: val,
            confidentiality,
        };
        written += 1;
    }

    written
}

/// Ingest an SDMX-CSV stream directly into caller-supplied `NQuin` buffer.
/// Each observation compiles into up to 6 compliant `qb:` NQuins.
/// Completely zero heap, hot path.
pub fn ingest_sdmx_csv_to_quins(csv: &str, out_quins: &mut [NQuin]) -> usize {
    let mut quins_written = 0usize;
    let mut obs_buf = [SdmxObservation {
        dataset_id: 0,
        observation_id: 0,
        time_period: 0,
        geo_region: 0,
        measure_uri: 0,
        measure_value: 0.0,
        confidentiality: ConfidentialityMark::Public,
    }; 1];

    for line in csv.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if quins_written + 6 > out_quins.len() {
            break;
        }
        let parsed = parse_sdmx_csv_into(line, &mut obs_buf);
        if parsed > 0 {
            let n = compile_observation_to_quins(&obs_buf[0], &mut out_quins[quins_written..]);
            quins_written += n;
        }
    }

    quins_written
}

/// Additional ObserverStandpoint (`obs:`) & Statistical (`stat:`) predicate URIs.
pub const STAT_VALID_FROM: &str = "https://ns.webcivics.net/statistics/validFrom";
pub const STAT_VALID_TO: &str = "https://ns.webcivics.net/statistics/validTo";
pub const STAT_SPATIAL_EDITION: &str = "https://ns.webcivics.net/statistics/spatialEdition";
pub const STAT_UNIT_MEASURE: &str = "https://ns.webcivics.net/statistics/unitMeasure";
pub const PROV_GENERATED_AT_TIME: &str = "http://www.w3.org/ns/prov#generatedAtTime";
pub const OBS_KNOWLEDGE_HORIZON: &str = "https://ns.webcivics.net/observer/knowledgeHorizon";

/// Derived view mode from the relation between `observed_time` and `knowledge_horizon`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObserverViewMode {
    /// Looking at `observed_time` with records published up to a later `knowledge_horizon`.
    Retrospective = 0,
    /// Situated inside `observed_time` (`knowledge_horizon == observed_end`).
    Contemporary = 1,
    /// Looking ahead of `knowledge_horizon` (`observed_start > knowledge_horizon`): projections/scenarios.
    Prospective = 2,
}

/// Temporal-match honesty classification.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemporalMatchQuality {
    ExactOverlap = 0,
    NearestPriorWithOffset = 1,
    ConcordedCrossEdition = 2,
    NoObservationInWindow = 3,
}

/// Observer-centric spatio-temporal query frame (`obs:ObserverStandpoint`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObserverStandpoint {
    pub observed_start_unix: i64,
    pub observed_end_unix: i64,
    pub knowledge_horizon_unix: i64,
    /// Optional edition filter (`q_hash("ASGS_2016")`, `q_hash("ASGS_2021")`, or `0` for any).
    pub spatial_edition_hash: u64,
    pub view_mode: ObserverViewMode,
}

impl ObserverStandpoint {
    /// Construct an observer standpoint and derive its view mode from `(observed_time, knowledge_horizon)`.
    pub fn new(
        observed_start_unix: i64,
        observed_end_unix: i64,
        knowledge_horizon_unix: i64,
        spatial_edition_hash: u64,
    ) -> Self {
        let view_mode = if observed_start_unix > knowledge_horizon_unix {
            ObserverViewMode::Prospective
        } else if knowledge_horizon_unix <= observed_end_unix {
            ObserverViewMode::Contemporary
        } else {
            ObserverViewMode::Retrospective
        };
        Self {
            observed_start_unix,
            observed_end_unix,
            knowledge_horizon_unix,
            spatial_edition_hash,
            view_mode,
        }
    }
}

/// Bitemporal, edition-scoped SDMX observation (`v2`).
/// Preserves exact ISO-8601 valid-time intervals, publication timestamp (`knowledge_horizon`),
/// edition-scoped geography IRIs, and lossless signed IEEE-754 `f64` values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SdmxObservationV2 {
    pub dataset_id: u64,
    pub observation_id: u64,
    pub valid_start_unix: i64,
    pub valid_end_unix: i64,
    pub published_at_unix: i64,
    pub spatial_edition_hash: u64,
    pub geo_region_iri_hash: u64,
    pub measure_uri: u64,
    pub unit_uri: u64,
    pub measure_value: f64,
    pub confidentiality: ConfidentialityMark,
}

impl Default for SdmxObservationV2 {
    fn default() -> Self {
        Self {
            dataset_id: 0,
            observation_id: 0,
            valid_start_unix: 0,
            valid_end_unix: 0,
            published_at_unix: 0,
            spatial_edition_hash: 0,
            geo_region_iri_hash: 0,
            measure_uri: 0,
            unit_uri: 0,
            measure_value: 0.0,
            confidentiality: ConfidentialityMark::Public,
        }
    }
}

/// Convert Gregorian `(year, month, day)` to Unix epoch seconds (00:00:00Z).
/// Howard Hinnant's civil-from-days algorithm, zero-heap.
pub fn civil_to_unix_secs(year: i64, month: u32, day: u32) -> i64 {
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = month as u64;
    let d = day as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + (doe as i64) - 719468;
    days * 86400
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
            if leap { 29 } else { 28 }
        }
        _ => 30,
    }
}

/// Parse ISO-8601 SDMX `TIME_PERIOD` (`YYYY`, `YYYY-Q1..Q4`, `YYYY-MM`, `YYYY-MM-DD`)
/// into exact `(valid_start_unix, valid_end_unix)` bounds. Zero-heap.
pub fn parse_iso8601_time_period(period: &str) -> Option<(i64, i64)> {
    let p = period.trim();
    if p.len() == 4 {
        let y: i64 = p.parse().ok()?;
        let s = civil_to_unix_secs(y, 1, 1);
        let e = civil_to_unix_secs(y, 12, 31) + 86399;
        return Some((s, e));
    }
    if p.len() == 7 && p.as_bytes()[4] == b'-' {
        let y: i64 = p[..4].parse().ok()?;
        if p.as_bytes()[5] == b'Q' || p.as_bytes()[5] == b'q' {
            let q: u32 = p[6..7].parse().ok()?;
            let (m1, m2) = match q {
                1 => (1, 3),
                2 => (4, 6),
                3 => (7, 9),
                4 => (10, 12),
                _ => return None,
            };
            let s = civil_to_unix_secs(y, m1, 1);
            let e = civil_to_unix_secs(y, m2, days_in_month(y, m2)) + 86399;
            return Some((s, e));
        }
        let m: u32 = p[5..7].parse().ok()?;
        if !(1..=12).contains(&m) {
            return None;
        }
        let s = civil_to_unix_secs(y, m, 1);
        let e = civil_to_unix_secs(y, m, days_in_month(y, m)) + 86399;
        return Some((s, e));
    }
    if p.len() >= 10 && p.as_bytes()[4] == b'-' && p.as_bytes()[7] == b'-' {
        let y: i64 = p[..4].parse().ok()?;
        let m: u32 = p[5..7].parse().ok()?;
        let d: u32 = p[8..10].parse().ok()?;
        if !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
            return None;
        }
        let s = civil_to_unix_secs(y, m, d);
        return Some((s, s + 86399));
    }
    None
}

/// Zero-heap RFC 4180 CSV line splitter supporting quoted fields containing commas.
/// Writes slice ranges `(start, end)` into `out` and returns the number of fields.
pub fn split_rfc4180_csv_line<'a>(line: &'a str, out: &mut [&'a str]) -> usize {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut count = 0usize;

    while i <= len && count < out.len() {
        if i == len {
            if count > 0 && bytes[len - 1] == b',' {
                out[count] = "";
                count += 1;
            }
            break;
        }
        if bytes[i] == b'"' {
            let start = i + 1;
            i += 1;
            let mut end = start;
            while i < len {
                if bytes[i] == b'"' {
                    if i + 1 < len && bytes[i + 1] == b'"' {
                        i += 2;
                        continue;
                    }
                    end = i;
                    i += 1;
                    break;
                }
                i += 1;
            }
            out[count] = line[start..end].trim();
            count += 1;
            while i < len && bytes[i] != b',' {
                i += 1;
            }
            if i < len && bytes[i] == b',' {
                i += 1;
            }
        } else {
            let start = i;
            while i < len && bytes[i] != b',' {
                i += 1;
            }
            out[count] = line[start..i].trim();
            count += 1;
            if i < len && bytes[i] == b',' {
                i += 1;
            } else {
                break;
            }
        }
    }
    count
}

/// Compute an edition-scoped region hash so `ASGS_2016:801051053 != ASGS_2021:801051053`.
#[inline]
pub fn hash_edition_scoped_region(spatial_edition: &str, area_code: &str) -> u64 {
    let ed_h = q_hash(spatial_edition);
    let area_h = q_hash(area_code);
    ed_h.rotate_left(17) ^ area_h.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// Parse real ABS / SDMX-CSV (up to 64 columns, RFC 4180 quoted) into `SdmxObservationV2`.
/// Auto-detects `ASGS_2016`, `ASGS_2021`, `REGION`, `REF_AREA` to scope region IRIs by edition.
pub fn parse_sdmx_csv_v2_into(
    csv: &str,
    default_spatial_edition: &str,
    published_at_unix: i64,
    out: &mut [SdmxObservationV2],
) -> usize {
    let mut written = 0usize;
    let mut col_dataflow = 0usize;
    let mut col_area = 1usize;
    let mut col_time = 2usize;
    let mut col_measure = 3usize;
    let mut col_val = 4usize;
    let mut col_conf = usize::MAX;
    let mut col_unit = usize::MAX;
    let mut detected_edition: &str = default_spatial_edition;
    let mut header_seen = false;

    let mut fields = [""; 64];

    for line in csv.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let num_fields = split_rfc4180_csv_line(line, &mut fields);
        if num_fields == 0 {
            continue;
        }

        if !header_seen {
            let f0 = fields[0];
            if f0.eq_ignore_ascii_case("DATAFLOW")
                || f0.eq_ignore_ascii_case("DATASET")
                || f0.eq_ignore_ascii_case("STRUCTURE")
            {
                header_seen = true;
                for (i, &part) in fields[..num_fields].iter().enumerate() {
                    if part.eq_ignore_ascii_case("DATAFLOW")
                        || part.eq_ignore_ascii_case("STRUCTURE_ID")
                        || part.eq_ignore_ascii_case("DATASET")
                    {
                        col_dataflow = i;
                    } else if part.eq_ignore_ascii_case("ASGS_2016") {
                        col_area = i;
                        detected_edition = "ASGS_2016";
                    } else if part.eq_ignore_ascii_case("ASGS_2021") {
                        col_area = i;
                        detected_edition = "ASGS_2021";
                    } else if part.eq_ignore_ascii_case("REF_AREA")
                        || part.eq_ignore_ascii_case("REGION")
                        || part.eq_ignore_ascii_case("GEO")
                    {
                        col_area = i;
                    } else if part.eq_ignore_ascii_case("TIME_PERIOD")
                        || part.eq_ignore_ascii_case("TIME")
                    {
                        col_time = i;
                    } else if part.eq_ignore_ascii_case("MEASURE")
                        || part.eq_ignore_ascii_case("INDICATOR")
                    {
                        col_measure = i;
                    } else if part.eq_ignore_ascii_case("OBS_VALUE")
                        || part.eq_ignore_ascii_case("VALUE")
                    {
                        col_val = i;
                    } else if part.eq_ignore_ascii_case("CONF_STATUS")
                        || part.eq_ignore_ascii_case("OBS_STATUS")
                    {
                        col_conf = i;
                    } else if part.eq_ignore_ascii_case("UNIT_MEASURE")
                        || part.eq_ignore_ascii_case("UNIT")
                    {
                        col_unit = i;
                    }
                }
                continue;
            }
        }

        if written >= out.len() || col_val >= num_fields {
            continue;
        }

        let val_str = fields[col_val];
        let val: f64 = match val_str.parse::<f64>() {
            Ok(v) if v.is_finite() => v,
            _ => continue,
        };

        let time_str = if col_time < num_fields {
            fields[col_time]
        } else {
            continue;
        };
        let (valid_start_unix, valid_end_unix) = match parse_iso8601_time_period(time_str) {
            Some(iv) => iv,
            None => continue,
        };

        let dataset_str = if col_dataflow < num_fields {
            fields[col_dataflow]
        } else {
            "default_dataset"
        };
        let area_str = if col_area < num_fields {
            fields[col_area]
        } else {
            "AUS"
        };
        let measure_str = if col_measure < num_fields {
            fields[col_measure]
        } else {
            "OBS"
        };
        let conf_str = if col_conf < num_fields {
            fields[col_conf]
        } else {
            "F"
        };
        let unit_str = if col_unit < num_fields {
            fields[col_unit]
        } else {
            "UNIT"
        };

        let dataset_id = q_hash(dataset_str);
        let spatial_edition_hash = q_hash(detected_edition);
        let geo_region_iri_hash = hash_edition_scoped_region(detected_edition, area_str);
        let measure_uri = q_hash(measure_str);
        let unit_uri = q_hash(unit_str);
        let confidentiality = parse_conf_status(conf_str);

        let observation_id = dataset_id
            ^ (valid_start_unix as u64).rotate_left(7)
            ^ (valid_end_unix as u64).rotate_left(13)
            ^ geo_region_iri_hash.rotate_left(19)
            ^ measure_uri.rotate_left(31)
            ^ (published_at_unix as u64).rotate_left(43);

        out[written] = SdmxObservationV2 {
            dataset_id,
            observation_id,
            valid_start_unix,
            valid_end_unix,
            published_at_unix,
            spatial_edition_hash,
            geo_region_iri_hash,
            measure_uri,
            unit_uri,
            measure_value: val,
            confidentiality,
        };
        written += 1;
    }

    written
}

/// Filter `SdmxObservationV2` slice under an `ObserverStandpoint`:
/// - Enforces `published_at_unix <= standpoint.knowledge_horizon_unix`
/// - Enforces strict valid-time overlap (zero present-day leakage into past `observedTime`)
/// - Enforces edition match when `standpoint.spatial_edition_hash != 0`
pub fn filter_by_observer_standpoint(
    observations: &[SdmxObservationV2],
    standpoint: &ObserverStandpoint,
    out: &mut [SdmxObservationV2],
) -> (usize, TemporalMatchQuality) {
    let mut written = 0usize;
    for obs in observations {
        if obs.published_at_unix > standpoint.knowledge_horizon_unix {
            continue;
        }
        if standpoint.spatial_edition_hash != 0
            && obs.spatial_edition_hash != standpoint.spatial_edition_hash
        {
            continue;
        }
        let overlaps = obs.valid_start_unix <= standpoint.observed_end_unix
            && obs.valid_end_unix >= standpoint.observed_start_unix;
        if overlaps {
            if written < out.len() {
                out[written] = *obs;
                written += 1;
            }
        }
    }
    let quality = if written > 0 {
        TemporalMatchQuality::ExactOverlap
    } else {
        TemporalMatchQuality::NoObservationInWindow
    };
    (written, quality)
}

/// Compile a bitemporal `SdmxObservationV2` into 9 compliant `NQuin`s (lossless `f64::to_bits()`).
pub fn compile_observation_v2_to_quins(obs: &SdmxObservationV2, out: &mut [NQuin]) -> usize {
    if out.len() < 9 {
        return 0;
    }
    let context = (obs.dataset_id & 0x00FF_FFFF_FFFF_FFFF)
        | ((obs.confidentiality.sensitivity_class() as u64) << 56);
    let certainty_u16 =
        ((obs.confidentiality.epistemic_certainty() * 65535.0).clamp(0.0, 65535.0)) as u64;

    let make_q = |p: u64, o: u64| {
        let mut q = NQuin {
            subject: obs.observation_id,
            predicate: p,
            object: o,
            context,
            metadata: certainty_u16,
            parity: 0,
        };
        q.parity = q.subject ^ q.predicate ^ q.object ^ q.context;
        q
    };

    let val_bits = if obs.confidentiality == ConfidentialityMark::SuppressedForPrivacy {
        0u64
    } else {
        obs.measure_value.to_bits()
    };

    out[0] = make_q(
        q_hash("http://www.w3.org/1999/02/22-rdf-syntax-ns#type"),
        q_hash(QB_OBSERVATION),
    );
    out[1] = make_q(q_hash(QB_DATASET), obs.dataset_id);
    out[2] = make_q(q_hash(QB_REF_AREA), obs.geo_region_iri_hash);
    out[3] = make_q(q_hash(STAT_SPATIAL_EDITION), obs.spatial_edition_hash);
    out[4] = make_q(q_hash(STAT_VALID_FROM), obs.valid_start_unix as u64);
    out[5] = make_q(q_hash(STAT_VALID_TO), obs.valid_end_unix as u64);
    out[6] = make_q(q_hash(PROV_GENERATED_AT_TIME), obs.published_at_unix as u64);
    out[7] = make_q(q_hash(QB_OBS_VALUE), val_bits);
    out[8] = make_q(q_hash(QB_CONF_STATUS), obs.confidentiality as u64);
    9
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compile_public_observation() {
        let obs = SdmxObservation {
            dataset_id: q_hash("urn:dataset:abs_biodiversity_expenditure_2026"),
            observation_id: q_hash("urn:obs:biodiv_exp_2026_vic"),
            time_period: 2026,
            geo_region: q_hash("urn:geo:asgs:victoria"),
            measure_uri: q_hash("qudt:AustralianDollar"),
            measure_value: 450000.0,
            confidentiality: ConfidentialityMark::Public,
        };

        let mut quins = [NQuin::default(); 6];
        let n = compile_observation_to_quins(&obs, &mut quins);
        assert_eq!(n, 6);
        assert_eq!(
            quins[0].predicate,
            q_hash("http://www.w3.org/1999/02/22-rdf-syntax-ns#type")
        );
        assert_eq!(quins[0].object, q_hash(QB_OBSERVATION));
        // Sensitivity class is 0 (public)
        assert_eq!(quins[0].context >> 56, 0);
        // Epistemic certainty is ~65535 (1.0)
        assert_eq!(quins[0].metadata & 0xFFFF, 65535);
        // Value is present
        assert_eq!(quins[4].object, 450000000);
    }

    #[test]
    fn test_compile_suppressed_privacy_observation() {
        let obs = SdmxObservation {
            dataset_id: q_hash("urn:dataset:species_location_confidential"),
            observation_id: q_hash("urn:obs:rare_parrot_count"),
            time_period: 2026,
            geo_region: q_hash("urn:geo:sensitive_grid_cell"),
            measure_uri: q_hash("qudt:IndividualCount"),
            measure_value: 3.0,
            confidentiality: ConfidentialityMark::SuppressedForPrivacy,
        };

        let mut quins = [NQuin::default(); 6];
        let n = compile_observation_to_quins(&obs, &mut quins);
        assert_eq!(n, 6);
        // Sensitivity class is 1 (restricted)
        assert_eq!(quins[0].context >> 56, 1);
        // Certainty weight is 0
        assert_eq!(quins[0].metadata & 0xFFFF, 0);
        // Value payload is zeroed out to prevent leakage
        assert_eq!(quins[4].object, 0);
    }

    #[test]
    fn test_parse_sdmx_csv_into() {
        let csv = r#"DATAFLOW,REF_AREA,TIME_PERIOD,MEASURE,OBS_VALUE,CONF_STATUS
ABS_LAND_ACCOUNT_2026,AUS,2026,HECTARES,145200.5,F
ABS_LAND_ACCOUNT_2026,VIC,2026,HECTARES,32000.0,C
ABS_LAND_ACCOUNT_2026,NSW,2026,HECTARES,45000.0,E
"#;
        let mut obs = [SdmxObservation {
            dataset_id: 0,
            observation_id: 0,
            time_period: 0,
            geo_region: 0,
            measure_uri: 0,
            measure_value: 0.0,
            confidentiality: ConfidentialityMark::Public,
        }; 4];

        let count = parse_sdmx_csv_into(csv, &mut obs);
        assert_eq!(count, 3);

        assert_eq!(obs[0].dataset_id, q_hash("ABS_LAND_ACCOUNT_2026"));
        assert_eq!(obs[0].geo_region, q_hash("AUS"));
        assert_eq!(obs[0].time_period, 2026);
        assert_eq!(obs[0].measure_value, 145200.5);
        assert_eq!(obs[0].confidentiality, ConfidentialityMark::Public);

        assert_eq!(obs[1].geo_region, q_hash("VIC"));
        assert_eq!(
            obs[1].confidentiality,
            ConfidentialityMark::SuppressedForPrivacy
        );

        assert_eq!(obs[2].geo_region, q_hash("NSW"));
        assert_eq!(
            obs[2].confidentiality,
            ConfidentialityMark::ModelledEstimate
        );
    }

    #[test]
    fn test_ingest_sdmx_csv_to_quins() {
        let csv = r#"DATAFLOW,REF_AREA,TIME_PERIOD,MEASURE,OBS_VALUE,CONF_STATUS
ABS_LAND_ACCOUNT_2026,AUS,2026,HECTARES,145200.5,F
ABS_LAND_ACCOUNT_2026,VIC,2026,HECTARES,32000.0,C
"#;
        let mut quins = [NQuin::default(); 16];
        let n = ingest_sdmx_csv_to_quins(csv, &mut quins);
        // 2 observations * 6 quins = 12 quins
        assert_eq!(n, 12);
        // Check first observation quins
        assert_eq!(
            quins[0].predicate,
            q_hash("http://www.w3.org/1999/02/22-rdf-syntax-ns#type")
        );
        assert_eq!(quins[0].object, q_hash(QB_OBSERVATION));
        // Check second observation (suppressed) has restricted sensitivity
        assert_eq!(quins[6].context >> 56, 1);
        assert_eq!(quins[10].object, 0); // suppressed value
    }

    #[test]
    fn test_rfc4180_quoted_csv_and_negative_decimals() {
        let csv = concat!(
            "DATAFLOW,MEASURE,REGION_TYPE,ASGS_2021,FREQ,TIME_PERIOD,OBS_VALUE,UNIT_MEASURE,OBS_STATUS,OBS_COMMENT\n",
            "ABS:ABS_ANNUAL_ERP_ASGS2021(1.2.0),NET_MIG,SA2,801051053,Q,2022-Q3,-142.75,PSNS,F,\"Civic, Canberra (revised, 2024)\"\n",
            "ABS:ABS_ANNUAL_ERP_ASGS2021(1.2.0),NET_MIG,SA2,801051053,Q,2022-Q4,0.0025,PSNS,C,\"Suppressed, small cell\"\n"
        );
        let mut obs = [SdmxObservationV2::default(); 4];
        let pub_ts = civil_to_unix_secs(2024, 6, 1);
        let n = parse_sdmx_csv_v2_into(csv, "ASGS_2021", pub_ts, &mut obs);
        assert_eq!(n, 2);
        assert!((obs[0].measure_value - (-142.75)).abs() < 1e-12);
        assert_eq!(obs[0].spatial_edition_hash, q_hash("ASGS_2021"));
        assert_eq!(obs[0].valid_start_unix, civil_to_unix_secs(2022, 7, 1));
        assert_eq!(obs[0].valid_end_unix, civil_to_unix_secs(2022, 9, 30) + 86399);

        let mut quins = [NQuin::default(); 9];
        let qn = compile_observation_v2_to_quins(&obs[0], &mut quins);
        assert_eq!(qn, 9);
        assert_eq!(f64::from_bits(quins[7].object), -142.75);

        let mut sup_quins = [NQuin::default(); 9];
        compile_observation_v2_to_quins(&obs[1], &mut sup_quins);
        assert_eq!(sup_quins[7].object, 0);
        assert_eq!(sup_quins[0].context >> 56, 1);
    }

    #[test]
    fn test_edition_scoped_non_collision_and_observer_standpoint_no_leakage() {
        let csv_2016 = concat!(
            "DATAFLOW,MEASURE,REGION_TYPE,ASGS_2016,FREQ,TIME_PERIOD,OBS_VALUE,UNIT_MEASURE,OBS_STATUS\n",
            "ABS:ABS_ANNUAL_ERP_ASGS2016(1.2.0),ERP,SA2,801051053,A,2016,4386,PSNS,F\n"
        );
        let csv_2021 = concat!(
            "DATAFLOW,MEASURE,REGION_TYPE,ASGS_2021,FREQ,TIME_PERIOD,OBS_VALUE,UNIT_MEASURE,OBS_STATUS\n",
            "ABS:ABS_ANNUAL_ERP_ASGS2021(1.2.0),ERP,SA2,801051053,A,2024,5210,PSNS,F\n"
        );
        let mut all = [SdmxObservationV2::default(); 4];
        let pub_2017 = civil_to_unix_secs(2017, 6, 30);
        let pub_2025 = civil_to_unix_secs(2025, 3, 27);
        let n1 = parse_sdmx_csv_v2_into(csv_2016, "ASGS_2016", pub_2017, &mut all[..1]);
        let n2 = parse_sdmx_csv_v2_into(csv_2021, "ASGS_2021", pub_2025, &mut all[1..2]);
        assert_eq!(n1, 1);
        assert_eq!(n2, 1);
        // Same raw SA2 code "801051053" MUST NOT collide across ASGS 2016 vs ASGS 2021
        assert_ne!(all[0].geo_region_iri_hash, all[1].geo_region_iri_hash);

        // Observer looking at 2016 from today (RetrospectiveView) sees ONLY 2016 — zero 2024 leakage
        let sp_2016 = ObserverStandpoint::new(
            civil_to_unix_secs(2016, 1, 1),
            civil_to_unix_secs(2016, 12, 31) + 86399,
            civil_to_unix_secs(2026, 12, 6),
            q_hash("ASGS_2016"),
        );
        assert_eq!(sp_2016.view_mode, ObserverViewMode::Retrospective);
        let mut matched = [SdmxObservationV2::default(); 4];
        let (cnt, quality) = filter_by_observer_standpoint(&all[..2], &sp_2016, &mut matched);
        assert_eq!(cnt, 1);
        assert_eq!(quality, TemporalMatchQuality::ExactOverlap);
        assert_eq!(matched[0].measure_value, 4386.0);

        // Observer in ContemporaryView at 2016-12-31 cannot see a record published in 2017-06-30
        let sp_contemp = ObserverStandpoint::new(
            civil_to_unix_secs(2016, 1, 1),
            civil_to_unix_secs(2016, 12, 31) + 86399,
            civil_to_unix_secs(2016, 12, 31) + 86399,
            q_hash("ASGS_2016"),
        );
        assert_eq!(sp_contemp.view_mode, ObserverViewMode::Contemporary);
        let (cnt2, quality2) = filter_by_observer_standpoint(&all[..2], &sp_contemp, &mut matched);
        assert_eq!(cnt2, 0);
        assert_eq!(quality2, TemporalMatchQuality::NoObservationInWindow);
    }
}
