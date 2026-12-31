//! Host trait — Poet and other environments implement this.

use crate::error::{DiagCode, Diagnostic};
use crate::span::Span;
use crate::value::{QuinRef, Value};

/// Where the host is running (P16.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostEnvironment {
    NativeDesktop,
    WasmSandbox,
}

/// Acceleration the host will actually use this pass (P16.1).
/// Default is scalar. SIMD/GPU must be measured, not advertised.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccelerationTier {
    ScalarCpu,
    VectorSimd512,
    GpuCompute512,
}

/// Host supplied by Qualia / tests.
pub trait Host {
    fn graph_query(&mut self, args: &[Value], take: u64, span: Span) -> Result<Value, Diagnostic>;

    fn graph_stage(&mut self, term: &Value, span: Span) -> Result<Value, Diagnostic>;

    fn graph_commit(&mut self, span: Span) -> Result<Value, Diagnostic>;

    /// Open a transaction. Default is a no-op.
    fn graph_begin(&mut self, _span: Span) -> Result<(), Diagnostic> {
        Ok(())
    }

    /// Drop uncommitted staged work. Default is a no-op.
    fn graph_abort(&mut self, _span: Span) -> Result<(), Diagnostic> {
        Ok(())
    }

    /// Complete a `transaction { ... }` block on normal exit.
    ///
    /// Hosts that stage writes inside a transaction override this to commit
    /// uncommitted work; the default delegates to `graph_abort` for backwards
    /// compatibility with external mock hosts.
    fn graph_end(&mut self, span: Span) -> Result<(), Diagnostic> {
        self.graph_abort(span)
    }

    fn aura_validate(
        &mut self,
        node: &Value,
        shape: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic>;

    fn pulse_publish(
        &mut self,
        topic: &str,
        payload: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic>;

    /// Wall clock as seconds since Unix epoch. External (core Â§11): forbidden
    /// in Pure cells. Default fails closed with E702 (WASM / hosts without a clock);
    /// native hosts override with `SystemTime::now`. Replay uses the receipt clock,
    /// not this binding.
    ///
    /// **DEPRECATED (X6, 2026-08-20):** Use `time_now` instead. Integer seconds
    /// cannot support sub-frame animation, physics dt, or deterministic WASM
    /// replay. Kept as a projection helper for display/logging only.
    fn time_unix(&mut self, span: Span) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "no clock available on this host",
        ))
    }

    /// The primary time primitive (X6): returns `Value::Instant` with
    /// nanosecond resolution, explicit `TimeScale`, and optional seal.
    /// Default fails closed with E702. Native hosts override with
    /// `SystemTime::now` â†’ `Instant::unix(secs, nanos)`.
    fn time_now(&mut self, span: Span) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "no clock available on this host",
        ))
    }

    /// Structured Unix time: `{ secs: I64, nanos: U64 }` (T19).
    /// Default calls `time_unix` and wraps it into a Record.
    fn time_unix_nanos(&mut self, span: Span) -> Result<Value, Diagnostic> {
        let secs_val = self.time_unix(span)?;
        let secs = secs_val.as_i64().unwrap_or(0);
        let mut rec = std::collections::BTreeMap::new();
        rec.insert("secs".into(), Value::I64(secs));
        rec.insert("nanos".into(), Value::U64(0));
        Ok(Value::Record(rec))
    }

    /// Monotonic nanos for frame timing and physics dt (T20).
    /// Default returns 0 (WASM has no monotonic clock until W12 replay Instant).
    fn time_monotonic_nanos(&mut self, _span: Span) -> Result<Value, Diagnostic> {
        Ok(Value::U64(0))
    }

    fn quin_seal(
        &mut self,
        subject: u64,
        predicate: u64,
        object: u64,
        context: u64,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        let _ = span;
        Ok(Value::quin_ref(QuinRef::from_quin(
            subject, predicate, object, context,
        )))
    }

    fn hash_iri(&self, iri: &str) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        for b in iri.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        h
    }

    fn graph_snapshot(&mut self, _span: Span) -> Result<Value, Diagnostic> {
        Ok(Value::U64(0))
    }

    fn capability_resolve(&mut self, id: &str, _span: Span) -> Result<Value, Diagnostic> {
        let mut rec = std::collections::BTreeMap::new();
        rec.insert("id".into(), Value::String(id.into()));
        rec.insert("vibe_bound".into(), Value::Bool(true));
        rec.insert("honesty".into(), Value::String("local".into()));
        Ok(Value::Record(rec))
    }

    /// Reach an engine capability by id. Default fails closed.
    ///
    /// `LocalHost()` answers from in-process catalog kernels (animation, HID).
    /// Poet and other hosts override this to reach the engine.
    fn capability_invoke(
        &mut self,
        id: &str,
        _args: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E300,
            span,
            format!("capability.invoke not bound on this host: {id}"),
        ))
    }

    /// Host ABI version. Returns "vibe-host-0.1" for the current
    /// trait surface. Hosts that add methods beyond 0.1 should
    /// return "vibe-host-0.2" or higher.
    fn host_version(&self) -> &str {
        crate::HOST_VERSION
    }

    fn environment(&self) -> HostEnvironment {
        #[cfg(target_arch = "wasm32")]
        {
            HostEnvironment::WasmSandbox
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            HostEnvironment::NativeDesktop
        }
    }

    fn acceleration_tier(&self) -> AccelerationTier {
        AccelerationTier::ScalarCpu
    }

    /// What the machine could run. Default equals this pass (`acceleration_tier`).
    fn available_acceleration(&self) -> AccelerationTier {
        self.acceleration_tier()
    }

    /// Proper time along a worldline, in seconds. Default: not available
    /// (E702). Hosts with a manifold metric implementation override this.
    fn time_proper_time(&mut self, _worldline_id: u64, span: Span) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "proper_time not available on this host",
        ))
    }

    /// Deterministic replay clock for WASM. Returns None when no
    /// replay clock is configured. When Some, the returned
    /// { secs, nanos } is used instead of wall-clock time.
    fn receipt_clock(&mut self, span: Span) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "no receipt clock configured on this host",
        ))
    }

    /// Sample a field at a pose. Returns a Quantity. Default: E702.
    fn field_sample(
        &mut self,
        _field_ref: u64,
        _pose: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "field_sample not available on this host",
        ))
    }

    /// Apply a law to arguments. Returns a Receipt. Default: E702.
    fn law_apply(
        &mut self,
        _law_ref: u64,
        _args: &[Value],
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "law_apply not available on this host",
        ))
    }

    /// Whether this host supports isolation snapshots for dry-run
    /// evaluation. Default: false. Hosts that can create an isolated
    /// snapshot (e.g. PoetSnapshot::fork) override this to return true.
    fn supports_isolation(&self) -> bool {
        false
    }

    /// Check whether a transformation preserves a conserved quantity (T34).
    ///
    /// Given the before and after states (as Mixtures or Records with
    /// mass/energy/charge fields), verify that the specified conserved
    /// quantity is preserved within tolerance. Default: E702 (no
    /// conservation checker available).
    fn conservation_check(
        &mut self,
        _quantity: &crate::value::ConservationQuantity,
        _before: &Value,
        _after: &Value,
        _tolerance: f64,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "conservation_check not available on this host",
        ))
    }

    /// Determine the causal relation between two events (T35).
    ///
    /// Given two events (each an Instant + Pose, or a Record with `time`
    /// and `position` fields), determine whether they are timelike,
    /// lightlike, or spacelike separated. Default: E702 (no spacetime
    /// metric available).
    fn causal_relation(
        &mut self,
        _event_a: &Value,
        _event_b: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "causal_relation not available on this host",
        ))
    }

    /// Execute a DAG pipeline (T24). The pipeline definition is passed
    /// as a Record value (from JSON or VibeScript construction). The
    /// host executes the DAG nodes in topological order, invoking
    /// capabilities for each node. Default: E702 (no DAG executor
    /// available on this host).
    fn dag_execute(
        &mut self,
        _pipeline: &Value,
        _blackboard: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "dag.execute not available on this host",
        ))
    }

    /// Validate a DAG pipeline definition (T24). Returns Ok(Null) if
    /// valid, Err with diagnostic if invalid (cycle, missing budget,
    /// missing capability). Default: E702.
    fn dag_validate(&mut self, _pipeline: &Value, span: Span) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "dag.validate not available on this host",
        ))
    }

    /// Check a deontic prohibition (T25). Given a capability ID and
    /// the current phase, verify that the capability is allowed. If
    /// forbidden, returns a sealed DeonticInterrupt receipt. Default:
    /// E702 (no deontic checker available).
    fn deontic_check(
        &mut self,
        _capability: &str,
        _phase: &str,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "deontic.check not available on this host",
        ))
    }

    /// Poll for the next inbound HID event (T42). Returns the next
    /// event from the host's HID loop, or Null if no event is
    /// available (non-blocking). Default: E702 (no HID loop on this
    /// host).
    fn hid_poll(&mut self, span: Span) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "hid.poll not available on this host",
        ))
    }

    /// Wait for the next inbound HID event with a timeout (T42).
    /// Returns the next event, or Null if the timeout expired.
    /// Default: E702.
    fn hid_wait(&mut self, _timeout_ns: u64, span: Span) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "hid.wait not available on this host",
        ))
    }

    /// Post an outbound cue (T45) â€” haptic, audio, visual, or
    /// accessibility. The cue ID identifies the output channel and
    /// the payload carries the cue data. Default: E702.
    fn cue_post(
        &mut self,
        _cue_id: &str,
        _payload: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        Err(Diagnostic::new(
            DiagCode::E702,
            span,
            "cue.post not available on this host",
        ))
    }

    define_vibe_host_crypto_zk_methods!();

    /// Sample live resident terrain height (metres) at world `(x, z)` for `scene3d.terrain_height`.
    /// Returns `Ok(None)` when no live mesh terrain is mounted on this host.
    fn scene3d_terrain_height(
        &mut self,
        _x: f64,
        _z: f64,
        _span: Span,
    ) -> Result<Option<f64>, Diagnostic> {
        Ok(None)
    }

    /// Sample live resident terrain unit normal `[nx, ny, nz]` at world `(x, z)` for `scene3d.terrain_normal`.
    /// Returns `Ok(None)` when no live mesh terrain is mounted on this host.
    fn scene3d_terrain_normal(
        &mut self,
        _x: f64,
        _z: f64,
        _span: Span,
    ) -> Result<Option<[f32; 3]>, Diagnostic> {
        Ok(None)
    }
}
