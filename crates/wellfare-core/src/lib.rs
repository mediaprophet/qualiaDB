pub mod anatomy;
pub mod assessment;
pub mod asset_aspects;
pub mod authority_attestation;
pub mod clinical;
pub mod companion_pairing;
pub mod companion_sync;
pub mod conditions;
pub mod credentials;
pub mod fiscal_assistant;
pub mod guardianship;
pub mod life_records;
pub mod live_share;
pub mod medication;
pub mod mental_wellbeing;
pub mod models;
pub mod n3_rules;
pub mod parser;
pub mod personal_records;
pub mod qualia_bindings;
pub mod rdf;
pub mod shapes;
pub mod sleep_analytics;
pub mod store;
#[cfg(target_arch = "wasm32")]
pub mod wasm;
pub mod webizen;
pub mod welfare_support;

/// Single source of truth for record envelopes, double-entry finance, and cooperative projects.
pub use qualia_cooperative_core::{finance, projects, record};

/// Re-export the T71 bridge types so consumers can use them without
/// qualifying through `record::`.
pub use record::{DurationBridge, InstantBridge};

/// Legacy coarse Unix timestamp (T71). To be replaced with
/// `vibe::value::Instant` in a future migration. Until then,
/// this is the bridge type. Do not add new uses — use Instant
/// where possible.
pub type AssertedTime = u32;

#[cfg(test)]
mod tests {
    use super::*;

    use chrono::Timelike;
    use parser::*;
    use rdf::*;

    #[test]
    fn asserted_time_type_alias_exists() {
        // T71: AssertedTime is a type alias for u32, bridging to Instant.
        let t: AssertedTime = 1700000000;
        assert_eq!(t, 1700000000u32);
        // Verify it's the same size as u32.
        assert_eq!(
            std::mem::size_of::<AssertedTime>(),
            std::mem::size_of::<u32>()
        );
    }

    #[test]
    fn test_parse_time_offset_minutes() {
        assert_eq!(parse_time_offset_minutes("60"), 60);
        assert_eq!(parse_time_offset_minutes("UTC+1000"), 600);
        assert_eq!(parse_time_offset_minutes("UTC-0500"), -300);
        assert_eq!(parse_time_offset_minutes(""), 0);
    }

    #[test]
    fn test_parse_samsung_datetime() {
        let dt = parse_samsung_datetime("1777632000000", 60).unwrap();
        assert_eq!(dt.timezone().local_minus_utc(), 3600);

        let dt2 = parse_samsung_datetime("2026-05-25 12:00:00", 60).unwrap();
        assert_eq!(dt2.timezone().local_minus_utc(), 3600);
        assert_eq!(dt2.hour(), 12);
    }

    #[test]
    fn test_parse_weight_csv() {
        let csv_data = "uuid,start_time,end_time,time_offset,weight,body_fat,muscle_mass,body_water,skeletal_muscle,bmi\n\
                        a1000001-0000-4000-8000-000000000001,1777632000000,1777632060000,60,72.0,18.5,32.1,55.2,30.5,23.1\n";
        let records = parse_weight_csv(csv_data).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].weight, 72.0);
        assert_eq!(records[0].bmi, 23.1);

        let rdf = weight_to_turtle(&records);
        assert!(rdf.contains("fhir:Observation.valueQuantity 72"));
        assert!(rdf.contains("health:bodyFatPercentage 18.5"));
    }

    #[test]
    fn test_parse_sleep_csv() {
        let csv_data = "uuid,start_time,end_time,time_offset,sleep_duration,efficiency,deep_sleep,rem_sleep,light_sleep,wake_up_count\n\
                        b2000001-0000-4000-8000-000000000001,1777681200000,1777707600000,60,440,78,90,110,240,0\n";
        let records = parse_sleep_csv(csv_data).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].sleep_duration, 440.0);
        assert_eq!(records[0].efficiency, 78.0);

        let rdf = sleep_to_turtle(&records);
        assert!(rdf.contains("health:sleepEfficiency 78"));
    }

    #[test]
    fn test_parse_heart_rate_csv() {
        let csv_data = "uuid,start_time,time_offset,heart_rate,min,max,heart_rate_zone,binning_data\n\
                        c3000001-0000-4000-8000-000000000001,1777668000000,60,68,58,120,rest,hr_bin_0.json\n";
        let records = parse_heart_rate_csv(csv_data).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].heart_rate, 68);

        let rdf = heart_rate_to_turtle(&records);
        assert!(rdf.contains("fhir:Observation.valueQuantity 68"));
    }

    #[test]
    fn test_parse_steps_csv() {
        let csv_data = "uuid,start_time,end_time,time_offset,count,calorie,distance\n\
                        e5000001-0000-4000-8000-000000000001,1777632000000,1777718340000,60,6500,210,4800\n";
        let records = parse_steps_csv(csv_data).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].count, 6500);

        let rdf = steps_to_turtle(&records);
        assert!(rdf.contains("fhir:Observation.valueQuantity 6500"));
        assert!(rdf.contains("health:caloriesBurned 210"));
    }
}
