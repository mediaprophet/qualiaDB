//! Physics `capability.invoke` wrappers (real ODE/PDE/eigen solver paths).
//!
//! Every function here marshals Vibe `Value` args into the tested
//! `PhysicsSimulationLibrary` solvers and shapes the result back into a
//! `Value::Record`. No physics is re-derived — the numerics delegate to
//! `integrate_dopri5`, `integrate_symplectic`, and `symmetric_eigen`.

use super::super::args;
use qualia_core_db::specialized_libs::physics_simulation::PhysicsSimulationLibrary;
use vibe::{Diagnostic, Span, Value};

/// Convert `Vec<Vec<f64>>` snapshots into a Vipe `List<List<F64>>`.
fn f64_matrix(xs: &[Vec<f64>]) -> Value {
    Value::List(
        xs.iter()
            .map(|row| args::f64_list_value(row.iter().copied()))
            .collect(),
    )
}

/// `PhysicsAndODE.projectile` — 2D ballistic motion with optional drag.
pub fn projectile(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let v0 = args::rec_f64(args_v, "v0").unwrap_or(10.0);
    let angle = args::rec_f64(args_v, "angle_rad").unwrap_or(std::f64::consts::FRAC_PI_4);
    let g = args::rec_f64(args_v, "g").unwrap_or(9.81);
    let drag = args::rec_f64(args_v, "drag").unwrap_or(0.0);
    let samples = args::rec_u64(args_v, "samples").unwrap_or(64) as usize;
    let max_time = args::rec_f64(args_v, "max_time").unwrap_or(10.0);
    let mut lib = PhysicsSimulationLibrary::new();
    lib.initialize()
        .map_err(|e| args::bad(span, format!("physics init: {e:?}")))?;
    let r = lib
        .run_projectile_motion(v0, angle, g, drag, samples, max_time)
        .map_err(|e| args::bad(span, format!("projectile: {e:?}")))?;
    Ok(args::record([
        ("range", Value::F64(r.range)),
        ("max_height", Value::F64(r.max_height)),
        ("time_of_flight", Value::F64(r.time_of_flight)),
        ("landed", Value::Bool(r.landed)),
    ]))
}

/// `Physics.wave_1d` — 1D scalar wave equation `u_tt = c²·u_xx` (Dirichlet ends).
pub fn wave_1d(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let u0 = args::rec_f64_list(args_v, "u0").ok_or_else(|| {
        args::bad(
            span,
            "wave_1d needs { u0: [f64], v0: [f64], c, dx, total_time, samples }",
        )
    })?;
    let v0 = args::rec_f64_list(args_v, "v0").unwrap_or_else(|| vec![0.0; u0.len()]);
    let c = args::rec_f64(args_v, "c").unwrap_or(1.0);
    let dx = args::rec_f64(args_v, "dx").unwrap_or(0.01);
    let total_time = args::rec_f64(args_v, "total_time").unwrap_or(1.0);
    let samples = args::rec_u64(args_v, "samples").unwrap_or(32) as usize;
    let mut lib = PhysicsSimulationLibrary::new();
    lib.initialize()
        .map_err(|e| args::bad(span, format!("physics init: {e:?}")))?;
    let r = lib
        .run_wave_equation_1d(u0, v0, c, dx, total_time, samples)
        .map_err(|e| args::bad(span, format!("wave_1d: {e:?}")))?;
    Ok(args::record([
        ("energy_initial", Value::F64(r.energy_initial)),
        ("energy_final", Value::F64(r.energy_final)),
        ("times", args::f64_list_value(r.times.iter().copied())),
        ("snapshots", f64_matrix(&r.snapshots)),
        (
            "final_displacement",
            args::f64_list_value(r.final_displacement.iter().copied()),
        ),
        ("steps_accepted", Value::U64(r.steps_accepted as u64)),
        ("steps_rejected", Value::U64(r.steps_rejected as u64)),
    ]))
}

/// `Physics.heat_diffusion_1d` — `u_t = α·u_xx` (insulated/Neumann ends).
pub fn heat_diffusion_1d(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let initial = args::rec_f64_list(args_v, "initial").ok_or_else(|| {
        args::bad(
            span,
            "heat_diffusion_1d needs { initial: [f64], alpha, dx, total_time, samples }",
        )
    })?;
    let alpha = args::rec_f64(args_v, "alpha").unwrap_or(0.1);
    let dx = args::rec_f64(args_v, "dx").unwrap_or(0.01);
    let total_time = args::rec_f64(args_v, "total_time").unwrap_or(1.0);
    let samples = args::rec_u64(args_v, "samples").unwrap_or(32) as usize;
    let mut lib = PhysicsSimulationLibrary::new();
    lib.initialize()
        .map_err(|e| args::bad(span, format!("physics init: {e:?}")))?;
    let r = lib
        .run_heat_diffusion_1d(initial, alpha, dx, total_time, samples)
        .map_err(|e| args::bad(span, format!("heat_diffusion_1d: {e:?}")))?;
    Ok(args::record([
        ("initial_mean", Value::F64(r.initial_mean)),
        ("final_mean", Value::F64(r.final_mean)),
        (
            "max_deviation_from_mean",
            Value::F64(r.max_deviation_from_mean),
        ),
        ("times", args::f64_list_value(r.times.iter().copied())),
        ("snapshots", f64_matrix(&r.snapshots)),
        (
            "final_temperature",
            args::f64_list_value(r.final_temperature.iter().copied()),
        ),
        ("steps_accepted", Value::U64(r.steps_accepted as u64)),
        ("steps_rejected", Value::U64(r.steps_rejected as u64)),
    ]))
}

/// `Physics.advection_diffusion_1d` — `u_t + c·u_x = α·u_xx` (periodic grid).
pub fn advection_diffusion_1d(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let initial = args::rec_f64_list(args_v, "initial").ok_or_else(|| {
        args::bad(span, "advection_diffusion_1d needs { initial: [f64], velocity, diffusion_coeff, dx, total_time, samples }")
    })?;
    let velocity = args::rec_f64(args_v, "velocity").unwrap_or(1.0);
    let diffusion_coeff = args::rec_f64(args_v, "diffusion_coeff").unwrap_or(0.01);
    let dx = args::rec_f64(args_v, "dx").unwrap_or(0.01);
    let total_time = args::rec_f64(args_v, "total_time").unwrap_or(1.0);
    let samples = args::rec_u64(args_v, "samples").unwrap_or(32) as usize;
    let mut lib = PhysicsSimulationLibrary::new();
    lib.initialize()
        .map_err(|e| args::bad(span, format!("physics init: {e:?}")))?;
    let r = lib
        .run_advection_diffusion_1d(initial, velocity, diffusion_coeff, dx, total_time, samples)
        .map_err(|e| args::bad(span, format!("advection_diffusion_1d: {e:?}")))?;
    Ok(args::record([
        ("advection_velocity", Value::F64(r.advection_velocity)),
        ("diffusion_coeff", Value::F64(r.diffusion_coeff)),
        ("initial_total", Value::F64(r.initial_total)),
        ("final_total", Value::F64(r.final_total)),
        ("times", args::f64_list_value(r.times.iter().copied())),
        ("snapshots", f64_matrix(&r.snapshots)),
        (
            "final_field",
            args::f64_list_value(r.final_field.iter().copied()),
        ),
        ("steps_accepted", Value::U64(r.steps_accepted as u64)),
        ("steps_rejected", Value::U64(r.steps_rejected as u64)),
    ]))
}

/// `Physics.harmonic_oscillator` — spring–mass, symplectic Yoshida4 integrator.
pub fn harmonic_oscillator(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let mass = args::rec_f64(args_v, "mass").unwrap_or(1.0);
    let k_spring = args::rec_f64(args_v, "k_spring").unwrap_or(1.0);
    let x0 = args::rec_f64(args_v, "x0").unwrap_or(1.0);
    let v0 = args::rec_f64(args_v, "v0").unwrap_or(0.0);
    let total_time = args::rec_f64(args_v, "total_time").unwrap_or(10.0);
    let samples = args::rec_u64(args_v, "samples").unwrap_or(100) as usize;
    let mut lib = PhysicsSimulationLibrary::new();
    lib.initialize()
        .map_err(|e| args::bad(span, format!("physics init: {e:?}")))?;
    let r = lib
        .run_harmonic_oscillator(mass, k_spring, x0, v0, total_time, samples)
        .map_err(|e| args::bad(span, format!("harmonic_oscillator: {e:?}")))?;
    Ok(args::record([
        ("analytic_period", Value::F64(r.analytic_period)),
        ("measured_period", Value::F64(r.measured_period)),
        ("energy_initial", Value::F64(r.energy_initial)),
        ("energy_final", Value::F64(r.energy_final)),
        ("max_energy_drift", Value::F64(r.max_energy_drift)),
        ("times", args::f64_list_value(r.times.iter().copied())),
        (
            "positions",
            args::f64_list_value(r.positions.iter().copied()),
        ),
        (
            "velocities",
            args::f64_list_value(r.velocities.iter().copied()),
        ),
    ]))
}

/// `Physics.pendulum` — nonlinear rigid-body pendulum `θ̈ = -(g/L)·sin θ`.
pub fn pendulum(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let length = args::rec_f64(args_v, "length").unwrap_or(1.0);
    let g = args::rec_f64(args_v, "g").unwrap_or(9.81);
    let theta0 = args::rec_f64(args_v, "theta0").unwrap_or(std::f64::consts::FRAC_PI_6);
    let omega0 = args::rec_f64(args_v, "omega0").unwrap_or(0.0);
    let total_time = args::rec_f64(args_v, "total_time").unwrap_or(10.0);
    let samples = args::rec_u64(args_v, "samples").unwrap_or(100) as usize;
    let mut lib = PhysicsSimulationLibrary::new();
    lib.initialize()
        .map_err(|e| args::bad(span, format!("physics init: {e:?}")))?;
    let r = lib
        .run_pendulum(length, g, theta0, omega0, total_time, samples)
        .map_err(|e| args::bad(span, format!("pendulum: {e:?}")))?;
    Ok(args::record([
        ("small_angle_period", Value::F64(r.small_angle_period)),
        ("measured_period", Value::F64(r.measured_period)),
        ("energy_initial", Value::F64(r.energy_initial)),
        ("energy_final", Value::F64(r.energy_final)),
        ("times", args::f64_list_value(r.times.iter().copied())),
        ("angles", args::f64_list_value(r.angles.iter().copied())),
        (
            "angular_velocities",
            args::f64_list_value(r.angular_velocities.iter().copied()),
        ),
        ("steps_accepted", Value::U64(r.steps_accepted as u64)),
        ("steps_rejected", Value::U64(r.steps_rejected as u64)),
    ]))
}

/// `Physics.n_body` — Newtonian N-body gravitation (2D, direct sum).
pub fn n_body(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let masses = args::rec_f64_list(args_v, "masses").ok_or_else(|| {
        args::bad(span, "n_body needs { masses: [f64], positions: [f64], velocities: [f64], g, softening, total_time, samples }")
    })?;
    let positions =
        args::rec_f64_list(args_v, "positions").unwrap_or_else(|| vec![0.0; masses.len() * 2]);
    let velocities =
        args::rec_f64_list(args_v, "velocities").unwrap_or_else(|| vec![0.0; masses.len() * 2]);
    let g = args::rec_f64(args_v, "g").unwrap_or(6.67430e-11);
    let softening = args::rec_f64(args_v, "softening").unwrap_or(0.1);
    let total_time = args::rec_f64(args_v, "total_time").unwrap_or(1.0);
    let samples = args::rec_u64(args_v, "samples").unwrap_or(32) as usize;
    let mut lib = PhysicsSimulationLibrary::new();
    lib.initialize()
        .map_err(|e| args::bad(span, format!("physics init: {e:?}")))?;
    let r = lib
        .run_nbody_gravitation(
            masses, positions, velocities, g, softening, total_time, samples,
        )
        .map_err(|e| args::bad(span, format!("n_body: {e:?}")))?;
    Ok(args::record([
        ("num_bodies", Value::U64(r.num_bodies as u64)),
        ("energy_initial", Value::F64(r.energy_initial)),
        ("energy_final", Value::F64(r.energy_final)),
        ("energy_drift_rel", Value::F64(r.energy_drift_rel)),
        (
            "angular_momentum_initial",
            Value::F64(r.angular_momentum_initial),
        ),
        (
            "angular_momentum_final",
            Value::F64(r.angular_momentum_final),
        ),
        ("times", args::f64_list_value(r.times.iter().copied())),
        ("position_snapshots", f64_matrix(&r.position_snapshots)),
        (
            "final_positions",
            args::f64_list_value(r.final_positions.iter().copied()),
        ),
        (
            "final_velocities",
            args::f64_list_value(r.final_velocities.iter().copied()),
        ),
        ("steps_accepted", Value::U64(r.steps_accepted as u64)),
        ("steps_rejected", Value::U64(r.steps_rejected as u64)),
    ]))
}

/// `Physics.molecular_dynamics` — 2D Lennard-Jones particles (velocity-Verlet).
pub fn molecular_dynamics(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let positions = args::rec_f64_list(args_v, "positions").ok_or_else(|| {
        args::bad(span, "molecular_dynamics needs { positions: [f64], velocities: [f64], epsilon, sigma, mass, total_time, samples }")
    })?;
    let velocities =
        args::rec_f64_list(args_v, "velocities").unwrap_or_else(|| vec![0.0; positions.len()]);
    let epsilon = args::rec_f64(args_v, "epsilon").unwrap_or(1.0);
    let sigma = args::rec_f64(args_v, "sigma").unwrap_or(1.0);
    let mass = args::rec_f64(args_v, "mass").unwrap_or(1.0);
    let total_time = args::rec_f64(args_v, "total_time").unwrap_or(1.0);
    let samples = args::rec_u64(args_v, "samples").unwrap_or(32) as usize;
    let mut lib = PhysicsSimulationLibrary::new();
    lib.initialize()
        .map_err(|e| args::bad(span, format!("physics init: {e:?}")))?;
    let r = lib
        .run_molecular_dynamics(
            positions, velocities, epsilon, sigma, mass, total_time, samples,
        )
        .map_err(|e| args::bad(span, format!("molecular_dynamics: {e:?}")))?;
    Ok(args::record([
        ("num_particles", Value::U64(r.num_particles as u64)),
        ("energy_initial", Value::F64(r.energy_initial)),
        ("energy_final", Value::F64(r.energy_final)),
        ("energy_drift_rel", Value::F64(r.energy_drift_rel)),
        ("temperature", Value::F64(r.temperature)),
        ("times", args::f64_list_value(r.times.iter().copied())),
        (
            "final_positions",
            args::f64_list_value(r.final_positions.iter().copied()),
        ),
        (
            "final_velocities",
            args::f64_list_value(r.final_velocities.iter().copied()),
        ),
        ("steps_accepted", Value::U64(r.steps_accepted as u64)),
        ("steps_rejected", Value::U64(r.steps_rejected as u64)),
    ]))
}

/// `Physics.cfd_step` — Burgers steady-state residual of a velocity field.
///
/// Mirrors `PhysicsSolver::solve_cfd_step`: the L2 norm of
/// `ν·u_xx − u·u_x` over interior nodes. The solver/mesh params in the
/// original are unused (the residual is a pure function of the field), so
/// this wrapper passes the velocity field directly.
pub fn cfd_step(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let velocity = args::rec_f64_list(args_v, "velocity")
        .ok_or_else(|| args::bad(span, "cfd_step needs { velocity: [f64] }"))?;
    let n = velocity.len();
    if n < 3 {
        return Ok(args::record([
            ("iterations", Value::U64(0)),
            ("residual_norm", Value::F64(f64::MAX)),
            ("converged", Value::Bool(false)),
        ]));
    }
    let dx = 1.0 / n as f64;
    let nu = 1.5e-5_f64;
    let mut sumsq = 0.0f64;
    for i in 1..n - 1 {
        let u_x = (velocity[i + 1] - velocity[i - 1]) / (2.0 * dx);
        let u_xx = (velocity[i + 1] - 2.0 * velocity[i] + velocity[i - 1]) / (dx * dx);
        let residual = nu * u_xx - velocity[i] * u_x;
        sumsq += residual * residual;
    }
    let residual_norm = sumsq.sqrt();
    Ok(args::record([
        ("iterations", Value::U64(1)),
        ("residual_norm", Value::F64(residual_norm)),
        ("converged", Value::Bool(residual_norm < 1e-6)),
    ]))
}

/// `Physics.quantum_states_1d` — time-independent Schrödinger eigenproblem.
///
/// **Classical simulation** — no QPU required. The TISE is discretised by
/// finite differences and the Hamiltonian is diagonalised by the classical
/// `symmetric_eigen` (Jacobi) eigensolver on CPU. This simulates quantum
/// mechanics; it does not use quantum hardware.
pub fn quantum_states_1d(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let potential = args::rec_f64_list(args_v, "potential").ok_or_else(|| {
        args::bad(
            span,
            "quantum_states_1d needs { potential: [f64], dx, mass, hbar, levels }",
        )
    })?;
    let dx = args::rec_f64(args_v, "dx").unwrap_or(0.01);
    let mass = args::rec_f64(args_v, "mass").unwrap_or(1.0);
    let hbar = args::rec_f64(args_v, "hbar").unwrap_or(1.054571817e-34);
    let levels = args::rec_u64(args_v, "levels").unwrap_or(3) as usize;
    let mut lib = PhysicsSimulationLibrary::new();
    lib.initialize()
        .map_err(|e| args::bad(span, format!("physics init: {e:?}")))?;
    let r = lib
        .run_quantum_stationary_states_1d(potential, dx, mass, hbar, levels)
        .map_err(|e| args::bad(span, format!("quantum_states_1d: {e:?}")))?;
    Ok(args::record([
        (
            "eigenvalues",
            args::f64_list_value(r.eigenvalues.iter().copied()),
        ),
        ("num_grid_points", Value::U64(r.num_grid_points as u64)),
        ("dx", Value::F64(r.dx)),
    ]))
}

/// `Physics.logistic_growth` — population dynamics `dN/dt = r·N·(1 − N/K)`.
pub fn logistic_growth(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let n0 = args::rec_f64(args_v, "n0").unwrap_or(1.0);
    let growth_rate = args::rec_f64(args_v, "growth_rate").unwrap_or(0.1);
    let carrying_capacity = args::rec_f64(args_v, "carrying_capacity").unwrap_or(100.0);
    let total_time = args::rec_f64(args_v, "total_time").unwrap_or(50.0);
    let samples = args::rec_u64(args_v, "samples").unwrap_or(50) as usize;
    let mut lib = PhysicsSimulationLibrary::new();
    lib.initialize()
        .map_err(|e| args::bad(span, format!("physics init: {e:?}")))?;
    let r = lib
        .run_logistic_growth(n0, growth_rate, carrying_capacity, total_time, samples)
        .map_err(|e| args::bad(span, format!("logistic_growth: {e:?}")))?;
    Ok(args::record([
        ("carrying_capacity", Value::F64(r.carrying_capacity)),
        ("growth_rate", Value::F64(r.growth_rate)),
        ("times", args::f64_list_value(r.times.iter().copied())),
        (
            "population",
            args::f64_list_value(r.population.iter().copied()),
        ),
        ("steps_accepted", Value::U64(r.steps_accepted as u64)),
        ("steps_rejected", Value::U64(r.steps_rejected as u64)),
    ]))
}

/// `Physics.field_sample` — Evaluates an ambient field at a given 3D position [x, y, z].
pub fn creator_field_sample(args_v: &Value, _span: Span) -> Result<Value, Diagnostic> {
    use vibe::physics::FieldDeclaration;

    let field_type = args::rec_str(args_v, "field").unwrap_or("atmosphere");
    let pos_list = args::rec_f64_list(args_v, "position").unwrap_or_else(|| vec![0.0, 0.0, 0.0]);

    let field = match field_type {
        "temperature" | "room_temperature" => FieldDeclaration::ambient_room_temperature(),
        "water" | "solvent" => {
            let conc = args::rec_f64(args_v, "concentration").unwrap_or(55500.0);
            FieldDeclaration::water_solvent(conc)
        }
        _ => FieldDeclaration::standard_atmosphere(),
    };

    let sample_val = field.sample_at(&pos_list);

    Ok(args::record([
        ("id", Value::String(field.id)),
        (
            "quantity",
            Value::String(field.quantity.as_iri().to_string()),
        ),
        ("unit", Value::String(field.unit.as_iri().to_string())),
        ("value", Value::F64(sample_val)),
    ]))
}

/// `Physics.material_query` — Returns faceted signature traits for a physical material.
///
/// Fail closed. A missing or unknown name is an error, never
/// [`vibe::physics::MaterialSignature::sugar_cube`]. Game water forms are
/// refused: they are not [`vibe::physics::MaterialSignature::liquid_water`].
/// Optical and acoustic are readings of one EMF spectrum axis, not a baked
/// texture. Same words for Poet and every other Qualia app.
pub fn creator_material_query(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    use vibe::physics::{MaterialSignature, SignatureFacet};

    let mat_id = args::rec_str(args_v, "material").filter(|s| !s.trim().is_empty()).ok_or_else(|| {
        args::bad(
            span,
            "material_query needs a known material signature; an unknown name does not fall back to sugar_cube",
        )
    })?;
    let sig = MaterialSignature::lookup(mat_id).map_err(|e| args::bad(span, e.message()))?;

    let mut map = std::collections::BTreeMap::new();
    map.insert("id".to_string(), Value::String(sig.id.clone()));
    map.insert("name".to_string(), Value::String(sig.name.clone()));
    map.insert("writes_spatial".to_string(), Value::Bool(false));
    map.insert("baked_frame".to_string(), Value::Bool(false));
    for facet in [
        SignatureFacet::Mechanical,
        SignatureFacet::Optical,
        SignatureFacet::Acoustic,
        SignatureFacet::Chemical,
        SignatureFacet::Thermal,
    ] {
        let fields = sig.facet_fields(facet);
        if fields.is_empty() {
            continue;
        }
        let mut facet_map = std::collections::BTreeMap::new();
        for (key, field) in fields {
            facet_map.insert(key.to_string(), facet_field_to_value(field));
        }
        map.insert(facet.as_str().to_string(), Value::Record(facet_map));
    }
    Ok(Value::Record(map))
}

fn facet_field_to_value(field: vibe::physics::FacetField) -> Value {
    match field {
        vibe::physics::FacetField::Num(n) => Value::F64(n),
        vibe::physics::FacetField::Text(s) => Value::String(s),
        vibe::physics::FacetField::Texts(xs) => {
            Value::List(xs.into_iter().map(Value::String).collect())
        }
    }
}

/// `Physics.part_signature` — bind a part continuant to a material signature.
///
/// Shared words for Poet and every Qualia app: `part`, `signature`, and either
/// `facet` or `reading`. `reading` is `colour` or `sound` — two readings of one
/// EMF spectrum axis, not one facet that hides which, and not a town or game
/// dialect. The part is its own continuant. `liquid_water` is not a water
/// condition. Flora, fauna, and funga are not sugar, water, or oil records.
/// Stress changes the spectrum reading; it does not swap a baked texture or
/// write spatial coordinates. The result is an editable construct (cells +
/// records), not a baked frame.
///
/// Optional `stress` in [0, 1] shifts the spectrum reading before the facet is read.
pub fn creator_part_signature(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    use vibe::physics::PartContinuant;

    let part = args::rec_str(args_v, "part").ok_or_else(|| {
        args::bad(
            span,
            "part_signature needs { part, signature, facet or reading }",
        )
    })?;
    let signature = args::rec_str(args_v, "signature").ok_or_else(|| {
        args::bad(
            span,
            "part_signature needs { part, signature, facet or reading }",
        )
    })?;
    let facet = args::rec_str(args_v, "facet");
    let reading = args::rec_str(args_v, "reading");
    let mut bound = PartContinuant::bind_with(part, signature, facet, reading)
        .map_err(|e| args::bad(span, e.message()))?;
    if let Some(stress) = args::rec_f64(args_v, "stress") {
        bound = bound.with_stress(stress);
    }
    Ok(bound.to_record())
}

/// `Physics.tick_spectrum_reading` — record query for a colour or sound reading.
///
/// Not a present and not a painted frame. Soft-rise still waits on a render
/// tick that actually draws. This returns the same editable construct as
/// `part_signature` (part, signature, and which reading — colour or sound on
/// one EMF spectrum axis). `painted_frame` is always false. A missing GPU
/// adapter does not make this a draw, and it does not write spatial coordinates.
/// Generic for Poet and every other Qualia app.
pub fn creator_tick_spectrum_reading(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let reading = args::rec_str(args_v, "reading").ok_or_else(|| {
        args::bad(
            span,
            "tick_spectrum_reading is a record query and needs { part, signature, reading: colour|sound }",
        )
    })?;
    if !matches!(reading, "colour" | "color" | "sound") {
        return Err(args::bad(span, "reading must be colour or sound"));
    }
    let mut queried = creator_part_signature(args_v, span)?;
    if let Value::Record(rec) = &mut queried {
        rec.insert("record_query".to_string(), Value::Bool(true));
        rec.insert("painted_frame".to_string(), Value::Bool(false));
        rec.insert("presents_frame".to_string(), Value::Bool(false));
        rec.insert("adapter_required".to_string(), Value::Bool(false));
    }
    Ok(queried)
}

/// `Physics.evaluate_interaction` — Applies interaction laws to continuants and ambient fields.
///
/// Fail closed. An omitted, blank, or unknown material is an error, never
/// [`vibe::physics::MaterialSignature::sugar_cube`]. Same catalog lookup as
/// `material_query`.
pub fn creator_evaluate_interaction(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    use vibe::physics::{
        evaluate_field_interactions, ContinuantState, FieldDeclaration, InteractionEvent,
        MaterialSignature,
    };
    use vibe::Pose;

    let id = args::rec_str(args_v, "id").unwrap_or("body_01").to_string();
    // Missing and blank names take the same path as an unknown name.
    let mat_id = args::rec_str(args_v, "material").unwrap_or("");
    let mass_kg = args::rec_f64(args_v, "mass_kg").unwrap_or(0.01);
    let pos_list = args::rec_f64_list(args_v, "position").unwrap_or_else(|| vec![0.0, 0.0, 0.0]);
    let pressure_kpa = args::rec_f64(args_v, "ambient_pressure_kpa");

    let mat = MaterialSignature::lookup(mat_id).map_err(|e| args::bad(span, e.message()))?;

    let mut continuant = ContinuantState {
        id: id.clone(),
        pose: Pose {
            position: pos_list,
            orientation: vec![1.0, 0.0, 0.0, 0.0],
            frame: None,
        },
        material: mat,
        mass_kg,
        is_solid: true,
        is_crushed: false,
        current_temperature_k: 293.15,
    };

    let mut fields = Vec::new();
    if let Some(p) = pressure_kpa {
        fields.push(FieldDeclaration {
            id: "did:q42:field:custom_pressure".to_string(),
            quantity: vibe::physics::FieldQuantity::Pressure,
            unit: vibe::physics::FieldUnit::KiloPascal,
            support: vibe::FieldSupport::Region,
            representation: vibe::FieldRepresentation::Analytic,
            profile: vibe::physics::AnalyticFieldProfile::Uniform(p),
        });
    } else {
        fields.push(FieldDeclaration::standard_atmosphere());
    }

    let mut events = Vec::new();
    evaluate_field_interactions(&mut continuant, &fields, &mut events);

    let event_strs: Vec<Value> = events
        .iter()
        .map(|e| match e {
            InteractionEvent::YieldExceeded { crush_ratio, .. } => {
                Value::String(format!("YieldExceeded(crush_ratio={crush_ratio:.2})"))
            }
            InteractionEvent::PhaseChange { new_phase, .. } => {
                Value::String(format!("PhaseChange(new_phase={new_phase})"))
            }
            InteractionEvent::DissolutionStep {
                dissolved_mass_kg, ..
            } => Value::String(format!(
                "DissolutionStep(dissolved_kg={dissolved_mass_kg:.4})"
            )),
            InteractionEvent::ImmiscibleBarrier { .. } => {
                Value::String("ImmiscibleBarrier".to_string())
            }
        })
        .collect();

    Ok(args::record([
        ("id", Value::String(continuant.id)),
        ("mass_kg", Value::F64(continuant.mass_kg)),
        ("is_crushed", Value::Bool(continuant.is_crushed)),
        ("is_solid", Value::Bool(continuant.is_solid)),
        ("events", Value::List(event_strs)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use vibe::Value;

    fn rec(pairs: &[(&str, Value)]) -> Value {
        let mut m = BTreeMap::new();
        for (k, v) in pairs {
            m.insert((*k).into(), v.clone());
        }
        Value::Record(m)
    }

    #[test]
    fn wave_1d_energy_conservation() {
        let n = 50;
        let u0: Vec<f64> = (0..n)
            .map(|i| (std::f64::consts::PI * i as f64 / (n - 1) as f64).sin())
            .collect();
        let v0 = vec![0.0; n];
        let args = rec(&[
            (
                "u0",
                Value::List(u0.iter().map(|x| Value::F64(*x)).collect()),
            ),
            (
                "v0",
                Value::List(v0.iter().map(|x| Value::F64(*x)).collect()),
            ),
            ("c", Value::F64(1.0)),
            ("dx", Value::F64(0.02)),
            ("total_time", Value::F64(0.5)),
            ("samples", Value::U64(10)),
        ]);
        let r = wave_1d(&args, vibe::Span::new(0, 0)).unwrap();
        match r {
            Value::Record(m) => {
                let ei = m.get("energy_initial").and_then(args::as_f64).unwrap();
                let ef = m.get("energy_final").and_then(args::as_f64).unwrap();
                assert!(ei > 0.0, "wave should have positive energy");
                assert!(
                    (ef - ei).abs() / ei < 0.1,
                    "energy should be roughly conserved: ei={ei} ef={ef}"
                );
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn heat_diffusion_relaxes_to_mean() {
        let initial = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0];
        let args = rec(&[
            (
                "initial",
                Value::List(initial.iter().map(|x| Value::F64(*x)).collect()),
            ),
            ("alpha", Value::F64(0.1)),
            ("dx", Value::F64(0.1)),
            ("total_time", Value::F64(5.0)),
            ("samples", Value::U64(10)),
        ]);
        let r = heat_diffusion_1d(&args, vibe::Span::new(0, 0)).unwrap();
        match r {
            Value::Record(m) => {
                let dev = m
                    .get("max_deviation_from_mean")
                    .and_then(args::as_f64)
                    .unwrap();
                assert!(dev < 0.5, "heat should diffuse: max_dev={dev}");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn harmonic_oscillator_period_matches_analytic() {
        let args = rec(&[
            ("mass", Value::F64(1.0)),
            ("k_spring", Value::F64(1.0)),
            ("x0", Value::F64(1.0)),
            ("v0", Value::F64(0.0)),
            ("total_time", Value::F64(20.0)),
            ("samples", Value::U64(200)),
        ]);
        let r = harmonic_oscillator(&args, vibe::Span::new(0, 0)).unwrap();
        match r {
            Value::Record(m) => {
                let analytic = m.get("analytic_period").and_then(args::as_f64).unwrap();
                let measured = m.get("measured_period").and_then(args::as_f64).unwrap();
                assert!(analytic > 0.0);
                assert!(
                    (measured - analytic).abs() / analytic < 0.05,
                    "period mismatch: analytic={analytic} measured={measured}"
                );
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn pendulum_small_angle_period() {
        let args = rec(&[
            ("length", Value::F64(1.0)),
            ("g", Value::F64(9.81)),
            ("theta0", Value::F64(0.01)),
            ("total_time", Value::F64(10.0)),
            ("samples", Value::U64(100)),
        ]);
        let r = pendulum(&args, vibe::Span::new(0, 0)).unwrap();
        match r {
            Value::Record(m) => {
                let small = m.get("small_angle_period").and_then(args::as_f64).unwrap();
                let measured = m.get("measured_period").and_then(args::as_f64).unwrap();
                let expected = 2.0 * std::f64::consts::PI * (1.0_f64 / 9.81).sqrt();
                assert!((small - expected).abs() < 1e-10);
                assert!(
                    (measured - expected).abs() / expected < 0.05,
                    "pendulum period: small={small} measured={measured}"
                );
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn n_body_two_body_energy_conserved() {
        let masses = vec![1.0, 1.0];
        let positions = vec![-1.0, 0.0, 1.0, 0.0];
        let velocities = vec![0.0, 0.5, 0.0, -0.5];
        let args = rec(&[
            (
                "masses",
                Value::List(masses.iter().map(|x| Value::F64(*x)).collect()),
            ),
            (
                "positions",
                Value::List(positions.iter().map(|x| Value::F64(*x)).collect()),
            ),
            (
                "velocities",
                Value::List(velocities.iter().map(|x| Value::F64(*x)).collect()),
            ),
            ("g", Value::F64(1.0)),
            ("softening", Value::F64(0.1)),
            ("total_time", Value::F64(0.5)),
            ("samples", Value::U64(10)),
        ]);
        let r = n_body(&args, vibe::Span::new(0, 0)).unwrap();
        match r {
            Value::Record(m) => {
                let drift = m.get("energy_drift_rel").and_then(args::as_f64).unwrap();
                assert!(drift < 0.2, "energy drift should be bounded: drift={drift}");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn molecular_dynamics_runs() {
        let positions = vec![0.0, 0.0, 2.0, 0.0];
        let velocities = vec![0.0, 0.0, 0.0, 0.0];
        let args = rec(&[
            (
                "positions",
                Value::List(positions.iter().map(|x| Value::F64(*x)).collect()),
            ),
            (
                "velocities",
                Value::List(velocities.iter().map(|x| Value::F64(*x)).collect()),
            ),
            ("epsilon", Value::F64(1.0)),
            ("sigma", Value::F64(1.0)),
            ("mass", Value::F64(1.0)),
            ("total_time", Value::F64(0.1)),
            ("samples", Value::U64(5)),
        ]);
        let r = molecular_dynamics(&args, vibe::Span::new(0, 0)).unwrap();
        match r {
            Value::Record(m) => {
                let n = m.get("num_particles").and_then(args::as_u64).unwrap();
                assert_eq!(n, 2);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn cfd_step_returns_residual() {
        let velocity: Vec<f64> = (0..50)
            .map(|i| (std::f64::consts::PI * i as f64 / 49.0).sin())
            .collect();
        let args = rec(&[(
            "velocity",
            Value::List(velocity.iter().map(|x| Value::F64(*x)).collect()),
        )]);
        let r = cfd_step(&args, vibe::Span::new(0, 0)).unwrap();
        match r {
            Value::Record(m) => {
                let residual = m.get("residual_norm").and_then(args::as_f64).unwrap();
                assert!(residual >= 0.0, "residual must be non-negative");
                assert!(residual.is_finite(), "residual must be finite");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn quantum_states_returns_eigenvalues() {
        // Infinite square well: V=0 inside, high walls at edges.
        let n = 40;
        let potential: Vec<f64> = (0..n)
            .map(|i| if i == 0 || i == n - 1 { 1e6 } else { 0.0 })
            .collect();
        let args = rec(&[
            (
                "potential",
                Value::List(potential.iter().map(|x| Value::F64(*x)).collect()),
            ),
            ("dx", Value::F64(0.025)),
            ("mass", Value::F64(1.0)),
            ("hbar", Value::F64(1.0)),
            ("levels", Value::U64(3)),
        ]);
        let r = quantum_states_1d(&args, vibe::Span::new(0, 0)).unwrap();
        match r {
            Value::Record(m) => {
                let eigs = m.get("eigenvalues");
                assert!(eigs.is_some(), "should return eigenvalues");
                if let Some(Value::List(xs)) = eigs {
                    assert_eq!(xs.len(), 3, "should return 3 levels");
                    // Eigenvalues should be ascending.
                    let vals: Vec<f64> = xs.iter().filter_map(args::as_f64).collect();
                    assert!(vals[1] > vals[0], "eigenvalues should be ascending");
                }
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn logistic_growth_approaches_carrying_capacity() {
        let args = rec(&[
            ("n0", Value::F64(1.0)),
            ("growth_rate", Value::F64(0.5)),
            ("carrying_capacity", Value::F64(100.0)),
            ("total_time", Value::F64(20.0)),
            ("samples", Value::U64(50)),
        ]);
        let r = logistic_growth(&args, vibe::Span::new(0, 0)).unwrap();
        match r {
            Value::Record(m) => {
                if let Some(Value::List(pop)) = m.get("population") {
                    let final_n = pop.last().and_then(args::as_f64).unwrap();
                    assert!(
                        final_n > 50.0,
                        "population should approach K=100: final={final_n}"
                    );
                    assert!(
                        final_n <= 100.0,
                        "population should not exceed K: final={final_n}"
                    );
                }
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn advection_diffusion_total_conserved() {
        let initial = vec![0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0];
        let args = rec(&[
            (
                "initial",
                Value::List(initial.iter().map(|x| Value::F64(*x)).collect()),
            ),
            ("velocity", Value::F64(0.5)),
            ("diffusion_coeff", Value::F64(0.01)),
            ("dx", Value::F64(0.1)),
            ("total_time", Value::F64(0.5)),
            ("samples", Value::U64(10)),
        ]);
        let r = advection_diffusion_1d(&args, vibe::Span::new(0, 0)).unwrap();
        match r {
            Value::Record(m) => {
                let i0 = m.get("initial_total").and_then(args::as_f64).unwrap();
                let f0 = m.get("final_total").and_then(args::as_f64).unwrap();
                assert!(
                    (f0 - i0).abs() / i0.abs().max(1e-10) < 0.05,
                    "total should be conserved: i0={i0} f0={f0}"
                );
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn invoke_creator_field_sample() {
        let args = rec(&[
            ("field", Value::String("atmosphere".to_string())),
            (
                "position",
                Value::List(vec![Value::F64(0.0), Value::F64(0.0), Value::F64(0.0)]),
            ),
        ]);
        let res = creator_field_sample(&args, Span::new(0, 0)).expect("field_sample");
        match res {
            Value::Record(m) => {
                let v = m.get("value").and_then(args::as_f64).unwrap();
                assert!((v - 101.325).abs() < 1e-4);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn invoke_part_signature_names_part_facet_and_refuses_water_forms() {
        let args = rec(&[
            (
                "part",
                Value::String("did:q42:part:water-tank-shell".into()),
            ),
            ("signature", Value::String("hdpe_tank_shell".into())),
            ("facet", Value::String("mechanical".into())),
        ]);
        let res = creator_part_signature(&args, Span::new(0, 0)).expect("part_signature");
        match res {
            Value::Record(m) => {
                assert_eq!(
                    m.get("part").and_then(|v| match v {
                        Value::String(s) => Some(s.as_str()),
                        _ => None,
                    }),
                    Some("did:q42:part:water-tank-shell")
                );
                assert_eq!(
                    m.get("signature").and_then(|v| match v {
                        Value::String(s) => Some(s.as_str()),
                        _ => None,
                    }),
                    Some("did:q42:material:hdpe-tank-shell-v1")
                );
                assert_eq!(m.get("subsumes_whole"), Some(&Value::Bool(false)));
                assert_eq!(m.get("baked_frame"), Some(&Value::Bool(false)));
                assert_eq!(m.get("reads_emf_spectrum"), Some(&Value::Bool(false)));
                assert!(m.get("reading").is_none());
                match m.get("fields") {
                    Some(Value::Record(r)) => {
                        let y = r.get("yield_kpa").and_then(args::as_f64).unwrap();
                        assert!((y - 25_000.0).abs() < 1e-6);
                    }
                    other => panic!("{other:?}"),
                }
            }
            other => panic!("{other:?}"),
        }

        let grey = rec(&[
            ("part", Value::String("did:q42:part:x".into())),
            ("signature", Value::String("grey".into())),
            ("facet", Value::String("chemical".into())),
        ]);
        let err = creator_part_signature(&grey, Span::new(0, 0)).unwrap_err();
        assert!(err.to_string().contains("liquid_water"), "{err}");

        let calm = rec(&[
            (
                "part",
                Value::String("did:q42:part:water-tank-shell".into()),
            ),
            ("signature", Value::String("hdpe_tank_shell".into())),
            ("facet", Value::String("optical".into())),
        ]);
        let stressed = rec(&[
            (
                "part",
                Value::String("did:q42:part:water-tank-shell".into()),
            ),
            ("signature", Value::String("hdpe_tank_shell".into())),
            ("facet", Value::String("optical".into())),
            ("stress", Value::F64(1.0)),
        ]);
        let calm_v = creator_part_signature(&calm, Span::new(0, 0)).unwrap();
        let hot_v = creator_part_signature(&stressed, Span::new(0, 0)).unwrap();
        let albedo = |v: &Value| match v {
            Value::Record(m) => match m.get("fields") {
                Some(Value::Record(r)) => r.get("albedo").and_then(args::as_f64).unwrap(),
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        };
        assert!(albedo(&hot_v) < albedo(&calm_v));
        match &hot_v {
            Value::Record(m) => {
                assert_eq!(m.get("spectrum_axis"), Some(&Value::String("emf".into())));
                assert_eq!(m.get("writes_spatial"), Some(&Value::Bool(false)));
                assert_eq!(m.get("reading"), Some(&Value::String("colour".into())));
            }
            other => panic!("{other:?}"),
        }

        let flora = rec(&[
            ("part", Value::String("did:q42:part:organism".into())),
            ("signature", Value::String("fauna".into())),
            ("reading", Value::String("sound".into())),
        ]);
        let err = creator_part_signature(&flora, Span::new(0, 0)).unwrap_err();
        assert!(err.to_string().contains("fauna"), "{err}");
    }

    #[test]
    fn invoke_creator_material_query() {
        let args = rec(&[("material", Value::String("sugar_cube".to_string()))]);
        let res = creator_material_query(&args, Span::new(0, 0)).expect("material_query");
        match res {
            Value::Record(m) => {
                assert!(m.contains_key("mechanical"));
                assert!(m.contains_key("chemical"));
                assert_eq!(m.get("name").and_then(args::as_str), Some("Sucrose Cube"));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn material_query_unknown_does_not_resolve_to_sugar() {
        let unknown = rec(&[("material", Value::String("not_a_material".into()))]);
        let err = creator_material_query(&unknown, Span::new(0, 0)).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("not a material record"),
            "unknown must fail closed: {msg}"
        );
        assert!(
            !msg.to_ascii_lowercase().contains("sucrose"),
            "error must not name the sugar cube: {msg}"
        );

        let blank = rec(&[("material", Value::String("  ".into()))]);
        assert!(creator_material_query(&blank, Span::new(0, 0)).is_err());
        assert!(creator_material_query(&rec(&[]), Span::new(0, 0)).is_err());

        let oil = rec(&[("material", Value::String("mineral_oil".into()))]);
        match creator_material_query(&oil, Span::new(0, 0)).unwrap() {
            Value::Record(m) => {
                assert_ne!(m.get("name").and_then(args::as_str), Some("Sucrose Cube"));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn tick_spectrum_reading_is_a_record_query_not_a_frame() {
        let args = rec(&[
            ("part", Value::String("did:q42:part:sample".into())),
            ("signature", Value::String("hdpe_tank_shell".into())),
            ("reading", Value::String("colour".into())),
        ]);
        match creator_tick_spectrum_reading(&args, Span::new(0, 0)).unwrap() {
            Value::Record(m) => {
                assert_eq!(m.get("record_query"), Some(&Value::Bool(true)));
                assert_eq!(m.get("painted_frame"), Some(&Value::Bool(false)));
                assert_eq!(m.get("presents_frame"), Some(&Value::Bool(false)));
                assert_eq!(m.get("writes_spatial"), Some(&Value::Bool(false)));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn evaluate_interaction_unknown_material_does_not_become_sugar() {
        let args = rec(&[
            ("id", Value::String("body".into())),
            ("material", Value::String("not_a_material".into())),
        ]);
        let err = creator_evaluate_interaction(&args, Span::new(0, 0)).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("not a material record"), "{msg}");
        assert!(!msg.to_ascii_lowercase().contains("sucrose"), "{msg}");
    }

    #[test]
    fn evaluate_interaction_omitted_material_does_not_become_sugar() {
        let omitted = rec(&[("id", Value::String("body".into()))]);
        let err = creator_evaluate_interaction(&omitted, Span::new(0, 0)).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("not a material record"), "{msg}");
        assert!(!msg.to_ascii_lowercase().contains("sucrose"), "{msg}");
        assert!(!msg.to_ascii_lowercase().contains("sugar"), "{msg}");

        let blank = rec(&[
            ("id", Value::String("body".into())),
            ("material", Value::String("   ".into())),
        ]);
        let blank_err = creator_evaluate_interaction(&blank, Span::new(0, 0)).unwrap_err();
        let blank_msg = blank_err.to_string();
        assert!(blank_msg.contains("not a material record"), "{blank_msg}");
        assert!(
            !blank_msg.to_ascii_lowercase().contains("sucrose"),
            "{blank_msg}"
        );
    }

    #[test]
    fn invoke_creator_evaluate_interaction() {
        let args = rec(&[
            ("id", Value::String("sugar_sample".to_string())),
            ("material", Value::String("sugar_cube".to_string())),
            ("ambient_pressure_kpa", Value::F64(200.0)),
        ]);
        let res =
            creator_evaluate_interaction(&args, Span::new(0, 0)).expect("evaluate_interaction");
        match res {
            Value::Record(m) => {
                let crushed = m.get("is_crushed").unwrap();
                assert_eq!(crushed, &Value::Bool(true));
            }
            other => panic!("{other:?}"),
        }
    }
}
