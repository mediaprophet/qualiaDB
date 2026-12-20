//! Embedded frozen §6.1–6.4 ABI WGSL module and specialist `qinst:` WESL compute kernels.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.

/// Canonical WESL module path hosting the frozen §6.1–6.4 ABI struct declarations.
pub const FROZEN_ABI_MODULE_PATH: &str = "qinst::abi::frozen_records";

/// Frozen §6.1–6.4 WGSL struct layouts (`Matter64Record` 64 B, `EmfWaveState` 80 B,
/// `CohortDescriptor` 32 B, `FluidPressureField` 48 B, `InstructiveDirectionEnvelope` 64 B).
pub const FROZEN_ABI_WGSL: &str = r#"
struct Matter64Record {
    mass_density: f32,
    youngs_modulus: f32,
    shear_modulus: f32,
    poisson_ratio: f32,
    moisture_turgor_ratio: f32,
    thermal_capacity: f32,
    thermal_conductivity: f32,
    yield_strength: f32,
    biochemical_marker_id: u32,
    dielectric_permittivity: f32,
    acoustic_velocity_shear: f32,
    acoustic_velocity_bulk: f32,
    damping_loss_factor: f32,
    porosity: f32,
    temperature_k: f32,
    thermal_emissivity_lwir: f32,
};

struct EmfWaveState {
    spectral_radiance: array<f32, 8>,
    polarization_stokes: vec4<f32>,
    phase_coherence: f32,
    scattering_albedo: f32,
    extinction_coeff: f32,
    refractive_index_real: f32,
    absorbed_power_w_m2: f32,
    solar_band_absorptance: f32,
    thermal_lwir_emissivity: f32,
    waveband_profile_id: u32,
};

struct CohortDescriptor {
    instance_offset: u32,
    instance_count: u32,
    diameter_min_m: f32,
    diameter_max_m: f32,
    matter_id: u32,
    flexural_rigidity_ei: f32,
    structural_damping: f32,
    flags: u32,
};

struct FluidPressureField {
    cell_origin: vec4<f32>,
    cell_dimensions: vec4<f32>,
    grid_resolution: vec4<u32>,
};

struct InstructiveDirectionEnvelope {
    origin_and_radius: vec4<f32>,
    wind_vector_and_gust: vec4<f32>,
    time_bounds_and_phase: vec4<f32>,
    cohort_mask_and_flags: vec4<u32>,
};
"#;

pub const EULER_BERNOULLI_WESL: &str = r#"
import qinst::abi::frozen_records;

const PI_F32: f32 = 3.14159265359;
const CANTILEVER_BETA1_SQ: f32 = 3.5160153;

@group(0) @binding(0) var<storage, read> cohorts: array<CohortDescriptor>;
@group(0) @binding(1) var<storage, read> materials: array<Matter64Record>;
@group(0) @binding(2) var<storage, read> envelopes: array<InstructiveDirectionEnvelope>;
@group(0) @binding(3) var<storage, read_write> sway_results: array<vec4<f32>>;

@compute @workgroup_size(64)
fn euler_bernoulli_branch_sway_cs(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= arrayLength(&cohorts)) {
        return;
    }
    let cohort = cohorts[idx];
    let mat_idx = min(cohort.matter_id, arrayLength(&materials) - 1u);
    let mat = materials[mat_idx];
    let env = envelopes[min(idx, arrayLength(&envelopes) - 1u)];

    let r = max(0.25 * (cohort.diameter_min_m + cohort.diameter_max_m), 1.0e-5);
    let r2 = r * r;
    let r4 = r2 * r2;
    let area = PI_F32 * r2;
    let inertia = 0.25 * PI_F32 * r4;
    let ei = max(mat.youngs_modulus * inertia, 1.0e-12);

    let length_m = max(env.origin_and_radius.w, 1.0e-4);
    let lateral_force = length(env.wind_vector_and_gust.xyz);
    let l3 = length_m * length_m * length_m;
    let tip_deflection = (lateral_force * l3) / (3.0 * ei);

    let linear_mass = max(mat.mass_density * area, 1.0e-9);
    let omega_0 = (CANTILEVER_BETA1_SQ / (length_m * length_m)) * sqrt(ei / linear_mass);
    let damping = max(cohort.structural_damping, mat.damping_loss_factor);
    let phase_lag = atan2(damping, 1.0);

    sway_results[idx] = vec4<f32>(ei, tip_deflection, omega_0, phase_lag);
}
"#;

pub const KIRCHHOFF_THERMAL_WESL: &str = r#"
import qinst::abi::frozen_records;

const SIGMA_SB: f32 = 5.6703744e-8;

struct RadiativeParams {
    incident_irradiance_w_m2: f32,
    sky_temp_k: f32,
    thickness_m: f32,
    dt_s: f32,
};

@group(0) @binding(0) var<storage, read_write> materials: array<Matter64Record>;
@group(0) @binding(1) var<storage, read_write> emf_states: array<EmfWaveState>;
@group(0) @binding(2) var<uniform> atmosphere: FluidPressureField;
@group(0) @binding(3) var<uniform> params: RadiativeParams;

@compute @workgroup_size(64)
fn kirchhoff_radiative_thermal_cs(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= arrayLength(&materials) || idx >= arrayLength(&emf_states)) {
        return;
    }
    var mat = materials[idx];
    var emf = emf_states[idx];

    let alpha_solar = clamp(emf.solar_band_absorptance, 0.0, 1.0);
    let eps_lwir = clamp(emf.thermal_lwir_emissivity, 0.0, 1.0);
    let p_abs = alpha_solar * max(params.incident_irradiance_w_m2, 0.0);

    let t_s = max(mat.temperature_k, 1.0);
    let t_sky = max(params.sky_temp_k, 1.0);
    let t_s2 = t_s * t_s;
    let t_sky2 = t_sky * t_sky;
    let p_em = eps_lwir * SIGMA_SB * ((t_s2 * t_s2) - (t_sky2 * t_sky2));

    let heat_cap_area = max(mat.mass_density * params.thickness_m * mat.thermal_capacity, 1.0e-6);
    let dt_dt = (p_abs - p_em) / heat_cap_area;

    emf.absorbed_power_w_m2 = p_abs;
    mat.temperature_k = max(t_s + dt_dt * params.dt_s, 1.0);
    mat.thermal_emissivity_lwir = eps_lwir;

    if (atmosphere.cell_origin.w <= 0.0) {
        mat.temperature_k = t_s;
    }
    materials[idx] = mat;
    emf_states[idx] = emf;
}
"#;

pub const MONIN_OBUKHOV_WESL: &str = r#"
import qinst::abi::frozen_records;

struct ConvectionParams {
    free_convection_h0: f32,
    forced_convection_ku: f32,
    thickness_m: f32,
    dt_s: f32,
};

@group(0) @binding(0) var<storage, read_write> materials: array<Matter64Record>;
@group(0) @binding(1) var<uniform> atmosphere: FluidPressureField;
@group(0) @binding(2) var<uniform> envelope: InstructiveDirectionEnvelope;
@group(0) @binding(3) var<uniform> params: ConvectionParams;
@group(0) @binding(4) var<storage, read_write> convection_out: array<vec4<f32>>;

@compute @workgroup_size(64)
fn monin_obukhov_convective_cooling_cs(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= arrayLength(&materials) || idx >= arrayLength(&convection_out)) {
        return;
    }
    var mat = materials[idx];
    let wind_speed = length(envelope.wind_vector_and_gust.xyz);
    let h_c = params.free_convection_h0 + params.forced_convection_ku * pow(max(wind_speed, 0.0), 0.8);
    let t_s = mat.temperature_k;
    let t_a = atmosphere.cell_origin.w;
    let sensible_flux_h = h_c * (t_s - t_a);

    let heat_cap_area = max(mat.mass_density * params.thickness_m * mat.thermal_capacity, 1.0e-6);
    let dt_dt = -sensible_flux_h / heat_cap_area;
    mat.temperature_k = max(t_s + dt_dt * params.dt_s, 1.0);

    materials[idx] = mat;
    convection_out[idx] = vec4<f32>(h_c, sensible_flux_h, dt_dt, wind_speed);
}
"#;
