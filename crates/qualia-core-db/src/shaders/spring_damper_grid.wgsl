// Analytical Mass-Spring-Damper Multi-Instance Grid Compute Kernel
// Evaluates parallel closed-form spring dynamics across thousands of vertices/particles.

struct SpringParticle {
    pos_x: f32,
    pos_y: f32,
    pos_z: f32,
    vel_x: f32,
    vel_y: f32,
    vel_z: f32,
    target_x: f32,
    target_y: f32,
    target_z: f32,
    stiffness: f32,
    damping: f32,
    mass: f32,
};

struct SpringParams {
    count: u32,
    dt: f32,
    _pad0: f32,
    _pad1: f32,
};

@group(0) @binding(0) var<uniform> params: SpringParams;
@group(0) @binding(1) var<storage, read> particles_in: array<SpringParticle>;
@group(0) @binding(2) var<storage, read_write> particles_out: array<SpringParticle>;

fn step_spring_1d(pos: f32, vel: f32, goal: f32, k: f32, c: f32, m: f32, dt: f32) -> vec2<f32> {
    let x0 = pos - goal;
    let v0 = vel;
    let mass_safe = max(m, 1.0e-4);
    let k_safe = max(k, 1.0e-4);

    let omega_n = sqrt(k_safe / mass_safe);
    let zeta = max(c, 0.0) / (2.0 * sqrt(mass_safe * k_safe));

    // Critical branch (|zeta - 1| < 1e-3)
    let decay_crit = exp(-omega_n * dt);
    let c2_crit = fma(omega_n, x0, v0);
    let x_crit = fma(c2_crit, dt, x0) * decay_crit;
    let v_crit = (c2_crit - omega_n * fma(c2_crit, dt, x0)) * decay_crit;
    let res_crit = vec2<f32>(goal + x_crit, v_crit);

    // Under-damped branch (zeta < 1)
    let under_rad = max(1.0 - zeta * zeta, 1.0e-6);
    let omega_d = omega_n * sqrt(under_rad);
    let decay_under = exp(-zeta * omega_n * dt);
    let cos_t = cos(omega_d * dt);
    let sin_t = sin(omega_d * dt);
    let c2_under = fma(zeta * omega_n, x0, v0) / omega_d;
    let x_under = decay_under * fma(x0, cos_t, c2_under * sin_t);
    let v_under = decay_under * (
        fma(-zeta * omega_n, x0, omega_d * c2_under) * cos_t
        - fma(omega_d, x0, zeta * omega_n * c2_under) * sin_t
    );
    let res_under = vec2<f32>(goal + x_under, v_under);

    // Over-damped branch (zeta > 1)
    let over_rad = max(zeta * zeta - 1.0, 1.0e-6);
    let gamma = omega_n * sqrt(over_rad);
    let r1 = -zeta * omega_n + gamma;
    let r2 = -zeta * omega_n - gamma;
    let denom_over = select(r2 - r1, -2.0e-3, abs(r2 - r1) < 1.0e-5);
    let c2_over = (v0 - r1 * x0) / denom_over;
    let c1_over = x0 - c2_over;
    let e1 = exp(clamp(r1 * dt, -40.0, 0.0));
    let e2 = exp(clamp(r2 * dt, -40.0, 0.0));
    let x_over = fma(c1_over, e1, c2_over * e2);
    let v_over = fma(c1_over * r1, e1, c2_over * r2 * e2);
    let res_over = vec2<f32>(goal + x_over, v_over);

    let non_crit = select(res_over, res_under, zeta < 1.0);
    return select(non_crit, res_crit, abs(zeta - 1.0) < 1.0e-3);
}

@compute @workgroup_size(64)
fn spring_grid_main(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let idx = global_id.x;
    if (idx >= params.count) {
        return;
    }

    let p = particles_in[idx];
    let res_x = step_spring_1d(p.pos_x, p.vel_x, p.target_x, p.stiffness, p.damping, p.mass, params.dt);
    let res_y = step_spring_1d(p.pos_y, p.vel_y, p.target_y, p.stiffness, p.damping, p.mass, params.dt);
    let res_z = step_spring_1d(p.pos_z, p.vel_z, p.target_z, p.stiffness, p.damping, p.mass, params.dt);

    var out_p = p;
    out_p.pos_x = res_x.x;
    out_p.vel_x = res_x.y;
    out_p.pos_y = res_y.x;
    out_p.vel_y = res_y.y;
    out_p.pos_z = res_z.x;
    out_p.vel_z = res_z.y;

    particles_out[idx] = out_p;
}
