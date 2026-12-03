//! Geospatial data adapters for integrating external layers into the canvas.

pub mod astrometry_adapter;
pub mod ckan_adapter;
pub mod dem_adapter;
pub mod gbif_adapter;
pub mod ivoa_tap_adapter;
pub mod ogc_3d_tiles;
pub mod opendap_adapter;
pub mod osm_adapter;
pub mod sparql_adapter;
pub mod stac_adapter;
pub mod wms_adapter;

pub mod canvas_defaults;

use std::collections::HashMap;

use crate::net::disclosure::NetworkDisclosureRegistry;

pub use astrometry_adapter::AstrometryAdapter;
pub use ckan_adapter::CkanAdapter;
pub use dem_adapter::{DemAdapter, DemHeightfield, DemTerrainAsset};
pub use gbif_adapter::GbifAdapter;
pub use ivoa_tap_adapter::IvoaTapAdapter;
pub use ogc_3d_tiles::Ogc3dTilesAdapter;
pub use opendap_adapter::OpendapAdapter;
pub use osm_adapter::OsmAdapter;
pub use sparql_adapter::SparqlAdapter;
pub use stac_adapter::StacAdapter;
pub use wms_adapter::WmsAdapter;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterHttpMethod {
    Get,
    Post,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterHttpRequest {
    pub method: AdapterHttpMethod,
    pub url: String,
    pub body: Option<String>,
    pub content_type: Option<&'static str>,
    pub service_label: &'static str,
}

impl AdapterHttpRequest {
    /// Build a GET request to `url` on behalf of `service_label`
    /// (used in error messages).
    pub fn get(url: String, service_label: &'static str) -> Self {
        Self {
            method: AdapterHttpMethod::Get,
            url,
            body: None,
            content_type: None,
            service_label,
        }
    }

    /// Build a POST with `body` sent as
    /// `application/x-www-form-urlencoded`.
    pub fn post_form(url: String, body: String, service_label: &'static str) -> Self {
        Self {
            method: AdapterHttpMethod::Post,
            url,
            body: Some(body),
            content_type: Some("application/x-www-form-urlencoded"),
            service_label,
        }
    }
}

/// Format a timestamp range (seconds or milliseconds) into a standard ISO 8601 / RFC 3339 interval.
pub fn format_iso8601_range(time_range: (u64, u64)) -> String {
    let fmt_single = |ts: u64| -> String {
        let ms = if ts < 10_000_000_000 { ts * 1000 } else { ts };
        chrono::DateTime::from_timestamp_millis(ms as i64)
            .map(|dt| dt.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
            .unwrap_or_else(|| format!("{ts}"))
    };
    format!("{}/{}", fmt_single(time_range.0), fmt_single(time_range.1))
}

/// Synchronous reqwest fetch returning the body as text (native only);
/// errors name the `service_label` on non-2xx.
#[cfg(not(target_arch = "wasm32"))]
fn execute_http_request_text(request: &AdapterHttpRequest) -> Result<String, String> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let client = reqwest::blocking::Client::new();
    let mut builder = match request.method {
        AdapterHttpMethod::Get => client.get(&request.url),
        AdapterHttpMethod::Post => client.post(&request.url),
    };
    if let Some(content_type) = request.content_type {
        builder = builder.header("Content-Type", content_type);
    }
    if let Some(body) = &request.body {
        builder = builder.body(body.clone());
    }

    let resp = builder.send().map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!(
            "{} API returned error: {}",
            request.service_label,
            resp.status()
        ));
    }
    resp.text().map_err(|e| e.to_string())
}

/// Synchronous reqwest fetch returning the body as bytes (native only)
/// — the DEM/binary path.
#[cfg(not(target_arch = "wasm32"))]
fn execute_http_request_bytes(request: &AdapterHttpRequest) -> Result<Vec<u8>, String> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let client = reqwest::blocking::Client::new();
    let mut builder = match request.method {
        AdapterHttpMethod::Get => client.get(&request.url),
        AdapterHttpMethod::Post => client.post(&request.url),
    };
    if let Some(content_type) = request.content_type {
        builder = builder.header("Content-Type", content_type);
    }
    if let Some(body) = &request.body {
        builder = builder.body(body.clone());
    }
    let response = builder.send().map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!(
            "{} API returned error: {}",
            request.service_label,
            response.status()
        ));
    }
    response
        .bytes()
        .map(|bytes| bytes.to_vec())
        .map_err(|error| error.to_string())
}

/// Status-only variant — discards the body, keeps the success/error
/// check (native only).
#[cfg(not(target_arch = "wasm32"))]
fn execute_http_request_status(request: &AdapterHttpRequest) -> Result<(), String> {
    execute_http_request_text(request).map(|_| ())
}

/// Async reqwest fetch returning text (wasm32 only — the sync blocking
/// client is unavailable there).
#[cfg(target_arch = "wasm32")]
async fn execute_http_request_text_async(request: &AdapterHttpRequest) -> Result<String, String> {
    let client = reqwest::Client::new();
    let mut builder = match request.method {
        AdapterHttpMethod::Get => client.get(&request.url),
        AdapterHttpMethod::Post => client.post(&request.url),
    };
    if let Some(content_type) = request.content_type {
        builder = builder.header("Content-Type", content_type);
    }
    if let Some(body) = &request.body {
        builder = builder.body(body.clone());
    }

    let resp = builder.send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!(
            "{} API returned error: {status}",
            request.service_label
        ));
    }
    resp.text().await.map_err(|e| e.to_string())
}

/// Async reqwest fetch returning bytes (wasm32 only).
#[cfg(target_arch = "wasm32")]
async fn execute_http_request_bytes_async(request: &AdapterHttpRequest) -> Result<Vec<u8>, String> {
    let client = reqwest::Client::new();
    let mut builder = match request.method {
        AdapterHttpMethod::Get => client.get(&request.url),
        AdapterHttpMethod::Post => client.post(&request.url),
    };
    if let Some(content_type) = request.content_type {
        builder = builder.header("Content-Type", content_type);
    }
    if let Some(body) = &request.body {
        builder = builder.body(body.clone());
    }
    let response = builder.send().await.map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!(
            "{} API returned error: {}",
            request.service_label,
            response.status()
        ));
    }
    response
        .bytes()
        .await
        .map(|bytes| bytes.to_vec())
        .map_err(|error| error.to_string())
}

/// wasm32 fail-closed variant: no blocking client exists, so callers
/// are directed to the async fetch path.
#[cfg(target_arch = "wasm32")]
fn execute_http_request_status(_request: &AdapterHttpRequest) -> Result<(), String> {
    Err(
        "Synchronous geospatial HTTP is unavailable on wasm32; call fetch_region_async instead"
            .to_string(),
    )
}

/// wasm32 fail-closed variant: no blocking client exists, so callers
/// are directed to the async fetch path.
#[cfg(target_arch = "wasm32")]
fn execute_http_request_text(_request: &AdapterHttpRequest) -> Result<String, String> {
    Err(
        "Synchronous geospatial HTTP is unavailable on wasm32; call fetch_region_async instead"
            .to_string(),
    )
}

/// wasm32 fetch path: consent-check via `registry`, issue the
/// adapter's request, then hand the body to `handle_fetch_body`.
/// Adapters needing binary/multi-request data are rejected up front.
#[cfg(target_arch = "wasm32")]
pub async fn fetch_region_async(
    adapter: &dyn DataAdapter,
    bbox: (f64, f64, f64, f64),
    time_range: (u64, u64),
    registry: &NetworkDisclosureRegistry,
) -> Result<(), String> {
    if adapter.requires_specialized_fetch_path() {
        return Err(
            "this adapter consumes binary or multi-request data; use its typed async fetch API"
                .into(),
        );
    }
    let request = adapter.build_fetch_request(bbox, time_range, registry)?;
    if adapter.needs_fetch_body() {
        let body = execute_http_request_text_async(&request).await?;
        adapter.handle_fetch_body(&body)
    } else {
        execute_http_request_text_async(&request).await.map(|_| ())
    }
}

/// Browser-safe fetch path that returns parsed graph features instead of
/// dropping the response after validating it. Adapters which render typed
/// geometry may additionally expose adapter-specific parsed outputs.
#[cfg(target_arch = "wasm32")]
pub async fn fetch_region_features_async(
    adapter: &dyn DataAdapter,
    bbox: (f64, f64, f64, f64),
    time_range: (u64, u64),
    registry: &NetworkDisclosureRegistry,
) -> Result<Vec<crate::NQuin>, String> {
    if adapter.requires_specialized_fetch_path() {
        return Err(
            "this adapter consumes binary or multi-request data; use its typed async fetch API"
                .into(),
        );
    }
    let request = adapter.build_fetch_request(bbox, time_range, registry)?;
    let body = execute_http_request_text_async(&request).await?;
    adapter.parse_response(&body)
}

pub trait DataAdapter {
    /// Returns the unique identifier for this adapter (e.g., "dem_adapter")
    fn adapter_id(&self) -> &'static str;

    /// Build the outbound request for a spatial bounding box [x1, y1, x2, y2]
    /// and temporal range [t0, t1]. Implementations must check `NetworkDisclosureRegistry`
    /// before returning an actual network request.
    fn build_fetch_request(
        &self,
        bbox: (f64, f64, f64, f64),
        time_range: (u64, u64),
        registry: &NetworkDisclosureRegistry,
    ) -> Result<AdapterHttpRequest, String>;

    /// Initiate fetching through the native blocking transport. Browser WASM
    /// cannot legally block on network I/O, so wasm callers use `fetch_region_async`.
    fn fetch_region(
        &self,
        bbox: (f64, f64, f64, f64),
        time_range: (u64, u64),
        registry: &NetworkDisclosureRegistry,
    ) -> Result<(), String> {
        let request = self.build_fetch_request(bbox, time_range, registry)?;
        if self.needs_fetch_body() {
            let body = execute_http_request_text(&request)?;
            self.handle_fetch_body(&body)
        } else {
            execute_http_request_status(&request)
        }
    }

    /// Whether the adapter consumes the response body instead of only checking
    /// that the endpoint accepted the request.
    fn needs_fetch_body(&self) -> bool {
        false
    }

    /// Whether this adapter needs its typed fetch method for correct handling.
    /// This prevents generic text transports from truncating tiled or binary data.
    fn requires_specialized_fetch_path(&self) -> bool {
        false
    }

    /// Parse or enqueue the fetched body. Most adapters currently only verify
    /// access; CKAN consumes JSON discovery results here.
    fn handle_fetch_body(&self, _body: &str) -> Result<(), String> {
        Ok(())
    }

    /// Parse a fetched response body into provenance `NQuin`s (title / license /
    /// created / source / lat / long, hashed with the same `generate_60bit_token`
    /// the SPARQL layer uses, so the results are queryable). Adapters that can
    /// interpret their response format override this — GBIF, OSM/Overpass, STAC,
    /// OGC 3D Tiles and SPARQL-results do — and the default yields none. This is
    /// how a fetched response becomes graph data rather than being discarded.
    fn parse_response(&self, _body: &str) -> Result<Vec<crate::NQuin>, String> {
        Ok(Vec::new())
    }

    /// Native fetch that returns the parsed provenance `NQuin`s: build the
    /// consent-gated request, execute it, and run `parse_response` on the body.
    /// A caller can then route the quins into the graph. (WASM callers fetch via
    /// `fetch_region_async` and call `parse_response` on the returned body.)
    fn fetch_region_features(
        &self,
        bbox: (f64, f64, f64, f64),
        time_range: (u64, u64),
        registry: &NetworkDisclosureRegistry,
    ) -> Result<Vec<crate::NQuin>, String> {
        let request = self.build_fetch_request(bbox, time_range, registry)?;
        let body = execute_http_request_text(&request)?;
        self.parse_response(&body)
    }

    /// Primary egress endpoint for disclosure checks and fetch reports.
    fn primary_endpoint(&self) -> &str;

    /// Honest estimate of how many tile/API units would be requested (no fake payloads).
    fn estimate_tile_count(&self, bbox: (f64, f64, f64, f64)) -> u32;
}

impl DataAdapter for DemAdapter {
    /// Registered adapter identifier (`self.id`).
    fn adapter_id(&self) -> &'static str {
        self.id
    }

    /// Build the Terrarium tile request via the inherent helper.
    fn build_fetch_request(
        &self,
        bbox: (f64, f64, f64, f64),
        time_range: (u64, u64),
        registry: &NetworkDisclosureRegistry,
    ) -> Result<AdapterHttpRequest, String> {
        DemAdapter::build_fetch_request(self, bbox, time_range, registry)
    }

    /// DEM responses are binary — the body must be consumed.
    fn needs_fetch_body(&self) -> bool {
        true
    }

    /// Binary PNG terrain can't go through the text pipeline.
    fn requires_specialized_fetch_path(&self) -> bool {
        true
    }

    /// Fail-closed: Terrarium responses are binary PNG; the typed DEM
    /// fetch methods decode them.
    fn handle_fetch_body(&self, _body: &str) -> Result<(), String> {
        Err(
            "Terrarium responses are binary PNG; call fetch_region_dem or fetch_region_dem_async"
                .into(),
        )
    }

    /// Native: delegates to `fetch_region_dem` and discards the asset.
    /// wasm32: fail-closed, directs callers to `fetch_region_dem_async`.
    fn fetch_region(
        &self,
        bbox: (f64, f64, f64, f64),
        _time_range: (u64, u64),
        registry: &NetworkDisclosureRegistry,
    ) -> Result<(), String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.fetch_region_dem(bbox, registry).map(|_| ())
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (bbox, registry);
            Err("use fetch_region_dem_async on wasm32 to fetch and compile terrain".into())
        }
    }

    /// Native: `fetch_region_dem` compiled to NQuins. wasm32:
    /// fail-closed, directs callers to `fetch_region_dem_async`.
    fn fetch_region_features(
        &self,
        bbox: (f64, f64, f64, f64),
        _time_range: (u64, u64),
        registry: &NetworkDisclosureRegistry,
    ) -> Result<Vec<crate::NQuin>, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.fetch_region_dem(bbox, registry)
                .map(|asset| asset.to_quins())
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (bbox, registry);
            Err("use fetch_region_dem_async on wasm32 to receive the compiled terrain asset".into())
        }
    }

    /// Fail-closed: binary PNG cannot be parsed as text.
    fn parse_response(&self, _body: &str) -> Result<Vec<crate::NQuin>, String> {
        Err("Terrarium responses are binary PNG; call the typed DEM fetch method".into())
    }

    /// Endpoint URL with the `{z}` tile template truncated.
    fn primary_endpoint(&self) -> &str {
        self.endpoint.split("{z}").next().unwrap_or(&self.endpoint)
    }

    /// Tile estimate via the inherent helper.
    fn estimate_tile_count(&self, bbox: (f64, f64, f64, f64)) -> u32 {
        DemAdapter::estimate_tile_count(self, bbox)
    }
}

impl DataAdapter for OsmAdapter {
    /// `"osm_adapter"`.
    fn adapter_id(&self) -> &'static str {
        "osm_adapter"
    }

    /// Build the Overpass/MVT request via the inherent helper.
    fn build_fetch_request(
        &self,
        bbox: (f64, f64, f64, f64),
        time_range: (u64, u64),
        registry: &NetworkDisclosureRegistry,
    ) -> Result<AdapterHttpRequest, String> {
        OsmAdapter::build_fetch_request(self, bbox, time_range, registry)
    }

    /// OSM vector data needs the response body.
    fn needs_fetch_body(&self) -> bool {
        true
    }

    /// Parse the response body as vector features (errors propagate).
    fn handle_fetch_body(&self, body: &str) -> Result<(), String> {
        self.parse_vector_features(body).map(|_| ())
    }

    /// Parse the body into feature NQuins via `parse_features`.
    fn parse_response(&self, body: &str) -> Result<Vec<crate::NQuin>, String> {
        self.parse_features(body)
    }

    /// The Overpass API endpoint.
    fn primary_endpoint(&self) -> &str {
        &self.overpass_endpoint
    }

    /// 1 Overpass query + z15 MVT tiles.
    fn estimate_tile_count(&self, bbox: (f64, f64, f64, f64)) -> u32 {
        // Overpass = 1 query + MVT tiles at z15
        1 + estimate_raster_tiles(bbox, 15)
    }
}

impl DataAdapter for WmsAdapter {
    /// `"wms_adapter"`.
    fn adapter_id(&self) -> &'static str {
        "wms_adapter"
    }

    /// Build the WMS GetMap request via the inherent helper.
    fn build_fetch_request(
        &self,
        bbox: (f64, f64, f64, f64),
        time_range: (u64, u64),
        registry: &NetworkDisclosureRegistry,
    ) -> Result<AdapterHttpRequest, String> {
        WmsAdapter::build_fetch_request(self, bbox, time_range, registry)
    }

    /// The WMS service endpoint.
    fn primary_endpoint(&self) -> &str {
        &self.endpoint
    }

    /// One GetMap per 256px tile at z12 viewport scale.
    fn estimate_tile_count(&self, bbox: (f64, f64, f64, f64)) -> u32 {
        // WMS GetMap: one request per 256px tile at typical viewport scale
        estimate_raster_tiles(bbox, 12)
    }
}

impl DataAdapter for GbifAdapter {
    /// `"gbif_adapter"`.
    fn adapter_id(&self) -> &'static str {
        "gbif_adapter"
    }

    /// Build the GBIF occurrence request via the inherent helper.
    fn build_fetch_request(
        &self,
        bbox: (f64, f64, f64, f64),
        time_range: (u64, u64),
        registry: &NetworkDisclosureRegistry,
    ) -> Result<AdapterHttpRequest, String> {
        GbifAdapter::build_fetch_request(self, bbox, time_range, registry)
    }

    /// The GBIF occurrence-search endpoint.
    fn primary_endpoint(&self) -> &str {
        &self.occurrence_endpoint
    }

    /// Page estimate: ~10 records/deg² at 300/page, minimum 1.
    fn estimate_tile_count(&self, bbox: (f64, f64, f64, f64)) -> u32 {
        // GBIF paginates at 300 records/page; estimate pages from bbox area (deg²).
        let area = (bbox.2 - bbox.0).abs() * (bbox.3 - bbox.1).abs();
        let pages = (area * 10.0).ceil() as u32;
        pages.max(1)
    }
}

/// Status of a layer fetch plan — honest, no fabricated payloads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayerFetchStatus {
    /// Egress consent not registered; fail-closed.
    ConsentDenied,
    /// Consent granted; fetch would proceed (stub — no network I/O performed).
    ReadyToFetch,
    /// Adapter id not found in registry.
    AdapterNotFound,
}

/// Structured report describing what a layer fetch *would* request.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerFetchReport {
    pub adapter_id: String,
    pub endpoint: String,
    pub bbox: (f64, f64, f64, f64),
    pub time_range: (u64, u64),
    pub estimated_tile_count: u32,
    pub status: LayerFetchStatus,
}

/// Holds registered geospatial adapters and the network disclosure registry.
pub struct AdapterRegistry {
    adapters: HashMap<String, Box<dyn DataAdapter>>,
    disclosure: NetworkDisclosureRegistry,
}

impl AdapterRegistry {
    /// Empty registry with a fresh disclosure registry (no adapters —
    /// use `Default` for the canvas built-ins).
    pub fn new() -> Self {
        Self {
            adapters: HashMap::new(),
            disclosure: NetworkDisclosureRegistry::new(),
        }
    }

    /// The egress-consent registry (read).
    pub fn disclosure_registry(&self) -> &NetworkDisclosureRegistry {
        &self.disclosure
    }

    /// The egress-consent registry (mutable — grant/revoke consent).
    pub fn disclosure_registry_mut(&mut self) -> &mut NetworkDisclosureRegistry {
        &mut self.disclosure
    }

    /// Register `adapter` under its `adapter_id`.
    pub fn register_adapter(&mut self, adapter: Box<dyn DataAdapter>) {
        let id = adapter.adapter_id().to_string();
        self.adapters.insert(id, adapter);
    }

    /// Describe what would be fetched for a layer. Performs consent check; does not
    /// initiate network I/O or return fabricated data.
    pub fn fetch_layer(
        &self,
        adapter_id: &str,
        bbox: (f64, f64, f64, f64),
        time_range: (u64, u64),
    ) -> Result<LayerFetchReport, String> {
        let adapter = self
            .adapters
            .get(adapter_id)
            .ok_or_else(|| format!("Adapter '{}' not registered", adapter_id))?;

        let endpoint = adapter.primary_endpoint().to_string();
        let tile_count = adapter.estimate_tile_count(bbox);

        let status = if self.disclosure.check_egress_consent(adapter_id, &endpoint) {
            LayerFetchStatus::ReadyToFetch
        } else {
            LayerFetchStatus::ConsentDenied
        };

        Ok(LayerFetchReport {
            adapter_id: adapter_id.to_string(),
            endpoint,
            bbox,
            time_range,
            estimated_tile_count: tile_count,
            status,
        })
    }
}

impl Default for AdapterRegistry {
    /// Registry pre-populated with the canvas default adapters.
    fn default() -> Self {
        let mut registry = Self::new();
        canvas_defaults::register_canvas_defaults(&mut registry);
        registry
    }
}

/// Rough Web-Mercator tile count estimate from a lon/lat bbox at a given zoom.
fn estimate_raster_tiles(bbox: (f64, f64, f64, f64), zoom: u8) -> u32 {
    let (x1, y1, x2, y2) = bbox;
    let n = 1u32 << zoom;
    let tx1 = ((x1 + 180.0) / 360.0 * n as f64).floor() as u32;
    let tx2 = ((x2 + 180.0) / 360.0 * n as f64).ceil() as u32;
    let ty1 = ((1.0
        - (y2.to_radians().tan() + 1.0 / y2.to_radians().cos()).ln() / std::f64::consts::PI)
        / 2.0
        * n as f64)
        .floor() as u32;
    let ty2 = ((1.0
        - (y1.to_radians().tan() + 1.0 / y1.to_radians().cos()).ln() / std::f64::consts::PI)
        / 2.0
        * n as f64)
        .ceil() as u32;
    let tiles_x = tx2.saturating_sub(tx1).max(1);
    let tiles_y = ty2.saturating_sub(ty1).max(1);
    tiles_x.saturating_mul(tiles_y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_adapter_registry_consent_denied() {
        let mut registry = AdapterRegistry::new();
        registry.register_adapter(Box::new(DemAdapter::new(
            "dem_adapter",
            "https://elevation.example.com",
        )));

        let report = registry
            .fetch_layer("dem_adapter", (0.0, 0.0, 1.0, 1.0), (0, 0))
            .expect("report");

        assert_eq!(report.status, LayerFetchStatus::ConsentDenied);
        assert_eq!(report.endpoint, "https://elevation.example.com/terrarium/");
        assert!(report.estimated_tile_count >= 1);
    }

    #[test]
    fn test_adapter_registry_consent_granted() {
        let mut registry = AdapterRegistry::new();
        registry.register_adapter(Box::new(OsmAdapter::new(
            "osm_adapter",
            "https://overpass-api.de/api/interpreter",
            "https://tiles.example.com/osm",
        )));
        registry.disclosure_registry_mut().register_egress(
            "osm_adapter",
            "https://overpass-api.de/api/interpreter",
            "Fetch OSM features",
            "User pans map",
        );

        let report = registry
            .fetch_layer("osm_adapter", (-0.1, 51.4, 0.1, 51.6), (0, 0))
            .expect("report");

        assert_eq!(report.status, LayerFetchStatus::ReadyToFetch);
        assert!(report.estimated_tile_count >= 1);
    }

    #[test]
    fn test_adapter_registry_unknown_adapter() {
        let registry = AdapterRegistry::new();
        let err = registry
            .fetch_layer("unknown_adapter", (0.0, 0.0, 1.0, 1.0), (0, 0))
            .unwrap_err();
        assert!(err.contains("not registered"));
    }
}
