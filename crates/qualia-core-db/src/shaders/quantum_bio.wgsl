// Quantum Biology Compute Shader (L6QuantumPhysics -> L1/L2 Biophysical Coupling)
//
// Evaluates physically parameterized quantum-biological observables with strict 16-byte
// POD alignment, hardware math intrinsics, and branchless confidence/state evaluation:
//   0: WKB Electron Tunneling (eV / nm / m_e units: kappa[nm^-1] = 5.123167 * sqrt(m_eff * dV_eV))
//   1: Cryptochrome Radical-Pair Singlet-Triplet Zeeman & Hyperfine Coherent Mixing (mT / ns)
//   2: WKB Proton / Hydride Hydrogen-Bond Tunneling (m_p = 1836.15267 * m_e)
//   3: Ligand-Receptor Boltzmann Free-Energy Occupancy & Dissociation Equilibrium (eV / K)
//   4: Bell Tunneling-Corrected Eyring-Arrhenius Enzyme Catalysis Rate (eV / K / s^-1)

struct QuantumUniforms {
    computation_type: u32,
    num_particles: u32,
    time_step_ns: f32,
    temperature_k: f32,
    barrier_height_ev: f32,
    barrier_width_nm: f32,
    magnetic_field_mt: f32,
    hyperfine_coupling_mt: f32,
    singlet_rate_ns: f32,
    triplet_rate_ns: f32,
    receptor_affinity_ev: f32,
    catalytic_prefactor_inv_s: f32,
};

// 64-byte 16-byte-aligned QuantumInput (eliminates bare vec3<f32> alignment traps)
struct QuantumInput {
    position_id: vec4<f32>,    // xyz: nm, w: bitcast<f32>(particle_id)
    velocity_energy: vec4<f32>,// xyz: nm/ns, w: energy_ev
    mass_charge_spin_phase: vec4<f32>, // x: mass_me_units, y: charge_e, z: spin_hbar, w: phase_rad
    amplitude: vec4<f32>,      // Coherent 2-state complex spinor (Re0, Im0, Re1, Im1)
};

// 32-byte 16-byte-aligned QuantumOutput
struct QuantumOutput {
    result_type: u32,
    computation_steps: u32,
    error_code: u32,
    confidence: f32,
    primary_value: f32,
    secondary_value: f32,
    _pad0: vec2<f32>,
    quantum_state: vec4<f32>,
};

@group(0) @binding(0) var<uniform> uniforms: QuantumUniforms;
@group(0) @binding(1) var<storage, read> input_buffer: array<QuantumInput>;
@group(0) @binding(2) var<storage, read_write> output_buffer: array<QuantumOutput>;

// sqrt(2 * m_e * 1 eV) / hbar = 5.1231672 nm^-1
const WKB_KAPPA_EV_NM: f32 = 5.1231672;
// Boltzmann constant in eV / K
const KB_EV_PER_K: f32 = 8.61733326e-5;
// Electron gyromagnetic ratio g_e * mu_B / hbar = 0.17608596 rad / (mT * ns)
const GAMMA_E_RAD_PER_MT_NS: f32 = 0.17608596;
const PROTON_TO_ELECTRON_MASS: f32 = 1836.15267;

fn branchless_range_confidence(val: f32, lo_soft: f32, hi_soft: f32) -> f32 {
    let in_lo = smoothstep(lo_soft * 0.1, lo_soft, val);
    let in_hi = 1.0 - smoothstep(hi_soft, hi_soft * 2.0, val);
    return clamp(0.50 + 0.45 * in_lo * in_hi, 0.50, 0.95);
}

fn evaluate_wkb_tunneling(in_p: QuantumInput, mass_me: f32) -> QuantumOutput {
    let v0_ev = max(uniforms.barrier_height_ev, 1.0e-5);
    let width_nm = max(uniforms.barrier_width_nm, 1.0e-4);
    let e_ev = max(in_p.velocity_energy.w, 0.0);
    let dv_ev = max(v0_ev - e_ev, 0.0);
    let kappa_nm_inv = WKB_KAPPA_EV_NM * sqrt(max(mass_me, 0.01) * dv_ev);
    let exponent = clamp(2.0 * kappa_nm_inv * width_nm, 0.0, 80.0);
    let prob = select(exp(-exponent), 1.0, e_ev >= v0_ev);
    let eff_exp = select(exponent, 0.0, e_ev >= v0_ev);

    let amp = sqrt(prob);
    // omega = E / hbar; 1 eV / hbar = 1519.2674 rad / ps = 1.5192674e6 rad / ns (modulo 2*pi via fract)
    let cycles = fract(e_ev * uniforms.time_step_ns * 241798.92);
    let phase = in_p.mass_charge_spin_phase.w + cycles * 6.283185307;

    var out: QuantumOutput;
    out.result_type = 0u;
    out.computation_steps = 1u;
    out.error_code = 0u;
    out.confidence = branchless_range_confidence(e_ev / v0_ev, 0.08, 0.92);
    out.primary_value = prob;
    out.secondary_value = eff_exp;
    out._pad0 = vec2<f32>(0.0);
    out.quantum_state = vec4<f32>(amp * cos(phase), amp * sin(phase), sqrt(max(1.0 - prob, 0.0)), 0.0);
    return out;
}

fn evaluate_radical_pair(in_p: QuantumInput) -> QuantumOutput {
    let b_eff_mt = sqrt(
        uniforms.magnetic_field_mt * uniforms.magnetic_field_mt
        + uniforms.hyperfine_coupling_mt * uniforms.hyperfine_coupling_mt
    );
    let omega_rad_ns = GAMMA_E_RAD_PER_MT_NS * b_eff_mt;
    let dt = max(uniforms.time_step_ns, 0.0);
    let theta = 0.5 * omega_rad_ns * dt;
    let c_s = cos(theta);
    let s_t = sin(theta);

    let k_s = max(uniforms.singlet_rate_ns, 1.0e-5);
    let k_t = max(uniforms.triplet_rate_ns, 1.0e-5);
    let eff_rate = k_s * c_s * c_s + k_t * s_t * s_t;
    let singlet_yield = (k_s * c_s * c_s / max(eff_rate, 1.0e-6)) * (1.0 - exp(-clamp(eff_rate * dt, 0.0, 60.0)));

    var out: QuantumOutput;
    out.result_type = 1u;
    out.computation_steps = 1u;
    out.error_code = 0u;
    out.confidence = branchless_range_confidence(singlet_yield, 0.02, 0.98);
    out.primary_value = singlet_yield;
    out.secondary_value = eff_rate;
    out._pad0 = vec2<f32>(in_p.mass_charge_spin_phase.z, b_eff_mt);
    out.quantum_state = vec4<f32>(c_s, 0.0, s_t, 0.0);
    return out;
}

fn evaluate_drug_binding(in_p: QuantumInput) -> QuantumOutput {
    let kt_ev = max(KB_EV_PER_K * max(uniforms.temperature_k, 1.0), 1.0e-5);
    let dg_ev = in_p.velocity_energy.w - uniforms.receptor_affinity_ev;
    let boltz = exp(clamp(dg_ev / kt_ev, -40.0, 40.0));
    let occupancy = 1.0 / (1.0 + boltz);
    let kd_rel = boltz;

    var out: QuantumOutput;
    out.result_type = 2u;
    out.computation_steps = 1u;
    out.error_code = 0u;
    out.confidence = branchless_range_confidence(occupancy, 0.05, 0.95);
    out.primary_value = occupancy;
    out.secondary_value = kd_rel;
    out._pad0 = vec2<f32>(0.0);
    out.quantum_state = vec4<f32>(occupancy, 1.0 - occupancy, dg_ev, kt_ev);
    return out;
}

fn evaluate_enzyme_catalysis(in_p: QuantumInput) -> QuantumOutput {
    let temp_k = max(uniforms.temperature_k, 10.0);
    let kt_ev = max(KB_EV_PER_K * temp_k, 1.0e-5);
    let ea_ev = max(in_p.velocity_energy.w, 1.0e-4);
    let arrhenius = exp(-clamp(ea_ev / kt_ev, 0.0, 50.0));

    // Bell parabolic barrier quantum-tunneling correction Q_t = (u/2) / sin(u/2) bounded smoothly
    let width_nm = max(uniforms.barrier_width_nm, 0.03);
    let hbar_omega_b_ev = (2.0 * ea_ev) / max(WKB_KAPPA_EV_NM * sqrt(PROTON_TO_ELECTRON_MASS * ea_ev) * width_nm, 0.5);
    let u_half = clamp(0.5 * hbar_omega_b_ev / kt_ev, 0.001, 1.48);
    let bell_q = u_half / max(sin(u_half), 1.0e-3);
    let k_cat = max(uniforms.catalytic_prefactor_inv_s, 1.0) * arrhenius * bell_q;

    var out: QuantumOutput;
    out.result_type = 3u;
    out.computation_steps = 1u;
    out.error_code = 0u;
    out.confidence = branchless_range_confidence(u_half, 0.05, 1.35);
    out.primary_value = k_cat;
    out.secondary_value = bell_q;
    out._pad0 = vec2<f32>(0.0);
    out.quantum_state = vec4<f32>(k_cat, bell_q, arrhenius, u_half);
    return out;
}

@compute @workgroup_size(64, 1, 1)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let tid = global_id.x;
    if (tid >= uniforms.num_particles) {
        return;
    }

    let in_p = input_buffer[tid];
    let mass_me = max(in_p.mass_charge_spin_phase.x, 1.0);
    var out: QuantumOutput;

    switch (uniforms.computation_type) {
        case 0u: {
            out = evaluate_wkb_tunneling(in_p, mass_me);
        }
        case 1u: {
            out = evaluate_radical_pair(in_p);
        }
        case 2u: {
            out = evaluate_wkb_tunneling(in_p, PROTON_TO_ELECTRON_MASS);
        }
        case 3u: {
            out = evaluate_drug_binding(in_p);
        }
        case 4u: {
            out = evaluate_enzyme_catalysis(in_p);
        }
        default: {
            out.result_type = 255u;
            out.computation_steps = 0u;
            out.error_code = 1u;
            out.confidence = 0.0;
            out.primary_value = 0.0;
            out.secondary_value = 0.0;
            out._pad0 = vec2<f32>(0.0);
            out.quantum_state = vec4<f32>(0.0);
        }
    }

    output_buffer[tid] = out;
}
