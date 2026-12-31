// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Adapter for Trajectory & Ephemeris REST APIs (NASA JPL Horizons, NeoWs, MPC, SDSS).

use crate::domains::geospatial::adapters::{AdapterHttpRequest, DataAdapter};
use crate::net::disclosure::NetworkDisclosureRegistry;

/// Canonical NASA JPL Horizons REST API endpoint.
pub const JPL_HORIZONS_API_URL: &str = "https://ssd.jpl.nasa.gov/api/horizons.api";

/// Canonicalizes legacy or malformed JPL Horizons URLs to [`JPL_HORIZONS_API_URL`] while
/// preserving unrelated astrometry endpoints (NeoWs, MPC, SDSS, CKAN).
pub fn normalize_horizons_endpoint(endpoint: &str) -> String {
    let trimmed = endpoint.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("ssd.jpl.nasa.gov") && lower.contains("horizons") {
        JPL_HORIZONS_API_URL.to_string()
    } else {
        trimmed.to_string()
    }
}

fn is_horizons_endpoint(endpoint: &str) -> bool {
    let lower = endpoint.to_ascii_lowercase();
    lower.contains("ssd.jpl.nasa.gov") && lower.contains("horizons")
}

fn format_horizons_utc(unix_s: u64) -> String {
    chrono::DateTime::from_timestamp(unix_s as i64, 0)
        .map(|dt| dt.format("%Y-%m-%dT%H:%M:%S").to_string())
        .unwrap_or_else(|| format!("JD{:.6}", 2_440_587.5 + unix_s as f64 / 86_400.0))
}

/// Adapter for Trajectory & Ephemeris REST APIs (e.g., NASA JPL Horizons, NeoWs, MPC).
pub struct AstrometryAdapter {
    pub id: &'static str,
    pub endpoint: String,
    command: String,
    center: String,
    ephem_type: String,
    step_size: String,
    out_units: String,
    vec_table: String,
}

impl AstrometryAdapter {
    /// Creates a default `AstrometryAdapter`, normalizing any JPL Horizons URL to the canonical
    /// `https://ssd.jpl.nasa.gov/api/horizons.api` endpoint.
    pub fn new(id: &'static str, endpoint: &str) -> Self {
        Self {
            id,
            endpoint: normalize_horizons_endpoint(endpoint),
            command: "399".to_string(),
            center: "500@10".to_string(),
            ephem_type: "VECTORS".to_string(),
            step_size: "1d".to_string(),
            out_units: "KM-S".to_string(),
            vec_table: "2".to_string(),
        }
    }

    /// Creates a canonical NASA JPL Horizons vector-ephemeris adapter for Earth (`399` @ Sun `500@10`).
    pub fn jpl_horizons() -> Self {
        Self::new("astrometry_jpl_horizons", JPL_HORIZONS_API_URL)
    }

    pub fn with_command(mut self, command: &str) -> Self {
        self.command = command.trim().to_string();
        self
    }

    pub fn with_center(mut self, center: &str) -> Self {
        self.center = center.trim().to_string();
        self
    }

    pub fn with_ephem_type(mut self, ephem_type: &str) -> Self {
        self.ephem_type = ephem_type.trim().to_string();
        self
    }

    pub fn with_step_size(mut self, step_size: &str) -> Self {
        self.step_size = step_size.trim().to_string();
        self
    }

    pub fn with_out_units(mut self, out_units: &str) -> Self {
        self.out_units = out_units.trim().to_string();
        self
    }

    pub fn with_vec_table(mut self, vec_table: &str) -> Self {
        self.vec_table = vec_table.trim().to_string();
        self
    }
}

impl DataAdapter for AstrometryAdapter {
    fn adapter_id(&self) -> &'static str {
        self.id
    }

    fn build_fetch_request(
        &self,
        _bbox: (f64, f64, f64, f64),
        time_range: (u64, u64),
        registry: &NetworkDisclosureRegistry,
    ) -> Result<AdapterHttpRequest, String> {
        if !registry.check_egress_consent(self.adapter_id(), &self.endpoint) {
            return Err(format!(
                "Consent denied or unregistered for astrometry endpoint {}",
                self.endpoint
            ));
        }

        let url = if is_horizons_endpoint(&self.endpoint) {
            let start = format_horizons_utc(time_range.0);
            let stop = format_horizons_utc(time_range.1.max(time_range.0.saturating_add(60)));
            format!(
                "{}?format=json&COMMAND='{}'&OBJ_DATA='NO'&MAKE_EPHEM='YES'&EPHEM_TYPE='{}'&CENTER='{}'&REF_PLANE='FRAME'&REF_SYSTEM='ICRF'&OUT_UNITS='{}'&VEC_TABLE='{}'&START_TIME='{}'&STOP_TIME='{}'&STEP_SIZE='{}'",
                JPL_HORIZONS_API_URL,
                self.command,
                self.ephem_type,
                self.center,
                self.out_units,
                self.vec_table,
                start,
                stop,
                self.step_size
            )
        } else {
            format!(
                "{}?format=json&START_TIME={}&STOP_TIME={}",
                self.endpoint, time_range.0, time_range.1
            )
        };

        Ok(AdapterHttpRequest::get(url, "Astrometry"))
    }

    fn primary_endpoint(&self) -> &str {
        &self.endpoint
    }

    fn estimate_tile_count(&self, _bbox: (f64, f64, f64, f64)) -> u32 {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_astrometry_adapter_consent_denied() {
        let registry = NetworkDisclosureRegistry::new();
        let adapter = AstrometryAdapter::new("astrometry_adapter", JPL_HORIZONS_API_URL);

        let res = adapter.fetch_region((0.0, 0.0, 1.0, 1.0), (0, 0), &registry);
        assert!(res.is_err());
    }

    #[test]
    fn test_astrometry_adapter_horizons_url_canonical_and_params() {
        let mut registry = NetworkDisclosureRegistry::new();
        registry.register_egress(
            "astrometry_jpl_horizons",
            JPL_HORIZONS_API_URL,
            "Fetch JPL Horizons ICRF vector ephemeris",
            "User opens solar system view",
        );
        let adapter = AstrometryAdapter::jpl_horizons()
            .with_command("499")
            .with_step_size("1h");

        // J2000.0 = 2000-01-01T12:00:00Z (946728000) -> +1 day
        let req = adapter
            .build_fetch_request((0.0, 0.0, 0.0, 0.0), (946_728_000, 946_814_400), &registry)
            .expect("consented horizons request");

        assert_eq!(adapter.primary_endpoint(), JPL_HORIZONS_API_URL);
        assert!(req
            .url
            .starts_with("https://ssd.jpl.nasa.gov/api/horizons.api?"));
        for required in [
            "format=json",
            "COMMAND='499'",
            "MAKE_EPHEM='YES'",
            "EPHEM_TYPE='VECTORS'",
            "CENTER='500@10'",
            "REF_SYSTEM='ICRF'",
            "OUT_UNITS='KM-S'",
            "START_TIME='2000-01-01T12:00:00'",
            "STOP_TIME='2000-01-02T12:00:00'",
            "STEP_SIZE='1h'",
        ] {
            assert!(
                req.url.contains(required),
                "missing {required} in {}",
                req.url
            );
        }
    }

    #[test]
    fn test_normalize_horizons_endpoint_repairs_broken_urls() {
        for broken in [
            "http://ssd.jpl.nasa.gov/api/horizons.api",
            "https://ssd.jpl.nasa.gov/horizons_batch.cgi",
            "https://ssd.jpl.nasa.gov/horizons.api?format=json",
        ] {
            let adapter = AstrometryAdapter::new("astrometry_jpl_horizons", broken);
            assert_eq!(adapter.primary_endpoint(), JPL_HORIZONS_API_URL);
        }
        let neows = AstrometryAdapter::new("astrometry_neows", "https://api.nasa.gov/neo/rest/v1/");
        assert_eq!(neows.primary_endpoint(), "https://api.nasa.gov/neo/rest/v1/");
    }
}
